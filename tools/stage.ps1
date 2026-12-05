# Stage a new build for the launcher (a dev tool, not part of the game).
# Smoke-tests the build off-screen; only if it passes, puts it in <play folder>\staged\ with a
# version line. The launcher swaps it in the next time the game is started, so a game that is
# open right now keeps running untouched. Also refreshes the launcher itself.
#   tools\stage.ps1 [-Exe path\to\phloem.exe] [-PlayDir folder] [-NoTest]
param(
    [string]$Exe,
    [string]$PlayDir,
    [switch]$NoTest
)
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
if (-not $PlayDir) {
    $remember = Join-Path $repo '.install-dir'
    if (Test-Path $remember) { $PlayDir = (Get-Content $remember -Raw).Trim() }
    else { $PlayDir = Join-Path $repo 'play' }
}
if (-not $Exe) {
    $candidates = @('target\release\phloem.exe', 'target\debug\phloem.exe') | ForEach-Object { Join-Path $repo $_ } | Where-Object { Test-Path $_ }
    $Exe = $candidates | Sort-Object { (Get-Item $_).LastWriteTime } -Descending | Select-Object -First 1
}
if (-not $Exe -or -not (Test-Path $Exe)) { Write-Host 'No build found. Build first (cargo build).' -ForegroundColor Red; exit 1 }

if (-not $NoTest) {
    Write-Host 'Smoke test (off-screen) ...'
    $p = Start-Process -FilePath $Exe -ArgumentList '--smoke-test' -Wait -PassThru -WindowStyle Hidden
    if ($p.ExitCode -ne 0) { Write-Host "Smoke test failed (exit $($p.ExitCode)). Nothing staged." -ForegroundColor Red; exit 1 }
}

$version = (Select-String -Path (Join-Path $repo 'Cargo.toml') -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$commit = ''
try { $commit = (git -C $repo log -1 --format=%h).Trim(); $branch = (git -C $repo branch --show-current).Trim(); $commit = "$branch $commit" } catch { }

New-Item -ItemType Directory -Force -Path (Join-Path $PlayDir 'staged') | Out-Null
Copy-Item (Join-Path $PSScriptRoot 'launch.ps1') (Join-Path $PlayDir 'launch.ps1') -Force
$game = Join-Path $PlayDir 'Phloem.exe'
if (-not (Test-Path $game)) {
    # First time: nothing is running from here yet, so put the game straight in place.
    Copy-Item $Exe $game -Force
    Set-Content (Join-Path $PlayDir 'version.txt') "$version ($commit)"
    Write-Host "Placed $version ($commit) in the play folder."
} else {
    $target = Join-Path $PlayDir 'staged\Phloem.exe'
    Copy-Item $Exe "$target.tmp" -Force
    Move-Item "$target.tmp" $target -Force
    Set-Content (Join-Path $PlayDir 'staged\version.txt') "$version ($commit)"
    Write-Host "Staged $version ($commit). It is used the next time the game is started."
}
exit 0
