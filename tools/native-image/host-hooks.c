/* Isolated host conversion and numerical reference hooks, never a native OS backend. */
#include "engine.h"
#include <stdlib.h>

// ------------------------=
// FUNC: image_abort_callback
// DESC: Leaves host checkpoint conversion independent of native job cancellation state.
// ------------------=
_Bool image_abort_callback(void *context) { (void)context; return 0; }
// ------------------------=
// FUNC: image_phase
// DESC: Keeps host reference and conversion independent of native job lifecycle state.
// ------------------=
void image_phase(unsigned phase, unsigned step) { (void)phase; (void)step; }

