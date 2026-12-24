# MO2 clean filters for Git for Windows

[mo2-clean.sed](mo2-clean.sed) removes frequently changing layout and
selection keys from the root `ModOrganizer.ini` when Git stages it. It leaves
the live file alone. Review the key list for your instance before enabling it.
Git stores the executable selector at index `1` and the Mod Information tab
at index `8`. The Conflicts subtab defaults to General (index `0`).
Restoring the INI also restores those selections.
It stores empty `[Servers]` and `[recentDirectories]` lists (`size=0`), omitting
server preferences, download history and recent file dialog paths. Restoring
the INI clears those lists. This filter does not scrub other paths, prior
commits or files packaged directly from the live instance.

In an existing `[Geometry]` section the filter writes a fixed Qt dock and
toolbar layout with the log hidden. Restoring the INI restores that layout.
The live window position and size remain local.

[mo2-meta-clean.sed](mo2-meta-clean.sed) stores populated UTC
`lastNexusQuery` and `lastNexusUpdate` values in the `[General]` section
of each mod's `meta.ini` as `2011-11-11T11:11:11Z`. Empty or absent keys
stay that way. Version changes and `nexusLastModified` remain visible.
Checking out normalized files can make MO2 consider update checks overdue.

[mo2-plugins-clean.sed](mo2-plugins-clean.sed) replaces Skyrim's exact
two-line English header at the start of `plugins.txt` with MO2's one-line
CRLF header. It preserves the remaining bytes, including plugin order,
activation markers and line endings.

## Setup

These independent examples target MO2 2.5.2 and Git for Windows. Close MO2
and start with a clean worktree. Keep the scripts outside the instance with
LF line endings. Run the commands from the instance repository root in
PowerShell. Adjust the example paths and use only the filters you want.

```powershell
git config --local filter.mo2.clean "sed -b -E -f 'C:/Tools/vrgit/examples/mo2-clean.sed'"
git config --local filter.mo2.smudge "sed -b -e ''"
git config --local filter.mo2.required true

git config --local filter.mo2meta.clean "sed -b -E -f 'C:/Tools/vrgit/examples/mo2-meta-clean.sed'"
git config --local filter.mo2meta.smudge "sed -b -e ''"
git config --local filter.mo2meta.required true

git config --local filter.mo2plugins.clean "sed -b -E -f 'C:/Tools/vrgit/examples/mo2-plugins-clean.sed'"
git config --local filter.mo2plugins.smudge "sed -b -e ''"
git config --local filter.mo2plugins.required true

git rev-parse --git-path info/attributes
```

Append the matching lines to the file printed by the last command. Create it
if needed. Replace `Example` with your profile name. Quote the whole pattern
if it contains spaces.

```gitattributes
/ModOrganizer.ini -text filter=mo2
/mods/*/meta.ini -text filter=mo2meta
/profiles/Example/plugins.txt -text filter=mo2plugins
```

Binary mode preserves CRLF. Required drivers report missing scripts.
The smudge commands pass stored bytes through unchanged on checkout.

## Verify

Choose only the paths you configured. Use an actual mod name for the
attribute check.

```powershell
git check-attr filter text -- ModOrganizer.ini 'mods/CBBE/meta.ini' 'profiles/Example/plugins.txt'
git add --renormalize -- ModOrganizer.ini ':(glob)mods/*/meta.ini' 'profiles/Example/plugins.txt'
git diff --cached --no-textconv
```

Review the staged changes before committing. Git status can flag a size
change with an empty diff. Run `vrgit --status` or refresh the UI to clear
those entries. Filters are local to this repository. Repeat setup for a new
clone before staging. To disable a filter, remove the attribute line first,
then remove the corresponding local Git configuration section.
