# Execute only the fixed program-owned verifier, on disposable runner directories.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
if ($env:GITHUB_ACTIONS -ne 'true' -or -not $env:RUNNER_TEMP) { throw 'CI only' }
New-Item -ItemType Directory -Path acl-evidence -Force | Out-Null
git rev-parse HEAD | Set-Content acl-evidence/commit.txt
$source = Get-Content crates/core/src/private_root.rs -Raw
$match = [regex]::Match($source, '(?s)const VERIFY: &str = r#"\r?\n(.*?)\r?\n"#;')
if (-not $match.Success) { throw 'exact production verifier not found' }
$code = $match.Groups[1].Value
$encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($code))
$exe = Join-Path $env:SystemRoot 'System32/WindowsPowerShell/v1.0/powershell.exe'
$systemModules = Join-Path (Split-Path $exe -Parent) 'Modules'
# Parent was created by the separately verified private fixture preparation.
$root = $env:USERPROFILE
$base = [IO.Path]::GetFullPath($env:RUNNER_TEMP).TrimEnd('\') + '\'
if (-not [IO.Path]::GetFullPath($root).StartsWith($base, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'fixture profile is not under runner temp'
}
$child = Join-Path $root 'new child'
$wide = Join-Path $root 'broad child'
[IO.Directory]::CreateDirectory($child) | Out-Null
[IO.Directory]::CreateDirectory($wide) | Out-Null
$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
$acl = Get-Acl -LiteralPath $wide
$everyone = [Security.Principal.SecurityIdentifier]::new('S-1-1-0')
$rule = [Security.AccessControl.FileSystemAccessRule]::new($everyone, 'ReadAndExecute', 'ContainerInherit, ObjectInherit', 'None', 'Allow')
$acl.AddAccessRule($rule)
Set-Acl -LiteralPath $wide -AclObject $acl
$cases = @(
    @{ name = 'private'; path = $root; expected = 0 },
    @{ name = 'inherited'; path = $child; expected = 0 },
    @{ name = 'broad'; path = $wide; expected = 15 },
    @{ name = 'missing'; path = (Join-Path $root 'missing'); expected = 11 }
)
$results = foreach ($case in $cases) {
    $owner = 'missing'
    if (Test-Path -LiteralPath $case.path) {
        $actual = (Get-Acl -LiteralPath $case.path).GetOwner([Security.Principal.SecurityIdentifier]).Value
        $owner = if ($actual -eq $identity.User.Value) { 'current_user' }
            elseif ($actual -eq 'S-1-5-32-544') { 'administrators' } else { 'other' }
    }
    $env:REPOTIDY_ACL_TARGET = $case.path
    $previousModules = $env:PSModulePath
    try {
        $env:PSModulePath = $systemModules
        & $exe -NoLogo -NoProfile -NonInteractive -EncodedCommand $encoded | Out-Null
        $status = $LASTEXITCODE
    } finally { $env:PSModulePath = $previousModules }
    [pscustomobject]@{ name = $case.name; owner_class = $owner; expected = $case.expected; exit_code = $status; passed = ($status -eq $case.expected) }
}
$report = [pscustomobject]@{
    default_owner_is_administrators = ($identity.Owner.Value -eq 'S-1-5-32-544')
    cases = @($results)
}
$report | ConvertTo-Json -Depth 4 | Tee-Object -FilePath acl-evidence/results.json
if (@($results | Where-Object { -not $_.passed }).Count -ne 0) { throw 'native ACL preflight failed' }
# All exact positive and negative exit codes matched. GitHub Actions otherwise
# propagates the last expected negative native exit code from this shell.
exit 0
