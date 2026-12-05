#include "cpu.h"
#include <assert.h>

// ------------------------=
// FUNC: main
// DESC: Exercises image admission for both supported levels and every MMU/alignment combination while preserving unrelated control bits.
// ------------------=
int main(void) {
    for (uint64_t level = 0; level <= 12; level += 4)
        for (uint64_t control = 0; control < 4; ++control) {
            int expected = (level == 4 || level == 8) && control == 1;
            assert(image_cpu_policy(level, control) == expected);
            assert(image_cpu_policy(level, control | UINT64_C(0xa5a5a5a500001004)) == expected);
        }
    return 0;
}
