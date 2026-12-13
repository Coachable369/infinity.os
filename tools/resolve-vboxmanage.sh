#!/bin/sh

# ------------------------=
# FUNC: resolve_vboxmanage
# DESC: Prefer the installed repaired runtime, retaining explicit overrides and stock fallback when no repair is installed.
# ------------------=
resolve_vboxmanage() {
    if test -n "${1:-}"; then
        command -v "$1" || return 1
        return 0
    fi
    vbox_repaired=${INFINITY_VBOX_HOST:-$HOME/Library/Application Support/InfinityOS/VirtualBoxHost}
    if test -e "$vbox_repaired/manage"; then
        if ! test -x "$vbox_repaired/manage" || ! test -x "$vbox_repaired/VirtualBox.app/Contents/MacOS/VBoxManage" ||
           ! test -f "$vbox_repaired/VirtualBox.app/Contents/MacOS/VBoxDD.dylib"; then
            echo "ERROR: The repaired VirtualBox runtime is incomplete: $vbox_repaired" >&2
            return 1
        fi
        printf '%s\n' "$vbox_repaired/manage"
        return 0
    fi
    if command -v VBoxManage >/dev/null 2>&1; then
        command -v VBoxManage
        return 0
    fi
    vbox_bundle=${2:-/Applications/VirtualBox.app}
    if test -x "$vbox_bundle/Contents/MacOS/VBoxManage"; then
        printf '%s\n' "$vbox_bundle/Contents/MacOS/VBoxManage"
        return 0
    fi
    return 1
}
