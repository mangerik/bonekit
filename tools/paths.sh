# The folders of this computer, which must not stand in anything that we hand out: they often hold the name of a person.
# The scripts in tools/ read this file after they have gone to the top folder.

# One line for each folder: <folder>=<what stands there instead>. rustc takes the last one that fits, so a folder inside
# another one comes after it. Each is there as it is called, without the links on the way to it, and as Windows writes it.
folders() {
	for pair in "$HOME=/home" "$(rustc --print sysroot)=/rust" "$PWD=/bonekit" "${CARGO_HOME:-$HOME/.cargo}=/cargo"; do
		[ -d "${pair%=*}" ] || continue
		for folder in "${pair%=*}" "$(cd "${pair%=*}" && pwd -P)" "$(cygpath -w "${pair%=*}" 2>/dev/null)"; do
			case "$folder" in "" | /) ;; *) printf '%s\n' "$folder=${pair##*=}" ;; esac
		done
	done
}

# What CARGO_ENCODED_RUSTFLAGS needs so that rustc writes the other names. Unlike RUSTFLAGS it takes folders with a space.
hidden() { folders | awk '{ printf "%s--remap-path-prefix=%s", between, $0; between = "\037" }'; }

# clean <file>...: fails and says why when one of them holds such a folder.
clean() {
	for file; do
		[ -f "$file" ] || { echo "$file is not there" >&2; return 1; }
		folders | while IFS= read -r folder; do
			folder="${folder%=*}"
			if LC_ALL=C grep -qaF -e "$folder/" -e "$folder\\" -- "$file"; then
				echo "$file holds the path $folder of this computer. It is not handed out." >&2
				exit 1
			fi
		done || return 1
	done
}
