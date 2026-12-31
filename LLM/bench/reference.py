"""Design-weighted external distributions. Never substitute different tasks for exact norms."""
import hashlib
import io
import urllib.request
from human_data import CACHE

FILES = {
1999: ('','a55f05f64cc87511754fcd74d05db6c016c43fc84509dced742fc7de6ea11a79','a17bd1ebfd6007b8dc93f16259cb090678eb6c467a39363b7e932bba15febf89'),
2001: ('_B','2d12a35c46d06e3e85bfa66be40c5943b53066c85ce159071f2fdb4bfbc38925','6458dc2307cee244ab6ba26f70ec78c7b842ffc68e668bc43f0ab6b9737937d9'),
2011: ('_G','086c0c5a1bcfe965671ec0ff1cd607d6924ce4ddee82610d21eea69bfbf353e7','eaf0525d1952626885af3e935415a1f66ad62c18698080e7354789c125af252d'),
2013: ('_H','f1120a0fb956bfb327dbd02a8a2ad2a37054fac38acd2a23ab5b4aca1eb3dabd','f8f0cbb3085a323d4cde22349b164878fea1e64dbc404e65b5815c7816b547d7')}

# ------------------------=
# FUNC: reference
# DESC: Join by respondent, apply interview or MEC weights and preserve separate eras and populations.
# ------------------=
def reference(fetch=False):
    import pandas as pd
    out = {}
    for period,years,field,weight in [('1999-2002',(1999,2001),'CFDRIGHT','WTINT4YR'),
                                       ('2011-2014',(2011,2013),'CFDDS','WTMEC2YR')]:
        tables = []
        for year in years:
            suffix,cf,dem = FILES[year]
            pair = []
            for kind,digest in [('CFQ',cf),('DEMO',dem)]:
                name = kind+suffix+'.xpt'
                path = CACHE/name
                if fetch and not path.exists():
                    url = f'https://wwwn.cdc.gov/Nchs/Data/Nhanes/Public/{year}/DataFiles/{name}'
                    data = urllib.request.urlopen(url,timeout=30).read(16_000_000)
                else:
                    data = path.read_bytes()
                if hashlib.sha256(data).hexdigest()!=digest:
                    raise ValueError(name)
                if not path.exists():
                    CACHE.mkdir(parents=True,exist_ok=True)
                    path.write_bytes(data)
                pair.append(pd.read_sas(io.BytesIO(data),format='xport'))
            a,b = pair
            rows = a.merge(b[['SEQN','RIDAGEYR',weight]],on='SEQN',validate='one_to_one')
            if len(rows)!=len(a) or rows.RIDAGEYR.min()<60:
                raise ValueError('invalid cohort')
            tables.append(rows)
        allrows = pd.concat(tables)
        valid = allrows.dropna(subset=[field,weight]).copy()
        valid = valid[valid[weight]>1e-10]
        w = valid[weight]/(2 if weight=='WTMEC2YR' else 1)
        raw = valid[field].round().astype(int)
        if not raw.between(0,133).all() or not len(valid):
            raise ValueError('invalid coding count')
        hist = w.groupby(raw).sum()/w.sum()
        out[period] = dict(n=len(valid),eligible=len(allrows),weight=weight,
                           mean=round(float((w*raw).sum()/w.sum()),3),
                           proportions={int(k):float(v) for k,v in hist.items()})
    return out
