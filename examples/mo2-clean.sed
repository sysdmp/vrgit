# Git for Windows: sed -b -E -f mo2-clean.sed
# Match MO2 2.5.2 keys only in their original sections.
/^\[Geometry\]\r?$/,/^\[/ {
    /^MainWindow_(state|geometry|categoriesSplitter_state)=/d
    /^MainWindow_(espList_state|downloadView_state|modList_state)=/d
    /^MainWindow_(docks_logDock_size|splitter_state|savegameList_state|dataTree_state)=/d
    /^(ProfilesDialog|SettingsDialog|EditExecutablesDialog|ModInfoDialog)_geometry=/d
    /^ModInfoDialog_(tabText|tabIni|tabImages|ESPs)Splitter_state=/d
    /^ModInfoDialog_(overwrite|overwritten|noConflict)(Expander|Tree)_state=/d
    /^ModInfoDialog_(conflictsAdvancedList|filetree)_state=/d
    /^__overwriteDialog_(geometry|filesView_state)=/d
}
/^\[Widgets\]\r?$/,/^\[/ {
    /^MainWindow_(tabWidget|modList)_index=/d
    s/^MainWindow_executablesListBox_index=-?[0-9]+(\r?)$/MainWindow_executablesListBox_index=1\1/
    s/^ModInfoDialog_tabWidget_index=-?[0-9]+(\r?)$/ModInfoDialog_tabWidget_index=8\1/
    /^SettingsDialog_tabWidget_index=/d
}
# Keep server and recent directory arrays empty in Git.
/^\[(Servers|recentDirectories)\]\r?$/,/^\[/ {
    s/^size=[0-9]+/size=0/
    /^[0-9]+\\/d
}
