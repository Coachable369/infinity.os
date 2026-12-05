# Generate an image

Ask the AI widget for an image in ordinary language, for example:

> Create a watercolor of a quiet harbor at sunrise.

Hermes interprets your request. Image requests use SDXL-Lightning 4-step;
ordinary conversation and questions continue through Hermes.

In the Command Window:

```
image A blue and white galaxy above a mountain lake
image status
image cancel
image open
```

The same image commands are available to your authenticated SSH session with
your account's permissions. The image job reports its current stage and four
denoising steps. CPU generation can take time; cancellation remains available.

Completed images are saved in your local Documents folder in Personal Space. Use Open
image in the widget or `image open` to view the saved result. The completion
message includes its path.

The widget's image card has its own Cancel button. Ctrl+I focuses its image
actions; Tab moves between them, Enter activates, and Escape dismisses the card.
Dismiss leaves a running job active. Existing voice and chat Stop controls keep
their current behavior; use the image card or `image cancel` to cancel an image.

The image model needs its installed payload, sufficient free image memory and
at least eight logical CPUs on QEMU and ordinary targets, or nine on ARM
VirtualBox. Increase the VM's CPU allocation and restart if it reports
insufficient processors. If image generation is unavailable, the command
reports why; ordinary AI conversation remains available. Only one image job
runs at a time. Existing-image editing is not supported by this backend.
