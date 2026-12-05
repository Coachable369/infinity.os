#ifndef INFINITY_IMAGE_PROMPT_WORKSPACE_H
#define INFINITY_IMAGE_PROMPT_WORKSPACE_H
#include <stddef.h>
#include <stdint.h>

// ------------------------=
// FUNC: image_prompt_workspace_extra
// DESC: Reserves bounded retained conditioning storage for every possible byte-BPE chunk without truncating a prompt or enlarging the short-prompt path.
// ------------------=
static inline size_t image_prompt_workspace_extra(size_t prompt_bytes) {
    if (prompt_bytes > 4096) return SIZE_MAX;
    size_t chunks = (prompt_bytes + 74) / 75;
    // Each additional chunk retains two F32[2048,77] regions, two I32[77]
    // tensors and their headers. Two MiB safely covers their ~1.205 MiB total.
    return chunks > 1 ? (chunks - 1) * (size_t)(2 * 1024 * 1024) : 0;
}
#endif
