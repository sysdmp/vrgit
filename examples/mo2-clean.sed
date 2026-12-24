# Git for Windows: sed -b -E -f mo2-clean.sed
# Match MO2 2.5.2 keys only in their original sections.
/^\[Geometry\]\r?$/,/^\[/ {
    # Insert the preferred dock layout once, then discard saved copies.
    s/^(\[Geometry\])(\r?)$/\1\2\nMainWindow_state=@ByteArray(\\0\\0\\0\\xff\\0\\0\\0\\0\\xfd\\0\\0\\0\\x1\\0\\0\\0\\x3\\0\\0\\x4\\x95\\0\\0\\0\\xc9\\xfc\\x1\\0\\0\\0\\x1\\xfb\\0\\0\\0\\xe\\0l\\0o\\0g\\0\\x44\\0o\\0\\x63\\0k\\0\\0\\0\\0\\0\\0\\0\\x4\\x95\\0\\0\\0R\\0\\xff\\xff\\xff\\0\\0\\x6\\xb6\\0\\0\\x4\\xe0\\0\\0\\0\\x4\\0\\0\\0\\x4\\0\\0\\0\\b\\0\\0\\0\\b\\xfc\\0\\0\\0\\x1\\0\\0\\0\\x2\\0\\0\\0\\x1\\0\\0\\0\\xe\\0t\\0o\\0o\\0l\\0\\x42\\0\\x61\\0r\\x1\\0\\0\\0\\0\\xff\\xff\\xff\\xff\\0\\0\\0\\0\\0\\0\\0\\0)\2/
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
    s/^ModInfoDialog_tabConflictsTabs_index=-?[0-9]+(\r?)$/ModInfoDialog_tabConflictsTabs_index=0\1/
    /^SettingsDialog_tabWidget_index=/d
}
# Keep server and recent directory arrays empty in Git.
/^\[(Servers|recentDirectories)\]\r?$/,/^\[/ {
    s/^size=[0-9]+/size=0/
    /^[0-9]+\\/d
}
# Bethesda Plugin Manager Extended list UI state
/^\[PluginPersistance\]\r?$/,/^\[/ {
    /^Bethesda%20Plugin%20Manager\\(plugin_list_scroll|pluginList_header|pluginList_expanded)=/d
}
