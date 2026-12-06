/* Image-private matrix tiles. Each result keeps the original GGML dot order. */
#if (defined(IMAGE_NATIVE) || defined(IMAGE_MATMUL_TEST)) && !defined(IMAGE_MATMUL_BASELINE)
#ifdef IMAGE_MATMUL_TEST
static bool image_matmul_tiles_enabled = true;
#endif

// ------------------------=
// FUNC: image_vec_dot_f16_four
// DESC: Reuses one activation load across four independent F16 rows without changing products, accumulators or reduction order.
// ------------------=
static void image_vec_dot_f16_four(int n, size_t stride, float *restrict result,
                                  const char *restrict rows, const ggml_fp16_t *restrict input) {
#if defined(GGML_SIMD)
    GGML_F16_VEC sums[4][GGML_F16_ARR] = {{GGML_F16_VEC_ZERO}};
    const int end = n & ~(GGML_F16_STEP - 1);
    for (int i = 0; i < end; i += GGML_F16_STEP) {
        for (int lane = 0; lane < GGML_F16_ARR; ++lane) {
            const GGML_F16_VEC activation = GGML_F16_VEC_LOAD(input + i + lane * GGML_F16_EPR, lane);
            for (int row = 0; row < 4; ++row) {
                const ggml_fp16_t *weight = (const ggml_fp16_t *)(rows + row * stride);
                const GGML_F16_VEC values = GGML_F16_VEC_LOAD(weight + i + lane * GGML_F16_EPR, lane);
                sums[row][lane] = GGML_F16_VEC_FMA(sums[row][lane], values, activation);
            }
        }
    }
    for (int row = 0; row < 4; ++row) {
        ggml_float sum = 0;
        GGML_F16_VEC_REDUCE(sum, sums[row]);
        const ggml_fp16_t *weight = (const ggml_fp16_t *)(rows + row * stride);
        for (int i = end; i < n; ++i)
            sum += (ggml_float)(GGML_FP16_TO_FP32(weight[i]) * GGML_FP16_TO_FP32(input[i]));
        result[row] = sum;
    }
#else
    for (int row = 0; row < 4; ++row)
        ggml_vec_dot_f16(n, result + row, 0, (ggml_fp16_t *)(rows + row * stride), 0,
                         (ggml_fp16_t *)input, 0, 1);
#endif
}

// ------------------------=
// FUNC: image_vec_dot_f32_four
// DESC: Reuses one activation load across four independent F32 rows with the original per-output SIMD sum and scalar tail.
// ------------------=
static void image_vec_dot_f32_four(int n, size_t stride, float *restrict result,
                                  const char *restrict rows, const float *restrict input) {
#if defined(GGML_SIMD)
    GGML_F32_VEC sums[4][GGML_F32_ARR] = {{GGML_F32_VEC_ZERO}};
    const int end = n & ~(GGML_F32_STEP - 1);
    for (int i = 0; i < end; i += GGML_F32_STEP) {
        for (int lane = 0; lane < GGML_F32_ARR; ++lane) {
            const GGML_F32_VEC activation = GGML_F32_VEC_LOAD(input + i + lane * GGML_F32_EPR);
            for (int row = 0; row < 4; ++row) {
                const float *weight = (const float *)(rows + row * stride);
                const GGML_F32_VEC values = GGML_F32_VEC_LOAD(weight + i + lane * GGML_F32_EPR);
                sums[row][lane] = GGML_F32_VEC_FMA(sums[row][lane], values, activation);
            }
        }
    }
    for (int row = 0; row < 4; ++row) {
        float sum = 0;
        GGML_F32_VEC_REDUCE(sum, sums[row]);
        const float *weight = (const float *)(rows + row * stride);
        for (int i = end; i < n; ++i) sum += weight[i] * input[i];
        result[row] = sum;
    }
#else
    for (int row = 0; row < 4; ++row)
        ggml_vec_dot_f32(n, result + row, 0, (const float *)(rows + row * stride), 0, input, 0, 1);
#endif
}
#endif
