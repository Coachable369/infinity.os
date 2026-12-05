#define IMAGE_NATIVE 1
#include "block-types.hpp"
#include "model-stream.hpp"
#include "ggml_extend.hpp"
#include <cassert>
#include <cmath>
#include <cstdint>
#include <vector>

// ------------------------=
// FUNC: image_fail
// DESC: Preserves typed failure observation in this isolated numerical fixture.
// ------------------=
extern "C" void image_fail(int error) { throw static_cast<uint32_t>(error); }

// ------------------------=
// FUNC: image_assert
// DESC: Fails the fixture if production attention rejects a valid tested shape or mask.
// ------------------=
extern "C" void image_assert(const char *, unsigned) { image_fail(IMAGE_ENGINE); }

// ------------------------=
// FUNC: compare
// DESC: Compares the real pinned CPU attention output with independent double-precision scaled-dot-product softmax.
// ------------------=
static void compare(ggml_type type, int queries, int keys, bool causal) {
    constexpr int width = 8;
    ggml_init_params parameters = {4 * 1024 * 1024, nullptr, false};
    ggml_context *context = ggml_init(parameters);
    assert(context);
    ggml_tensor *q = ggml_new_tensor_3d(context, type, width, queries, 1);
    ggml_tensor *k = ggml_new_tensor_3d(context, type, width, keys, 1);
    ggml_tensor *v = ggml_new_tensor_3d(context, type, keys, width, 1);
    for (int i = 0; i < width * queries; ++i) ggml_set_f32_1d(q, i, ((i * 11 + 3) % 23 - 11) / 9.0f);
    for (int i = 0; i < width * keys; ++i) {
        ggml_set_f32_1d(k, i, ((i * 7 + 5) % 19 - 9) / 8.0f);
        ggml_set_f32_1d(v, i, ((i * 13 + 2) % 29 - 14) / 11.0f);
    }
    ggml_tensor *result = ggml_nn_attention(context, q, k, v, causal);
    assert(result && result->type == GGML_TYPE_F32 && result->ne[0] == width && result->ne[1] == queries);
    ggml_cgraph *graph = ggml_new_graph(context);
    ggml_build_forward_expand(graph, result);
    assert(ggml_graph_compute_with_ctx(context, graph, 1) == GGML_STATUS_SUCCESS);
    for (int row = 0; row < queries; ++row) {
        const int included = causal ? keys - queries + row + 1 : keys;
        std::vector<double> scores(included);
        double maximum = -INFINITY;
        for (int key = 0; key < included; ++key) {
            double dot = 0;
            for (int feature = 0; feature < width; ++feature)
                dot += double(ggml_get_f32_1d(q, row * width + feature)) * ggml_get_f32_1d(k, key * width + feature);
            scores[key] = dot / std::sqrt(double(width));
            maximum = std::max(maximum, scores[key]);
        }
        double sum = 0;
        for (double &score : scores) { score = std::exp(score - maximum); sum += score; }
        for (int feature = 0; feature < width; ++feature) {
            double reference = 0;
            for (int key = 0; key < included; ++key)
                reference += scores[key] / sum * ggml_get_f32_1d(v, feature * keys + key);
            const double actual = ggml_get_f32_1d(result, row * width + feature);
            assert(std::isfinite(actual));
            assert(std::abs(actual - reference) < (type == GGML_TYPE_F16 ? 0.002 : 0.00002));
        }
    }
    ggml_free(context);
}

// ------------------------=
// FUNC: main
// DESC: Covers SDXL unequal cross-attention and CLIP causal attention at both native forward precisions.
// ------------------=
int main() {
    for (ggml_type type : {GGML_TYPE_F32, GGML_TYPE_F16}) {
        compare(type, 5, 3, false);
        compare(type, 3, 3, true);
        compare(type, 3, 3, false);
        compare(type, 2, 5, true);
    }
    return 0;
}
