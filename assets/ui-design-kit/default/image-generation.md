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
cancelling work. A committed image offers Open image and Dismiss; opening uses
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
