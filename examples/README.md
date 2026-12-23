# MO2 clean filter for Git for Windows

[mo2-clean.sed](mo2-clean.sed) removes frequently changing layout and
selection keys from the root `ModOrganizer.ini` when Git stages it. It leaves
the live file alone. Review the key list for your instance before enabling it.
Git stores the executable selector at index `1` and the Mod Information tab
at index `8`. Restoring the INI also restores those selections.
It stores empty `[Servers]` and `[recentDirectories]` lists (`size=0`), omitting
server preferences, download history and recent file dialog paths. Restoring
the INI clears those lists. This filter does not scrub other paths, prior
commits or files packaged directly from the live instance.

In an existing `[Geometry]` section the filter writes a fixed Qt dock and
toolbar layout with the log hidden. Restoring the INI restores that layout.
The live window position and size remain local.

This example targets MO2 2.5.2 and uses the sed bundled with Git for Windows.

## Setup

Start with a clean, tracked INI. Close MO2 and run the commands in PowerShell
from the instance repository root. Adjust the script path to a stable location
outside the instance. Keep the single quotes around the path inside the command
if it contains spaces.

```powershell
git config --local filter.mo2.clean "sed -b -E -f 'C:/Tools/vrgit/examples/mo2-clean.sed'"
git config --local filter.mo2.smudge "sed -b -e ''"
git config --local filter.mo2.required true
git rev-parse --git-path info/attributes
```

Append this line to the file printed by the last command. Create the file if
needed. Keep existing rules for other files.

```gitattributes
/ModOrganizer.ini -text filter=mo2
```

The binary flag preserves CRLF. The required driver makes Git report a missing
script instead of silently staging UI state. The smudge command passes the
stored bytes through unchanged on checkout.

## Verify

```powershell
git check-attr filter text -- ModOrganizer.ini
git add --renormalize -- ModOrganizer.ini
git diff --cached --no-textconv -- ModOrganizer.ini
```

Expect only deletions of matching keys that were present. Review and commit
the staged change. Git status can still flag a size change with an empty diff.
Run `vrgit --status` or refresh the UI to clear those entries from Git status.

**Restoring or checking out the INI can reset local UI state.** The removed
keys are absent from the stored file. This setup is local to the repository.
Repeat it for a new clone before staging the INI. To disable it, remove the
attribute line first, then run `git config --local --remove-section filter.mo2`
if that section is dedicated to this example.
