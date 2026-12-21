#!/usr/bin/env python3
"""Install device-specific BCM4388 data onto the InfinityOS boot volume."""
import argparse
from pathlib import Path
import os
import tempfile


# ------------------------=
# FUNC: provision
# DESC: Publishes a complete target-provided firmware set together, refusing partial or accidental replacements.
# ------------------=
def provision(esp, firmware, ptb, calibration):
    root = esp / "EFI" / "INFINITY"
    if not root.is_dir():
        raise ValueError("Choose the mounted InfinityOS EFI volume")
    if firmware.stem != ptb.stem or "4388" not in firmware.stem:
        raise ValueError("Choose matching BCM4388 firmware and PTB files for this board")
    if firmware.suffix.lower() != ".bin" or ptb.suffix.lower() != ".ptb":
        raise ValueError("Expected one .bin and one .ptb")
    dest = root / "BCM4388"
    if dest.exists():
        raise FileExistsError(f"{dest} already exists")
    with tempfile.TemporaryDirectory(dir=root) as temp:
        stage = Path(temp) / "BCM4388"
        stage.mkdir()
        for source, name, limit in [(firmware, "firmware.bin", 3 << 20),
                                    (ptb, "firmware.ptb", 0x50000),
                                    (calibration, "beamforming.bin", 0xf000)]:
            with source.open("rb") as infile:
                data = infile.read(limit + 1)
            if not 0 < len(data) <= limit:
                raise ValueError(f"Unexpected size for {source}")
            with (stage / name).open("xb") as out:
                out.write(data)
                out.flush()
                os.fsync(out.fileno())
        stage.rename(dest)
    return dest


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("esp", "firmware", "ptb", "calibration"):
        parser.add_argument("--" + arg, required=True, type=Path)
    args = parser.parse_args()
    try:
        print(provision(**vars(args)))
    except (OSError, ValueError) as error:
        parser.exit(1, f"{error}\n")
