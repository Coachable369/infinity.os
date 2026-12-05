/* Host converter only: it never executes image generation or masquerades as a native backend. */
#include "engine.h"
#include <stdlib.h>

// ------------------------=
// FUNC: image_abort_callback
// DESC: Leaves host checkpoint conversion independent of native job cancellation state.
// ------------------=
_Bool image_abort_callback(void *context) { (void)context; return 0; }
// ------------------------=
// FUNC: image_phase
// DESC: Provides the unused generation hook when linking the checkpoint converter only.
// ------------------=
void image_phase(unsigned phase, unsigned step) { (void)phase; (void)step; }

