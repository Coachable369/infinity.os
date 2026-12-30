"""Apply the current numerical rubric to a saved comparison without rerunning either model."""
import hashlib
import json
from pathlib import Path
import sys
from chat import CASES, grade


# ------------------------=
# FUNC: main
# DESC: Validate scenario identity and reconstruct numeric metrics from unchanged raw replies.
# ------------------=
def main(folder):
    report = json.loads((folder / 'metrics.json').read_text())
    if report['scenarios'] != hashlib.sha256(CASES.read_bytes()).hexdigest():
        raise ValueError('scenario set changed')
    cases = json.loads(CASES.read_text())
    for mode in report['engines']:
        values = strict = total = 0
        for i in range(report['rounds']):
            path = folder / f'{mode}-{i}.json'
            records = json.loads(path.read_text())
            expected = [(j, k, pair) for j, case in enumerate(cases)
                        for k, pair in enumerate(case, start=1)]
            for row, (j, k, pair) in zip(records['rows'], expected, strict=True):
                if (row['case'], row['turn'], row['prompt']) != (j, k, pair[0]):
                    raise ValueError('unexpected record')
                if len(pair) > 1:
                    grade(row, pair[1])
                    total += 1
                    values += int(row['value_pass'])
                    strict += int(row['numeric_pass'])
            path.write_text(json.dumps(records, indent=2) + '\n')
        report['engines'][mode].update(numeric_pass=strict, value_pass=values, numeric_total=total)
        print(mode, values, strict, total)
    (folder / 'metrics.json').write_text(json.dumps(report, indent=2) + '\n')


if __name__ == '__main__':
    main(Path(sys.argv[1]))
