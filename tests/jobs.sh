# How much the scripts in tests/ and tools/ run at once. They read this file after they have gone to the top folder.
# BONEKIT_JOBS=<number> lets Godot and cargo each do that many things at once. Without it Godot runs one at a time and
# cargo uses four jobs, so that a computer stays good to work on meanwhile. See CONTRIBUTING.md.
case "$BONEKIT_JOBS" in
"" | [1-9] | [1-9][0-9]) ;;
*) echo "BONEKIT_JOBS has to be a number from 1 to 99, not $BONEKIT_JOBS"; exit 1 ;;
esac
export CARGO_BUILD_JOBS="${BONEKIT_JOBS:-4}" RUST_TEST_THREADS="${BONEKIT_JOBS:-4}"
GODOT_JOBS="${BONEKIT_JOBS:-1}"
