# Git for Windows: sed -b -E -f mo2-clean.sed
# Only remove these MO2 2.5.2 keys in their original sections.
/^\[Geometry\]\r?$/,/^\[/ {
    /^MainWindow_(state|geometry|categoriesSplitter_state)=/d
    /^MainWindow_(espList_state|downloadView_state|modList_state)=/d
}
/^\[Widgets\]\r?$/,/^\[/ {
    /^MainWindow_(tabWidget|modList)_index=/d
    /^SettingsDialog_tabWidget_index=/d
}
