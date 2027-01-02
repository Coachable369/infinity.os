"""Read the public OpenPsychometrics research archives without executing bundled scripts."""
import base64
from collections import Counter
import csv
from dataclasses import dataclass
import hashlib
import io
import json
from pathlib import Path
import random
import re
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parents[1]
CACHE = ROOT.parent / 'build/ariaes/human'
URL = 'https://openpsychometrics.org/_rawdata/'
DIGESTS = {
    'FSIQ_0.1_data.zip': '6ac2deb7aa6913dc7f5c8141a48d6cc3035403eb07d5db411827505c46696135',
    'VIQT_data.zip': 'dfeda357d8e5eba931d7cfe7b2a3e3cca3364ee782f7f9f480e392f3b2e6ed2c',
}
SEED = 482519


@dataclass(frozen=True)
class Task:
    section: str
    prompts: tuple
    key: int
    maximum: int


# ------------------------=
# FUNC: archive
# DESC: Pin the exact study and keep all participant records outside tracked results.
# ------------------=
def archive(name, fetch):
    path = CACHE / name
    if not path.exists() and fetch:
        with urllib.request.urlopen(URL + name, timeout=30) as response:
            data = response.read(3_000_000)
        if hashlib.sha256(data).hexdigest() != DIGESTS[name]:
            raise ValueError('unrecognized download')
        CACHE.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != DIGESTS[name]:
        raise ValueError('study archive changed')
    return zipfile.ZipFile(io.BytesIO(data))


# ------------------------=
# FUNC: selections
# DESC: Decode a participant's unordered response with an empty selection worth zero.
# ------------------=
def selections(value):
    ids = [int(v) for v in value.split(',') if v]
    if len(set(ids)) != len(ids):
        raise ValueError('repeated choice')
    return set(ids)


# ------------------------=
# FUNC: calibrate
# DESC: Recover each option's sign from fully correct subsets and check every participant score.
# ------------------=
def calibrate(rows, field, options):
    observed = [(selections(row[field+'a']), int(row[field+'s'])) for row in rows]
    positive = set().union(*(ids for ids, score in observed if len(ids) == score))
    if not 3 <= len(positive) <= 5 or set().union(*(ids for ids, _ in observed)) != set(options):
        raise ValueError('incomplete response key')
    for ids, score in observed:
        if 2*len(ids & positive) - len(ids) != score:
            raise ValueError('inconsistent response key')
    return positive


# ------------------------=
# FUNC: raster
# DESC: Encode the projected silhouette and shaded faces on a fixed grid without consulting any labels.
# ------------------=
def raster(data):
    from PIL import Image
    image = Image.open(io.BytesIO(base64.b64decode(data))).convert('RGBA')
    image = image.crop(image.getbbox()).resize((12, 12), Image.Resampling.BOX)
    pixels = list(image.get_flattened_data() if hasattr(image, 'get_flattened_data') else image.getdata())
    intensity = sorted(max(p[:3]) for p in pixels if p[3] >= 128)
    lo, hi = (intensity[len(intensity)*i//3] for i in (1, 2))
    grid = ''.join('.' if a < 128 else 'xyz'[int(max(r,g,b)>lo)+int(max(r,g,b)>hi)]
                   for r,g,b,a in pixels)
    return '/'.join(grid[i:i+12] for i in range(0,144,12))


# ------------------------=
# FUNC: load_study
# DESC: Keep all three sections paired by respondent and give each model identical randomized probes.
# ------------------=
def load_study(fetch=False):
    rng = random.Random(SEED)
    with archive('FSIQ_0.1_data.zip', fetch) as z:
        base = 'FSIQ_0.1_data/'
        rows = list(csv.DictReader(z.read(base+'data.csv').decode().splitlines()))
        demo = base+'demo/'
        vocabulary = json.JSONDecoder().raw_decode(z.read(demo+'subtest-V.js').decode().split('vitems:')[1].lstrip())[0]
        sequences = json.JSONDecoder().raw_decode(z.read(demo+'subtest-ISM.js').decode().split('seq_key:')[1].lstrip())[0]
        shapes = json.loads(z.read(demo+'shapes.json'))
        icons = json.loads(z.read(demo+'icons.json'))
    if (len(rows), len(vocabulary), len(sequences)) != (3194,7,6):
        raise ValueError('incorrect study size')
    tasks = []
    norms = {s:Counter() for s in ['V','R','M','total','without_memory']}
    labels = list('ABCDEFGHJKLMNPQRSTUVWXYZ')
    for section, count in [('V',7),('R',6),('M',6)]:
        for i in range(1,count+1):
            field = f'{section}Q{i}'
            options = list(range(1,9))
            if section == 'V':
                word, values = vocabulary[i-1]
                probes = {j:f'Does {values[j-1]} mean the same as {word}?' for j in options}
            elif section == 'R':
                options = [10*i+j for j in options]
                ref = raster(shapes[str(10*i)])
                probes = {j:'Same 3D object after rotation? Rows split by /, . empty, xyz shading. '
                          +ref+' vs '+raster(shapes[str(j)])+'?' for j in options}
            else:
                sequence, options, _ = sequences[i-1]
                rng.shuffle(sequence)
                symbols = rng.sample(labels, len(set(sequence+options)))
                names = dict(zip(sorted(set(sequence+options)), symbols, strict=True))
                images = {base64.b64decode(icons['I'+str(j)]) for j in names}
                if len(images) != len(names):
                    raise ValueError('ambiguous icon identity')
                shown = ' '.join(names[j] for j in sequence)
                probes = {j:f'Was {names[j]} in the sequence {shown}?' for j in options}
            rng.shuffle(options)
            positive = calibrate(rows,field,options)
            if section=='M' and positive != set(sequence).intersection(options):
                raise ValueError('memory key mismatch')
            mask = sum(1<<k for k,j in enumerate(options) if j in positive)
            prompts = tuple(probes[j]+' A) Yes B) No. Answer A or B.' for j in options)
            tasks.append(Task(section,prompts,mask,len(positive)))
    for row in rows:
        points = [sum(int(row[f'{s}Q{i}s']) for i in range(1,n+1)) for s,n in [('V',7),('R',6),('M',6)]]
        for name,value in zip(norms,points+[sum(points),sum(points[:2])],strict=True):
            norms[name][value] += 1
    return tasks,norms


# ------------------------=
# FUNC: load_vocabulary
# DESC: Preserve the independent study's pair choices, skip action and fractional penalty in hundredths.
# ------------------=
def load_vocabulary(fetch=False):
    with archive('VIQT_data.zip',fetch) as z:
        lines = z.read('VIQT_data/codebook.txt').decode().splitlines()
        rows = csv.DictReader(z.read('VIQT_data/VIQT_data.csv').decode('latin1').splitlines(), delimiter='\t')
    items = [line.split() for line in lines if re.match(r'^Q\d+\s',line)]
    if len(items)!=45 or any(len(item)!=7 for item in items):
        raise ValueError('invalid vocabulary data')
    tasks = []
    rng = random.Random(SEED)
    for name, key, *words in items:
        order = list(range(5))
        rng.shuffle(order)
        pairs = [(a,b) for i,a in enumerate(order) for b in order[i+1:]]
        rng.shuffle(pairs)
        target = next(j for j,(a,b) in enumerate(pairs) if (1<<a)+(1<<b)==int(key))
        prompts = tuple(f'Does {words[a]} mean the same as {words[b]}? A) Yes B) No. Answer A or B.'
                        for a,b in pairs)
        tasks.append(Task('pairs',prompts,target,100))
    norms = Counter()
    for row in rows:
        right = sum(int(row[name])==int(key) for name,key,*_ in items)
        # In the published full score missing responses (0) cost points, explicit skips (-1) do not.
        wrong = 45 - right - sum(row[name]=='-1' for name,*_ in items)
        score = right*100 - wrong*35
        if right != int(row['score_right']) or score != round(100*float(row['score_full'])):
            raise ValueError('vocabulary score mismatch')
        norms[score] += 1
    if sum(norms.values())!=12173:
        raise ValueError('incomplete vocabulary sample')
    return tasks,norms
