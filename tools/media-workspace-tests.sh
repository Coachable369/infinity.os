#!/bin/sh
set -eu
. ./tools/require-build-kit.sh
mkdir -p builds/validation build/tmp builds/.studio-work/behavior-tests
python3 tools/media-catalog-test.py
python3 tools/media-player-flow-test.py
python3 tools/media-workspace-test.py
rustc --edition=2021 --test -Awarnings tools/minimized-shelf-test.rs -o builds/.studio-work/behavior-tests/media-shelf-test
builds/.studio-work/behavior-tests/media-shelf-test native_ --test-threads=1
