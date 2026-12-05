/* Included only by the private engine after its unchanged SDXL implementation. */
#include "finite-values.h"

struct ImageVaePhase : StableDiffusionGGML {
    // ------------------------=
    // FUNC: ImageVaePhase
    // DESC: Owns only the production full VAE and selects the existing untiled XL normalization path.
    // ------------------=
    ImageVaePhase() {
        n_threads = 1;
        version = VERSION_XL;
        scale_factor = 0.13025f;
        vae_decode_only = true;
        vae_tiling = false;
        backend = ggml_backend_cpu_init();
        vae_backend = backend;
        if (!backend) image_fail(IMAGE_MEMORY);
        first_stage_model = std::make_shared<AutoEncoderKL>(backend, GGML_TYPE_F32, true);
    }

    // ------------------------=
    // FUNC: ~ImageVaePhase
    // DESC: Destroys VAE buffers before the base owner destroys their CPU backend.
    // ------------------=
    ~ImageVaePhase() { first_stage_model.reset(); }
};

// ------------------------=
// FUNC: image_vae_decode
// DESC: Loads only required unchanged VAE weights and reuses the existing full-frame XL decode, normalization and RGB conversion.
// ------------------=
extern "C" int image_vae_decode(const float *latent, size_t latent_bytes, uint32_t width, uint32_t height,
                                unsigned char *output, size_t output_bytes) {
    if (!latent || !output || width < 256 || height < 256 || width > 1024 || height > 1024
        || width % 64 || height % 64 || output_bytes != static_cast<size_t>(width) * height * 3
        || latent_bytes != static_cast<size_t>(width / 8) * (height / 8) * 4 * sizeof(float)) return IMAGE_SIZE;
    ImageVaePhase owner;
    if (!owner.first_stage_model->alloc_params_buffer()) return IMAGE_MEMORY;
    {
        ModelLoader loader;
        if (!loader.init_from_file("/sdxl-lightning.gguf") || loader.get_sd_version() != VERSION_XL) return IMAGE_MODEL;
        std::map<std::string, ggml_tensor *> required;
        owner.first_stage_model->get_param_tensors(required, "first_stage_model");
        if (!loader.load_tensors(required, owner.backend)) return IMAGE_MODEL;
    }
    // Destroy loader metadata and conversion buffers before the large contiguous graph reservation.
    image_check();
    ggml_init_params params = {10 * 1024 * 1024 + static_cast<size_t>(width) * height * 3 * sizeof(float), nullptr, false};
    std::unique_ptr<ggml_context, decltype(&ggml_free)> work(ggml_init(params), &ggml_free);
    if (!work) return IMAGE_MEMORY;
    ggml_tensor *input = ggml_new_tensor_4d(work.get(), GGML_TYPE_F32, width / 8, height / 8, 4, 1);
    if (!input || !ggml_is_contiguous(input) || ggml_nbytes(input) != latent_bytes) return IMAGE_ENGINE;
    std::memcpy(input->data, latent, latent_bytes);
    ggml_tensor *decoded = owner.decode_first_stage(work.get(), input);
    if (!decoded || decoded->type != GGML_TYPE_F32 || decoded->ne[0] != width || decoded->ne[1] != height
        || decoded->ne[2] != 3 || decoded->ne[3] != 1) return IMAGE_ENGINE;
    if (!image_values_finite(static_cast<const float *>(decoded->data),ggml_nelements(decoded))) return IMAGE_ENGINE;
    unsigned char *pixels = sd_tensor_to_image(decoded);
    if (!pixels) return IMAGE_MEMORY;
    image_check();
    std::memcpy(output, pixels, output_bytes);
    free(pixels);
    return IMAGE_OK;
}
