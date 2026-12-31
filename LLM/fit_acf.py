"""Train a single versioned bridge or the three initial mappings. Never publish automatically."""
import argparse
import json
import os
from acf.bridges import SHAPES,fit
from acf.native import Native,ROOT,sources,source_graph,digest

if __name__=='__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--only',choices=SHAPES)
    parser.add_argument('--version',default='0.1.0')
    args = parser.parse_args()
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    n = Native()
    try:
        pins = {}
        for name in [args.only] if args.only else SHAPES:
            pins[name] = fit(n,name,folder,args.version)
            print(pins[name],flush=True)
        (folder/'bridges.json').write_text(json.dumps(pins,indent=2,allow_nan=False)+'\n')
    finally:
        n.close()
