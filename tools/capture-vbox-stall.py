"""Collect macOS VirtualBox freeze evidence even when the guest cannot log."""
import argparse
from datetime import datetime, timezone
import json
from pathlib import Path
import re
import subprocess
import tempfile


# ------------------------=
# FUNC: main
# DESC: Captures host thread stacks and recent device events without sending input or pausing the VM.
# ------------------=
def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("vm", help="running VirtualBox VM name or UUID")
    args = parser.parse_args()
    info = subprocess.run(["VBoxManage", "showvminfo", args.vm, "--machinereadable"],
                          check=True, capture_output=True, text=True, timeout=10).stdout
    fields = dict(re.findall(r'^([A-Za-z0-9]+)="(.*)"$', info, re.MULTILINE))
    uuid = fields["UUID"]
    processes = subprocess.check_output(["ps", "-axo", "pid=,command="], text=True, timeout=5)
    candidates = [line.split(None, 1)[0] for line in processes.splitlines()
                  if re.search(r"/(?:VirtualBoxVM|VBoxHeadless) ", line)
                  and re.search(r" --startvm " + re.escape(uuid) + r"(?: |$)", line)]
    if len(candidates) != 1:
        parser.error("A single running macOS VM process is required")
    destination = Path(__file__).resolve().parents[1] / "builds/validation/virtualbox-stalls"
    destination.mkdir(parents=True, exist_ok=True)
    report = Path(tempfile.mkdtemp(prefix=uuid + "-", dir=destination))
    with (Path(fields["LogFldr"]) / "VBox.log").open("rb") as device_log:
        device_log.seek(max(0, device_log.seek(0, 2) - 65536))
        (report / "VBox-tail.log").write_bytes(device_log.read())
    version = subprocess.check_output(["VBoxManage", "--version"], text=True, timeout=5).strip()
    (report / "capture.json").write_text(json.dumps({
        "captured_utc": datetime.now(timezone.utc).isoformat(), "vm_uuid": uuid,
        "pid": int(candidates[0]), "virtualbox_version": version,
    }, indent=2) + "\n")
    subprocess.run(["/usr/bin/sample", candidates[0], "2", "-file", str(report / "threads.txt")],
                   check=True, timeout=15)
    print(report)


if __name__ == "__main__":
    main()
