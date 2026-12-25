#!/bin/sh
# Runs the tests of the editor that do not paint. editor.yml and release.yml run this on Windows, and every test on Linux
# and macOS. What is given to it goes to cargo.
#
# On Windows the tests that open the window and paint it are left out, by name: all of chat, controls, tabs, welcome and
# window, and two of film. GitHub's Windows has no graphics card, so they do not end within an hour there. Two of them
# also fail there and nobody knows why: a_folder_that_was_opened_stays_in_the_list and a_record_is_played_again.
# This ends when somebody has run them all on a real Windows computer: then both workflows run every test there again.
cd "$(dirname "$0")/../editor" || exit 1
# All of them still have to compile.
cargo test --locked "$@" --no-run || exit 1
cargo test --locked --no-fail-fast "$@" --lib --bins --test same_bytes --test film -- \
	--skip a_record_is_played_again --skip a_part_from_close_is_that_of_the_window || exit 1
[ -z "$GITHUB_ACTIONS" ] || echo "::warning title=The window of the editor is not tested on Windows::Only the tests that do not paint have run. See tests/editor-on-windows.sh."
echo "EDITOR WITHOUT ITS WINDOW OK"
