"""Second dialogue sample written only after Horizon routing was frozen."""
import json
import os
import sys
from pathlib import Path
from chat import ROOT, run


# ------------------------=
# FUNC: main
# DESC: Record replies to new wording with strict isolation across the five short conversations.
# ------------------=
def main():
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    print(folder,flush=True)
    cases = json.loads(Path(__file__).with_suffix('.json').read_bytes())
    for mode in ['general-core','horizon-core'] + (['hermes'] if '--hermes' in sys.argv else []):
        result = run(mode, cases)
        (folder/f'{mode}.json').write_text(json.dumps(result,indent=2)+'\n')


if __name__ == '__main__':
    main()
