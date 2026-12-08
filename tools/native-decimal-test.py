"""Checks native SDK decimal operations against independent integer arithmetic."""
import ctypes
import json
import os
from pathlib import Path
import random
import runpy
import subprocess

ROOT = Path(__file__).resolve().parents[1]
LOW, HIGH, SCALE = -(1 << 63), (1 << 63) - 1, 1_000_000

# ------------------------=
# FUNC: truncation
# DESC: Computes signed truncation with unbounded Python integers as an independent overflow oracle.
# ------------------=
def truncation(numerator, denominator):
    return (-1 if (numerator < 0) != (denominator < 0) else 1) * (abs(numerator) // abs(denominator))

# ------------------------=
# FUNC: canonical
# DESC: Formats the exact unbounded integer oracle without binary floating-point rounding.
# ------------------=
def canonical(value):
    whole, fraction = divmod(abs(value), SCALE)
    return ('-' if value < 0 else '') + str(whole) + (('.' + f'{fraction:06d}'.rstrip('0')) if fraction else '')

# ------------------------=
# FUNC: main
# DESC: Exercises range, precision, exact arithmetic, parsing, formatting and failure atomicity, then cross-compiles the same header for both targets.
# ------------------=
def main():
    assert os.environ.get('INFINITY_BUILD_KIT_ACTIVE') == '1', 'Use ./build-kit run python3 tools/native-decimal-test.py'
    work = ROOT / 'builds/.studio-work/native-decimal'
    work.mkdir(parents=True, exist_ok=True)
    source = work / 'wrappers.c'
    source.write_text('''#include <infinity/decimal.h>
// ------------------------=
// FUNC: parse
// DESC: Exposes the actual SDK parser for bounded behavioral tests.
// ------------------=
int parse(const char *s, int64_t *o) { return infinity_decimal_parse(s,o); }
// ------------------------=
// FUNC: format
// DESC: Exposes the actual SDK formatter for bounded behavioral tests.
// ------------------=
int format(int64_t v, char *o, size_t n) { return infinity_decimal_format(v,o,n); }
// ------------------------=
// FUNC: calculate
// DESC: Exposes the actual SDK arithmetic for independent integer comparison.
// ------------------=
int calculate(char op,int64_t a,int64_t b,int64_t *o) {return infinity_decimal_calculate(op,a,b,o);}
''')
    compiler = '/opt/homebrew/opt/llvm/bin/clang'
    common = ['-std=c17', '-O2', '-ffreestanding', '-fno-builtin', '-Wall', '-Wextra', '-Werror', '-isystem', str(ROOT / 'sdk/c/include')]
    library = work / 'decimal.dylib'
    subprocess.run([compiler, *common, '-shared', '-fPIC', str(source), '-o', str(library)], check=True)
    native = ctypes.CDLL(str(library))
    pointer = ctypes.POINTER(ctypes.c_int64)
    native.parse.argtypes = [ctypes.c_char_p, pointer]
    native.format.argtypes = [ctypes.c_int64, ctypes.c_char_p, ctypes.c_size_t]
    native.calculate.argtypes = [ctypes.c_char, ctypes.c_int64, ctypes.c_int64, pointer]
    randomizer = random.Random(2491)
    values = [LOW, HIGH, 0, 1, -1, SCALE, -SCALE, 12500000, -2250000]
    values += [randomizer.randint(LOW, HIGH) for _ in range(2000)]
    for value in values:
        output = ctypes.create_string_buffer(40)
        assert native.format(value, output, 32) == 0
        assert output.value.decode() == canonical(value)
        parsed = ctypes.c_int64(77)
        assert native.parse(output.value, ctypes.byref(parsed)) == 0 and parsed.value == value
        guard = ctypes.create_string_buffer(b'Z' * 40)
        before = guard.raw
        assert native.format(value, guard, len(output.value)) == 4 and guard.raw == before
    for text, expected in [(' +.5 ', 500000), ('-0.000001', -1), ('12.', 12000000), ('1.230000000', 1230000), ('\t-0\n', 0)]:
        parsed = ctypes.c_int64(77)
        assert native.parse(text.encode(), ctypes.byref(parsed)) == 0 and parsed.value == expected
    for text in ['', ' ', '.', '+', 'nan', 'inf', '1e2', '1x', '1.2.3', '1 2', '0.0000001', '-9223372036854.775809', '9223372036854.775808', '9' * 256]:
        parsed = ctypes.c_int64(77)
        assert native.parse(text.encode(), ctypes.byref(parsed)) != 0 and parsed.value == 77
    pairs = [(a,b) for a in values[:9] for b in values[:9]]
    pairs += [(randomizer.randint(LOW,HIGH), randomizer.randint(LOW,HIGH)) for _ in range(5000)]
    pairs += [(randomizer.randint(-100000000,100000000), randomizer.randint(-100000000,100000000)) for _ in range(1000)]
    for left, right in pairs:
        for operation in '+-*/?':
            output = ctypes.c_int64(77)
            result = native.calculate(operation.encode(), left, right, ctypes.byref(output))
            if operation == '?' or operation == '/' and right == 0:
                assert result == (1 if operation == '?' else 3) and output.value == 77
                continue
            expected = left + right if operation == '+' else left - right if operation == '-' else truncation(left * right, SCALE) if operation == '*' else truncation(left * SCALE, right)
            if LOW <= expected <= HIGH:
                assert result == 0 and output.value == expected, (operation,left,right,output.value,expected,result)
            else:
                assert result == 2 and output.value == 77
    for architecture in ('aarch64','x86_64'):
        output = work / (architecture + '.o')
        subprocess.run([compiler, *common, '--target=' + architecture + '-none-elf', '-c', str(source), '-o', str(output)], check=True)
        undefined = subprocess.check_output(['/opt/homebrew/opt/llvm/bin/llvm-nm', '--undefined-only', str(output)])
        assert not undefined.strip(), 'SDK helpers must not introduce runtime or compiler-library dependencies'
    package = runpy.run_path(str(ROOT / 'tools/package-sdk.py'))
    _, payloads, _ = package['catalog']()
    assert payloads['APIKit/C/include/infinity/decimal.h'] == (ROOT / 'sdk/c/include/infinity/decimal.h').read_bytes()
    assert payloads['APIKit/C/Decimal.md'] == (ROOT / 'sdk/distribution/Decimal.md').read_bytes()
    receipt = dict(passed=True, round_trips=len(values), arithmetic_cases=len(pairs)*5,
                   targets_compiled=['aarch64','x86_64'], installed=False)
    (work / 'evidence.json').write_text(json.dumps(receipt, indent=2) + '\n')
    print(json.dumps(receipt))

if __name__ == '__main__':
    main()
