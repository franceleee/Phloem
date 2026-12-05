# Phloem installer for Windows.
# Asks one question (the install folder), then downloads and sets up everything it needs:
# the Rust toolchain, the Microsoft C++ build tools if missing, builds the game,
# and puts Phloem.exe plus a desktop shortcut in place. Run it again to update.
param(
    [string]$InstallDir,
    [switch]$NoBuild,
    [switch]$NoShortcut
)

$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$Repo = $PSScriptRoot
$Remember = Join-Path $Repo '.install-dir'

function Step([int]$pct, [string]$msg) {
    Write-Progress -Activity 'Installing Phloem' -Status "$pct%  $msg" -PercentComplete $pct
    Write-Host ("[{0,3}%] {1}" -f $pct, $msg) -ForegroundColor Green
}

function Download([string]$url, [string]$dest) {
    $old = $ProgressPreference
    $ProgressPreference = 'SilentlyContinue'   # the built-in progress bar makes downloads very slow
    try { Invoke-WebRequest -Uri $url -OutFile $dest -UseBasicParsing }
    finally { $ProgressPreference = $old }
}

try {
    # ---- The one question: where to install -------------------------------------------
    if (-not $InstallDir -and (Test-Path $Remember)) {
        $InstallDir = (Get-Content $Remember -Raw).Trim()
        Write-Host "Using the install folder from last time: $InstallDir"
    }
    if (-not $InstallDir) {
        # Suggest the non-system drive with the most free space.
        $sys = $env:SystemDrive.TrimEnd(':')
        $drive = Get-PSDrive -PSProvider FileSystem |
            Where-Object { $_.Name -ne $sys -and $_.Free -gt 10GB } |
            Sort-Object Free -Descending | Select-Object -First 1
        $default = if ($drive) { "$($drive.Name):\Phloem" } else { "$env:SystemDrive\Phloem" }
        $answer = Read-Host "Install folder for Phloem and its tools (press Enter for $default)"
        $InstallDir = if ([string]::IsNullOrWhiteSpace($answer)) { $default } else { $answer.Trim('"', ' ') }
    }
    $InstallDir = [IO.Path]::GetFullPath($InstallDir)
    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    Set-Content -Path $Remember -Value $InstallDir

    $Tools = Join-Path $InstallDir 'tools'
    $Tmp = Join-Path $Tools 'tmp'
    New-Item -ItemType Directory -Force -Path $Tools, $Tmp | Out-Null
    # Keep every download, cache and build file inside the install folder.
    $env:RUSTUP_HOME = Join-Path $Tools 'rustup'
    $env:CARGO_HOME = Join-Path $Tools 'cargo'
    $env:CARGO_TARGET_DIR = Join-Path $InstallDir 'build'
    $env:TEMP = $Tmp
    $env:TMP = $Tmp
    $env:PATH = (Join-Path $env:CARGO_HOME 'bin') + ';' + $env:PATH

    # ---- Microsoft C++ build tools (Rust needs their linker on Windows) ---------------
    Step 5 'Checking for the Microsoft C++ build tools'
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    $vc = $null
    if (Test-Path $vswhere) {
        $vc = & $vswhere -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath | Select-Object -First 1
    }
    if ($vc) {
        Write-Host "  Found: $vc"
    } else {
        Step 10 'Downloading the Microsoft C++ build tools'
        $bt = Join-Path $Tmp 'vs_buildtools.exe'
        Download 'https://aka.ms/vs/17/release/vs_buildtools.exe' $bt
        Step 15 'Installing the C++ build tools (Windows will ask for permission; this takes 10-20 minutes)'
        Write-Host '  Note: Windows always keeps a few shared parts (the Visual Studio Installer and the Windows SDK) on the system drive.'
        $btDir = Join-Path $Tools 'BuildTools'
        $p = Start-Process -FilePath $bt -Verb RunAs -Wait -PassThru -ArgumentList @(
            '--quiet', '--wait', '--norestart', '--nocache',
            '--installPath', "`"$btDir`"",
            '--add', 'Microsoft.VisualStudio.Workload.VCTools',
            '--includeRecommended')
        if ($p.ExitCode -ne 0 -and $p.ExitCode -ne 3010) {
            throw "The C++ build tools installer failed with exit code $($p.ExitCode)."
        }
        if ($p.ExitCode -eq 3010) { Write-Host '  The build tools ask for a restart later; the install can continue now.' }
    }

    # ---- Rust ----------------------------------------------------------------------
    $cargo = Join-Path $env:CARGO_HOME 'bin\cargo.exe'
    if (Test-Path $cargo) {
        Step 35 'Updating Rust'
        & (Join-Path $env:CARGO_HOME 'bin\rustup.exe') update stable --no-self-update
        if ($LASTEXITCODE -ne 0) { throw 'Updating Rust failed.' }
    } else {
        Step 30 'Downloading Rust'
        $ri = Join-Path $Tmp 'rustup-init.exe'
        Download 'https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe' $ri
        Step 35 'Installing Rust into the install folder'
        & $ri -y --no-modify-path --profile minimal --default-toolchain stable
        if ($LASTEXITCODE -ne 0) { throw 'Installing Rust failed.' }
    }
    & $cargo --version

    if ($NoBuild) {
        Step 100 'Tools ready (build skipped with -NoBuild)'
        exit 0
    }

    # ---- Build ---------------------------------------------------------------------
    Step 45 'Building Phloem (the first time takes 15-25 minutes; later updates are quick)'
    Push-Location $Repo
    try {
        & $cargo build --release
        if ($LASTEXITCODE -ne 0) { throw 'The build failed. The messages above say why.' }
    } finally { Pop-Location }

    # ---- Put the game in place -----------------------------------------------------
    Step 90 'Copying the game'
    $exe = Join-Path $env:CARGO_TARGET_DIR 'release\phloem.exe'
    $game = Join-Path $InstallDir 'Phloem.exe'
    # The first install puts the game in place; updates are staged and swapped in by the
    # launcher the next time the game starts, so an open game is never touched.
    & (Join-Path $Repo 'tools\stage.ps1') -Exe $exe -PlayDir $InstallDir -NoTest
    if ($LASTEXITCODE -ne 0) { throw 'Putting the game in place failed.' }

    if (-not $NoShortcut) {
    Step 95 'Creating a desktop shortcut'
    $desktop = [Environment]::GetFolderPath('Desktop')
    $shell = New-Object -ComObject WScript.Shell
    $lnk = $shell.CreateShortcut((Join-Path $desktop 'Phloem.lnk'))
    $lnk.TargetPath = Join-Path $PSHOME 'powershell.exe'
    $lnk.Arguments = '-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "' + (Join-Path $InstallDir 'launch.ps1') + '"'
    $lnk.WorkingDirectory = $InstallDir
    $lnk.IconLocation = "$game,0"
    $lnk.WindowStyle = 7
    $lnk.Save()
    }

    Step 100 'Done'
    Write-Progress -Activity 'Installing Phloem' -Completed
    Write-Host ''
    Write-Host "Phloem is installed: $game" -ForegroundColor Cyan
    Write-Host 'Start it from the desktop shortcut. To update later, pull the newest branch and run install.cmd again; the new version is used the next time you start the game, even if it is open now.'
    exit 0
}
catch {
    Write-Progress -Activity 'Installing Phloem' -Completed
    Write-Host ''
    Write-Host "Install failed: $($_.Exception.Message)" -ForegroundColor Red
    exit 1
}
