# Security

## Supported versions

Bonekit is in an early stage. Only the newest release gets fixes. See the [releases page](https://github.com/mangerik/bonekit/releases).

## Reporting a weakness

Please do not open a public issue for it. Report it in private through GitHub:

1. Open the [Security tab](https://github.com/mangerik/bonekit/security) of this repository.
2. Choose **Report a vulnerability** and fill in the form. The [direct link](https://github.com/mangerik/bonekit/security/advisories/new) opens it at once.

Only the maintainers can read such a report. GitHub explains the route in [Privately reporting a security vulnerability](https://docs.github.com/en/code-security/how-tos/report-and-fix-vulnerabilities/report-privately).

Say, as far as you know it:

- the version (`bonekit --version`, or the version in `addons/bonekit/plugin.cfg`) and the operating system,
- what you did, with the smallest files that show it,
- what happens, and what an attacker could do with it.

You get an answer in the report itself. When the weakness is confirmed, a fix is prepared in private and published as a new release with an advisory that credits you, unless you ask not to be named.

## What counts

Bonekit reads files that may come from somebody else: `drawing.svg` and `character.toml` for the program, and `.bonekit` files for the Godot addon. Examples of a weakness:

- a drawing or data file that makes `bonekit` read or write a file outside the folders it was given, or run something,
- a `.bonekit` file that makes the addon run code or reach files when Godot imports or plays it,
- a way to make the editor accept or install an update that Bonekit has not signed, or an older one,
- a way to change the downloads of a release or what the workflows in `.github/workflows/` publish.

A crash with a clear message, a wrong picture or a slow build is a normal bug. Use the [issues](https://github.com/mangerik/bonekit/issues) for those.
