"""Compare measured cost on identical tasks that both neural checkpoints solved."""
import json
import os
from statistics import median
from chat import ROOT, run
from quality import groups, challenge, vocabulary


# ------------------------=
# FUNC: measure
# DESC: Rotate serial execution order and preserve per-question success across warm resident runs.
# ------------------=
def measure(modes, questions, repeats):
    ids = {mode: vocabulary(mode) for mode in modes}
    timings = {mode: [] for mode in modes}
    correct = {}
    rss = {mode: [] for mode in modes}
    cases = [[q if isinstance(q[1], int) else q[:1]] for q in questions]
    for i in range(repeats):
        for mode in modes[i % len(modes):] + modes[:i % len(modes)]:
            data = run(mode, cases, quiet=True)
            rss[mode].append(data['peak_bytes'])
            passed = set()
            times = []
            for j, (r, (_, target)) in enumerate(zip(data['rows'], questions, strict=True)):
                assert r['source'] in ('neural', 'declined')
                times.append(r['ms'])
                if not r['complete']:
                    continue
                if (r['numeric_pass'] if isinstance(target, int) else r['class_id'] == ids[mode].get(target, -1)):
                    passed.add(j)
            if mode in correct:
                assert correct[mode] == passed, 'non-deterministic outcomes'
            correct[mode] = passed
            timings[mode].append(times)
    shared = set.intersection(*correct.values())
    report = dict(total=len(cases), shared_correct=len(shared), rounds=repeats)
    for mode in modes:
        runs = timings[mode]
        matched = sorted(t[j] for t in runs for j in shared)
        report[mode] = dict(correct=len(correct[mode]), peak_mib=max(rss[mode])/1048576,
                            matched_median_ms=median(matched), matched_p95_ms=matched[(95*len(matched)-1)//100],
                            all_correct_per_second=[1000*len(correct[mode])/sum(t) for t in runs])
    return report


# ------------------------=
# FUNC: main
# DESC: Test serial single-thread CPU performance on common tasks and a broader development mix.
# ------------------=
def main():
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    modes = ['raw-core', 'single', 'single-core']
    report = dict(build=folder.name)
    for key, suite in [('prior', list(groups())), ('expanded', list(challenge()))]:
        questions = [q for _, cases in suite for q in cases]
        report[key] = measure(modes, questions, 3)
        print(key, report[key])
    (folder/'efficiency.json').write_text(json.dumps(report, indent=2)+'\n')
    print(folder)


if __name__ == '__main__':
    main()
