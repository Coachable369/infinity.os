#define IMAGE_MATMUL_TEST 1
#include "ggml.c"

// ------------------------=
// FUNC: fill_tensor
// DESC: Fills complete backing tensors with deterministic finite inputs including values that expose rounding differences.
// ------------------=
static void fill_tensor(struct ggml_tensor *tensor, unsigned seed) {
    for (int64_t i = 0; i < ggml_nelements(tensor); ++i)
        ggml_set_f32_1d(tensor, (int)i, (float)((int)((i * 31 + seed) % 257) - 128) / 37.0f);
}

// ------------------------=
// FUNC: execute
// DESC: Runs the real graph with either original single-row dots or shared-load four-row dots using identical work storage.
// ------------------=
static int64_t execute(struct ggml_cgraph *graph, struct ggml_cplan *plan, int mode) {
    image_matmul_tiles_enabled = mode != 0;
    image_matmul_fhm_enabled = mode == 2;
    int64_t start = ggml_time_us();
    assert(ggml_graph_compute(graph, plan) == GGML_STATUS_SUCCESS);
    return ggml_time_us() - start;
}

// ------------------------=
// FUNC: compare_graph
// DESC: Proves bit-identical full matrix outputs for conversion, tails, padded strides, batch broadcasting and different worker counts.
// ------------------=
static void compare_graph(enum ggml_type type, int width, int rows, int columns, int padding, int threads, bool timing) {
    struct ggml_init_params init = {64 * 1024 * 1024, NULL, false};
    struct ggml_context *context = ggml_init(init);
    assert(context);
    const int batches = timing ? 1 : 2;
    struct ggml_tensor *weights_storage = ggml_new_tensor_3d(context, type, width + padding, rows, batches);
    struct ggml_tensor *inputs_storage = ggml_new_tensor_3d(context, GGML_TYPE_F32, width + padding, columns, batches * 2);
    fill_tensor(weights_storage, 17); fill_tensor(inputs_storage, 43);
    struct ggml_tensor *weights = ggml_view_3d(context, weights_storage, width, rows, batches,
        weights_storage->nb[1], weights_storage->nb[2], 0);
    struct ggml_tensor *inputs = ggml_view_3d(context, inputs_storage, width, columns, batches * 2,
        inputs_storage->nb[1], inputs_storage->nb[2], 0);
    struct ggml_tensor *output = ggml_mul_mat(context, weights, inputs);
    struct ggml_cgraph *graph = ggml_new_graph(context);
    ggml_build_forward_expand(graph, output);
    struct ggml_cplan plan = ggml_graph_plan(graph, threads);
    plan.work_data = malloc(plan.work_size);
    assert(!plan.work_size || plan.work_data);
    const size_t bytes = ggml_nbytes(output);
    void *reference = malloc(bytes);
    assert(reference);
    execute(graph, &plan, false);
    memcpy(reference, output->data, bytes);
    memset(output->data, 0xa5, bytes);
    execute(graph, &plan, true);
    assert(memcmp(reference, output->data, bytes) == 0);
    execute(graph, &plan, 2);
    assert(memcmp(reference, output->data, bytes) == 0);
    if (timing) {
        int64_t original[5], tiled[5], fhm[5];
        for (unsigned round = 0; round < 5; ++round) {
            if (round & 1) {
                tiled[round] = execute(graph, &plan, true);
                original[round] = execute(graph, &plan, false);
            } else {
                original[round] = execute(graph, &plan, false);
                tiled[round] = execute(graph, &plan, true);
            }
            assert(memcmp(reference, output->data, bytes) == 0);
            fhm[round] = execute(graph, &plan, 2);
            assert(memcmp(reference, output->data, bytes) == 0);
        }
        printf("{\"type\":%d,\"width\":%d,\"rows\":%d,\"columns\":%d,\"threads\":%d,\"original_us\":[", type,width,rows,columns,threads);
        for(unsigned i=0;i<5;++i) printf("%s%lld",i?",":"",(long long)original[i]);
        printf("],\"tiled_us\":[");
        for(unsigned i=0;i<5;++i) printf("%s%lld",i?",":"",(long long)tiled[i]);
        printf("],\"fhm_us\":[");
        for(unsigned i=0;i<5;++i) printf("%s%lld",i?",":"",(long long)fhm[i]);
        printf("]}\n");
    }
    free(reference); free(plan.work_data); ggml_free(context);
}

// ------------------------=
// FUNC: compare_half_edges
// DESC: Verifies widening dots preserve subnormal, signed zero, mixed sign, finite extrema and tail arithmetic.
// ------------------=
static void compare_half_edges(void) {
#if defined(__aarch64__) && !defined(__ARM_FEATURE_FP16_VECTOR_ARITHMETIC)
    const uint16_t values[] = {0,0x8000,1,0x8001,0x3ff,0x83ff,0x400,0x8400,0x3c00,0xbc00,0x7bff,0xfbff};
    ggml_fp16_t weights[4][129], input[129];
    for (int i=0;i<129;++i) {
        input[i]=values[i%12];
        for(int r=0;r<4;++r)weights[r][i]=values[(i*7+r)%12];
    }
    for(int n=1;n<=129;++n) {
        float expected[4],actual[4];
        image_matmul_fhm_enabled=false;
        image_vec_dot_f16_four(n,sizeof(weights[0]),expected,(const char *)weights,input);
        image_matmul_fhm_enabled=true;
        image_vec_dot_f16_four(n,sizeof(weights[0]),actual,(const char *)weights,input);
        assert(memcmp(expected,actual,sizeof(actual))==0);
    }
#endif
}

// ------------------------=
// FUNC: main
// DESC: Covers real SDXL convolution dimensions plus odd widths, row tails and strided batches before measuring matched matrix work.
// ------------------=
int main(void) {
    compare_half_edges();
    const int widths[] = {1, 15, 16, 31, 32, 63, 64, 127, 128, 576};
    const int rows[] = {3, 4, 7, 16, 19};
    for (unsigned type = 0; type < 2; ++type)
        for (unsigned width = 0; width < sizeof(widths) / sizeof(widths[0]); ++width)
            for (unsigned row = 0; row < sizeof(rows) / sizeof(rows[0]); ++row)
                for (int threads = 1; threads <= 4; threads *= 4)
                    compare_graph(type ? GGML_TYPE_F16 : GGML_TYPE_F32, widths[width], rows[row], 5,
                        row & 1 ? 3 : 0, threads, false);
    for (unsigned type = 0; type < 2; ++type)
        compare_graph(type ? GGML_TYPE_F16 : GGML_TYPE_F32, 576, 128, 512, 0, 1, true);
    return 0;
}
