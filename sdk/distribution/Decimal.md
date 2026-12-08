# Checked decimal values

`#include <infinity/decimal.h>` provides the same allocation-free integer
implementation on ARM64 and x86_64. It is embedded with the native compiler's
headers and included in the installed SDK.

`InfinityDecimal` stores millionths in a signed 64-bit integer. Its range is
−9223372036854.775808 through 9223372036854.775807. Initialize zero with `0`;
parse other values instead of calculating a scale in application code.

| Function | Behavior |
|---|---|
| `infinity_decimal_parse(text, &value)` | Reads a complete decimal string, with optional sign and surrounding ASCII whitespace. Rejects exponent notation, nonfinite values, junk, overflow and nonzero digits beyond six fractional places. |
| `infinity_decimal_calculate(op, left, right, &result)` | Supports `+`, `-`, `*`, `/`. Multiplication and division truncate toward zero at six places. Wide intermediate products prevent false overflow; an unrepresentable result or division by zero returns an error. |
| `infinity_decimal_format(value, buffer, capacity)` | Writes a canonical decimal string. A 32-byte buffer accommodates every value. Use ordinary string output to display it. |

Every function returns `INFINITY_DECIMAL_OK` (zero) on success. Check the return
before using its output. Errors are `INVALID`, `RANGE`, `ZERO`, `CAPACITY` and
`PRECISION`, prefixed with `INFINITY_DECIMAL_`. Failed calls leave outputs
unchanged. Inputs must be valid pointers and input strings must be terminated.

```c
InfinityDecimal left, right, result;
char display[32];
if (infinity_decimal_parse("12.5", &left) == 0 &&
    infinity_decimal_parse("-2.25", &right) == 0 &&
    infinity_decimal_calculate('+', left, right, &result) == 0 &&
    infinity_decimal_format(result, display, sizeof display) == 0) {
    printf("%s\n", display);
}
```

Behavioral validation: `./build-kit run python3 tools/native-decimal-test.py`.
The native compiler probe also compiles, links and executes decimal operations
through its normal isolated application path. Host checks and cross-compilation
do not by themselves establish installed-system acceptance.
