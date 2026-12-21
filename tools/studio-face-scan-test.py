"""Build and exercise the facial scanner in the isolated Studio workspace."""
import os
import subprocess
from pathlib import Path


# ------------------------=
# FUNC: main
# DESC: Rebuilds the exact native painter before its behavioral and Swift transport checks, with no ISO workspace writes.
# ------------------=
def main():
    if not os.environ.get("INFINITY_BUILD_KIT_ACTIVE") or os.environ.get("INFINITY_BUILD_DOMAIN") != "studio":
        raise SystemExit("Use ./build-kit studio-face-scan-tests")
    root = Path(__file__).resolve().parents[1]
    os.chdir(root)
    work = root / "builds/.studio-work/face-scan"
    work.mkdir(parents=True, exist_ok=True)
    subprocess.run(["rustc", "--edition=2021", "--test", "-Awarnings", "tools/face-scan-motion-test.rs", "-o", str(work / "motion-test")], check=True)
    subprocess.run([str(work / "motion-test")], check=True)
    library = work / "libinfinity_browser_core.rlib"
    subprocess.run(["rustc", "--edition=2021", "--crate-name", "infinity_browser_core", "--crate-type", "rlib", "-C", "opt-level=z", "sdk/infinity-browser-core/lib.rs", "-o", str(library)], check=True)
    compiler = ["rustc", "--edition=2021", "-O", "-Awarnings", "--extern", f"infinity_browser_core={library}", "tools/active-painter-test.rs"]
    subprocess.run([*compiler, "-o", str(work / "painter-test")], check=True)
    subprocess.run([str(work / "painter-test"), "--face-enrollment-only"], check=True)
    subprocess.run([str(work / "painter-test"), "--interaction-performance"], check=True)
    renderer = root / "builds/.studio-work/behavior-tests/infinity-studio-native-renderer"
    renderer.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run([*compiler, "--emit=link,dep-info", "--cfg", "studio_native_preview", "-o", str(work / "native-renderer")], check=True)
    (work / "native-renderer").replace(renderer)
    (work / "native-renderer.d").replace(renderer.with_suffix(".d"))
    subprocess.run(["python3", "tools/studio-renderer-manifest.py", str(renderer)], check=True)
    subprocess.run(["swift", "test", "--scratch-path", "builds/.studio-work/swift", "--cache-path", "builds/.studio-work/cache/swiftpm", "--config-path", "builds/.studio-work/cache/swiftpm-config", "--security-path", "builds/.studio-work/cache/swiftpm-security", "--package-path", "tools/installer-designer", "--filter", "NativePreviewTests.testFace"], check=True)


if __name__ == "__main__":
    main()
