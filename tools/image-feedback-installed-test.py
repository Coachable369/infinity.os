#!/usr/bin/env python3
"""Exercise real image-node progress and inline delivery in a private disk-only ARM guest."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import time

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("image_feedback_fixture", ROOT / "tools/bonsai-installed-benchmark.py")
fixture = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fixture)
image, native = fixture.image, fixture.native

# ------------------------=
# FUNC: main
# DESC: Preserves the installed fixture, updates only a private clone and observes real image completion plus native Open/Dismiss controls.
# ------------------=
def main():
    assert os.environ.get("INFINITY_BUILD_KIT_ACTIVE") == "1", "Use ./build-kit run python3 tools/image-feedback-installed-test.py"
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kernel", type=Path, required=True)
    parser.add_argument("--name", required=True)
    parser.add_argument("--widget-picker", action="store_true", help="Verify explicit model selection before image admission")
    args = parser.parse_args()
    assert 0 < len(args.name) <= 24 and all(c.isalnum() or c in "-_" for c in args.name)
    kernel = args.kernel.resolve()
    assert kernel.is_relative_to(ROOT) and kernel.is_file()
    image.stopped(fixture.BASELINE)
    original = fixture.stamp(fixture.BASELINE)
    work = ROOT / "builds/validation/image-feedback-installed" / args.name
    assert len(os.fsencode(work / "node-1/qmp.sock")) < 104, "Use a shorter run name for the QEMU socket"
    work.parent.mkdir(parents=True, exist_ok=True)
    assert not work.exists()
    assert shutil.disk_usage(work.parent).free > 3 * kernel.stat().st_size + 2 * image.GIB
    work.mkdir(); (work / "node-1").mkdir(); (work / "artifacts").mkdir()
    disk = work / "node-1/installed.raw"
    subprocess.run(["/bin/cp", "-c", str(fixture.BASELINE), str(disk)], check=True)
    assert not os.path.samefile(fixture.BASELINE, disk)
    target = work / "artifacts/installed-kernel.elf"
    subprocess.run(["/bin/cp", "-c", str(kernel), str(target)], check=True)
    subprocess.run(["python3", str(ROOT / "tools/update-installed-clone.py"), str(disk), str(target),
                    "--apply", "--verify-write-ranges-only"], check=True)
    # The historical fixture predates the packaged FP16-safe VAE. Refresh only
    # its private image shards/notices and verify the actual disk bytes before boot.
    model = runpy.run_path(str(ROOT / "tools/image-model.py"))
    stage = work / "image-payload"
    packaged = model["package"](model["MODEL"], stage)
    esp_start = image.read_gpt(disk)["ranges"][0][1]
    esp = f"{disk}@@{esp_start * 512}"
    previous = json.loads(subprocess.check_output(["mtype", "-i", esp,
        "::/EFI/INFINITY/PAYLOAD/SDXL-MANIFEST.json"], text=True))
    subprocess.run(["mcopy", "-o", "-i", esp, *map(str, sorted(stage.iterdir())),
                    "::/EFI/INFINITY/PAYLOAD/"], check=True)
    parity = model["verify_esp"](esp, model["MODEL"])
    proof = dict(baseline=str(fixture.BASELINE), baseline_stamp=original, kernel=str(kernel),
                 installed_acceptance=False, fresh_install=False, canonical_media=False,
                 model_payload_changed=previous != packaged, previous_image_model=previous,
                 image_model=packaged, image_model_parity=parity,
                 audio_regression_tested=False, events=[])
    guest = image.ImageGuest(work, image.mode_configuration(True))
    try:
        guest.boot(False)
        state = guest.authenticate()
        assert state[3] == 1 and state[4] == 5 and state[9] & 3 == 3
        guest.width, guest.height = state[11:13]
        devices = guest.qmp("query-block")
        assert not any(d.get("removable") and d.get("inserted") for d in devices)
        proof["disk_only_authenticated"] = True
        if args.widget_picker:
            proof["widget_picker"] = image.widget.verify_model_picker(guest, native)
        guest.key("ctrl", "j")
        visible = image.widget.wait(guest, native, lambda s: s[3] == 1 and s[10] == 1 and s[43] == 0, timeout=120)
        x, y, width, height = visible[20:24]
        native.ui.click(guest, x + width // 2, y + height // 2)
        focused = image.widget.wait(guest, native, lambda s: s[3] == 1 and s[4] == 2 and s[10] == 1, timeout=120)
        if focused[5]:
            guest.key("ctrl", "x")
        image.widget.wait(guest, native, lambda s: s[4] == 2 and s[5:7] == (0, 0))
        # Explicit fast size bounds UI acceptance duration; native quality is measured separately at the new default1024.
        prompt = "Generate an image of a blue glass sphere on a white table at 512x512."
        prior = image.image_state(guest)
        guest.text(prompt)
        image.widget.wait(guest, native, lambda s: s[5:7] == (len(prompt.encode()), len(prompt.encode())))
        began = time.monotonic(); guest.key("ret")
        image.widget.wait(guest, native, lambda s: s[5:7] == (0, 0) and s[45] > 0)
        last_phase = None
        while time.monotonic() - began < 900:
            current = image.image_state(guest)
            if current["id"] > prior["id"]:
                assert current["origin"] == 4 and current["owner"] != "00" * 16 and current["session"] != "00" * 16
                phase = (current["phase"], current["step"])
                if phase != last_phase:
                    proof["events"].append(dict(elapsed=time.monotonic() - began, snapshot=current))
                    print(json.dumps(proof["events"][-1]), flush=True)
                    last_phase = phase
                    if current["phase"] in (3, 4, 5):
                        time.sleep(.25)
                        guest.screenshot("node-progress-" + str(current["phase"]) + "-" + str(current["step"]))
                if current["phase"] in (8, 9, 10):
                    break
            time.sleep(.25)
        else:
            raise AssertionError(dict(timeout=True, last=current))
        assert current["phase"] == 8 and current["error"] == 0 and current["artifact"] and current["version"] > 0
        assert (current["width"], current["height"], current["saved_width"], current["saved_height"]) == (512, 512, 512, 512)
        proof["complete"] = current
        time.sleep(2)
        proof["inline_screenshot"] = str(guest.screenshot("inline-image-complete"))
        guest.key("ctrl", "i")
        image.widget.wait(guest, native, lambda s: s[4] == 7)
        guest.key("ret"); time.sleep(1)
        proof["opened_screenshot"] = str(guest.screenshot("inline-image-opened"))
        guest.key("esc"); guest.key("ctrl", "i")
        image.widget.wait(guest, native, lambda s: s[4] == 7)
        guest.key("tab")
        image.widget.wait(guest, native, lambda s: s[4] == 8)
        guest.key("ret")
        image.widget.wait(guest, native, lambda s: s[4] == 2)
        time.sleep(1)
        proof["dismissed_screenshot"] = str(guest.screenshot("inline-image-dismissed"))
        proof["behavioral_flow_completed"] = True
        proof["visual_review_pending"] = True
    except BaseException as error:
        proof["failure"] = repr(error)
        if guest.process is not None and guest.process.poll() is None:
            try:
                proof["failure_screenshot"] = str(guest.screenshot("image-feedback-failed"))
            except BaseException as capture_error:
                proof["capture_failure"] = repr(capture_error)
        raise
    finally:
        guest.stop()
        assert fixture.stamp(fixture.BASELINE) == original
        image.stopped(fixture.BASELINE)
        (work / "result.json").write_text(json.dumps(proof, indent=2) + "\n")

if __name__ == "__main__":
    main()
