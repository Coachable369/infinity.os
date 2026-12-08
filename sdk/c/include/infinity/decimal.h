#ifndef INFINITY_DECIMAL_H
#define INFINITY_DECIMAL_H

#include <stddef.h>
#include <stdint.h>

/* Signed fixed point with six fractional places. Arithmetic truncates toward
 * zero at that precision. No allocation, floating point, or runtime imports.
 * Every failed operation leaves caller-owned outputs unchanged. */
typedef int64_t InfinityDecimal;
enum InfinityDecimalStatus {
    INFINITY_DECIMAL_OK = 0, INFINITY_DECIMAL_INVALID = 1,
    INFINITY_DECIMAL_RANGE = 2, INFINITY_DECIMAL_ZERO = 3,
    INFINITY_DECIMAL_CAPACITY = 4, INFINITY_DECIMAL_PRECISION = 5
};
#define INFINITY_DECIMAL_SCALE 1000000ULL

// ------------------------=
// FUNC: infinity_decimal_magnitude
// DESC: Converts a signed fixed-point value to its magnitude without overflowing on INT64_MIN.
// ------------------=
static inline uint64_t infinity_decimal_magnitude(InfinityDecimal value) {
    return value < 0 ? (uint64_t)0 - (uint64_t)value : (uint64_t)value;
}

// ------------------------=
// FUNC: infinity_decimal_signed
// DESC: Checks the signed range before atomically publishing a magnitude.
// ------------------=
static inline int infinity_decimal_signed(uint64_t value, int negative, InfinityDecimal *out) {
    uint64_t limit = (uint64_t)INT64_MAX + (negative != 0);
    if (value > limit) return INFINITY_DECIMAL_RANGE;
    *out = negative ? (value == limit ? INT64_MIN : -(int64_t)value) : (int64_t)value;
    return INFINITY_DECIMAL_OK;
}

// ------------------------=
// FUNC: infinity_decimal_space
// DESC: Recognizes ASCII whitespace without locale or library state.
// ------------------=
static inline int infinity_decimal_space(char c) {
    return c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\f' || c == '\v';
}

// ------------------------=
// FUNC: infinity_decimal_parse
// DESC: Parses a complete signed decimal with up to six significant fractional places, rejecting junk, nonfinite values and range loss.
// ------------------=
static inline int infinity_decimal_parse(const char *text, InfinityDecimal *out) {
    if (!text || !out) return INFINITY_DECIMAL_INVALID;
    while (infinity_decimal_space(*text)) ++text;
    int negative = *text == '-';
    if (*text == '+' || *text == '-') ++text;
    uint64_t whole = 0, fraction = 0, scale = 1;
    unsigned digits = 0;
    const uint64_t limit = (uint64_t)INT64_MAX + (negative != 0);
    while (*text >= '0' && *text <= '9') {
        unsigned digit = (unsigned)(*text++ - '0');
        if (whole > (limit / INFINITY_DECIMAL_SCALE - digit) / 10)
            return INFINITY_DECIMAL_RANGE;
        whole = whole * 10 + digit; digits = 1;
    }
    if (*text == '.') {
        ++text;
        while (*text >= '0' && *text <= '9') {
            unsigned digit = (unsigned)(*text++ - '0'); digits = 1;
            if (scale < INFINITY_DECIMAL_SCALE) { fraction = fraction * 10 + digit; scale *= 10; }
            else if (digit) return INFINITY_DECIMAL_PRECISION;
        }
    }
    if (!digits) return INFINITY_DECIMAL_INVALID;
    while (infinity_decimal_space(*text)) ++text;
    if (*text) return INFINITY_DECIMAL_INVALID;
    fraction *= INFINITY_DECIMAL_SCALE / scale;
    if (whole > limit / INFINITY_DECIMAL_SCALE
        || (whole == limit / INFINITY_DECIMAL_SCALE && fraction > limit % INFINITY_DECIMAL_SCALE))
        return INFINITY_DECIMAL_RANGE;
    return infinity_decimal_signed(whole * INFINITY_DECIMAL_SCALE + fraction, negative, out);
}

// ------------------------=
// FUNC: infinity_decimal_product
// DESC: Forms an exact unsigned 128-bit product using only native 64-bit arithmetic.
// ------------------=
static inline void infinity_decimal_product(uint64_t a, uint64_t b, uint64_t *high, uint64_t *low) {
    uint64_t a0 = (uint32_t)a, a1 = a >> 32, b0 = (uint32_t)b, b1 = b >> 32;
    uint64_t t = a0 * b0, bottom = (uint32_t)t;
    t = a1 * b0 + (t >> 32);
    uint64_t middle = (uint32_t)t, top = t >> 32;
    t = a0 * b1 + middle;
    *high = a1 * b1 + top + (t >> 32);
    *low = (t << 32) | bottom;
}

// ------------------------=
// FUNC: infinity_decimal_quotient
// DESC: Divides a wide product by a nonzero magnitude with an exact 64-step bound and explicit overflow.
// ------------------=
static inline int infinity_decimal_quotient(uint64_t high, uint64_t low, uint64_t divisor, uint64_t *out) {
    if (!divisor) return INFINITY_DECIMAL_ZERO;
    if (high >= divisor) return INFINITY_DECIMAL_RANGE;
    uint64_t result = 0, remainder = high;
    for (unsigned bit = 64; bit-- > 0;) {
        unsigned carry = (unsigned)(remainder >> 63);
        remainder = (remainder << 1) | ((low >> bit) & 1);
        if (carry || remainder >= divisor) { remainder -= divisor; result |= (uint64_t)1 << bit; }
    }
    *out = result;
    return INFINITY_DECIMAL_OK;
}

// ------------------------=
// FUNC: infinity_decimal_calculate
// DESC: Performs checked decimal addition, subtraction, multiplication or division without overflowing intermediate products.
// ------------------=
static inline int infinity_decimal_calculate(char operation, InfinityDecimal left, InfinityDecimal right, InfinityDecimal *out) {
    if (!out) return INFINITY_DECIMAL_INVALID;
    InfinityDecimal result;
    if (operation == '+' || operation == '-') {
        int overflow = operation == '+' ? __builtin_add_overflow(left, right, &result)
                                        : __builtin_sub_overflow(left, right, &result);
        if (overflow) return INFINITY_DECIMAL_RANGE;
        *out = result; return INFINITY_DECIMAL_OK;
    }
    if (operation != '*' && operation != '/') return INFINITY_DECIMAL_INVALID;
    uint64_t a = infinity_decimal_magnitude(left), b = infinity_decimal_magnitude(right), high, low, value;
    infinity_decimal_product(a, operation == '*' ? b : INFINITY_DECIMAL_SCALE, &high, &low);
    int status = infinity_decimal_quotient(high, low, operation == '*' ? INFINITY_DECIMAL_SCALE : b, &value);
    if (status) return status;
    return infinity_decimal_signed(value, (left < 0) != (right < 0), out);
}

// ------------------------=
// FUNC: infinity_decimal_format
// DESC: Formats a canonical decimal into bounded caller storage, stripping only insignificant fractional zeroes.
// ------------------=
static inline int infinity_decimal_format(InfinityDecimal value, char *output, size_t capacity) {
    if (!output) return INFINITY_DECIMAL_INVALID;
    char text[32], reverse[20]; size_t length = 0, count = 0;
    uint64_t magnitude = infinity_decimal_magnitude(value), whole = magnitude / INFINITY_DECIMAL_SCALE;
    uint64_t fraction = magnitude % INFINITY_DECIMAL_SCALE;
    if (value < 0) text[length++] = '-';
    do { reverse[count++] = (char)('0' + whole % 10); whole /= 10; } while (whole);
    while (count) text[length++] = reverse[--count];
    if (fraction) {
        text[length++] = '.';
        for (uint64_t divisor = INFINITY_DECIMAL_SCALE / 10; divisor; divisor /= 10)
            text[length++] = (char)('0' + (fraction / divisor) % 10);
        while (text[length - 1] == '0') --length;
    }
    if (capacity <= length) return INFINITY_DECIMAL_CAPACITY;
    for (size_t i = 0; i < length; ++i) output[i] = text[i];
    output[length] = 0;
    return INFINITY_DECIMAL_OK;
}

#endif
