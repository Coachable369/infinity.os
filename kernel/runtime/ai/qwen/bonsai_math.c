/* Native Bonsai operators. Compile with -O3 -ffp-contract=off, never -ffast-math.
 * ARM builds additionally require -mstrict-align: tensor bytes may be unaligned and float arenas guarantee only 4-byte alignment.
 * All exported entrypoints use pointers/integers; scalar FP returns stay inside this C unit.
 * No allocation, libc math, worker dispatch, or host OS services.
 */
#include <stdint.h>
#include <stddef.h>
#if defined(__aarch64__)
#include <arm_neon.h>
#endif
#define BONSAI_MAX_WIDTH 17408u
#define BONSAI_GATE_SLICE 1024u

// ------------------------=
// FUNC: bonsai_fp_enter
// DESC: Protects a bounded hardware-FP slice from firmware IRQ handlers on the ARM soft-float kernel.
// ------------------=
static inline uint64_t bonsai_fp_enter(void) {
#if defined(__aarch64__) && (!defined(__STDC_HOSTED__) || !__STDC_HOSTED__)
    uint64_t saved, level, control;
    __asm__ volatile("mrs %0, daif\nmsr daifset, #2\nmrs %1, CurrentEL"
                     : "=r"(saved), "=r"(level) :: "memory");
    if (level == 4) {
        __asm__ volatile("mrs %0, cpacr_el1" : "=r"(control));
        control |= 3ull << 20;
        __asm__ volatile("msr cpacr_el1, %0\nisb" :: "r"(control) : "memory");
    } else if (level == 8) {
        __asm__ volatile("mrs %0, cptr_el2" : "=r"(control));
        control &= ~(1ull << 10);
        __asm__ volatile("msr cptr_el2, %0\nisb" :: "r"(control) : "memory");
    }
    return saved;
#else
    return 0;
#endif
}

// ------------------------=
// FUNC: bonsai_fp_leave
// DESC: Restores exactly the caller's interrupt mask after the native slice.
// ------------------=
static inline void bonsai_fp_leave(uint64_t saved) {
#if defined(__aarch64__) && (!defined(__STDC_HOSTED__) || !__STDC_HOSTED__)
    __asm__ volatile("msr daif, %0" :: "r"(saved) : "memory");
#else
    (void)saved;
#endif
}

// ------------------------=
// FUNC: bonsai_bits
// DESC: Reads IEEE float bits without a numeric conversion.
// ------------------=
static inline uint32_t bonsai_bits(float value) {
    union { float f; uint32_t u; } v = { .f = value };
    return v.u;
}

// ------------------------=
// FUNC: bonsai_float
// DESC: Reconstructs an IEEE float from integer bits without a math-library dependency.
// ------------------=
static inline float bonsai_float(uint32_t bits) {
    union { uint32_t u; float f; } v = { .u = bits };
    return v.f;
}

// ------------------------=
// FUNC: bonsai_le32
// DESC: Reads potentially unaligned little-endian weights or sign metadata.
// ------------------=
static inline uint32_t bonsai_le32(const uint8_t *p) {
    return (uint32_t)p[0] | (uint32_t)p[1] << 8 | (uint32_t)p[2] << 16 | (uint32_t)p[3] << 24;
}

// ------------------------=
// FUNC: bonsai_sqrt
// DESC: Uses a hardware square root without an errno/libm call on either native architecture.
// ------------------=
static inline float bonsai_sqrt(float input) {
    float output;
#if defined(__aarch64__)
    __asm__("fsqrt %s0, %s1" : "=w"(output) : "w"(input));
#elif defined(__x86_64__) || defined(__i386__)
    __asm__("sqrtss %1, %0" : "=x"(output) : "x"(input));
#else
#error "Bonsai hardware math requires an ARM64 or x86 native adapter"
#endif
    return output;
}

#if defined(__aarch64__)
// ------------------------=
// FUNC: bonsai_load4
// DESC: Loads four floats through byte-element NEON loads, retaining strict-alignment safety for four-byte arenas.
// ------------------=
static inline float32x4_t bonsai_load4(const float *source) {
    float32x4_t value;
    __asm__("ld1 {%0.16b}, [%1]" : "=w"(value) : "r"(source), "m"(*(const int8_t (*)[16])source));
    return value;
}

// ------------------------=
// FUNC: bonsai_store4
// DESC: Stores four floats without assuming sixteen-byte arena alignment.
// ------------------=
static inline void bonsai_store4(float *target, float32x4_t value) {
    __asm__ volatile("st1 {%0.16b}, [%1]" :: "w"(value), "r"(target) : "memory");
}
#endif

// ------------------------=
// FUNC: bonsai_dot_ordered
// DESC: Rounds products to F32 and accumulates four independent F64 lanes to avoid a serial dependency at every element.
// ------------------=
static inline float bonsai_dot_ordered(const float *a, const float *b, size_t count) {
#if defined(__aarch64__)
    float64x2_t low = vdupq_n_f64(-0.0), high = vdupq_n_f64(-0.0);
    size_t i = 0;
    for (; i + 4 <= count; i += 4) {
        float32x4_t product = vmulq_f32(bonsai_load4(a + i), bonsai_load4(b + i));
        low = vaddq_f64(low, vcvt_f64_f32(vget_low_f32(product)));
        high = vaddq_f64(high, vcvt_f64_f32(vget_high_f32(product)));
    }
    double total = (vgetq_lane_f64(low, 0) + vgetq_lane_f64(low, 1))
                 + (vgetq_lane_f64(high, 0) + vgetq_lane_f64(high, 1));
    for (; i < count; ++i) {
        float product = a[i] * b[i];
        total += (double)product;
    }
    return (float)total;
#else
    double lanes[4] = { -0.0, -0.0, -0.0, -0.0 };
    size_t i = 0;
    for (; i + 4 <= count; i += 4) {
        for (size_t lane = 0; lane < 4; ++lane) {
            float product = a[i + lane] * b[i + lane];
            lanes[lane] += (double)product;
        }
    }
    double total = (lanes[0] + lanes[1]) + (lanes[2] + lanes[3]);
    for (; i < count; ++i) {
        float product = a[i] * b[i];
        total += (double)product;
    }
    return (float)total;
#endif
}

// ------------------------=
// FUNC: infinity_bonsai_dot
// DESC: Evaluates one bounded F32/F64 dot through a pointer-only public ABI.
// ------------------=
void infinity_bonsai_dot(const float *a, const float *b, size_t count, float *output) {
    uint64_t saved = bonsai_fp_enter();
    *output = bonsai_dot_ordered(a, b, count);
    bonsai_fp_leave(saved);
}

// ------------------------=
// FUNC: infinity_bonsai_delta_rows
// DESC: Writes at most eight transposed GDN state rows with F32 products and bounded F64 sums, leaving committed state untouched.
// ------------------=
void infinity_bonsai_delta_rows(const float *restrict old, float *restrict next,
    const float *restrict q, const float *restrict k, const float *restrict v,
    float *restrict output, const float *restrict decay, const float *restrict beta,
    size_t width, size_t first, int zero) {
    uint64_t saved = bonsai_fp_enter();
    float scale = 1.0f / bonsai_sqrt((float)width);
    size_t end = first + 8 < width ? first + 8 : width;
    size_t j = first;
#if defined(__aarch64__)
    /* Pair independent rows to reuse the key/query loads while preserving each sum lane. */
    if (width % 4 == 0) {
        float32x4_t decay4 = vdupq_n_f32(*decay);
        for (; j + 1 < end; j += 2) {
            float *row0 = next + j * width, *row1 = row0 + width;
            const float *old0 = old + j * width, *old1 = old0 + width;
            float64x2_t low0 = vdupq_n_f64(-0.0), high0 = vdupq_n_f64(-0.0);
            float64x2_t low1 = vdupq_n_f64(-0.0), high1 = vdupq_n_f64(-0.0);
            for (size_t i = 0; i < width; i += 4) {
                float32x4_t key = bonsai_load4(k + i);
                float32x4_t state0 = zero ? vdupq_n_f32(0.0f) : vmulq_f32(bonsai_load4(old0 + i), decay4);
                float32x4_t state1 = zero ? vdupq_n_f32(0.0f) : vmulq_f32(bonsai_load4(old1 + i), decay4);
                bonsai_store4(row0 + i, state0); bonsai_store4(row1 + i, state1);
                float32x4_t product0 = vmulq_f32(state0, key), product1 = vmulq_f32(state1, key);
                low0 = vaddq_f64(low0, vcvt_f64_f32(vget_low_f32(product0)));
                high0 = vaddq_f64(high0, vcvt_f64_f32(vget_high_f32(product0)));
                low1 = vaddq_f64(low1, vcvt_f64_f32(vget_low_f32(product1)));
                high1 = vaddq_f64(high1, vcvt_f64_f32(vget_high_f32(product1)));
            }
            double sum0 = (vgetq_lane_f64(low0, 0) + vgetq_lane_f64(low0, 1))
                        + (vgetq_lane_f64(high0, 0) + vgetq_lane_f64(high0, 1));
            double sum1 = (vgetq_lane_f64(low1, 0) + vgetq_lane_f64(low1, 1))
                        + (vgetq_lane_f64(high1, 0) + vgetq_lane_f64(high1, 1));
            float32x4_t delta0 = vdupq_n_f32((v[j] - (float)sum0) * *beta);
            float32x4_t delta1 = vdupq_n_f32((v[j + 1] - (float)sum1) * *beta);
            low0 = high0 = low1 = high1 = vdupq_n_f64(-0.0);
            for (size_t i = 0; i < width; i += 4) {
                float32x4_t key = bonsai_load4(k + i), query = bonsai_load4(q + i);
                float32x4_t state0 = vaddq_f32(bonsai_load4(row0 + i), vmulq_f32(delta0, key));
                float32x4_t state1 = vaddq_f32(bonsai_load4(row1 + i), vmulq_f32(delta1, key));
                bonsai_store4(row0 + i, state0); bonsai_store4(row1 + i, state1);
                float32x4_t product0 = vmulq_f32(state0, query), product1 = vmulq_f32(state1, query);
                low0 = vaddq_f64(low0, vcvt_f64_f32(vget_low_f32(product0)));
                high0 = vaddq_f64(high0, vcvt_f64_f32(vget_high_f32(product0)));
                low1 = vaddq_f64(low1, vcvt_f64_f32(vget_low_f32(product1)));
                high1 = vaddq_f64(high1, vcvt_f64_f32(vget_high_f32(product1)));
            }
            sum0 = (vgetq_lane_f64(low0, 0) + vgetq_lane_f64(low0, 1))
                 + (vgetq_lane_f64(high0, 0) + vgetq_lane_f64(high0, 1));
            sum1 = (vgetq_lane_f64(low1, 0) + vgetq_lane_f64(low1, 1))
                 + (vgetq_lane_f64(high1, 0) + vgetq_lane_f64(high1, 1));
            output[j] = (float)sum0 * scale;
            output[j + 1] = (float)sum1 * scale;
        }
    }
#endif
    for (; j < end; ++j) {
        float *row = next + j * width;
#if defined(__aarch64__)
        float32x4_t decay4 = vdupq_n_f32(*decay);
        float64x2_t low = vdupq_n_f64(-0.0), high = vdupq_n_f64(-0.0);
        size_t i = 0;
        for (; i + 4 <= width; i += 4) {
            float32x4_t state = zero ? vdupq_n_f32(0.0f) : vmulq_f32(bonsai_load4(old + j * width + i), decay4);
            bonsai_store4(row + i, state);
            float32x4_t product = vmulq_f32(state, bonsai_load4(k + i));
            low = vaddq_f64(low, vcvt_f64_f32(vget_low_f32(product)));
            high = vaddq_f64(high, vcvt_f64_f32(vget_high_f32(product)));
        }
        double prediction_sum = (vgetq_lane_f64(low, 0) + vgetq_lane_f64(low, 1))
                              + (vgetq_lane_f64(high, 0) + vgetq_lane_f64(high, 1));
        for (; i < width; ++i) {
            row[i] = zero ? 0.0f : old[j * width + i] * *decay;
            float product = row[i] * k[i];
            prediction_sum += (double)product;
        }
        float delta = (v[j] - (float)prediction_sum) * *beta;
        float32x4_t delta4 = vdupq_n_f32(delta);
        low = high = vdupq_n_f64(-0.0);
        i = 0;
        for (; i + 4 <= width; i += 4) {
            float32x4_t product = vmulq_f32(delta4, bonsai_load4(k + i));
            float32x4_t state = vaddq_f32(bonsai_load4(row + i), product);
            bonsai_store4(row + i, state);
            float32x4_t weighted = vmulq_f32(state, bonsai_load4(q + i));
            low = vaddq_f64(low, vcvt_f64_f32(vget_low_f32(weighted)));
            high = vaddq_f64(high, vcvt_f64_f32(vget_high_f32(weighted)));
        }
        double output_sum = (vgetq_lane_f64(low, 0) + vgetq_lane_f64(low, 1))
                          + (vgetq_lane_f64(high, 0) + vgetq_lane_f64(high, 1));
        for (; i < width; ++i) {
            float product = delta * k[i];
            row[i] += product;
            float weighted = row[i] * q[i];
            output_sum += (double)weighted;
        }
        output[j] = (float)output_sum * scale;
#else
        double prediction_lanes[4] = { -0.0, -0.0, -0.0, -0.0 };
        size_t i = 0;
        for (; i + 4 <= width; i += 4) {
            for (size_t lane = 0; lane < 4; ++lane) {
                size_t n = i + lane;
                float state = zero ? 0.0f : old[j * width + n] * *decay;
                row[n] = state;
                float product = state * k[n];
                prediction_lanes[lane] += (double)product;
            }
        }
        double prediction_sum = (prediction_lanes[0] + prediction_lanes[1])
                              + (prediction_lanes[2] + prediction_lanes[3]);
        for (; i < width; ++i) {
            row[i] = zero ? 0.0f : old[j * width + i] * *decay;
            float product = row[i] * k[i];
            prediction_sum += (double)product;
        }
        float delta = (v[j] - (float)prediction_sum) * *beta;
        double output_lanes[4] = { -0.0, -0.0, -0.0, -0.0 };
        i = 0;
        for (; i + 4 <= width; i += 4) {
            for (size_t lane = 0; lane < 4; ++lane) {
                size_t n = i + lane;
                float product = delta * k[n];
                float state = row[n] + product;
                row[n] = state;
                float weighted = state * q[n];
                output_lanes[lane] += (double)weighted;
            }
        }
        double output_sum = (output_lanes[0] + output_lanes[1])
                          + (output_lanes[2] + output_lanes[3]);
        for (; i < width; ++i) {
            float product = delta * k[i];
            row[i] += product;
            float weighted = row[i] * q[i];
            output_sum += (double)weighted;
        }
        output[j] = (float)output_sum * scale;
#endif
    }
    bonsai_fp_leave(saved);
}

// ------------------------=
// FUNC: infinity_bonsai_norm
// DESC: Implements learned RMS or epsilon-clamped L2 with ordered F64 squared sums; input/output may alias.
// ------------------=
void infinity_bonsai_norm(const float *input, float *output, const uint8_t *weights,
    size_t count, int l2) {
    uint64_t saved = bonsai_fp_enter();
    double sum = -0.0;
    for (size_t i = 0; i < count; ++i) {
        float product = input[i] * input[i];
        sum += (double)product;
    }
    float scale;
    if (l2) {
        float root = bonsai_sqrt((float)sum);
        scale = 1.0f / (root < 1e-6f ? 1e-6f : root);
    } else {
        float mean = (float)(sum / (double)count);
        scale = 1.0f / bonsai_sqrt(mean + 1e-6f);
    }
    for (size_t i = 0; i < count; ++i) {
        float value = input[i] * scale;
        output[i] = l2 ? value : value * bonsai_float(bonsai_le32(weights + i * 4));
    }
    bonsai_fp_leave(saved);
}

// ------------------------=
// FUNC: bonsai_hadamard_body
// DESC: Executes exactly the scalar 1024-lane butterfly and normalization order within each independent block.
// ------------------=
static inline void bonsai_hadamard_body(float *values, size_t count) {
    for (size_t offset = 0; offset < count; offset += 1024) {
        float *block = values + offset;
        for (size_t stride = 1; stride < 1024; stride *= 2) {
            for (size_t base = 0; base < 1024; base += stride * 2) {
                for (size_t j = 0; j < stride; ++j) {
                    float a = block[base + j], b = block[base + j + stride];
                    block[base + j] = a + b;
                    block[base + j + stride] = a - b;
                }
            }
        }
        for (size_t i = 0; i < 1024; ++i) block[i] *= 1.0f / 32.0f;
    }
}

// ------------------------=
// FUNC: infinity_bonsai_hadamard
// DESC: Applies the bounded normalized Sylvester transform without exposing floats in the entrypoint ABI.
// ------------------=
void infinity_bonsai_hadamard(float *values, size_t count) {
    uint64_t saved = bonsai_fp_enter();
    bonsai_hadamard_body(values, count);
    bonsai_fp_leave(saved);
}

// ------------------------=
// FUNC: infinity_bonsai_transform
// DESC: Applies forward sign/group permutations or inverse embedding signs around the same native Hadamard.
// ------------------=
void infinity_bonsai_transform(const float *input, float *output, const uint8_t *signs,
    size_t count, int grouped, int inverse) {
    uint64_t saved = bonsai_fp_enter();
    for (size_t i = 0; i < count; ++i) {
        size_t head = i / 128;
        size_t source = grouped ? ((head % 3) * 16 + head / 3) * 128 + i % 128 : i;
        float value = input[source];
        output[i] = inverse ? value : value * (float)(int32_t)bonsai_le32(signs + i * 4);
    }
    bonsai_hadamard_body(output, count);
    if (inverse) {
        for (size_t i = 0; i < count; ++i)
            output[i] *= (float)(int32_t)bonsai_le32(signs + i * 4);
    }
    bonsai_fp_leave(saved);
}

// ------------------------=
// FUNC: infinity_bonsai_q8_prepare
// DESC: Prepares at most four Q8_K blocks with signed-max scaling and exact ties-to-even integer packing.
// ------------------=
int infinity_bonsai_q8_prepare(const float *input, uint8_t *packed, float *scales,
    size_t width, size_t first, size_t end) {
    uint64_t saved = bonsai_fp_enter();
    int status = 0;
    if (width == 0 || width > BONSAI_MAX_WIDTH || width % 256 || first > end ||
        end > width / 256 || end - first > 4) goto done;
    for (size_t block = first; block < end; ++block) {
        const float *x = input + block * 256;
        uint32_t maximum_bits = 0;
        float maximum = 0.0f;
        for (size_t i = 0; i < 256; ++i) {
            uint32_t bits = bonsai_bits(x[i]) & 0x7fffffffu;
            if (bits >= 0x7f800000u) goto done;
            if (bits > maximum_bits) { maximum_bits = bits; maximum = x[i]; }
        }
        if (!maximum_bits) {
            scales[block] = 0.0f;
            for (size_t i = 0; i < 256; ++i) packed[block * 256 + i] = 0;
            continue;
        }
        float inverse = -127.0f / maximum;
        if ((bonsai_bits(inverse) & 0x7fffffffu) >= 0x7f800000u) goto done;
        scales[block] = 1.0f / inverse;
        for (size_t i = 0; i < 256; ++i) {
            float scaled = inverse * x[i];
            float rounded = scaled + 12582912.0f;
            int q = (int)(bonsai_bits(rounded) & 0x007fffffu) - 0x00400000;
            if (q > 127) q = 127;
            if (q < -128) goto done;
            packed[block * 256 + i] = (uint8_t)(int8_t)q;
        }
    }
    status = 1;
 done:
    bonsai_fp_leave(saved);
    return status;
}

// ------------------------=
// FUNC: infinity_attention_softmax
// DESC: Reuses the existing unmodified native exp evaluator; its F32 sum is deliberately unused here.
// ------------------=
extern void infinity_attention_softmax(float *scores, const float *maximum, size_t count, float *sum);

// ------------------------=
// FUNC: infinity_bonsai_scores
// DESC: Computes at most 32 strided 256-lane key dots and updates the existing head maximum without resetting it.
// ------------------=
int infinity_bonsai_scores(const float *query, const float *keys, size_t stride,
    size_t count, float *scores, float *maximum) {
    uint64_t saved = bonsai_fp_enter();
    int status = 1;
    for (size_t t = 0; t < count; ++t) {
        float score = bonsai_dot_ordered(query, keys + t * stride, 256) * (1.0f / 16.0f);
        if ((bonsai_bits(score) & 0x7fffffffu) >= 0x7f800000u) { status = 0; break; }
        scores[t] = score;
        if (score > *maximum) *maximum = score;
    }
    bonsai_fp_leave(saved);
    return status;
}

// ------------------------=
// FUNC: infinity_bonsai_softmax
// DESC: Reuses native exponential evaluation then preserves Bonsai's ordered F64 sum and F32 reciprocal normalization.
// ------------------=
void infinity_bonsai_softmax(float *scores, size_t count, const float *maximum) {
    uint64_t saved = bonsai_fp_enter();
    float ignored_sum;
    infinity_attention_softmax(scores, maximum, count, &ignored_sum);
    double sum = 0.0;
    for (size_t i = 0; i < count; ++i) sum += (double)scores[i];
    float inverse = 1.0f / (float)sum;
    for (size_t i = 0; i < count; ++i) scores[i] *= inverse;
    bonsai_fp_leave(saved);
}

// ------------------------=
// FUNC: infinity_bonsai_values
// DESC: Accumulates at most 32 time positions into an existing 256-lane head, preserving separate F32 multiply/add rounding.
// ------------------=
void infinity_bonsai_values(const float *values, const float *scores, size_t stride,
    size_t count, float *output) {
    uint64_t saved = bonsai_fp_enter();
    for (size_t t = 0; t < count; ++t) {
#if defined(__aarch64__)
        float32x4_t score = vdupq_n_f32(scores[t]);
        for (size_t i = 0; i < 256; i += 4) {
            float32x4_t product = vmulq_f32(score, bonsai_load4(values + t * stride + i));
            bonsai_store4(output + i, vaddq_f32(bonsai_load4(output + i), product));
        }
#else
        for (size_t i = 0; i < 256; ++i) {
            float product = scores[t] * values[t * stride + i];
            output[i] += product;
        }
#endif
    }
    bonsai_fp_leave(saved);
}

// ------------------------=
// FUNC: infinity_bonsai_gate
// DESC: Reuses native exp while preserving Bonsai's reciprocal, SiLU, and final product rounding order.
// ------------------=
void infinity_bonsai_gate(const float *gate, const float *up, float *output, size_t count, int silu) {
    uint64_t saved = bonsai_fp_enter();
    float exponents[BONSAI_GATE_SLICE];
    float maximum = 0.0f, ignored_sum;
    for (size_t i = 0; i < count; ++i) exponents[i] = -gate[i];
    infinity_attention_softmax(exponents, &maximum, count, &ignored_sum);
    for (size_t i = 0; i < count; ++i) {
        float reciprocal = 1.0f / (1.0f + exponents[i]);
        float value = silu ? gate[i] * reciprocal : reciprocal;
        output[i] = value * up[i];
    }
    bonsai_fp_leave(saved);
}

// ------------------------=
// FUNC: infinity_bonsai_convolution
// DESC: Advances at most 128 causal convolution channels and applies native SiLU without soft-float scalar operations.
// ------------------=
void infinity_bonsai_convolution(const float *old, float *next, const float *input,
    float *output, const uint8_t *weights, size_t first, size_t count, int zero) {
    uint64_t saved = bonsai_fp_enter();
    float exponents[128], maximum = 0.0f, ignored_sum;
    for (size_t n = 0; n < count; ++n) {
        size_t c = first + n, at = c * 3;
        float p0 = zero ? 0.0f : old[at];
        float p1 = zero ? 0.0f : old[at + 1];
        float p2 = zero ? 0.0f : old[at + 2];
        float sum = 0.0f;
        sum += p0 * bonsai_float(bonsai_le32(weights + (c * 4) * 4));
        sum += p1 * bonsai_float(bonsai_le32(weights + (c * 4 + 1) * 4));
        sum += p2 * bonsai_float(bonsai_le32(weights + (c * 4 + 2) * 4));
        sum += input[c] * bonsai_float(bonsai_le32(weights + (c * 4 + 3) * 4));
        output[c] = sum; exponents[n] = -sum;
        next[at] = p1; next[at + 1] = p2; next[at + 2] = input[c];
    }
    infinity_attention_softmax(exponents, &maximum, count, &ignored_sum);
    for (size_t n = 0; n < count; ++n) {
        float reciprocal = 1.0f / (1.0f + exponents[n]);
        output[first + n] *= reciprocal;
    }
    bonsai_fp_leave(saved);
}

// ------------------------=
// FUNC: bonsai_half
// DESC: Decodes PQ2 half scales locally for the portable hardware-FP packed-dot baseline.
// ------------------=
static inline float bonsai_half(const uint8_t *p) {
    uint16_t h = (uint16_t)p[0] | (uint16_t)p[1] << 8;
    uint32_t sign = (uint32_t)(h & 32768u) << 16;
    uint32_t exponent = (h >> 10) & 31u, fraction = h & 1023u;
    if (!exponent) {
        float value = (float)fraction * (1.0f / 16777216.0f);
        return sign ? -value : value;
    }
    return bonsai_float(sign | (exponent == 31 ? 0x7f800000u : (exponent + 112) << 23) | fraction << 13);
}

// ------------------------=
// FUNC: infinity_bonsai_pq2_q8_portable
// DESC: Executes the same integer dot and ordered block-scale accumulation with native C floats on x86.
// ------------------=
void infinity_bonsai_pq2_q8_portable(const uint8_t *data, const int8_t *input, const float *scales,
    float *output, size_t width, size_t rows) {
    uint64_t saved = bonsai_fp_enter();
    size_t blocks = width / 128;
    for (size_t row = 0; row < rows; ++row) {
        float total = 0.0f;
        for (size_t block = 0; block < blocks; ++block) {
            const uint8_t *w = data + (row * blocks + block) * 34;
            int sum = 0;
            for (size_t i = 0; i < 128; ++i)
                sum += ((int)((w[2 + i / 4] >> (2 * (i % 4))) & 3u) - 1) * (int)input[block * 128 + i];
            float scale = bonsai_half(w) * scales[block / 2];
            total += scale * (float)sum;
        }
        output[row] = total;
    }
    bonsai_fp_leave(saved);
}

// ------------------------=
// FUNC: infinity_bonsai_residual
// DESC: Adds a bounded residual vector using hardware F32 and the original rounding order.
// ------------------=
void infinity_bonsai_residual(float *restrict target, const float *restrict source, size_t count) {
    uint64_t saved = bonsai_fp_enter();
    for (size_t i = 0; i < count; ++i) target[i] += source[i];
    bonsai_fp_leave(saved);
}

// ------------------------=
// FUNC: infinity_bonsai_bf16_rows
// DESC: Fuses BF16 reads with ordered F32-product/F64-lane dot products for at most eight gate rows.
// ------------------=
void infinity_bonsai_bf16_rows(const uint8_t *restrict weights, const float *restrict input, float *restrict output,
    size_t width, size_t count) {
    uint64_t saved = bonsai_fp_enter();
    for (size_t row = 0; row < count; ++row) {
        const uint8_t *bytes = weights + row * width * 2;
#if defined(__aarch64__)
        float64x2_t low = vdupq_n_f64(-0.0), high = vdupq_n_f64(-0.0);
        size_t i = 0;
        for (; i + 4 <= width; i += 4) {
            uint8x8_t raw;
            __asm__("ld1 {%0.8b}, [%1]" : "=w"(raw) : "r"(bytes + i * 2) : "memory");
            uint32x4_t bits = vshlq_n_u32(vmovl_u16(vreinterpret_u16_u8(raw)), 16);
            float32x4_t product = vmulq_f32(vreinterpretq_f32_u32(bits), bonsai_load4(input + i));
            low = vaddq_f64(low, vcvt_f64_f32(vget_low_f32(product)));
            high = vaddq_f64(high, vcvt_f64_f32(vget_high_f32(product)));
        }
        double sum = (vgetq_lane_f64(low, 0) + vgetq_lane_f64(low, 1))
                   + (vgetq_lane_f64(high, 0) + vgetq_lane_f64(high, 1));
#else
        double lanes[4] = { -0.0, -0.0, -0.0, -0.0 };
        size_t i = 0;
        for (; i + 4 <= width; i += 4) {
            for (size_t lane = 0; lane < 4; ++lane) {
                size_t n = i + lane;
                uint32_t bits = (uint32_t)bytes[n * 2] << 16 | (uint32_t)bytes[n * 2 + 1] << 24;
                float product = bonsai_float(bits) * input[n];
                lanes[lane] += (double)product;
            }
        }
        double sum = (lanes[0] + lanes[1]) + (lanes[2] + lanes[3]);
#endif
        for (; i < width; ++i) {
            uint32_t bits = (uint32_t)bytes[i * 2] << 16 | (uint32_t)bytes[i * 2 + 1] << 24;
            float product = bonsai_float(bits) * input[i];
            sum += (double)product;
        }
        output[row] = (float)sum;
    }
    bonsai_fp_leave(saved);
}

// ------------------------=
// FUNC: infinity_bonsai_q8_planar
// DESC: Converts each bounded 256-byte Q8 block into contiguous four-lane planes once before worker publication.
// ------------------=
void infinity_bonsai_q8_planar(uint8_t *packed, size_t first, size_t end) {
    uint64_t saved = bonsai_fp_enter();
    uint8_t temporary[128];
    for (size_t block = first * 2; block < end * 2; ++block) {
        uint8_t *bytes = packed + block * 128;
        for (size_t plane = 0; plane < 4; ++plane)
            for (size_t lane = 0; lane < 32; ++lane) temporary[plane * 32 + lane] = bytes[lane * 4 + plane];
        for (size_t lane = 0; lane < 128; ++lane) bytes[lane] = temporary[lane];
    }
    bonsai_fp_leave(saved);
}

#if defined(__aarch64__)
// ------------------------=
// FUNC: bonsai_batch_load
// DESC: Reads a contiguous activation plane through a byte-element load, preserving strict-alignment safety.
// ------------------=
static inline int8x16_t bonsai_batch_load(const int8_t *source) {
    int8x16_t value;
    __asm__("ld1 {%0.16b}, [%1]" : "=w"(value) : "r"(source), "m"(*(const int8_t (*)[16])source));
    return value;
}

// ------------------------=
// FUNC: bonsai_batch_half
// DESC: Decodes a byte-aligned half scale with the same hardware conversion as the production single-token packed kernel.
// ------------------=
static inline float bonsai_batch_half(const uint8_t *source) {
    uint32_t bits = (uint32_t)source[0] | (uint32_t)source[1] << 8;
    float value;
    __asm__("fmov %s0, %w1\nfcvt %s0, %h0" : "=&w"(value) : "r"(bits));
    return value;
}

// ------------------------=
// FUNC: bonsai_batch_dotprod
// DESC: Reuses each unpacked weight plane across three independent token sums with exact integer dot products and ordered F32 block accumulation.
// ------------------=
__attribute__((target("dotprod")))
static void bonsai_batch_dotprod(const uint8_t *data, const float *packed,
    float *output, size_t width, size_t rows) {
    size_t scales = width / 256, activation_stride = scales + width / 4;
    const int8_t *input[3]; const float *scale[3];
    for (size_t token = 0; token < 3; ++token) {
        scale[token] = packed + token * activation_stride;
        input[token] = (const int8_t *)(scale[token] + scales);
    }
    uint8x16_t mask = vdupq_n_u8(3), one = vdupq_n_u8(1);
    for (size_t row = 0; row < rows; ++row) {
        float total[3] = {0, 0, 0};
        for (size_t block = 0; block < width / 128; ++block) {
            const uint8_t *weights = data + (row * width / 128 + block) * 34;
            int32x4_t sums[3] = {vdupq_n_s32(0), vdupq_n_s32(0), vdupq_n_s32(0)};
            for (size_t half = 0; half < 2; ++half) {
                uint8x16_t bits = vreinterpretq_u8_s8(bonsai_batch_load((const int8_t *)(weights + 2 + half * 16)));
                int8x16_t plane0 = vreinterpretq_s8_u8(vsubq_u8(vandq_u8(bits, mask), one));
                int8x16_t plane1 = vreinterpretq_s8_u8(vsubq_u8(vandq_u8(vshrq_n_u8(bits, 2), mask), one));
                int8x16_t plane2 = vreinterpretq_s8_u8(vsubq_u8(vandq_u8(vshrq_n_u8(bits, 4), mask), one));
                int8x16_t plane3 = vreinterpretq_s8_u8(vsubq_u8(vshrq_n_u8(bits, 6), one));
                for (size_t token = 0; token < 3; ++token) {
                    const int8_t *x = input[token] + block * 128 + half * 16;
                    sums[token] = vdotq_s32(sums[token], plane0, bonsai_batch_load(x));
                    sums[token] = vdotq_s32(sums[token], plane1, bonsai_batch_load(x + 32));
                    sums[token] = vdotq_s32(sums[token], plane2, bonsai_batch_load(x + 64));
                    sums[token] = vdotq_s32(sums[token], plane3, bonsai_batch_load(x + 96));
                }
            }
            float weight_scale = bonsai_batch_half(weights);
            for (size_t token = 0; token < 3; ++token) {
                float factor = weight_scale * scale[token][block / 2];
                total[token] += factor * (float)vaddvq_s32(sums[token]);
            }
        }
        for (size_t token = 0; token < 3; ++token) output[row * 3 + token] = total[token];
    }
}
#endif

// ------------------------=
// FUNC: infinity_bonsai_pq2_q8_batch3
// DESC: Runs bounded three-token prefill on available native arithmetic while retaining the same fallback semantics and interrupt ownership.
// ------------------=
void infinity_bonsai_pq2_q8_batch3(const uint8_t *data, const float *packed,
    float *output, size_t width, size_t rows, size_t dot_product) {
    uint64_t saved = bonsai_fp_enter();
#if defined(__aarch64__)
    if (dot_product) { bonsai_batch_dotprod(data, packed, output, width, rows); bonsai_fp_leave(saved); return; }
#else
    (void)dot_product;
#endif
    size_t scales = width / 256, activation_stride = scales + width / 4;
    const int8_t *input[3]; const float *scale[3];
    for (size_t token = 0; token < 3; ++token) {
        scale[token] = packed + token * activation_stride;
        input[token] = (const int8_t *)(scale[token] + scales);
    }
    for (size_t row = 0; row < rows; ++row) {
        float total[3] = {0, 0, 0};
        for (size_t block = 0; block < width / 128; ++block) {
            const uint8_t *weights = data + (row * width / 128 + block) * 34;
            int sum[3] = {0, 0, 0};
            for (size_t lane = 0; lane < 128; ++lane) {
                int coefficient = ((weights[2 + lane / 4] >> (2 * (lane % 4))) & 3) - 1;
                for (size_t token = 0; token < 3; ++token) sum[token] += coefficient * input[token][block * 128 + (lane % 4) * 32 + lane / 4];
            }
            float weight_scale = bonsai_half(weights);
            for (size_t token = 0; token < 3; ++token) total[token] += (weight_scale * scale[token][block / 2]) * (float)sum[token];
        }
        for (size_t token = 0; token < 3; ++token) output[row * 3 + token] = total[token];
    }
    bonsai_fp_leave(saved);
}

// ------------------------=
// FUNC: infinity_bonsai_q8_planar_sums
// DESC: Prepares bounded activation planes and exact integer sums once per matrix instead of rearranging them for every weight row.
// ------------------=
void infinity_bonsai_q8_planar_sums(uint8_t *packed, int32_t *sums, size_t first, size_t end) {
    uint64_t saved = bonsai_fp_enter();
    for (size_t block = first * 2; block < end * 2; ++block) {
        int32_t sum = 0;
        for (size_t lane = 0; lane < 128; ++lane) sum += (int8_t)packed[block * 128 + lane];
        sums[block] = sum;
    }
    infinity_bonsai_q8_planar(packed, first, end);
    bonsai_fp_leave(saved);
}

#if defined(__aarch64__)
// ------------------------=
// FUNC: bonsai_planar_dotprod
// DESC: Shares planar activation loads over four rows and subtracts the precomputed coefficient bias after exact integer accumulation.
// ------------------=
__attribute__((target("dotprod")))
static void bonsai_planar_dotprod(const uint8_t *data, const int8_t *input,
    const float *scales, const int32_t *bias, float *output, size_t width, size_t rows) {
    const size_t blocks = width / 128;
    const uint8x16_t mask = vdupq_n_u8(3);
    for (size_t first = 0; first < rows; first += 4) {
        size_t count = rows - first < 4 ? rows - first : 4;
        const uint8_t *row[4];
        for (size_t r = 0; r < 4; ++r) row[r] = data + (first + (r < count ? r : 0)) * blocks * 34;
        float32x4_t total = vdupq_n_f32(0.0f);
        for (size_t block = 0; block < blocks; ++block) {
            int32x4_t sum[4] = {vdupq_n_s32(0),vdupq_n_s32(0),vdupq_n_s32(0),vdupq_n_s32(0)};
            for (size_t half = 0; half < 2; ++half) {
                const int8_t *x = input + block * 128 + half * 16;
                int8x16_t a0 = bonsai_batch_load(x), a1 = bonsai_batch_load(x + 32);
                int8x16_t a2 = bonsai_batch_load(x + 64), a3 = bonsai_batch_load(x + 96);
                for (size_t r = 0; r < 4; ++r) {
                    uint8x16_t bits = vreinterpretq_u8_s8(bonsai_batch_load((const int8_t *)(row[r] + block * 34 + 2 + half * 16)));
                    sum[r] = vdotq_s32(sum[r], vreinterpretq_s8_u8(vandq_u8(bits, mask)), a0);
                    sum[r] = vdotq_s32(sum[r], vreinterpretq_s8_u8(vandq_u8(vshrq_n_u8(bits, 2), mask)), a1);
                    sum[r] = vdotq_s32(sum[r], vreinterpretq_s8_u8(vandq_u8(vshrq_n_u8(bits, 4), mask)), a2);
                    sum[r] = vdotq_s32(sum[r], vreinterpretq_s8_u8(vshrq_n_u8(bits, 6)), a3);
                }
            }
            // Reduce the four independent rows into four lanes and accumulate in block order.
            int32x4_t pairs01 = vpaddq_s32(sum[0], sum[1]);
            int32x4_t pairs23 = vpaddq_s32(sum[2], sum[3]);
            int32x4_t integers = vsubq_s32(vpaddq_s32(pairs01, pairs23), vdupq_n_s32(bias[block]));
            uint16_t scale_bits[4];
            for (size_t r = 0; r < 4; ++r) {
                const uint8_t *w = row[r] + block * 34;
                scale_bits[r] = (uint16_t)w[0] | ((uint16_t)w[1] << 8);
            }
            float32x4_t weights = vcvt_f32_f16(vreinterpret_f16_u16(vld1_u16(scale_bits)));
            float32x4_t factors = vmulq_n_f32(weights, scales[block / 2]);
            total = vaddq_f32(total, vmulq_f32(factors, vcvtq_f32_s32(integers)));
        }
        if (count == 4) {
            bonsai_store4(output + first, total);
        } else {
            float tail[4];
            vst1q_f32(tail, total);
            for (size_t r = 0; r < count; ++r) output[first + r] = tail[r];
        }
    }
}
#endif

// ------------------------=
// FUNC: infinity_bonsai_pq2_planar_rows
// DESC: Evaluates bounded prepared rows through the optional ARM dot adapter or exact portable fallback, preserving interrupt ownership.
// ------------------=
void infinity_bonsai_pq2_planar_rows(const uint8_t *data, const int8_t *input,
    const float *scales, const int32_t *bias, float *output, size_t width, size_t rows, size_t dot) {
    uint64_t saved = bonsai_fp_enter();
#if defined(__aarch64__)
    if (dot) { bonsai_planar_dotprod(data,input,scales,bias,output,width,rows); bonsai_fp_leave(saved); return; }
#else
    (void)dot;
#endif
    size_t blocks = width / 128;
    for (size_t row = 0; row < rows; ++row) {
        float total = 0;
        for (size_t block = 0; block < blocks; ++block) {
            const uint8_t *w = data + (row * blocks + block) * 34;
            int32_t sum = -bias[block];
            for (size_t lane = 0; lane < 128; ++lane)
                sum += ((w[2 + lane / 4] >> (2 * (lane % 4))) & 3)
                     * (int32_t)input[block * 128 + (lane % 4) * 32 + lane / 4];
            total += (bonsai_half(w) * scales[block / 2]) * (float)sum;
        }
        output[row] = total;
    }
    bonsai_fp_leave(saved);
}

// ------------------------=
// FUNC: infinity_bonsai_finite
// DESC: Rejects every NaN/infinity by integer bit pattern in a bounded SIMD slice, preserving all finite values and exact IRQ ownership.
// ------------------=
int infinity_bonsai_finite(const float *values,size_t count) {
    if(count>16384) return 0;
    uint64_t saved=bonsai_fp_enter();size_t i=0;uint32_t maximum=0;
#if defined(__aarch64__)
    uint32x4_t a=vdupq_n_u32(0),b=a,c=a,d=a,mask=vdupq_n_u32(0x7fffffff);
    for(;i+16<=count;i+=16) {
        a=vmaxq_u32(a,vandq_u32(vreinterpretq_u32_f32(bonsai_load4(values+i)),mask));
        b=vmaxq_u32(b,vandq_u32(vreinterpretq_u32_f32(bonsai_load4(values+i+4)),mask));
        c=vmaxq_u32(c,vandq_u32(vreinterpretq_u32_f32(bonsai_load4(values+i+8)),mask));
        d=vmaxq_u32(d,vandq_u32(vreinterpretq_u32_f32(bonsai_load4(values+i+12)),mask));
    }
    maximum=vmaxvq_u32(vmaxq_u32(vmaxq_u32(a,b),vmaxq_u32(c,d)));
#endif
    for(;i<count;++i) {uint32_t bits=bonsai_bits(values[i])&0x7fffffff;if(bits>maximum)maximum=bits;}
    bonsai_fp_leave(saved);return maximum<0x7f800000;
}
