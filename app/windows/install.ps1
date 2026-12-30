# Puts Third Hand on this PC, for this account alone:
#   irm https://github.com/2witstudios/thirdhand/releases/latest/download/install.ps1 | iex
# Run it again for a newer version. It needs no administrator.
# The programs are signed by nobody yet. The checksum shows a broken download, and not who made it.

# All of it is in here, so that half a download does nothing.
function Install-ThirdHand {
    $ErrorActionPreference = 'Stop'
    # With its bar Windows PowerShell downloads many times slower.
    $ProgressPreference = 'SilentlyContinue'
    # An unchanged Windows lets no script file run, not even those behind Get-FileHash and Expand-Archive. So .NET does both.
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $releases = 'https://github.com/2witstudios/thirdhand/releases'
    $to = "$env:LOCALAPPDATA\Programs\thirdhand"
    $programs = 'thirdhand.exe', 'app-store.exe'
    # Windows PowerShell would stop here at whatever thirdhand says of an error, if somebody keeps what this says.
    function Tell($thirdhand, $what) { $ErrorActionPreference = 'Continue'; try { & $thirdhand $what 2>&1 | Out-Null } catch { throw } }

    if ([Environment]::OSVersion.Version.Build -lt 22000) { throw 'Third Hand needs Windows 11.' }
    # What the PC has. A PowerShell for another chip is told its own.
    $has = (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Environment').PROCESSOR_ARCHITECTURE
    $chip = @{ AMD64 = 'x64'; ARM64 = 'arm64' }[$has]
    if (-not $chip) { throw "There is no Third Hand for this processor ($has)." }
    $name = "thirdhand-windows-$chip.zip"

    $new = Join-Path ([IO.Path]::GetTempPath()) "thirdhand-$([guid]::NewGuid())"
    New-Item -ItemType Directory $new | Out-Null
    try {
        # Which release is the latest, asked once: the program and its checksum have to be of the same one.
        $ask = [Net.WebRequest]::Create("$releases/latest"); $ask.AllowAutoRedirect = $false; $ask.Timeout = 30000
        $said = $ask.GetResponse(); $leads = "$($said.Headers['Location'])"; $said.Close()
        if ($leads -notmatch '/tag/v(\d+\.\d+\.\d+)$') { throw 'GitHub does not say which Third Hand is the latest. Nothing was changed.' }
        $version = $Matches[1]; $from = "$releases/download/v$version"
        Write-Host "Downloading Third Hand $version..."
        Invoke-WebRequest "$from/$name" -OutFile "$new\$name" -UseBasicParsing
        Invoke-WebRequest "$from/SHA256SUMS" -OutFile "$new\SHA256SUMS" -UseBasicParsing
        $bytes = [Security.Cryptography.SHA256]::Create().ComputeHash([IO.File]::ReadAllBytes("$new\$name"))
        $sum = -join ($bytes | ForEach-Object { $_.ToString('x2') })
        if ((Get-Content "$new\SHA256SUMS") -cnotcontains "$sum  $name") { throw 'The download is broken. Nothing was changed.' }
        [IO.Compression.ZipFile]::ExtractToDirectory("$new\$name", "$new\in")
        foreach ($program in $programs) {
            if (-not (Test-Path "$new\in\$program" -PathType Leaf)) { throw "The download has no $program. Nothing was changed." }
        }

        New-Item -ItemType Directory -Force $to | Out-Null
        # What an earlier update moved aside. One that an agent still runs stays until the next time.
        Get-ChildItem $to -Filter '*.old' | Remove-Item -Force -ErrorAction SilentlyContinue
        if (Test-Path "$to\thirdhand.exe") {
            # It lets a step that is under way end first. Agents go on with the new one by themselves.
            Tell "$to\thirdhand.exe" quit
            if ($LASTEXITCODE) { throw 'The Third Hand that is here could not be ended. Nothing was changed.' }
        }
        # Windows lets nobody write over a program that runs, but it may be called something else.
        $aside = @()
        try {
            foreach ($program in $programs) {
                # It gets its name once it is whole: PurePoint looks at that file. Until then an update would clear it away.
                $whole = "$program.$([guid]::NewGuid()).old"
                Copy-Item "$new\in\$program" "$to\$whole"
                if (Test-Path "$to\$program") {
                    $old = "$program.$([guid]::NewGuid()).old"
                    Rename-Item "$to\$program" $old
                    $aside += , ($program, $old)
                }
                Rename-Item "$to\$whole" $program
            }
        } catch {
            foreach ($one in $aside) {
                Remove-Item "$to\$($one[0])" -Force -ErrorAction SilentlyContinue
                Rename-Item "$to\$($one[1])" $one[0]
            }
            Get-ChildItem $to -Filter '*.old' | Remove-Item -Force -ErrorAction SilentlyContinue
            throw
        }
        Copy-Item "$new\in\LICENSE" $to -Force
        foreach ($one in $aside) { Remove-Item "$to\$($one[1])" -Force -ErrorAction SilentlyContinue }
        # An agent can have started the old one again just before, and this ends it. It also shows whether Windows lets the new one run.
        try { Tell "$to\thirdhand.exe" quit } catch {
            throw "Third Hand is in $to, but Windows doesn't let it start: $_ Smart App Control blocks programs that nobody signed."
        }
        if ($LASTEXITCODE) { throw "Third Hand $version is in $to, but the one from before still runs. Sign out of Windows once to end it." }
        $later = 0
        if ($aside) {
            # One that was only just starting couldn't be told to end. Once the new one runs it gives way by itself.
            Tell "$to\thirdhand.exe" status
            # Over SSH, for one, there is no desktop. The update is done all the same.
            $later = $LASTEXITCODE
        }
        # The first tries of Third Hand lay elsewhere. Nothing starts one again once it has another name.
        $first = "$env:LOCALAPPDATA\thirdhand\thirdhand.exe"
        $named = if (Test-Path $first -PathType Leaf) { $first }
        if ($named) {
            Rename-Item $first "thirdhand.exe.$([guid]::NewGuid()).old"
            Copy-Item "$to\thirdhand.exe" $first
            try {
                Tell $first status
                # An agent that asks for something just now starts it again, until its file is gone.
                foreach ($n in 1..20) { Tell $first quit; Remove-Item $first -Force -ErrorAction SilentlyContinue; if ($LASTEXITCODE -or -not (Test-Path $first)) { break } }
            } finally { if (Test-Path $first) { Rename-Item $first "thirdhand.exe.$([guid]::NewGuid()).old" } }
        }
    } finally {
        Remove-Item $new -Recurse -Force -ErrorAction SilentlyContinue
    }
    Write-Host "Third Hand $version is in $to."
    if ($later) { Write-Host "It couldn't be started from here. It starts when an agent on the PC's own desktop asks for it. If an older one still runs there, this ends it: & `"$to\thirdhand.exe`" quit" }
    Write-Host "To give it to Claude Code: claude mcp add thirdhand -- `"$to\thirdhand.exe`" mcp"
    # The last thing said, so that nobody misses it.
    if ($named) { Write-Host "If an agent's settings name $named, change that to $to\thirdhand.exe. Until then it has no Third Hand." }
}

Install-ThirdHand
