#ifndef INFINITY_IMAGE_FINITE_VALUES_H
#define INFINITY_IMAGE_FINITE_VALUES_H
#include <stdint.h>
#include <stddef.h>
#include <string.h>

// ------------------------=
// FUNC: image_values_finite
// DESC: Rejects NaN and infinity before an invalid tensor can become apparently successful black RGB pixels.
// ------------------=
static inline int image_values_finite(const float *values, size_t count) {
    if (!values || !count) return 0;
    for (size_t i=0; i<count; ++i) {
        uint32_t bits;
        memcpy(&bits, values+i, sizeof(bits));
        if ((bits & UINT32_C(0x7f800000)) == UINT32_C(0x7f800000)) return 0;
    }
    return 1;
}
#endif
