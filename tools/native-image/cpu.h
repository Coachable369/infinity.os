#ifndef INFINITY_IMAGE_CPU_H
#define INFINITY_IMAGE_CPU_H
#include <stdint.h>

// ------------------------=
// FUNC: image_cpu_policy
// DESC: Admits RAM vector accesses only at a supported privilege level with translation enabled and alignment trapping disabled.
// ------------------=
static inline int image_cpu_policy(uint64_t level, uint64_t sctlr) {
    return (level == 4 || level == 8) && (sctlr & 3) == 1;
}
#endif
