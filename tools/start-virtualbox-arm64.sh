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
started=false
if test "$frontend" = headless; then
    vm_uuid=$(printf '%s\n' "$machine_info" | sed -n 's/^UUID="\(.*\)"/\1/p')
    log_dir=$(printf '%s\n' "$machine_info" | sed -n 's/^LogFldr="\(.*\)"/\1/p')
    test -n "$vm_uuid" && test -n "$log_dir" || { echo "ERROR: Missing VM UUID or log directory." >&2; exit 1; }
fi

case "$machine_state" in
    running)
        echo "PASS: '$vm_name' is already running with verified input hardware."
        ;;
    poweroff|aborted)
        "$vboxmanage" startvm "$vm_name" --type "$frontend"
        started=true
        ;;
    *)
        echo "ERROR: '$vm_name' cannot be started from state '$machine_state'." >&2
        exit 1
        ;;
esac
test "$frontend" = headless || exit 0

# ------------------------=
# FUNC: viewer_attached
# DESC: Confirm that the live viewer for this UUID initialized its guest framebuffer.
# ------------------=
viewer_attached() {
    test -r "$log_dir/VBoxUI.log" || return 1
    pid=$(awk '/Process ID:/ {pid=$NF} /GUI: UIFrameBufferPrivate::performResize:/ {frame=1}
               END {if (pid ~ /^[0-9]+$/ && frame) print pid}' "$log_dir/VBoxUI.log")
    test -n "$pid" || return 1
    case "$(ps -ww -p "$pid" -o command=)" in
        *" --separate --startvm $vm_uuid") return 0 ;;
        *) return 1 ;;
    esac
}

viewer_attached && exit 0
# Component loading belongs to the signed viewer. Only registry and IPC
# are shared with the private engine.
export VBOX_IPC_SOCKETID=infinityos-audio-fixed VBOX_USER_HOME="$repaired_root/registry"
export VBOX_APP_HOME=/Applications/VirtualBox.app/Contents/MacOS
mkdir -p "$project_root/build/vm-logs"
viewer_log="$project_root/build/vm-logs/repaired-viewer.log"
child=
if test -n "${INFINITY_VBOX_VIEWER:-}"; then
    nohup "$viewer" --separate --startvm "$vm_uuid" >"$viewer_log" 2>&1 </dev/null &
    child=$!
elif ! /usr/bin/open -n -a "${viewer%/Contents/MacOS/*}" \
        --env "VBOX_IPC_SOCKETID=$VBOX_IPC_SOCKETID" --env "VBOX_USER_HOME=$VBOX_USER_HOME" \
        --env "VBOX_APP_HOME=$VBOX_APP_HOME" --stderr "$viewer_log" --args --separate --startvm "$vm_uuid"; then
    echo "ERROR: macOS could not open the VirtualBox viewer." >&2
else
    child=launchservices
fi

attempt=0
while test -n "$child" && test "$attempt" -lt 30; do
    if viewer_attached; then
        printf "Attached VirtualBox viewer to '%s'.\n" "$vm_name"
        exit 0
    fi
    test "$child" = launchservices || kill -0 "$child" 2>/dev/null || break
    sleep 1
    attempt=$((attempt + 1))
done
if test "$started" = true; then
    "$vboxmanage" controlvm "$vm_uuid" poweroff || echo "ERROR: Could not stop the new headless VM." >&2
fi
echo "ERROR: Viewer failed to attach to '$vm_name'. See $viewer_log and $log_dir/VBoxUI.log." >&2
exit 1
