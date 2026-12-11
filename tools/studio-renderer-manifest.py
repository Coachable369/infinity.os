"""Record the native painter's compiler-reported source dependencies for Studio."""
import json
from pathlib import Path
import shlex
import sys


# ------------------------=
# FUNC: main
# DESC: Records source freshness beside the renderer without changing runtime assets.
# ------------------=
def main():
    binary = Path(sys.argv[1]).resolve()
    dependency_line = binary.with_suffix('.d').read_text().splitlines()[0]
    dependencies = shlex.split(dependency_line.split(': ', 1)[1])
    # Authored templates and artwork are supplied separately by each preview.
    # Rust source changes require a newly compiled production painter.
    sources = sorted({str(Path(p).resolve()) for p in dependencies if p.endswith('.rs')})
    if not sources:
        raise RuntimeError('Renderer has no compiler-reported source dependencies')
    if any(Path(p).stat().st_mtime > binary.with_suffix('.d').stat().st_mtime for p in sources):
        raise RuntimeError('Renderer sources changed during compilation; rebuild Studio')
    inputs = [{'path': p, 'size': Path(p).stat().st_size,
               'modified': Path(p).stat().st_mtime} for p in sources]
    binary.with_name(binary.name + '.sources.json').write_text(json.dumps({
        'size': binary.stat().st_size, 'inputs': inputs,
    }))


if __name__ == '__main__':
    main()
