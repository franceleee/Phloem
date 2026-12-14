# CLAUDE.md - Phloem (Claude only)

Only Claude edits this file. Other AIs: do not edit it; tell Franz if you need something changed here.


## Read first
AGENTS.md (the rules for everyone), then README.md, VISION.md, ROADMAP.md, and the end of WORKLOG.md.
Only read ART_HANDOFF.md when explicitly working on art, cutouts, or textures.
How to build, check and hand back: Workflow.md.

Open rainforest work (bare trunks, floating storm log, dry-season brown, smoke-test fix, balance proposal): HANDOFF_RAINFOREST.md.

## Phloem rules for Claude
- Wait for Franz's "go" before changing anything. Building, running and testing to check a task needs no extra "go".
- Use the branch Franz names. If he names none, follow the numbered-branch rule in his global CLAUDE.md.
- Always build with `CARGO_HOME=E:\dev\toolchains\cargo-home`. A build with the default CARGO_HOME (on C:) and a build with the one on E: do not share compiled crates: switching between them rebuilds all of Bevy (about 20 minutes or more). Never clone the repo or delete `target`.
- Colours only from src/game/palette.rs.
- No em dashes in text Claude writes (code comments, Guide, docs, logs).
- Keep each file's line endings: the index is LF, many working files are CRLF.
- Every change that the player can see updates the Guide (src/game/guide_text.rs) in the same change, plus a "What's new" line for the version in Cargo.toml.
- Saves must keep loading: new saved fields get `#[serde(default)]`.
- Simulation shapes first, art is optional: follow the 3-layer plant model and art boundary in AGENTS.md. Never require or generate cutout art to add or test plant forms.
- Do not edit another AI's named file (such as a GEMINI.md or CODEX.md).
- Commit messages start with [Claude]. Record each piece of work in WORKLOG.md, tagged [Claude], and say which shell was used.
- After three failed test runs on the same problem: stop, save the work, and ask Franz.
- Temporary probe tests are not committed: run them, save them to workspace\probes, revert.
