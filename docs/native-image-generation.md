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
commands. The widget also exposes an SDXL-Lightning image specialist selection.
It retains Hermes for conversation; explicit image requests work with every
widget selection, including Local Intent. Leading creation requests such as
"Create an image", "Could you generate a picture", "Draw", "Paint" and "Sketch"
take the same authorized image path without waiting for classification. Negated
requests, questions about generation and requests for image-editor software do
not use this shortcut. Ambiguous requests retain semantic routing.

## Backend and resources

The backend is ByteDance SDXL-Lightning **4-step**, using the official all-in-one
checkpoint pinned in `tools/image-model.py`. The native conversion quantizes
UNet matrices to Q4_0 and preserves the source precision of CLIP. It embeds the
FP16-safe SDXL VAE from `madebyollin/sdxl-vae-fp16-fix`, revision
`207b116dae70ace3637169f1ddd2434b91b3a8cd`, SHA-256
`235745af8d86bf4a4c1b5b4f529868b37019a10f7c0b2e79ad0abca3a22bc6e1`.
The corrected VAE replaces the original decoder inside the same local GGUF;
there is no runtime download or external inference service. Conversion receipts
bind both source checkpoints and the quantization policy. To migrate an older
cache explicitly, use `./build-kit run python3 tools/image-model.py reconvert`.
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
encoded as a PNG by default (or explicit BMP) in the requesting user's local Documents folder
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

The follow-up isolated the fault to the original decoder: a finite 1024px
denoiser latent produced 3,145,728 nonfinite decoded values with that VAE. The
corrected, bundled VAE produced zero nonfinite values and a coherent lighthouse
watercolor from the exact same latent. Native latent capture and RGB conversion
now reject nonfinite tensors rather than publishing black pixels as success.
The host's eight-thread corrected decode took 48.610 seconds, comparable to the
original decoder. This is a correctness fix, not a demonstrated image speedup.
At that checkpoint the production image engine used one independent worker.
The December 6 image-only joining adapter now uses up to eight eligible CPUs while
excluding the six existing service APs; installed image latency remains open. Host reference tools are
diagnostic executables and are never linked into or required by InfinityOS.

The production freestanding ARM decoder also decoded that saved latent into a
coherent 1024px image, reached Ready at 580.993 seconds, used 7,130,521,600 bytes
of its arena, and passed latent scrubbing and release assertions. This standalone
QEMU/HVF result validates the native decoder, not a full native denoiser run or
an installed desktop session. Evidence is linked in the
[specialist improvements report](ai-specialist-improvements-2026-12-05.md).

The quoted-task router improves the verified image, app-edit and browser
examples, but an ambiguous appearance request such as “Make it blue” can still
select an OS theme action. Ambiguous-reference routing and installed classifier
latency remain open. The unaccepted context-preservation experiment is retained
only in validation evidence, outside production source.

## Interactive output size (December 6, 2026)

Desktop image agents and Console image commands default to 1024x1024, the model's native generation size. The user selected this quality default after 512x512 output failed to preserve the requested subject. For a faster 512x512 draft, say “Create an image of a cat riding a horse at 512x512” or run `image --size 512 a cat riding a horse`. `--size 1024` and “at full resolution” explicitly select the default. Both sizes use the same local SDXL four-step engine and save to Documents; 1024x1024 requires more time and working memory. Direct ImageKit/service requests keep their explicitly supplied dimensions. Resolution improves the available generation detail; it does not guarantee every subject or relationship for every seed.

## Output formats (December 6, 2026)

PNG is the default for new widget, worker-agent and Console images. Use `image --format bmp PROMPT` or end an image request with `as BMP` to select BMP. Explicit `--format png` / `as PNG` is also supported, and format and size options can be combined. Existing images are unchanged. JPEG/WebP export is not implemented.

The allocation-free PNG writer emits 8-bit RGB with standard stored DEFLATE blocks, Adler-32 and PNG chunk CRCs. It preserves every generated pixel and adds no compressor dependency or inference step. This initial implementation favors bounded CPU cost and interoperability, not file-size compression; PNG files are roughly the same size as BMP. The same native store transaction owns publication, correct extension/MIME metadata, failure handling and Documents location on both architectures.
