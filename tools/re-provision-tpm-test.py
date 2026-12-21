"""Behavioral reprovisioning contract: the actual script requests TPM 2.0."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

# ------------------------=
# FUNC: main
# DESC: Runs the real reprovisioner against an isolated VirtualBox fixture and asserts numeric TPM configuration plus created disk and unregister state, never human-readable output.
# ------------------=
def main():
    root = Path(__file__).resolve().parent.parent
    with tempfile.TemporaryDirectory(prefix="infinity-tpm-provision-", dir=root / "build/tmp") as directory:
        work = Path(directory).resolve()
        binary, state, vm = (work / name for name in ("bin", "state", "vm"))
        for path in (binary, state, vm):
            path.mkdir()
        for name in ("VBoxManage", "uname", "file"):
            target = binary / name
            shutil.copyfile(root / "tools/test-fixtures/re-provision" / name, target)
            target.chmod(0o700)
        # Execute an isolated repository with media in its canonical builds path.
        (work / "tools").mkdir()
        (work / "builds").mkdir()
        shutil.copyfile(root / "re-provision.sh", work / "re-provision.sh")
        shutil.copyfile(root / "tools/select-install-iso.sh", work / "tools/select-install-iso.sh")
        shutil.copyfile(root / "tools/resolve-vboxmanage.sh", work / "tools/resolve-vboxmanage.sh")
        iso = work / "builds/test.iso"
        # The VirtualBox/file fixtures model ISO structure; the real selector
        # still requires a nonempty artifact before any destructive operation.
        iso.write_bytes(b"infinity-test-iso\x00")
        environment = dict(os.environ, PATH=f"{binary}:{os.environ['PATH']}",
            TEST_STATE_PATH=str(state), TEST_VM_DIRECTORY=str(vm), TEST_ISO_PATH=str(iso),
            TEST_MEDIUM_MODE="orphan", INFINITY_VBOXMANAGE=str(binary / "VBoxManage"))
        for key in ("INFINITY_VM_MEMORY_MB", "INFINITY_VM_CPU_COUNT", "INFINITY_VM_DISK_SIZE_MB"):
            environment.pop(key, None)
        environment.pop("INFINITY_VM_WEBCAM", None)
        result = subprocess.run(["sh", str(work / "re-provision.sh"), "infinityos-4", str(iso)],
            env=environment, capture_output=True, timeout=20)
        assert result.returncode == 0, result.stderr.decode(errors="replace")
        forward = (state / "ssh-forward").read_text().strip().split(",")
        assert forward == ["infinity-ssh", "tcp", "127.0.0.1", "22222", "", "22"]
        assert int((state / "tpm-version").read_text()) == 200
        assert int((state / "memory").read_text()) == 30720
        assert int((state / "disk-size-mb").read_text()) == 65536
        assert (state / "--boot1").read_text().strip() == "disk"
        assert (state / "--boot2").read_text().strip() == "dvd"
        assert (vm / "infinityos-4.vdi").is_file()
        assert not (state / "unregistered").exists()
        assert (state / "camera-attached").read_text().strip() == "facetime-camera-id"
        assert (state / "power-state").read_text().strip() == "running"

        for initial, race, failure, succeeds in (
            ("poweroff", False, False, True),
            ("aborted", False, False, True),
            ("saved", False, False, True),
            ("running", False, False, True),
            ("paused", False, False, True),
            ("running", True, False, True),
            ("running", False, True, False),
            ("starting", False, False, False),
            ("inaccessible", False, False, False),
        ):
            shutil.rmtree(state)
            state.mkdir()
            (state / "vm-state").write_text("old\n")
            previous_disk = (vm / "infinityos-4.vdi").read_bytes()
            environment.update(TEST_INITIAL_STATE=initial,
                TEST_STOP_RACE=str(int(race)), TEST_STOP_FAILURE=str(int(failure)))
            result = subprocess.run(["sh", str(work / "re-provision.sh"), "infinityos-4", str(iso)],
                env=environment, capture_output=True, timeout=20)
            assert (result.returncode == 0) == succeeds, (initial, result.stderr.decode(errors="replace"))
            assert (state / "poweroff-attempted").exists() == (initial in ("running", "paused"))
            assert (state / "discarded").exists() == (initial == "saved")
            assert (state / "unregistered").exists() == succeeds
            assert (state / "vm-state").read_text().strip() == ("new" if succeeds else "old")
            if succeeds:
                assert (state / "attached-iso").read_bytes() == iso.read_bytes()
            else:
                assert (vm / "infinityos-4.vdi").read_bytes() == previous_disk

        for selection, missing, failure, succeeds in (
            ("facetime", False, False, True),
            ("off", True, False, True),
            ("facetime", True, False, False),
            ("custom-camera-id", False, False, True),
            ("facetime", False, True, False),
        ):
            shutil.rmtree(state)
            state.mkdir()
            (state / "vm-state").write_text("old\n")
            environment.update(INFINITY_VM_WEBCAM=selection,
                TEST_CAMERA_MISSING=str(int(missing)), TEST_CAMERA_FAILURE=str(int(failure)),
                TEST_INITIAL_STATE="poweroff", TEST_STOP_RACE="0", TEST_STOP_FAILURE="0")
            result = subprocess.run(["sh", str(work / "re-provision.sh"), "infinityos-4", str(iso)],
                env=environment, capture_output=True, timeout=20)
            assert (result.returncode == 0) == succeeds, result.stderr.decode(errors="replace")
            if missing and selection != "off":
                assert not (state / "unregistered").exists()
                assert (state / "vm-state").read_text().strip() == "old"
            elif selection == "off":
                assert not (state / "power-state").exists()
                assert not (state / "camera-attached").exists()
            else:
                assert (state / "power-state").read_text().strip() == "running"
                assert (state / "camera-attached").exists() == (not failure)
                if not failure:
                    expected = "facetime-camera-id" if selection == "facetime" else selection
                    assert (state / "camera-attached").read_text().strip() == expected

        # Sparse ISO fixtures exercise real file-length sizing without copying
        # payloads or allocating multi-gigabyte test artifacts.
        for gib, override, expected in (
            (22, None, 65536), (70, None, 79872),
            (22, "30720", 30720), (22, "16384", None),
            (22, "30719", None), (22, "0", None),
            (22, "-1", None), (22, "abc", None),
            (22, "065536", None), (22, "99999999999999999999", None),
        ):
            shutil.rmtree(state)
            state.mkdir()
            (state / "vm-state").write_text("old\n")
            previous_disk = (vm / "infinityos-4.vdi").read_bytes()
            with iso.open("wb") as media:
                media.truncate(gib * 1024**3)
            environment.update(INFINITY_VM_WEBCAM="off", TEST_INITIAL_STATE="running",
                TEST_STOP_RACE="0", TEST_STOP_FAILURE="0")
            environment.pop("INFINITY_VM_DISK_SIZE_MB", None)
            if override is not None:
                environment["INFINITY_VM_DISK_SIZE_MB"] = override
            result = subprocess.run(["sh", str(work / "re-provision.sh"), "infinityos-4", str(iso)],
                env=environment, capture_output=True, timeout=20)
            assert (result.returncode == 0) == (expected is not None), result.stderr.decode(errors="replace")
            if expected is not None:
                assert int((state / "disk-size-mb").read_text()) == expected
            else:
                assert not (state / "poweroff-attempted").exists()
                assert not (state / "unregistered").exists()
                assert not (state / "disk-size-mb").exists()
                assert (vm / "infinityos-4.vdi").read_bytes() == previous_disk

        # The repaired runtime must start the engine headless and attach the camera.
        shutil.rmtree(state)
        state.mkdir()
        iso.write_bytes(b"fixture-iso")
        for name in ("start-virtualbox-arm64.sh", "configure-virtualbox-arm64.sh"):
            shutil.copy2(root / "tools" / name, work / "tools" / name)
        repair = work / "repair"
        engine = repair / "VirtualBox.app/Contents/MacOS/VBoxManage"
        engine.parent.mkdir(parents=True)
        shutil.copy2(binary / "VBoxManage", engine)
        engine.with_name("VBoxDD.dylib").write_bytes(b"fixture")
        shutil.copy2(binary / "VBoxManage", repair / "manage")
        viewer = work / "viewer"
        viewer.write_text("""#!/bin/sh
printf 'Process ID: %s\\nGUI: UIFrameBufferPrivate::performResize:\\n' "$$" > "$TEST_STATE_PATH/VBoxUI.log"
sleep 4
""")
        viewer.chmod(0o700)
        for key in ("INFINITY_VBOXMANAGE", "INFINITY_VM_DISK_SIZE_MB"):
            environment.pop(key, None)
        environment.update(INFINITY_VBOX_HOST=str(repair), INFINITY_VBOX_VIEWER=str(viewer),
            INFINITY_VBOXMANAGE=str(repair / "manage"),
            INFINITY_VM_WEBCAM="facetime", TEST_INITIAL_STATE="poweroff",
            TEST_CAMERA_MISSING="0", TEST_CAMERA_FAILURE="0")
        result = subprocess.run(["sh", str(work / "re-provision.sh"), "infinityos-4", str(iso)],
            env=environment, capture_output=True, timeout=20)
        assert result.returncode == 0, result.stderr.decode(errors="replace")
        assert (state / "frontend").read_text().strip() == "headless"
        assert (state / "camera-attached").read_text().strip() == "facetime-camera-id"

if __name__ == "__main__":
    main()
