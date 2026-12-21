"""Exercise Lite media in an isolated 8 GiB, one-vCPU UEFI PC with standard VGA."""
from pathlib import Path
import os
import shutil
import runpy
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]


# ------------------------=
# FUNC: main
# DESC: Installs the candidate to a new sparse disk and checks the first boot with the DVD detached.
# ------------------=
def main():
    iso = Path(sys.argv[1]).resolve(strict=True)
    guest_class = runpy.run_path(str(ROOT / "tools/ms9-installed-acceptance.py"))["Guest"]
    with tempfile.TemporaryDirectory(prefix="lite-", dir=ROOT / "build/tmp") as directory:
        work = Path(directory)
        artifacts = work / "artifacts"
        artifacts.mkdir()
        (artifacts / "installer.iso").symlink_to(iso)
        for name in ("kernel.elf", "installed-kernel.elf"):
            (artifacts / name).symlink_to(ROOT / "build/x86_64" / name)
        guest = guest_class(work, 1, "/opt/homebrew/share/qemu/edk2-x86_64-code.fd",
                            memory_mb=8192, width=1024, height=768)
        guest.boot_timeout_seconds = 600
        guest.install_timeout_seconds = 1800
        installed = False
        try:
            guest.install()
            installed = True
        except Exception:
            log = guest.work / ("installer.log" if guest.installer else "installed.log")
            if log.exists():
                print(log.read_bytes()[-3500:].decode(errors="replace"), file=sys.stderr)
            raise
        finally:
            guest.stop()
            evidence = ROOT / "builds/validation/lite-x86_64" / os.environ["INFINITY_BUILD_ID"]
            evidence.mkdir(parents=True, exist_ok=True)
            if installed:
                # Keep the tested disk for the subsequent paired-node chat check.
                (evidence / "node-1").mkdir()
                guest.disk.rename(evidence / "node-1/installed.raw")
            for pattern in ("*.log", "installed-complete.ppm", "detached-onboarding.ppm"):
                for path in guest.work.glob(pattern):
                    shutil.copyfile(path, evidence / path.name)


if __name__ == "__main__":
    main()
