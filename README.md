# vrgit

A Windows terminal UI for committing changes to a portable Mod Organizer 2
instance. Select files or folders, preview diffs and commit with a suggested
scope such as `mods/CBBE: `. Supports a separate Git directory.

## Setup

1. Install Git for Windows and extract the [release zip](https://github.com/sysdmp/vrgit/releases) outside the instance.
2. Copy [vrgit.example.toml](vrgit.example.toml) to `vrgit.toml` beside the executable.
   Set absolute paths, branch and commit identity for an existing repository.
   For a separate Git directory without a `.git` pointer, set the repository's
   local `core.worktree` to the absolute instance path.
3. Run `vrgit.exe --status` to check the target, then `vrgit.exe` to review changes.
   Use `--config <path>` to select another TOML file.

For MO2, add `vrgit.exe` to the executable blacklist so it sees the physical
files. Exclude it from Root Builder's automatic build and cleanup if enabled.
Check ignore rules for credentials and private files before committing.

Both the UI and `--status` skip tracked modifications when Git finds no
unstaged difference after applying clean filters. This includes size changes
that still appear in `git status`. New files and deletions stay visible.
Display-only textconv rules cannot hide changes from vrgit.

See the optional [MO2 clean filter example](examples/README.md) for Git for Windows.

## Keys

`/` filters, `Space` toggles selection, `d` previews a diff, `r` refreshes.
`Tab` cycles through the tree, subject and optional multiline body.
`Ctrl+S` commits selected changes. `Esc` returns to the tree and `q` quits.

Build from source with `cargo build --locked --release` on Windows x64 (MSVC).

[MIT](LICENSE)
