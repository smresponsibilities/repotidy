# Fresh disposable fixture only. No production ACL changes.
param([switch]$Broad)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
if ($env:GITHUB_ACTIONS -ne 'true' -or -not $env:RUNNER_TEMP -or -not $env:REPOTIDY_LEDGER_FIXTURE) {
    throw 'CI only'
}
$path = [IO.Path]::GetFullPath($env:REPOTIDY_LEDGER_FIXTURE)
$base = [IO.Path]::GetFullPath($env:RUNNER_TEMP).TrimEnd('\') + '\'
if (-not $path.StartsWith($base, [StringComparison]::OrdinalIgnoreCase) -or
    (Test-Path -LiteralPath $path)) { throw 'expected vacant fixture under runner temp' }
$item = New-Item -ItemType Directory -Path $path
if ($item.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) { throw 'unexpected reparse point' }
$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User
$acl = [Security.AccessControl.DirectorySecurity]::new()
$acl.SetOwner($sid)
$acl.SetAccessRuleProtection($true, $false)
$rule = [Security.AccessControl.FileSystemAccessRule]::new($sid, 'FullControl', 'ContainerInherit, ObjectInherit', 'None', 'Allow')
$acl.AddAccessRule($rule)
if ($Broad) {
    $everyone = [Security.Principal.SecurityIdentifier]::new('S-1-1-0')
    $wide = [Security.AccessControl.FileSystemAccessRule]::new($everyone, 'ReadAndExecute', 'ContainerInherit, ObjectInherit', 'None', 'Allow')
    $acl.AddAccessRule($wide)
}
Set-Acl -LiteralPath $path -AclObject $acl
# Check exact production policy before launching the installed binary.
$source = Get-Content (Join-Path $PSScriptRoot '../crates/core/src/private_root.rs') -Raw
$match = [regex]::Match($source, '(?s)const VERIFY: &str = r#"\r?\n(.*?)\r?\n"#;')
if (-not $match.Success) { throw 'production verifier not found' }
$encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($match.Groups[1].Value))
$exe = Join-Path $env:SystemRoot 'System32/WindowsPowerShell/v1.0/powershell.exe'
$env:PSModulePath = Join-Path (Split-Path $exe -Parent) 'Modules'
$env:REPOTIDY_ACL_TARGET = $path
& $exe -NoLogo -NoProfile -NonInteractive -EncodedCommand $encoded | Out-Null
$actual = $LASTEXITCODE
$expected = if ($Broad) { 15 } else { 0 }
Write-Output "RT_LEDGER_FIXTURE_ACL expected=$expected actual=$actual"
if ($actual -ne $expected) { throw 'fixture ACL does not match expected production verdict' }
exit 0
