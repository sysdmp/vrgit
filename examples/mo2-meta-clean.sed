# Keep empty timestamps and preserve the original line endings.
/^\[General\]\r?$/,/^\[/ {
    s/^(lastNexus(Query|Update)=)[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z(\r?)$/\12011-11-11T11:11:11Z\3/
}
