# Phloem workflow

How a change goes from idea to the copy Franz plays. AGENTS.md has the rules; this file has the steps.

## On Franz's laptop
1. Wait for Franz's "go".
2. Work in the real folder (E:\dev\Programs\Phloem) on the branch Franz names. Scratch copies go in workspace\ (git-ignored).
3. Build with the shared cargo home on E: (PowerShell):
   ```
   $env:CARGO_HOME = 'E:\dev\toolchains\cargo-home'
   cargo build
   ```
   Use the same CARGO_HOME every time. A different one rebuilds all of Bevy (20 minutes or more). Never delete `target`.
4. Checks (all must pass; record the results in WORKLOG.md):
   - `cargo build` with no warnings
   - `cargo test --lib`
   - `target\debug\phloem.exe --smoke-test --shots DIR` and look at the pictures (create DIR first, under workspace\: a missing folder still says SMOKE OK but takes no pictures)
   - `target\debug\phloem.exe --smoke-test --saves DIR` twice in a row (the second run continues the saved game)
   - for a biome change, also `--smoke-test --biome rainforest --shots DIR` and a hands-off run such as `--sim-days 1095 --biome rainforest` (with and without `--autopilot`)
5. `tools\stage.ps1`: it smoke-tests the newest build and stages it in play\staged\. The launcher swaps it in when Franz next starts the game. Never copy over play\Phloem.exe or touch play\saves.
6. Commit (message starts with the AI's name, such as [Claude]) and push to the task's branch. Never push to main; never force-push.
7. Tell Franz the branch, the short commit id and one line on what changed.

## On Franz's desktop
He pulls the branch; his auto builders run on pull. The desktop checkout is download-only.
