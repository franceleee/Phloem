# Phloem launcher (a dev tool, not part of the game).
# The desktop shortcut runs this instead of Phloem.exe. If a newer build is waiting in
# staged\, it replaces Phloem.exe first, then the game starts. Builds are only ever put in
# staged\, so the copy you are playing is never touched while it runs. Saves and settings
# next to Phloem.exe are left alone.
param([switch]$NoStart)   # -NoStart: only apply a waiting update (for testing)
$ErrorActionPreference = 'Stop'
$dir = $PSScriptRoot
$game = Join-Path $dir 'Phloem.exe'
$stagedDir = Join-Path $dir 'staged'
$staged = Join-Path $stagedDir 'Phloem.exe'
$logFile = Join-Path $dir 'launcher.log'

# No user, computer or folder names in the log.
function Hide([string]$t) {
    foreach ($p in @(@($dir, '<game folder>'), @($env:USERPROFILE, '<home>'), @($env:USERNAME, '<user>'), @($env:COMPUTERNAME, '<computer>'))) {
        if ($p[0]) { $t = $t -ireplace [regex]::Escape($p[0]), $p[1] }
    }
    $t
}
function Log([string]$m) {
    try { Add-Content -Path $logFile -Value ('{0:yyyy-MM-dd HH:mm:ss} {1}' -f (Get-Date), (Hide $m)) } catch { }
}

if (Test-Path $staged) {
    $running = @(Get-Process -Name 'Phloem' -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $game })
    if ($running.Count -gt 0) {
        Log 'A new build is waiting, but Phloem is already open. It will be used next time.'
    } else {
        $version = ''
        $vf = Join-Path $stagedDir 'version.txt'
        if (Test-Path $vf) { $version = (Get-Content $vf -Raw).Trim() }
        try {
            Copy-Item $staged "$game.new" -Force
            Move-Item "$game.new" $game -Force
            Remove-Item $staged -Force
            if (Test-Path $vf) { Move-Item $vf (Join-Path $dir 'version.txt') -Force }
            Log "Updated to $version"
        } catch {
            Log "Update failed, starting the previous version: $($_.Exception.Message)"
            Remove-Item "$game.new" -Force -ErrorAction SilentlyContinue
        }
    }
}

if (-not (Test-Path $game)) {
    Log 'Phloem.exe is missing. Run install.cmd (or tools\stage.ps1) again.'
    exit 1
}
if (-not $NoStart) { Start-Process -FilePath $game -WorkingDirectory $dir }
