"""Measure the deployed decoder. No training framework or unreviewed code execution."""
from collections import defaultdict
import io
import json
import os
import struct
import subprocess
import tempfile
import hashlib
from pathlib import Path

import numpy as np
from PIL import Image
from corpus import ROOT, COLORS, SIDE, masks, examples

CASES = {
    'add': [(6, -4, 2), (3, 5, 8)],
    'subtract': [(6, -4, 10), (3, 5, -2)],
    'multiply': [(6, -4, -24), (3, 5, 15)],
    'maximum': [(6, -4, 6), (3, 5, 5)],
    'minimum': [(6, -4, -4), (3, 5, 3)],
    'square': [(-3, 9), (4, 16)],
    'cube': [(-3, -27), (4, 64)],
    'is_even': [(-3, 0), (4, 1)],
    'double_value': [(-3, -6), (4, 8)],
}

# ------------------------=
# FUNC: exercise
# DESC: Permit only an exact vetted function before running two independent behavioral probes.
# ------------------=
def exercise(code, reviewed):
    if code != reviewed.encode('ascii'):
        return False
    name = reviewed.split()[1].split('(')[0]
    cases = CASES[name]
    if reviewed.startswith('def '):
        scope = {'__builtins__': {}}
        exec(code, scope)
        return all(scope[name](*args) == result for *args, result in cases)
    checks = [f'{name}({",".join(map(str,args))}) == {result}' for *args, result in cases]
    program = code + ('\nint main(void) { return !('+' && '.join(checks)+'); }\n').encode()
    with tempfile.TemporaryDirectory(dir=ROOT.parent/'build/tmp') as tmp:
        out = Path(tmp)/'run'
        subprocess.run(['cc', '-std=c11', '-x', 'c', '-', '-o', out], input=program, check=True, timeout=20)
        return subprocess.run([out], timeout=2).returncode == 0

# ------------------------=
# FUNC: main
# DESC: Measure held-out prompts with the binary decoder and retain natural-language replies for human review.
# ------------------=
def main():
    rows = [(group,prompt,answer) for split,group,prompt,answer in examples() if split=='val']
    rows.extend(('probe',prompt,None) for prompt in [
        'how can i get to my files', 'show me the shortcut for task manager',
        'what do i type to view memory usage', 'how do i search for a word in notes',
        'can you explain a loop to me', 'thanks for your help today',
        'i need an idea for a small project', 'what is the capital of france',
        'write a function in c that adds two numbers', 'write python to reverse a list'])
    binary = ROOT.parent/'build/cargo/release/infinity-ariaes'
    data = ''.join(f'{group}\t{prompt}\n' for group,prompt,_ in rows).encode()
    run = subprocess.run([binary,'--batch'], input=data, stdout=subprocess.PIPE, check=True, timeout=120)
    stream = io.BytesIO(run.stdout)
    state_bytes, model_bytes = struct.unpack('<QQ',stream.read(16))
    weights = (ROOT/'artifacts/ariaes.bin').read_bytes()
    assert stream.read(len(weights)) == weights
    assert state_bytes + model_bytes + len(weights) < 1_310_720
    times = defaultdict(list)
    declined = defaultdict(int)
    results = defaultdict(list)
    expected = masks() > .5
    colors = np.array(list(COLORS.values()))
    bg = np.array([8,16,36])
    review = []
    for group,prompt,answer in rows:
        size, nanos = struct.unpack('<IQ',stream.read(12))
        output = stream.read(size)
        assert len(output)==size
        times[group].append(nanos/1e6)
        if not size:
            declined[group] += 1
        if group=='image':
            image = Image.open(io.BytesIO(output))
            assert image.size==(SIDE,SIDE) and image.mode=='RGB'
            rgb = np.asarray(image).reshape(-1,3)
            si,ci = answer
            color = colors[ci]
            mask = ((rgb-bg)@(color-bg)) > .5*((color-bg)@(color-bg))
            shape = expected[si]
            results['iou'].append(float((mask&shape).sum()/(mask|shape).sum()))
            results['rgb_mae'].append(float(abs(np.median(rgb[shape],axis=0)-color).mean()))
        elif group=='math':
            try:
                ok = int(output)==int(answer)
            except ValueError:
                ok = False
            results['arithmetic'].append(ok)
        elif group=='code' and answer.startswith(('int ','def ')):
            results['functions'].append(exercise(output,answer))
        else:
            review.append(dict(group=group, prompt=prompt, reply=output.decode('ascii'), target=answer))
    assert not stream.read()
    report = dict(build=os.environ['INFINITY_BUILD_ID'],
        declined=dict(declined), state_bytes=state_bytes, model_index_bytes=model_bytes, weights_bytes=len(weights),
        sha256=hashlib.sha256(weights).hexdigest(),
        latency_ms={k:dict(count=len(v),median=round(float(np.median(v)),3),
            p95=round(float(np.percentile(v,95)),3)) for k,v in times.items()},
        metrics={k:dict(count=len(v),mean=round(float(np.mean(v)),5)) for k,v in results.items()})
    print(json.dumps(report))
    folder = ROOT/'runs'/report['build']
    folder.mkdir(parents=True)
    (folder/'review.json').write_text(json.dumps(review,indent=2)+'\n')
    (folder/'results.json').write_text(json.dumps(report,indent=2)+'\n')
    assert len(results['functions'])==18 and all(results['functions'])
    assert len(results['iou'])==90 and np.mean(results['iou'])>.95 and np.mean(results['rgb_mae'])<12

if __name__=='__main__':
    main()
