#include "finite-values.h"
#include <assert.h>

// ------------------------=
// FUNC: main
// DESC: Exercises the production tensor gate with finite extrema, signed zero, NaNs and infinities without model-output prose as evidence.
// ------------------=
int main(void) {
    const uint32_t cases[]={0,0x80000000,0x3f800000,0x7f7fffff,0xff7fffff,1,
        0x7f800000,0xff800000,0x7fc00000,0x7f800001};
    float values[10];memcpy(values,cases,sizeof(values));
    assert(image_values_finite(values,6));
    assert(!image_values_finite(0,6));assert(!image_values_finite(values,0));
    for(size_t i=6;i<10;++i) assert(!image_values_finite(values+i,1));
    return 0;
}
