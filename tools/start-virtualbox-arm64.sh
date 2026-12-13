#!/bin/sh
set -eu

project_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
script_directory=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
. "$script_directory/resolve-vboxmanage.sh"
vboxmanage=$(resolve_vboxmanage "${INFINITY_VBOXMANAGE:-}") || exit 1
export INFINITY_VBOXMANAGE="$vboxmanage"
vm_name=${1:-}

if test -z "$vm_name"; then
    echo "Usage: $0 <VirtualBox-VM-name>" >&2
    exit 2
fi

"$script_directory/configure-virtualbox-arm64.sh" "$vm_name"
printf 'VirtualBox runtime: %s\n' "$vboxmanage"
repaired_root=${INFINITY_VBOX_HOST:-$HOME/Library/Application Support/InfinityOS/VirtualBoxHost}
frontend=gui
if test "$vboxmanage" = "$repaired_root/manage"; then
    frontend=headless
    viewer=${INFINITY_VBOX_VIEWER:-/Applications/VirtualBox.app/Contents/Resources/VirtualBoxVM.app/Contents/MacOS/VirtualBoxVM}
    test -x "$viewer" || { echo "ERROR: VirtualBox viewer not found: $viewer" >&2; exit 1; }
fi

machine_info=$("$vboxmanage" showvminfo "$vm_name" --machinereadable)
machine_state=$(printf '%s\n' "$machine_info" |
    sed -n 's/^VMState="\(.*\)"/\1/p')
case "$machine_state" in
    running)
        echo "PASS: '$vm_name' is already running with verified input hardware."
        ;;
    poweroff|aborted)
        "$vboxmanage" startvm "$vm_name" --type "$frontend"
        ;;
    *)
        echo "ERROR: '$vm_name' cannot be started from state '$machine_state'." >&2
        exit 1
        ;;
esac
if test "$frontend" = headless; then
    vm_uuid=$(printf '%s\n' "$machine_info" | sed -n 's/^UUID="\(.*\)"/\1/p')
    test -n "$vm_uuid" || { echo "ERROR: VM UUID unavailable." >&2; exit 1; }
    export VBOX_IPC_SOCKETID=infinityos-audio-fixed VBOX_USER_HOME="$repaired_root/registry"
    export VBOX_APP_HOME="$repaired_root/VirtualBox.app/Contents/MacOS"
    mkdir -p "$project_root/build/vm-logs"
    nohup "$viewer" --separate --startvm "$vm_uuid" > "$project_root/build/vm-logs/repaired-viewer.log" 2>&1 < /dev/null &
fi
