# Installing Phloem (Windows)

## Quick install (recommended)
1. Get the repo (GitHub Desktop: clone `franceleee/Phloem` and switch to the newest numbered branch, or download it as a ZIP and unpack it).
2. Double-click **`install.cmd`** in the repo folder.
3. It asks one thing: **the folder to install into** (Enter accepts the suggestion, the largest non-system drive). Everything else is automatic:
   - checks for the Microsoft C++ build tools and installs them if missing (Windows asks for permission once; a few shared parts always go on the system drive),
   - downloads Rust into `<folder>\tools` (nothing is added to your system PATH),
   - builds the game into `<folder>\build` (15-25 minutes the first time),
   - puts `<folder>\Phloem.exe` in place and a **Phloem** shortcut on the desktop.
4. **Updating:** pull the newest branch, double-click `install.cmd` again. It remembers the folder and only rebuilds what changed.

Advanced: `install.ps1 -InstallDir D:\Games\Phloem` skips the question; `-NoBuild` only sets up the tools.

The rest of this page is the manual route, for reference.

## 1. What you need (one time)
1. **Git** (or GitHub Desktop) to get the code.
2. **Visual Studio Build Tools** with the **Desktop development with C++** workload (it includes the MSVC compiler and the Windows SDK that Rust needs).
   Download "Build Tools for Visual Studio" from https://visualstudio.microsoft.com/downloads/ (under *Tools for Visual Studio*), run it, tick **Desktop development with C++**, install.
3. **Rust** via rustup: download `rustup-init.exe` from https://rustup.rs and accept the defaults (stable, MSVC toolchain).
   Check it in a new PowerShell window:
   ```powershell
   rustc --version
   cargo --version
   ```
4. **An up-to-date graphics driver** (AMD, Intel or NVIDIA). Phloem uses DirectX 12 or Vulkan; an old driver is the most common reason the window fails to open.

### Optional: keep caches off C:
Rust downloads libraries into `%USERPROFILE%\.cargo` by default. To keep them on another drive, set `CARGO_HOME` before building, for example:
```powershell
$env:CARGO_HOME = "E:\dev\toolchains\cargo-home"
```
(Set it permanently in *System Properties > Environment Variables* if you like.) The build output itself goes into the project's own `target` folder.

## 2. Get the code
With GitHub Desktop: clone `franceleee/Phloem`, then switch to the newest numbered branch (for example `0.0.1`).

Or with Git in PowerShell (pick the folder you want it in):
```powershell
git clone https://github.com/franceleee/Phloem.git
cd Phloem
git checkout 0.0.1
```

## 3. Build and play
In the `Phloem` folder:
```powershell
cargo run --release
```
The first run compiles everything (about 15-25 minutes, a few GB in `target`), then the game opens. After that, `cargo run --release` starts in seconds.

The finished game is `target\release\phloem.exe`. You can make a desktop shortcut to it; it needs no other files.

For faster rebuilds while developing, `cargo run` (without `--release`) also works; the project already optimizes its dependencies in that mode.

## 4. Check that everything works (optional)
```powershell
cargo test --lib                                   # simulation unit tests
cargo run --release -- --sim-days 730 --seed 5     # two simulated years, no window, prints a summary
cargo run --release -- --smoke-test                # runs off-screen briefly, prints "SMOKE OK"
```

## 5. Updating
Pull the latest branch (GitHub Desktop: *Fetch origin*, then switch branch; or `git fetch` and `git checkout <branch>` then `git pull`), then run `cargo run --release` again. Only changed code is recompiled.

## Troubleshooting
- **`link.exe not found` or `cannot find Windows SDK`**: the Visual Studio Build Tools C++ workload is missing. Install it (step 1.2) and open a new PowerShell window.
- **The window does not open, or a graphics error mentions wgpu, DX12 or Vulkan**: update the graphics driver. On laptops with two GPUs, try running on the other one (Windows Settings > Display > Graphics).
- **The build runs out of memory**: close other programs, or build with fewer parallel jobs: `cargo build --release -j 4`.
- **Disk space**: `target` can grow to several GB. Deleting it is safe; the next build recreates it.

## Controls
See the Controls section in [README.md](README.md). Press H in the game to show or hide the help.
