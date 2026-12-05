/* Native Bonsai operators. Compile with -O3 -ffp-contract=off, never -ffast-math.
 * ARM builds additionally require -mstrict-align: tensor bytes may be unaligned and float arenas guarantee only 4-byte alignment.
 * All exported entrypoints use pointers/integers; scalar FP returns stay inside this C unit.
 * No allocation, libc math, worker dispatch, or host OS services.
 */
#include <stdint.h>
#include <stddef.h>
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

// ------------------------=
// FUNC: bonsai_dot_ordered
// DESC: Rounds products to F32 and accumulates four independent F64 lanes to avoid a serial dependency at every element.
// ------------------=
static inline float bonsai_dot_ordered(const float *a, const float *b, size_t count) {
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
void infinity_bonsai_delta_rows(const float *old, float *next, const float *q, const float *k,
    const float *v, float *output, const float *decay, const float *beta,
    size_t width, size_t first, int zero) {
    uint64_t saved = bonsai_fp_enter();
    float scale = 1.0f / bonsai_sqrt((float)width);
    size_t end = first + 8 < width ? first + 8 : width;
    for (size_t j = first; j < end; ++j) {
        float *row = next + j * width;
        for (size_t i = 0; i < width; ++i)
            row[i] = zero ? 0.0f : old[j * width + i] * *decay;
        float prediction = bonsai_dot_ordered(row, k, width);
        float delta = (v[j] - prediction) * *beta;
        for (size_t i = 0; i < width; ++i) {
            float product = delta * k[i];
            row[i] += product;
        }
        output[j] = bonsai_dot_ordered(row, q, width) * scale;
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
        for (size_t i = 0; i < 256; ++i) {
            float product = scores[t] * values[t * stride + i];
            output[i] += product;
        }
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
