# Only fresh synthetic directories on a disposable Windows Actions runner.
param([switch]$IsolateProfile)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or -not $env:RUNNER_TEMP -or -not $env:GITHUB_ENV) {
    throw 'CI only'
}
$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User
$root = Join-Path $env:RUNNER_TEMP ('repotidy-private-' + [Guid]::NewGuid().ToString('N'))
function New-PrivateFixtureDirectory([string]$Path) {
    if (Test-Path -LiteralPath $Path) { throw 'fixture already exists' }
    $item = New-Item -ItemType Directory -Path $Path
    if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'unexpected reparse point' }
    $acl = [Security.AccessControl.DirectorySecurity]::new()
    $acl.SetOwner($sid)
    $acl.SetAccessRuleProtection($true, $false)
    $rule = [Security.AccessControl.FileSystemAccessRule]::new(
        $sid, 'FullControl', 'ContainerInherit, ObjectInherit', 'None', 'Allow')
    $acl.AddAccessRule($rule)
    Set-Acl -LiteralPath $Path -AclObject $acl
    $actual = Get-Acl -LiteralPath $Path
    if ($actual.GetOwner([Security.Principal.SecurityIdentifier]).Value -ne $sid.Value -or
        -not $actual.AreAccessRulesProtected) { throw 'fixture owner or protection mismatch' }
    $rules = @($actual.GetAccessRules($true, $true, [Security.Principal.SecurityIdentifier]))
    if ($rules.Count -ne 1 -or $rules[0].IdentityReference.Value -ne $sid.Value -or
        $rules[0].AccessControlType -ne 'Allow' -or
        $rules[0].FileSystemRights -ne 'FullControl') { throw 'unexpected fixture ACL' }
}
New-PrivateFixtureDirectory $root
$temp = Join-Path $root 'temp'
New-PrivateFixtureDirectory $temp
"TEMP=$temp" | Out-File -FilePath $env:GITHUB_ENV -Encoding utf8 -Append
"TMP=$temp" | Out-File -FilePath $env:GITHUB_ENV -Encoding utf8 -Append
if ($IsolateProfile) {
    $profileRoot = Join-Path $root 'profile'
    New-PrivateFixtureDirectory $profileRoot
    "USERPROFILE=$profileRoot" | Out-File -FilePath $env:GITHUB_ENV -Encoding utf8 -Append
}
Write-Output 'RT_PRIVATE_WINDOWS_FIXTURE_READY'
