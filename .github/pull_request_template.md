## What this changes

<!-- What it does and why. Link the issue: "Closes #12". -->

## How it was checked

<!-- Tick what you ran. The same commands run on every pull request; see CONTRIBUTING.md. -->

- [ ] `cargo fmt --check`
- [ ] `cargo clippy --workspace --all-targets --locked -- -D warnings`
- [ ] `cargo test --workspace --locked`
- [ ] `tests/check.sh` ends in `ALL OK`
- [ ] `tests/compare.sh --pictures` ends in `RUST OK`

## Before review

- [ ] One topic only
- [ ] A fix comes with a test or a test drawing that fails without it
- [ ] The files in `godot/characters/` are built again, if what a character builds into has changed
- [ ] `README.md`, `docs/guide.md` and `docs/features.md` follow the change, and their Indonesian versions too (or I ask a maintainer to translate)
- [ ] The script interface and the file format stay as they are, or an issue has agreed on the change
