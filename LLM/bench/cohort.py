"""Post-stratified same-form research comparisons. No inference of population validity from size."""
import argparse
import json
from collections import defaultdict
from math import isclose,isfinite,sqrt
from statistics import NormalDist
from form import seal
from human import THRESHOLD

# ------------------------=
# FUNC: composite
# DESC: Weight five faculties equally, averaging the two verbal subtests within their faculty.
# ------------------=
def composite(d):
    # Integer common denominator avoids artificial tie breaks in the empirical distribution.
    return ((d['similarity']+d['concept'])*24*133+
            2*(d['fluid']+d['rotation'])*24*133+
            d['ordered']*128*133+d['coding']*128*24)

# ------------------------=
# FUNC: normalize
# DESC: Rank against a reviewed stratified probability sample with simultaneous conservative bounds.
# ------------------=
def normalize(sheet,observed,cohort):
    from standard import score
    if (cohort['form']!=seal(sheet) or cohort['design']!='stratified-srs'
        or not all(cohort.get(k) for k in ('population','protocol_review','sampling_review'))):
        raise ValueError('unreviewed or unmatched cohort')
    mass = cohort['population_shares']
    if (not mass or not all(isfinite(x) and 0<x<=1 for x in mass.values())
        or not isclose(sum(mass.values()),1,rel_tol=1e-9)):
        raise ValueError('invalid population shares')
    strata,seen = defaultdict(list),set()
    for r in cohort['participants']:
        if (not r['id'] or r['id'] in seen or r['stratum'] not in mass):
            raise ValueError('duplicate or unassigned respondent')
        seen.add(r['id'])
        strata[r['stratum']].append(composite(score(sheet,r['raw'])))
    if set(strata)!=set(mass) or min(map(len,strata.values()))<30:
        raise ValueError('missing or undersampled stratum')
    target = composite(score(sheet,observed))
    below=tied=lo=hi=variance=0.
    z = NormalDist().inv_cdf(1-.025/len(mass))
    for k,values in strata.items():
        n,w = len(values),mass[k]
        variance += w*w/n
        a,b = sum(x<target for x in values),values.count(target)
        below += w*a/n
        tied += w*b/n
        # Wilson limits with Bonferroni adjustment across independent strata and both tails.
        for count,sign in [(a,-1),(a+b,1)]:
            p = count/n
            bound = (p+z*z/(2*n)+sign*z*sqrt((p*(1-p)+z*z/(4*n))/n))/(1+z*z/n)
            if sign<0:
                lo += w*max(0,bound)
            else:
                hi += w*min(1,bound)
    effective = 1/variance
    mid = below+tied/2
    supported = effective>=10000 and min(map(min,strata.values()))<=target<=max(map(max,strata.values()))
    return dict(n=len(seen),effective_n=round(effective,2),population=cohort['population'],
                percentile=100*mid,rank_band=[100*lo,100*hi],human_iq=None,
                research_index=NormalDist(100,15).inv_cdf(mid) if supported and 0<mid<1 else None,
                target_supported=supported and lo>=THRESHOLD)

if __name__=='__main__':
    from standard import ROOT,OUT,read,locked
    from pathlib import Path
    import os
    parser = argparse.ArgumentParser()
    parser.add_argument('cohort',type=Path)
    args = parser.parse_args()
    sheet = locked(ROOT/'runs'/os.environ['INFINITY_BUILD_ID']/'images')
    results = read(OUT/'augmented.json')
    dataset = read(args.cohort)
    for mode,raw in [(m,results[m]['raw']) for m in ('unassisted','assisted','augmented')]+[('hermes',read(OUT/'hermes.json'))]:
        print(mode,json.dumps(normalize(sheet,raw,dataset),allow_nan=False))
