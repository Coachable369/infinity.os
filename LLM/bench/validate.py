"""Measure untruncated native rollouts, reviewed code behavior and integrity checks."""
from collections import Counter
import json
import os
from pathlib import Path
import subprocess
import sys
from compare import configure, run, ROOT, PROMPTS

sys.path.insert(0,str(ROOT))
from corpus import examples
from evaluate import exercise

# ------------------------=
# FUNC: main
# DESC: Compare fresh generation outcomes on the same held-out examples, including abstentions.
# ------------------=
def main():
    checkpoint=Path(sys.argv[1])
    configure(checkpoint)
    folder=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    subprocess.run(['cargo','build','--offline','--release','--manifest-path','LLM/bench/Cargo.toml'],check=True)
    rows=[(g,q,y) for split,g,q,y in examples() if split=='val' and g!='image']
    report=dict(build=folder.name,sha256=os.environ['ARIAES_SHA256'])
    for engine in ('small','core','guided-base','guided'):
        stats=Counter()
        records=run('check-'+engine,[r[1] for r in rows],folder,0)['rows']
        for (group,_,target),row in zip(rows,records,strict=True):
            stats[group+'_requests']+=1
            stats[group+'_completed']+=int(row['complete'])
            if group=='math':
                try:
                    correct=row['complete'] and int(row['reply'])==int(target)
                except ValueError:
                    correct=False
                stats['arithmetic_pass']+=int(correct)
            if group=='code' and target.startswith(('def ','int ')):
                stats['functions']+=1
                stats['functions_pass']+=int(row['complete'] and exercise(row['reply'].encode(),target))
        report[engine]=dict(stats)
    for i in range(3):
        run('guided',PROMPTS,folder,i)
    print(report)
    (folder/'validation.json').write_text(json.dumps(report,indent=2)+'\n')

if __name__=='__main__':
    main()
