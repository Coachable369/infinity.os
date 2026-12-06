#include "engine.h"
#include "finite-values.h"
#include "stable-diffusion.h"
#include <cstdlib>
#include <cstring>

static float *latent_target;
static size_t latent_capacity;
static uint32_t latent_width, latent_height;
static bool latent_captured;

// ------------------------=
// FUNC: image_capture_latent
// DESC: Copies only validated unscaled final latent values into the caller's private reservation before all generation owners return.
// ------------------=
extern "C" int image_capture_latent(const float *values, size_t bytes, uint32_t width, uint32_t height) {
    size_t expected = static_cast<size_t>(width / 8) * (height / 8) * 4 * sizeof(float);
    if (!latent_target || latent_captured || !values || width != latent_width || height != latent_height
        || bytes != expected || bytes > latent_capacity
        || !image_values_finite(values,bytes/sizeof(float))) return 0;
    image_check();
    std::memcpy(latent_target, values, bytes);
    latent_captured = true;
    return 1;
}

// ------------------------=
// FUNC: progress
// DESC: Reports actual completed Euler steps while keeping VAE tile notifications separate.
// ------------------=
static void progress(int step, int steps, float elapsed, void *) {
    (void)elapsed;
    struct image_snapshot snapshot;
    image_snapshot(&snapshot);
    if (snapshot.stage != IMAGE_DECODING && steps == 4)
        image_phase(IMAGE_DENOISING, step < 0 ? 0u : static_cast<unsigned>(step));
    image_check();
}

// ------------------------=
// FUNC: quiet_log
// DESC: Keeps generated prompts and native model diagnostics out of ambient kernel logs.
// ------------------=
static void quiet_log(enum sd_log_level_t, const char *, void *) { image_check(); }

// ------------------------=
// FUNC: image_generate_latent
// DESC: Executes unchanged SDXL conditioning and four Euler steps, returning copied latent values after all generation owners are destroyed.
// ------------------=
extern "C" int image_generate_latent(const char *prompt, uint64_t seed, uint32_t width, uint32_t height,
                                     float *output, size_t output_size) {
    if (!output || width < 256 || height < 256 || width > 1024 || height > 1024 || width % 64 || height % 64
        || output_size < static_cast<size_t>(width / 8) * (height / 8) * 4 * sizeof(float)) return image_result(IMAGE_SIZE);
    latent_target = output; latent_capacity = output_size;
    latent_width = width; latent_height = height; latent_captured = false;
    sd_set_log_callback(quiet_log, nullptr);
    sd_set_progress_callback(progress, nullptr);
    image_phase(IMAGE_LOADING, 0);
    // The private port exposes this one immutable, verified boot resource only.
    sd_ctx_t *context = new_sd_ctx("/sdxl-lightning.gguf", "", "", "", "", "", "",
        true, true, true, 8, SD_TYPE_Q4_0, CUDA_RNG, DISCRETE, true, true, true);
    if (!context) return image_result(IMAGE_MODEL);
    if (!image_model_kind(context)) { free_sd_ctx(context); return image_result(IMAGE_MODEL); }
    image_check();
    image_phase(IMAGE_ENCODING, 0);
    // The pinned private patch interprets CFG<=1 as positive-only conditioning,
    // matching Diffusers guidance_scale=0 rather than generating the negative branch.
    sd_image_t *images = txt2img(context, prompt, "", -1, 0.0f, width, height,
        EULER, 4, static_cast<int64_t>(seed), 1, nullptr, 0.0f, 0.0f, false, "");
    int result = latent_captured && !images ? IMAGE_OK : IMAGE_ENGINE;
    if (images) { std::free(images[0].data); std::free(images); }
    free_sd_ctx(context);
    latent_target = nullptr; latent_capacity = 0;
    return image_result(result);
}

// ------------------------=
// FUNC: image_decode_latent
// DESC: Rebinds callbacks after private reset and decodes the exact saved latent using the unchanged full VAE and normalization path.
// ------------------=
extern "C" int image_decode_latent(const float *latent, size_t bytes, uint32_t width, uint32_t height,
                                   unsigned char *output, size_t output_size) {
    sd_set_log_callback(quiet_log, nullptr);
    sd_set_progress_callback(progress, nullptr);
    image_phase(IMAGE_DECODING, 4);
    return image_result(image_vae_decode(latent, bytes, width, height, output, output_size));
}
