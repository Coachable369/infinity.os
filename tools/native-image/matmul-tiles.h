/* Image-private matrix tiles. Each result keeps the original GGML dot order. */
#if (defined(IMAGE_NATIVE) || defined(IMAGE_MATMUL_TEST)) && !defined(IMAGE_MATMUL_BASELINE)
#ifdef IMAGE_MATMUL_TEST
static bool image_matmul_tiles_enabled = true;
static bool image_matmul_fhm_enabled = true;
#endif

#if defined(__aarch64__) && !defined(__ARM_FEATURE_FP16_VECTOR_ARITHMETIC)
#if defined(__APPLE__) && !defined(IMAGE_NATIVE)
#include <sys/types.h>
#include <sys/sysctl.h>
#endif
// ------------------------=
// FUNC: image_has_fhm
// DESC: Admits optional widening half products only on a CPU advertising the instruction, retaining portable fallback.
// ------------------=
static bool image_has_fhm(void) {
#ifdef IMAGE_MATMUL_TEST
    if (!image_matmul_fhm_enabled) return false;
#endif
    static int cached=0;
    int known=__atomic_load_n(&cached,__ATOMIC_RELAXED);
    if(known)return known==2;
    bool supported=false;
#ifdef IMAGE_NATIVE
    uint64_t features;
    __asm__("mrs %0, ID_AA64ISAR0_EL1" : "=r"(features));
    supported=((features >> 48) & 15) == 1;
#elif defined(__APPLE__)
    int available=0;size_t bytes=sizeof(available);
    supported=sysctlbyname("hw.optional.arm.FEAT_FHM",&available,&bytes,NULL,0)==0 && available;
#endif
    __atomic_store_n(&cached,supported?2:1,__ATOMIC_RELAXED);return supported;
}
// ------------------------=
// FUNC: image_vec_dot_f16_fhm_four
// DESC: Uses widening half multiply-add with the same four F32 accumulators and reduction order as the existing conversion path.
// ------------------=
__attribute__((target("fp16fml")))
static void image_vec_dot_f16_fhm_four(int n,size_t stride,float *restrict result,
                                     const char *restrict rows,const ggml_fp16_t *restrict input) {
    float32x4_t sums[4][4]={0};
    const int end=n&~15;
    for(int i=0;i<end;i+=16) {
        float16x8_t a=vld1q_f16((const __fp16 *)(input+i));
        float16x8_t b=vld1q_f16((const __fp16 *)(input+i+8));
        for(int r=0;r<4;++r) {
            const __fp16 *w=(const __fp16 *)(rows+r*stride)+i;
            float16x8_t x=vld1q_f16(w),y=vld1q_f16(w+8);
            sums[r][0]=vfmlalq_low_f16(sums[r][0],x,a);
            sums[r][1]=vfmlalq_high_f16(sums[r][1],x,a);
            sums[r][2]=vfmlalq_low_f16(sums[r][2],y,b);
            sums[r][3]=vfmlalq_high_f16(sums[r][3],y,b);
        }
    }
    for(int r=0;r<4;++r) {
        ggml_float sum=0;
        GGML_F16_VEC_REDUCE(sum,sums[r]);
        const ggml_fp16_t *w=(const ggml_fp16_t *)(rows+r*stride);
        for(int i=end;i<n;++i)sum+=(ggml_float)(GGML_FP16_TO_FP32(w[i])*GGML_FP16_TO_FP32(input[i]));
        result[r]=sum;
    }
}
#endif

// ------------------------=
// FUNC: image_vec_dot_f16_four
// DESC: Reuses one activation load across four independent F16 rows without changing products, accumulators or reduction order.
// ------------------=
static void image_vec_dot_f16_four(int n, size_t stride, float *restrict result,
                                  const char *restrict rows, const ggml_fp16_t *restrict input) {
#if defined(__aarch64__) && !defined(__ARM_FEATURE_FP16_VECTOR_ARITHMETIC)
    if(image_has_fhm()) {image_vec_dot_f16_fhm_four(n,stride,result,rows,input);return;}
#endif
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
