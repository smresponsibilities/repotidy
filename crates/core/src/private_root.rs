//! Fail-closed Windows ACL preflight for production backup scratch/output roots.
//! Read only: never modifies a user-selected ACL. The caller must prevent
//! subsequent ACL or path replacement; administrators and SYSTEM are trusted.
use std::path::Path;

#[cfg(windows)]
const VERIFY: &str = r#"
$ErrorActionPreference = 'Stop'
$PSModuleAutoLoadingPreference = 'None'
$stage = 'directory'
try {
    $path = $env:REPOTIDY_ACL_TARGET
    $item = [IO.DirectoryInfo]::new($path)
    if (-not $item.Exists -or $item.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) { exit 11 }
    $stage = 'owner'
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $sid = $identity.User
    $sections = [Security.AccessControl.AccessControlSections]'Access, Owner'
    $acl = $item.GetAccessControl($sections)
    $owner = $acl.GetOwner([Security.Principal.SecurityIdentifier]).Value
    # Elevated Windows tokens may create directories owned by BUILTIN\Administrators.
    # Accept only the effective token's actual default owner in that already
    # trusted group; all DACL checks still require explicit current-user access.
    $admin = 'S-1-5-32-544'
    $principal = [Security.Principal.WindowsPrincipal]::new($identity)
    $trustedDefault = $owner -eq $admin -and $identity.Owner.Value -eq $admin -and $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    if ($owner -ne $sid.Value -and -not $trustedDefault) { exit 12 }
    if (-not $acl.AreAccessRulesCanonical) { exit 13 }
    $stage = 'descriptor'
    [byte[]]$descriptor = $acl.GetSecurityDescriptorBinaryForm()
    $raw = [Security.AccessControl.RawSecurityDescriptor]::new($descriptor, 0)
    if ($null -eq $raw.DiscretionaryAcl -or -not $raw.ControlFlags.HasFlag([Security.AccessControl.ControlFlags]::DiscretionaryAclPresent)) { exit 14 }
    $allowed = @($sid.Value, 'S-1-5-18', 'S-1-5-32-544')
    $stage = 'ace'
    $full = [int][Security.AccessControl.FileSystemRights]::FullControl
    $hasInheritedOwnerAccess = $false
    $dacl = $raw.DiscretionaryAcl
    for ($i = 0; $i -lt $dacl.Count; $i++) {
        $ace = $dacl[$i]
        if ($ace -isnot [Security.AccessControl.CommonAce] -or $ace.IsCallback -or
            $ace.AceQualifier -ne [Security.AccessControl.AceQualifier]::AccessAllowed -or
            $allowed -notcontains $ace.SecurityIdentifier.Value) { exit 15 }
        $flags = $ace.AceFlags
        if ($ace.SecurityIdentifier.Value -eq $sid.Value -and
            ($ace.AccessMask -band $full) -eq $full -and
            $flags.HasFlag([Security.AccessControl.AceFlags]::ObjectInherit) -and
            $flags.HasFlag([Security.AccessControl.AceFlags]::ContainerInherit) -and
            -not $flags.HasFlag([Security.AccessControl.AceFlags]::InheritOnly) -and
            -not $flags.HasFlag([Security.AccessControl.AceFlags]::NoPropagateInherit)) {
            $hasInheritedOwnerAccess = $true
        }
    }
    if (-not $hasInheritedOwnerAccess) { exit 16 }
    exit 0
} catch { [Console]::Error.WriteLine($stage + ':' + $_.Exception.GetType().FullName); exit 5 }
"#;

// Windows PowerShell expects UTF-16LE Base64 for -EncodedCommand. Encode only
// fixed program-owned scripts; selected paths are still passed as data.
#[cfg(any(windows, test))]
fn encoded_script(script: &str) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut encoded = String::new();
    for chunk in bytes.chunks(3) {
        let a = u32::from(chunk[0]);
        let b = u32::from(*chunk.get(1).unwrap_or(&0));
        let c = u32::from(*chunk.get(2).unwrap_or(&0));
        let word = (a << 16) | (b << 8) | c;
        encoded.push(char::from(ALPHABET[((word >> 18) & 63) as usize]));
        encoded.push(char::from(ALPHABET[((word >> 12) & 63) as usize]));
        encoded.push(if chunk.len() > 1 {
            char::from(ALPHABET[((word >> 6) & 63) as usize])
        } else {
            '='
        });
        encoded.push(if chunk.len() > 2 {
            char::from(ALPHABET[(word & 63) as usize])
        } else {
            '='
        });
    }
    encoded
}

#[cfg(windows)]
pub(crate) const ACL_PREFLIGHT_TIMEOUT_SECS: u64 = 60;

#[cfg(windows)]
fn run_script(path: &Path, script: &str) -> bool {
    use std::os::windows::fs::MetadataExt;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    if !path.is_absolute() || !meta.is_dir() || meta.file_attributes() & 0x400 != 0 {
        return false;
    }
    let Ok(canonical) = std::fs::canonicalize(path) else {
        return false;
    };
    let Some(value) = canonical.to_str() else {
        return false;
    };
    let value = value.strip_prefix(r"\\?\").unwrap_or(value);
    // Ordinary local drive only; no UNC, device paths or alternate streams.
    let bytes = value.as_bytes();
    if bytes.len() < 3
        || !bytes[0].is_ascii_alphabetic()
        || bytes[1] != b':'
        || bytes[2] != b'\\'
        || bytes[3..].contains(&b':')
    {
        return false;
    }
    let Some(system) = std::env::var_os("SystemRoot") else {
        return false;
    };
    let exe = Path::new(&system).join("System32/WindowsPowerShell/v1.0/powershell.exe");
    if !exe.is_absolute() || !exe.is_file() {
        return false;
    }
    // Do not inherit PowerShell 7 or user-controlled module search paths.
    let modules = exe
        .parent()
        .expect("absolute system executable")
        .join("Modules");
    let encoded = encoded_script(script);
    // The fixture executable is not compiled with cfg(test). Allow only
    // fixed stage/status diagnostics on CI; never log selected paths or keys.
    let diagnostics = cfg!(test) || std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true");
    let Ok(mut child) = Command::new(exe)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-EncodedCommand",
            &encoded,
        ])
        .env("PSModulePath", modules)
        .env("REPOTIDY_ACL_TARGET", value)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(if diagnostics {
            Stdio::inherit()
        } else {
            Stdio::null()
        })
        .spawn()
    else {
        if diagnostics {
            eprintln!("ACL preflight subprocess could not start");
        }
        return false;
    };
    // Cold Windows PowerShell startup can exceed 15 seconds on loaded CI
    // runners. Keep the fail-closed deadline bounded without changing ACL rules.
    let deadline = Instant::now() + Duration::from_secs(ACL_PREFLIGHT_TIMEOUT_SECS);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if diagnostics && !status.success() {
                    eprintln!("ACL preflight subprocess status: {:?}", status.code());
                }
                return status.success();
            }
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            outcome => {
                if diagnostics {
                    let reason = if outcome.is_ok() {
                        "deadline exceeded"
                    } else {
                        "wait failed"
                    };
                    eprintln!("ACL preflight subprocess: {reason}");
                }
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

/// On Windows require current-user ownership or the effective administrator
/// token's trusted default owner, with no access grants beyond the current
/// account, SYSTEM or Administrators, and inheritable current-user access.
/// Other platforms retain their existing private-path contract.
pub fn backup_root_allowed(path: &Path) -> bool {
    #[cfg(windows)]
    return run_script(path, VERIFY);
    #[cfg(not(windows))]
    {
        let _ = path;
        true
    }
}

pub(crate) fn require_backup_root(path: &Path) -> Result<(), crate::backup_stream::StreamError> {
    if backup_root_allowed(path) {
        Ok(())
    } else {
        Err(crate::backup_stream::StreamError::Invalid)
    }
}

/// Test-only: configure a newly created disposable directory, never a user path.
#[cfg(test)]
pub(crate) fn private_fixture(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    #[cfg(windows)]
    {
        const PRIVATE: &str = r#"
$ErrorActionPreference = 'Stop'
$PSModuleAutoLoadingPreference = 'None'
$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User
$acl = [Security.AccessControl.DirectorySecurity]::new()
$acl.SetOwner($sid)
$acl.SetAccessRuleProtection($true, $false)
$rule = [Security.AccessControl.FileSystemAccessRule]::new($sid, 'FullControl', 'ContainerInherit, ObjectInherit', 'None', 'Allow')
$acl.AddAccessRule($rule)
[IO.DirectoryInfo]::new($env:REPOTIDY_ACL_TARGET).SetAccessControl($acl)
"#;
        assert!(run_script(path, PRIVATE));
        assert!(backup_root_allowed(path));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoded_command_preserves_utf16le() {
        assert_eq!(encoded_script(""), "");
        assert_eq!(encoded_script("A"), "QQA=");
        assert_eq!(encoded_script("A😀"), "QQA92ADe");
        assert_eq!(encoded_script("A\nB"), "QQAKAEIA");
    }

    #[test]
    fn backup_acl_preflight_native_fixture() {
        let root = tempfile::tempdir().unwrap();
        #[cfg(windows)]
        {
            let fixture = root.path().join("acl fixture");
            std::fs::create_dir(&fixture).unwrap();
            const PRIVATE: &str = r#"
$ErrorActionPreference = 'Stop'
$PSModuleAutoLoadingPreference = 'None'
$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User
$acl = [Security.AccessControl.DirectorySecurity]::new()
$acl.SetOwner($sid)
$acl.SetAccessRuleProtection($true, $false)
$rule = [Security.AccessControl.FileSystemAccessRule]::new($sid, 'FullControl', 'ContainerInherit, ObjectInherit', 'None', 'Allow')
$acl.AddAccessRule($rule)
[IO.DirectoryInfo]::new($env:REPOTIDY_ACL_TARGET).SetAccessControl($acl)
"#;
            assert!(run_script(&fixture, PRIVATE));
            assert!(backup_root_allowed(&fixture));
            let child = fixture.join("child");
            std::fs::create_dir(&child).unwrap();
            assert!(backup_root_allowed(&child));
            const BROAD: &str = r#"
$ErrorActionPreference = 'Stop'
$PSModuleAutoLoadingPreference = 'None'
$sections = [Security.AccessControl.AccessControlSections]'Access, Owner'
$acl = [IO.DirectoryInfo]::new($env:REPOTIDY_ACL_TARGET).GetAccessControl($sections)
$everyone = [Security.Principal.SecurityIdentifier]::new('S-1-1-0')
$rule = [Security.AccessControl.FileSystemAccessRule]::new($everyone, 'ReadAndExecute', 'ContainerInherit, ObjectInherit', 'None', 'Allow')
$acl.AddAccessRule($rule)
[IO.DirectoryInfo]::new($env:REPOTIDY_ACL_TARGET).SetAccessControl($acl)
"#;
            assert!(run_script(&fixture, BROAD));
            assert!(!backup_root_allowed(&fixture));
            let source = root.path().join("source");
            std::fs::write(&source, b"fixture").unwrap();
            let destination = fixture.join("capture");
            assert_eq!(
                crate::backup_transaction::capture_selected(
                    [61; 32],
                    &destination,
                    &[(crate::backup_manifest::Component::ReleaseAssets, &source)],
                    |_, _| panic!("unsafe parent must not persist keys"),
                ),
                Err(crate::backup_stream::StreamError::Invalid)
            );
            assert!(!destination.exists());
            assert!(run_script(&fixture, PRIVATE));
            assert!(!backup_root_allowed(&fixture.join("missing")));
        }
        #[cfg(not(windows))]
        assert!(backup_root_allowed(root.path()));
    }
}
