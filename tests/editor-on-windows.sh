#!/bin/sh
# Runs the tests of the editor that need no graphics card. editor.yml and release.yml run this on Windows, and every test
# on Linux and macOS. editor.yml lets two computers share it: "lib" as the first word runs the tests inside the library,
# "rest" all others, and without either it runs both. What else is given to it goes to cargo.
#
# On Windows most tests that open the window are left out, by name: those of alive, ask, chat, components, controls, draw,
# joints, report, start, tabs, welcome and window, and one of film. GitHub's Windows has no graphics card, so they do not
# end within an hour there. The few that are quick run: all of folders and of pictures, one of controls, two of report and the
# other ones of film. All of not_saved run as well, because a file that somebody else reads is in the way only there.
# This ends when somebody has run them all on a real Windows computer: then both workflows run every test there again.
cd "$(dirname "$0")/../editor" || exit 1
half=
case "$1" in lib | rest) half="$1"; shift ;; esac
# The cache of cargo brings along what tests of another run have left in their settings.
[ -z "$GITHUB_ACTIONS" ] || rm -rf target/settings
mkdir -p target/settings
# All of them still have to compile.
[ "$half" = lib ] || cargo test --locked "$@" --no-run || exit 1
[ "$half" = rest ] || cargo test --locked --no-fail-fast "$@" --lib || exit 1
[ "$half" != lib ] || { echo "THE LIBRARY OF THE EDITOR OK"; exit 0; }
cargo test --locked --no-fail-fast "$@" --bins --test same_bytes --test folders --test film --test pictures -- \
	--skip a_part_from_close_is_that_of_the_window || exit 1
cargo test --locked "$@" --test controls -- --exact a_folder_that_was_opened_stays_in_the_list || exit 1
cargo test --locked "$@" --test report -- a_crash_is_written_down a_box_says || exit 1
cargo test --locked "$@" --test not_saved || exit 1
[ -z "$GITHUB_ACTIONS" ] || echo "::warning title=The window of the editor is hardly tested on Windows::Only the tests that do not paint and a few quick ones have run. See tests/editor-on-windows.sh."
echo "EDITOR WITHOUT MOST OF ITS WINDOW OK"
