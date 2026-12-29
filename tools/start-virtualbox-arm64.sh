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

# ------------------------=
# FUNC: read_machine_info
# DESC: Wait for a prior GUI session to release its COM objects across a fast power cycle.
# ------------------=
read_machine_info() {
    retries=0
    until snapshot=$("$vboxmanage" showvminfo "$1" --machinereadable); do
        retries=$((retries + 1))
        test "$retries" -lt 6 || return 1
        sleep 1
    done
    printf '%s\n' "$snapshot"
}
machine_info=$(read_machine_info "$vm_name")
# ------------------------=
# FUNC: prepare_trace_directories
# DESC: Restore configured serial-file parents after disposable build cleanup without truncating existing traces.
# ------------------=
prepare_trace_directories() {
    printf '%s\n' "$machine_info" | python3 -c '
import json, re, sys
from pathlib import Path
for line in sys.stdin:
    key, separator, value = line.strip().partition("=")
    if separator and re.fullmatch(r"uartmode[1-4]", key):
        mode = json.loads(value)
        if mode.startswith("file,"):
            destination = mode[5:]
            if not destination:
                raise SystemExit("ERROR: Serial trace file path is empty")
            Path(destination).parent.mkdir(parents=True, exist_ok=True)
'
}
prepare_trace_directories
machine_state=$(printf '%s\n' "$machine_info" |
    sed -n 's/^VMState="\(.*\)"/\1/p')
started=false
if test "$frontend" = headless; then
    vm_uuid=$(printf '%s\n' "$machine_info" | sed -n 's/^UUID="\(.*\)"/\1/p')
    log_dir=$(printf '%s\n' "$machine_info" | sed -n 's/^LogFldr="\(.*\)"/\1/p')
    test -n "$vm_uuid" && test -n "$log_dir" || { echo "ERROR: Missing VM UUID or log directory." >&2; exit 1; }
fi

# ------------------------=
# FUNC: prepare_repaired_gui
# DESC: Cache the matching Qt frontend alongside links to the repaired runtime so one process owns input and display.
# ------------------=
prepare_repaired_gui() (
    set -eu
    umask 077
    stock=/Applications/VirtualBox.app/Contents
    repaired="$repaired_root/VirtualBox.app/Contents"
    gui=Resources/VirtualBoxVM.app
    headless="$repaired/Resources/VBoxHeadless.app"
    version=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$stock/$gui/Contents/Info.plist")
    case "$("$vboxmanage" --version)" in
        "${version}r"*) ;;
        *) echo "ERROR: VirtualBox GUI and repaired engine versions differ." >&2; exit 1 ;;
    esac
    key=$(shasum -a 256 "$stock/$gui/Contents/MacOS/VirtualBoxVM" "$headless/Contents/MacOS/VBoxHeadless" |
        shasum -a 256 | awk '{print $1}')
    cache="$repaired_root/gui-cache"
    target="$cache/$key"
    mkdir -p "$cache"
    if ! test -x "$target/VirtualBox.app/Contents/$gui/Contents/MacOS/VirtualBoxVM"; then
        temp=$(mktemp -d "$cache/.prepare.XXXXXX")
        trap 'rm -rf -- "$temp"' EXIT
        contents="$temp/VirtualBox.app/Contents"
        mkdir -p "$contents/MacOS" "$contents/Resources"
        for file in "$repaired"/MacOS/*; do ln -s "$file" "$contents/MacOS/"; done
        for item in Frameworks plugins XPCServices; do ln -s "$stock/$item" "$contents/$item"; done
        ln -s "$stock/MacOS/UICommon.dylib" "$contents/MacOS/"
        codesign --verify "$stock/$gui"
        cp -R "$stock/$gui" "$contents/$gui"
        codesign -d --entitlements :- "$headless" >"$temp/permissions.plist" 2>/dev/null
        plutil -lint "$temp/permissions.plist" >/dev/null
        codesign --force --sign - --entitlements "$temp/permissions.plist" "$contents/$gui" >&2
        codesign --verify "$contents/$gui"
        # Atomic directory publication also allows two VMs to prepare the same cache.
        python3 - "$temp" "$target" <<'PYTHON'
import errno, os, sys
try:
    os.rename(sys.argv[1], sys.argv[2])
except OSError as exc:
    if exc.errno not in (errno.EEXIST, errno.ENOTEMPTY):
        raise
PYTHON
    fi
    printf '%s\n' "$target/VirtualBox.app/Contents"
)

if test "$frontend" = headless && test -z "${INFINITY_VBOX_VIEWER:-}"; then
    case "$machine_state" in
        running)
            if printf '%s\n' "$machine_info" | grep -qx 'SessionName="GUI/Qt"'; then exit 0; fi
            ;;
        poweroff|aborted)
            contents=$(prepare_repaired_gui)
            mkdir -p "$project_root/build/vm-logs"
            gui_log="$project_root/build/vm-logs/gui-$vm_uuid.log"
            VBOX_APP_HOME="$contents/MacOS" VBOX_USER_HOME="$repaired_root/registry" \
            VBOX_IPC_SOCKETID=infinityos-audio-fixed nohup \
                "$contents/Resources/VirtualBoxVM.app/Contents/MacOS/VirtualBoxVM" --startvm "$vm_uuid" \
                >"$gui_log" 2>&1 </dev/null &
            gui_pid=$!
            for attempt in $(seq 1 45); do
                kill -0 "$gui_pid" 2>/dev/null || break
                # A shared showvminfo session can race the GUI's initial
                # exclusive lock. Enumerating running machines needs no lock.
                if ! "$vboxmanage" list runningvms | awk -v uuid="{$vm_uuid}" '$NF==uuid {found=1} END {exit !found}'; then
                    sleep 1
                    continue
                fi
                info=$(read_machine_info "$vm_uuid") || break
                if printf '%s\n' "$info" | grep -qx 'VMState="running"' &&
                   printf '%s\n' "$info" | grep -qx 'SessionName="GUI/Qt"'; then
                    printf "Started '%s' in the repaired GUI process.\n" "$vm_name"
                    exit 0
                fi
                sleep 1
            done
            kill "$gui_pid" 2>/dev/null || true
            echo "ERROR: Repaired GUI launch failed. See $gui_log." >&2
            exit 1
            ;;
    esac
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
