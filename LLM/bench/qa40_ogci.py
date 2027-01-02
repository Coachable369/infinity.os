"""Run the workspace with the exact OGCI scorer committed before the model rename."""
from hashlib import sha256
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory


REVISION='6caf0c1c13f1b9fd61a85f8185980884e16a8e40'
PINS={
    'bank.py':'c8000b39c6194b5809978746888ff7c3206ad6c497079c25352ecbc3a702eb6c',
    'freeze.py':'d7c1abaf35273bafbfcb14e2d29ab8b101af3240ab05825c55e09a6a654cccdf',
    'score.py':'0a3b8e33c7b9a388148f31bb557a3acaeec2d6c28a33c5406bd83610fce9fc49',
}


# ------------------------=
# FUNC: main
# DESC: Authenticate the original source before import and retain the scorer's own lock checks.
# ------------------=
def main():
    root=Path(__file__).resolve().parents[2]
    with TemporaryDirectory(dir=root/'LLM'/'runs',prefix='ogci-source-') as tmp:
        for name,pin in PINS.items():
            raw=subprocess.check_output(['git','show',REVISION+':tools/ogci/'+name],cwd=root)
            if sha256(raw).hexdigest()!=pin:
                raise ValueError(name)
            (Path(tmp)/name).write_bytes(raw)
        sys.path.insert(0,tmp)
        import score
        if Path(score.__file__).resolve()!=Path(tmp)/'score.py':
            raise RuntimeError('unexpected scoring module')
        if sys.argv[1:]==['--prose']:
            from qa42_prose import output,run
        elif sys.argv[1:]==['--events']:
            from qa41_events import output,run
        elif not sys.argv[1:]:
            from qa40_workspace import output,run
        else:
            raise ValueError('unsupported reader')
        run(output(),'ogci')


if __name__=='__main__':
    main()
