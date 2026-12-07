# Local image generation — reuse specification

Reuse the existing AI galaxy widget and assistant transcript card, Sapphire
Primary/Secondary compact buttons, native Inter labels, and the authorized
[file preview](file-preview.md). No new artwork, image background, icon family,
outer border, window frame, voice control, or widget geometry is introduced.

A bounded result card sits at the bottom of the authored transcript viewport,
above the unchanged composer. Its title identifies SDXL-Lightning while the
existing conversation model picker remains unchanged. It uses the established
12px content inset, reduced to the kit's 8px inset at compact heights,
24px title row, 20px body line rhythm, 8px action gap and 32px button height.
Progress states describe actual native loading, prompt encoding, four sampling
steps, pixel decoding and durable saving. Only sampling reports a step count;
no elapsed-time percentage implies model progress. Cancellation explicitly
waits for worker acknowledgement. Failures retain actionable, typed guidance.
Processor-capacity guidance states the platform-specific minimum: eight logical
CPUs on QEMU and ordinary targets, nine on ARM VirtualBox. The compact card
retains that distinction and directs the user to add CPUs and restart.

The active card offers Cancel and Dismiss. Dismiss hides the card without
cancelling work. Background nodes keep a single phase-updated entry in the
conversation rather than covering it with an active card. A committed image
automatically uses the authored transcript viewport for its result card. The
existing title and a one-line Documents receipt sit above an aspect-fit image;
Open image and Dismiss remain anchored below it. All image pixels stay inside
the transcript and leave the model picker, composer and voice controls intact.
The completed card uses the existing compact 8px inset, 24px title, 20px receipt,
8px gaps and 32px action buttons. Its image shrinks with the available height,
preserves aspect ratio and never crops or stretches the generated result.
Below 200 logical pixels of transcript height, the completion card reflows to
two columns: the image occupies the left content region, and the same 32px Open
and Dismiss buttons stack on the right with an 8px gap. Its 24px top row keeps
the SDXL-Lightning title and a short Saved indicator; the full Documents receipt
remains in the node's conversation entry. This avoids reducing a completed image
to a sliver on compact displays. Labels and controls retain their native scale.

PNG and BMP decode once after durable storage ownership/object/version checks,
outside the paint loop, into a maximum 512px RGBA thumbnail. Source dimensions
are bounded to 1024px. The private cache belongs to the exact owner, session,
object and version; scratch bytes erase after decode and cached pixels erase on
result replacement or logout. Dismissing preserves the same owned result for
reopening. Invalid/changed files show a recoverable preview failure, never the
previous image. Open image uses
the existing session-owned read-only preview and rechecks file ownership.
Terminal notices remain in the assistant timeline. Ctrl+I focuses the image
actions; Tab then moves between them, Enter activates,
and Escape dismisses when an image action is focused. The existing composer
and audio-control Tab order and Stop behavior remain unchanged.
Focus/hover/pressed states reuse shared UIKit surfaces. Reduced motion introduces
no animation in this card.

`image PROMPT`, `image status`, `image cancel`, and `image open` use the same
owned job as a semantically admitted AI widget request. Command Window receives
actual completion and the saved Documents path. A remote command uses its own
full session identity and never opens or replaces the desktop preview. An
ordinary question about images remains conversational model work.

Acceptance remains separate: typed lifecycle/authorization/atomic-save tests;
production card and preview screenshots at actual widget geometry; real native
model generation; installer payload parity; installed-runtime interaction.
A synthetic RGB fixture may verify bitmap encoding and preview pixels, but
must never be reported as evidence that the model generated an image.
