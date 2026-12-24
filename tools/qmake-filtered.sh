#!/bin/sh
# Wrapper around qmake6 for linuxdeploy-plugin-qt: reports a filtered plugin directory
# (QT_PLUGIN_DIR_FILTERED) so KDE's optional kimg_* image plugins are not bundled.
# kimg_jxr.so needs libjpegxr (jxrlib), which isn't installed, and the app needs none of them.
out=$(/usr/bin/qmake6 "$@") || exit $?
if [ "$1" = "-query" ] && [ "$2" = "QT_INSTALL_PLUGINS" ]; then
    printf '%s\n' "$QT_PLUGIN_DIR_FILTERED"
elif [ "$1" = "-query" ] && [ -z "$2" ]; then
    printf '%s\n' "$out" | sed "s#^\(QT_INSTALL_PLUGINS[^:]*\):.*#\1:$QT_PLUGIN_DIR_FILTERED#"
else
    printf '%s\n' "$out"
fi
