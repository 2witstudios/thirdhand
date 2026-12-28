# Tries what docs/questions.md, part 7, "After a restart" wants of Windows. Windows itself asks three times. Nothing of thirdhand's is
# used or changed: all of it happens in one test key, HKLM\SOFTWARE\thirdhand-test, which is gone at the end.
#   pwsh -NoProfile -File try-reg.ps1            shows the plan and does nothing
#   pwsh -NoProfile -File try-reg.ps1 -Go        does it, step by step, each after Return
param([switch]$Go)
$ErrorActionPreference = 'Stop'
$reg = Join-Path ([Environment]::SystemDirectory) 'reg.exe'
$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$top = 'HKLM\SOFTWARE\thirdhand-test'; $key = "$top\$sid"; $read = "Registry::HKEY_LOCAL_MACHINE\SOFTWARE\thirdhand-test"
$name = 'phone-' + ('0' * 64)
$word = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes('{"v":1,"key":"test","name":"test","since":0}')).TrimEnd('=').Replace('+', '-').Replace('/', '_')
$write = "add `"$key`" /v $name /t REG_SZ /d $word /f /reg:64"
$clear = "delete `"$top`" /f /reg:64"
$got = [Collections.Generic.List[string]]::new()
function Note($text) { $got.Add($text); Write-Host "   -> $text" }

$p = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System'
$me = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
$raised = $me.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
Note "Windows $([Environment]::OSVersion.Version); this runs as administrator: $raised"
foreach ($v in 'EnableLUA', 'ConsentPromptBehaviorAdmin', 'ConsentPromptBehaviorUser', 'PromptOnSecureDesktop', 'TypeOfAdminApprovalMode') { Note "$v = $($p.$v)" }
if (Test-Path $read) { throw "The test key is there already. Look at it first: $top" }

$steps = @(
    @{ say = 'Windows asks whether "Registry Console Tool" may change your computer. Press NO.'; run = $write; there = $false }
    @{ say = 'The same question once more. Press YES. It writes one test entry.'; run = $write; there = $true }
    @{ say = 'The same question a last time. Press YES. It deletes the test entry again.'; run = $clear; there = $false }
)
if (-not $Go) {
    Write-Host "`nThis is only the plan. With -Go it happens:"
    $n = 0; foreach ($s in $steps) { $n++; Write-Host "$n. $($s.say)`n      reg.exe $($s.run -replace [regex]::Escape($sid), '<your SID>')" }
    return
}
if ($raised) { throw 'Start it in an ordinary window, not as administrator: then Windows would not ask.' }

function Rights {
    # Who may write there, as an ordinary program sees it.
    $writes = 0x2 -bor 0x4 -bor 0x20 -bor 0x10000 -bor 0x40000 -bor 0x80000 -bor 0x10000000 -bor 0x40000000
    foreach ($k in $read, "$read\$sid") {
        $acl = Get-Acl $k; $owner = $acl.GetOwner([Security.Principal.SecurityIdentifier]).Value
        $who = foreach ($a in $acl.GetAccessRules($true, $true, [Security.Principal.SecurityIdentifier])) {
            $r = [BitConverter]::ToUInt32([BitConverter]::GetBytes([int]$a.RegistryRights), 0)
            if ($a.AccessControlType -eq 'Allow' -and ($r -band $writes)) { "$($a.IdentityReference.Value)$(if ($a.PropagationFlags -band 2) { ' (only for what is below)' })" }
        }
        Note "$(if ($k -eq $read) { 'the key' } else { 'the key below it' }): owner $($owner -replace [regex]::Escape($sid), 'ME'); may write: $(($who | ForEach-Object { $_ -replace [regex]::Escape($sid), 'ME' }) -join ', ')"
    }
    try { New-ItemProperty "$read\$sid" -Name 'mine' -Value 1 -ErrorAction Stop | Out-Null; Note 'WRONG: an ordinary program could write there' } catch { Note 'an ordinary program cannot write there' }
}

$n = 0
foreach ($s in $steps) {
    $n++; Write-Host "`nStep $n of 3. $($s.say)"; Read-Host '   Press Return when you are ready' | Out-Null
    $began = Get-Date
    try {
        $run = Start-Process $reg $s.run -Verb RunAs -WindowStyle Hidden -PassThru -Wait
        Note "step $n`: reg.exe ran, exit code $($run.ExitCode), after $([int]((Get-Date) - $began).TotalSeconds) s"
    } catch {
        $inner = $_.Exception; while ($inner.InnerException) { $inner = $inner.InnerException }
        Note "step $n`: Windows didn't start it, error $($inner.NativeErrorCode)"
    }
    $value = if (Test-Path "$read\$sid") { (Get-ItemProperty "$read\$sid").$name }
    $right = if ($s.there) { $value -ceq $word } else { -not (Test-Path $read) }
    Note "step $n`: the entry is $(if ($value) { 'there' } else { 'not there' }); as it should be: $right"
    if ($n -eq 2 -and $value) { Rights }
    $seen = Read-Host '   What name did Windows show, and did the screen go dark around it? (or Return)'
    if ($seen) { Note "step $n`: seen: $seen" }
}
Write-Host "`nDone. The test entry is $(if (Test-Path $read) { "STILL THERE. To delete it, start this in Windows' own terminal as administrator: reg $clear" } else { 'gone' })."
$file = Join-Path ([IO.Path]::GetTempPath()) 'thirdhand-try-reg.txt'; $got | Set-Content $file; Write-Host "What came of it is in $file. It names no account."
