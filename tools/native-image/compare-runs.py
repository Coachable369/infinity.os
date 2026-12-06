#!/usr/bin/env python3
"""Compare measured production image runs and exact generated pixels."""
import argparse
import json
import os
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


# ------------------------=
# FUNC: observe
# DESC: Reads typed terminal, cancellation and deadline receipts and derives generation duration from the same admitted request.
# ------------------=
def observe(directory):
    inputs = json.loads((directory / "inputs.json").read_text())
    evidence = json.loads((directory / "evidence.json").read_text())
    assert evidence["native_image_verified"] and evidence["native_float_abi_verified"]
    assert not evidence["failures"] and not evidence["exceptions"]
    phases = evidence["phases"]
    assert any(p["id"] == 2 and p["stage"] == 7 for p in phases)
    assert any(p["id"] == 3 and p["stage"] == 8 and p["error"] == 7 for p in phases)
    request = [p for p in phases if p["id"] == 4]
    admitted = next(p for p in request if p["stage"] == 1)
    ready = next(p for p in request if p["stage"] == 6)
    assert ready["step"] == 4 and ready["error"] == 0
    pixels = (directory / "image.ppm").read_bytes()
    header = f"P6\n{ready['width']} {ready['height']}\n255\n".encode()
    assert pixels.startswith(header) and len(pixels) - len(header) == ready["width"] * ready["height"] * 3
    return inputs, pixels, {
        "path": str(directory.relative_to(ROOT)),
        "width": ready["width"], "height": ready["height"],
        "generation_ns": ready["elapsed_ns"] - admitted["elapsed_ns"],
        "peak_bytes": ready["peak_bytes"], "rgb_bytes": len(pixels) - len(header),
    }


# ------------------------=
# FUNC: main
# DESC: Requires identical model, prompt, cohort, dimensions and actual pixels before publishing the measured timing comparison.
# ------------------=
def main():
    if os.environ.get("INFINITY_BUILD_KIT_ACTIVE") != "1":
        raise SystemExit("Use ./build-kit run python3 tools/native-image/compare-runs.py")
    parser = argparse.ArgumentParser()
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    args = parser.parse_args()
    before, after = args.before.resolve(), args.after.resolve()
    assert before.is_relative_to(ROOT) and after.is_relative_to(ROOT)
    old_inputs, old_pixels, old = observe(before)
    new_inputs, new_pixels, new = observe(after)
    for key in ("compute_threads", "model_sha256", "source_sha256", "model_bytes", "phase_test", "decoder_test", "prompt"):
        assert old_inputs[key] == new_inputs[key], key
    assert (old["width"], old["height"], old["peak_bytes"]) == (new["width"], new["height"], new["peak_bytes"])
    assert old_pixels == new_pixels
    result = {"before": old, "after": new, "exact_pixels": True,
              "time_reduction": 1 - new["generation_ns"] / old["generation_ns"],
              "speedup": old["generation_ns"] / new["generation_ns"]}
    (after / "performance-comparison.json").write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
