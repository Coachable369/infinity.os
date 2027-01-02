"""Require bitwise matching decisions from the original and separately rebuilt native engines."""
from archive_paths import run_file
import json
import os
import math
from standard import ROOT,BIN,probe,locked,panel,contrasts,fresh,SUFFIX,digest,seal
from simverb import PARENT,paths

# ------------------------=
# FUNC: run
# DESC: Match every float, including abstentions, delayed memory and visual inputs, without updating the parent.
# ------------------=
def run():
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    bank,model = paths(PARENT)
    sheet = locked(out/'images')
    qs = [q for _,q,_ in sheet['items']]+[p for t in panel()[0] for p in t.prompts]
    qs += [q+SUFFIX for _,q,_ in [*contrasts(),*fresh()]]
    memory = ['\t'.join((a,b,q)) for a,b,tests,_ in sheet['memory'] for q in tests]
    workers = [BIN/'assess',ROOT.parent/'build/ariaes/acf-check/release/assess']
    result = dict(build=out.name,binaries=list(map(digest,workers)),bank=PARENT['bank'],form=seal(sheet),tasks={})
    for mode,lines,width in [('binary',qs,1),('joint',qs,1),('memory',memory,10),('coding',[q for q,_ in sheet['speed']],9)]:
        a,b = [probe([w,run_file(model),bank/'core.bin',PARENT['bank']],mode,lines,width) for w in workers]
        if not a or not all(map(math.isfinite,a)) or a!=b or seal(a)!=seal(b):
            raise ValueError(mode)
        result['tasks'][mode] = dict(prompts=len(lines),values=len(a),output=seal(a))
        print(mode,len(lines),flush=True)
    (out/'parity.json').write_text(json.dumps(result,indent=2)+'\n')

if __name__=='__main__':
    run()
