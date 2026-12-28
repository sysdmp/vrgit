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

Both the UI and `--status` refresh Git's cached file metadata when a tracked
file appears modified but its filtered content matches the index. This clears
false changes that can block a rebase. vrgit checks the paths in a temporary
index and discards the refresh if it would stage a change. Working files stay
untouched. New files, deletions and real edits remain visible. Display-only
textconv rules cannot hide changes from vrgit.

See the optional [MO2 clean filter examples](examples/README.md) for Git for Windows.

For a single mod install, the suggested subject keeps the mod's scope even
when you also select profile `modlist.txt` files and matching Remember
Installation Choices saves (`saves_v4/<game>/<mod name>.json`).
Selecting a top-level ESP, ESM or ESL in that mod also allows profile
`plugins.txt` and `loadorder.txt` changes in the same scope. This checks
selected paths only. All selected files still go into the commit.
A second mod keeps the normal
fallback scope. The optional metadata filter removes Nexus timestamp churn
before vrgit sees it.

For a tracked tool install or update, selecting files under one
`tools/<tool>/` directory and one `mods/<name>/meta.ini` suggests
`tools/<tool>: ` by default. The folder names can differ. Profile
`modlist.txt` files and matching Remember Installation Choices saves
can accompany the install. Other selected files keep the normal scope
rules. For example, select xEdit and its tracking mod together for
`tools/xEdit: install xEdit`. A script edit alone can still use
`tools/xEdit/Edit Scripts: `.

For MO2 plugins, select one tracking mod's `meta.ini` alongside the
plugin files. A package folder or a top-level Python or DLL filename
supplies the scope, such as `plugins/rootbuilder: ` or `plugins/DDSPreview: `.
Supporting files in `plugins/data/` can accompany the plugin. Multiple
plugin names suggest `plugins: `.

Selecting `stylesheets/` files with the tracker suggests the tracking
mod's name, such as `stylesheets/Void Theme: `, even with multiple
palettes and a companion plugin. Both rules allow profile modlists and
matching installer saves. Leave unrelated edits such as `ModOrganizer.ini`
unselected to keep the suggested scope. The action is yours to type.

## Keys

`/` filters, `Space` toggles selection, `d` previews a diff, `r` refreshes.
`Tab` cycles through the tree, subject and optional multiline body.
`Ctrl+S` commits selected changes. `Esc` returns to the tree and `q` quits.

Build from source with `cargo build --locked --release` on Windows x64 (MSVC).

[MIT](LICENSE)
