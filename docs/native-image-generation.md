# Native image generation

Typed requests from the desktop AI widget and Command Window share a closed,
session-bound image intent. Hermes classifies meaning and context. Conversation,
questions about image models and source-code changes retain their existing text
or application route. The model cannot provide an executable command, a file
destination, credentials or a replacement prompt as authority.

The router receives a dedicated classification task with the user's request
quoted as data. Its four categories are complete vocabulary tokens, followed
by an end token. Native code retains the original request and bound source
identity; the classifier cannot rewrite either. Ordinary conversation resumes
through Hermes after classification, with its saved conversation restored.

The explicit `image PROMPT` command supplies the same native image operation.
`image status`, `image cancel` and `image open` address only the caller's current
job. SSH must retain its authenticated account and session when using these
commands. Image generation is not a language-model selection: it does not
replace Hermes in the widget's conversation model picker.

## Backend and resources

The backend is ByteDance SDXL-Lightning **4-step**, using the official all-in-one
checkpoint pinned in `tools/image-model.py`. The native conversion quantizes
UNet matrices to Q4_0 and preserves the source precision of CLIP and VAE tensors.
Inference uses Euler with trailing timesteps, four steps and CFG disabled.
Model licenses and source attribution accompany the installed payload.

The image engine owns separate model and eight-GiB work allocations. Optional
image allocation failure must not prevent normal OS boot or change Hermes,
Bonsai, speech models or their arenas. The first six online APs are excluded
from image admission so the existing native speech owner and its maximum helper
cohort remain available. This requires at least eight logical CPUs, including
the UI CPU, on QEMU and ordinary targets. ARM VirtualBox reserves its highest
eligible CPU for the platform timer service, so it requires at least nine
logical CPUs. This is a capacity rule, not a measured latency claim. There is
no host service or GPU dependency.

The UI thread only admits, polls and publishes jobs. Native inference runs on
an independently admitted AP, checks cancellation and a deadline, and retains
its arena until terminal acknowledgement. A cancelled, expired or revoked job
must never publish an image. Native inference time and peak memory must be
measured on the target before making performance claims.

When the eligible CPU is temporarily occupied, the prepared request remains
Queued and retains its original deadline. Polling retries only image-worker
admission; cancellation or expiry can finish a queued job without starting
inference. Existing speech and background-worker scheduling remain unchanged.

Admission diagnostics distinguish an unavailable engine, insufficient CPU
capacity, an existing image job, and an unsuccessful worker lease. They retain
numeric status and ownership receipts without recording prompt or image data.

## Ownership and publication

Requests retain exact owner, session, correlation and input bytes. The service
revalidates the user's AI grant, active session and Personal Space write
capability at admission, polling and publication. The complete RGB result is
encoded as a BMP in the requesting user's local Documents folder
(`/home/<user-home>/documents/`) and committed with its namespace and MIME metadata through
the native atomic download transaction. Only a successful commit is Complete.
Results never overwrite existing files. Opening reuses authorized file preview.

## Boot and installation

Boot ABI 12 appends independent image-resource fields without changing existing
field offsets. FAT-safe P5 shards contain a 4096-byte descriptor followed by the
converted GGUF. The installed loader bounds the descriptor and allocations,
loads the model, and frees both optional allocations on read failure. P0/P1
installer and P3/P4 language-model formats are unchanged.

`tools/image-model.py verify-esp` extracts actual P5 shards, compares their
reassembled bytes with the converted model, and verifies the descriptor and
attribution. This is artifact parity evidence, separate from installed runtime
generation. Kernel compilation, routing tests and a host-generated image alone
do not establish installed-runtime acceptance.

## Current acceptance limits

The December 5 installed ARM run completed the four sampling steps, decoded
and saved a 1024×1024 BMP, and retained identical owned bytes after a disk-only
cold boot. The exported image was entirely black. Image-output acceptance
therefore remains open; lifecycle completion is not usable-image proof.

The quoted-task router improves the verified image, app-edit and browser
examples, but an ambiguous appearance request such as “Make it blue” can still
select an OS theme action. Ambiguous-reference routing and installed classifier
latency remain open. The unaccepted context-preservation experiment is retained
only in validation evidence, outside production source.
