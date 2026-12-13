#include <stdint.h>
#include <stddef.h>
#if defined(__aarch64__) && !defined(QWEN_SCALAR)
#include <arm_neon.h>
#endif
#define QWEN_MAX_WIDTH 18944
#ifndef QWEN_SCALAR
// ------------------------=
// FUNC: attention_fp_enter
// DESC: Protects each bounded hardware-FP call from firmware IRQ handlers in the soft-float kernel.
// ------------------=
static uint64_t attention_fp_enter(void) {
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
// FUNC: attention_fp_leave
// DESC: Restores the caller's interrupt mask after a bounded native attention operation.
// ------------------=
static void attention_fp_leave(uint64_t saved) {
#if defined(__aarch64__) && (!defined(__STDC_HOSTED__) || !__STDC_HOSTED__)
    __asm__ volatile("msr daif, %0" :: "r"(saved) : "memory");
#else
    (void)saved;
#endif
}
/* expf reduction derived from libm 0.2.16 / FreeBSD e_expf.c.
 * Copyright (C) 1993 Sun Microsystems, Inc. All rights reserved.
 * Developed at SunPro, a Sun Microsystems, Inc. business.
 * Permission to use, copy, modify, and distribute this software is freely
 * granted, provided that this notice is preserved.
 */
// ------------------------=
// FUNC: native_expf
// DESC: Evaluates the same bounded float exponential polynomial using hardware FP, without a soft-float ABI crossing.
// ------------------=
static float native_expf(float x) {
    union { float f; uint32_t u; } bits = {.f=x};
    uint32_t hx = bits.u & 0x7fffffffu;
    int sign = bits.u >> 31;
    if (hx >= 0x42aeac50u) {
        if (hx > 0x7f800000u) return x;
        if (hx >= 0x42b17218u && !sign) return x * 0x1p127f;
        if (sign && hx >= 0x42cff1b5u) return 0.0f;
    }
    int k;
    float hi, lo;
    if (hx > 0x3eb17218u) {
        k = hx > 0x3f851592u ? (int)(1.4426950216f * x + (sign ? -0.5f : 0.5f)) : 1 - sign - sign;
        hi = x - (float)k * 6.9314575195e-1f;
        lo = (float)k * 1.4286067653e-6f;
        x = hi - lo;
    } else if (hx > 0x39000000u) {
        k = 0; hi = x; lo = 0.0f;
    } else return 1.0f + x;
    float xx = x * x;
    float c = x - xx * (1.6666625440e-1f + xx * -2.7667332906e-3f);
    float y = 1.0f + (x * c / (2.0f - c) - lo + hi);
    if (k == 0) return y;
    if (k > 127) { y *= 0x1p127f; k -= 127; }
    if (k < -126) { y *= 0x1p-102f; k += 102; }
    union { uint32_t u; float f; } scale = {.u=(uint32_t)(127 + k) << 23};
    return y * scale.f;
}
// ------------------------=
// FUNC: infinity_swiglu
// DESC: Computes one bounded gated activation vector on native FP with the existing multiply/divide order.
// ------------------=
void infinity_swiglu(float *gate, const float *up, size_t count) {
    uint64_t saved = attention_fp_enter();
    for (size_t i = 0; i < count; ++i)
        gate[i] = up[i] * gate[i] / (1.0f + native_expf(-gate[i]));
    attention_fp_leave(saved);
}
// ------------------------=
// FUNC: infinity_transformer_residual
// DESC: Adds one bounded residual vector with unchanged binary32 rounding through a pointer-only ABI.
// ------------------=
void infinity_transformer_residual(float *values, const float *residual, size_t count) {
    uint64_t saved = attention_fp_enter();
    for (size_t i = 0; i < count; ++i) values[i] += residual[i];
    attention_fp_leave(saved);
}
// ------------------------=
// FUNC: transformer_sqrt
// DESC: Evaluates the correctly rounded hardware square root without requiring a hosted errno implementation.
// ------------------=
static float transformer_sqrt(float value) {
    float result;
#if defined(__aarch64__)
    __asm__("fsqrt %s0, %s1" : "=w"(result) : "w"(value));
#elif defined(__x86_64__) || defined(__i386__)
    __asm__("sqrtss %1, %0" : "=x"(result) : "x"(value));
#else
#error "Native transformer math requires an ARM or x86 adapter"
#endif
    return result;
}
// ------------------------=
// FUNC: infinity_transformer_rms
// DESC: Applies the existing serial RMS reduction and weight multiplication order using hardware FP.
// ------------------=
void infinity_transformer_rms(const float *input, float *weights_output,
                              size_t count, const float *epsilon) {
    uint64_t saved = attention_fp_enter();
    float sum = -0.0f;
    for (size_t i = 0; i < count; ++i) sum += input[i] * input[i];
    float scale = 1.0f / transformer_sqrt(sum / (float)count + *epsilon);
    for (size_t i = 0; i < count; ++i) weights_output[i] *= input[i] * scale;
    attention_fp_leave(saved);
}
// ------------------------=
// FUNC: infinity_transformer_rope
// DESC: Rotates adjacent Q/K pairs using the original separate products and per-position angle table.
// ------------------=
void infinity_transformer_rope(float *values, size_t count, const float *rotary) {
    uint64_t saved = attention_fp_enter();
    for (size_t head = 0; head < count; head += 128) {
        for (size_t i = 0; i < 64; ++i) {
            float a = values[head + 2*i], b = values[head + 2*i + 1];
            float s = rotary[2*i], c = rotary[2*i + 1];
            values[head + 2*i] = a*c - b*s;
            values[head + 2*i + 1] = a*s + b*c;
        }
    }
    attention_fp_leave(saved);
}
// ------------------------=
// FUNC: infinity_attention_scores
// DESC: Computes initialized causal key dots with hardware FP and the original reduction order; pointer-only ABI.
// ------------------=
void infinity_attention_scores(const float *query, const float *keys,
                               size_t count, size_t stride, float *scores,
                               float *maximum) {
    uint64_t saved = attention_fp_enter();
    float max = -__builtin_inff();
    size_t time = 0;
#if defined(__aarch64__)
    // Independent positions occupy the SIMD lanes. Every position still adds
    // its 128 products in their original order, without a horizontal reduction.
    for (; time + 4 <= count; time += 4) {
        float32x4_t dots = vdupq_n_f32(-0.0f);
        for (size_t i = 0; i < 128; i += 4) {
            float32x4_t a = vld1q_f32(keys + time * stride + i);
            float32x4_t b = vld1q_f32(keys + (time + 1) * stride + i);
            float32x4_t c = vld1q_f32(keys + (time + 2) * stride + i);
            float32x4_t d = vld1q_f32(keys + (time + 3) * stride + i);
            float32x4_t ab0 = vzip1q_f32(a,b), ab1 = vzip2q_f32(a,b);
            float32x4_t cd0 = vzip1q_f32(c,d), cd1 = vzip2q_f32(c,d);
            float32x4_t k0 = vcombine_f32(vget_low_f32(ab0),vget_low_f32(cd0));
            float32x4_t k1 = vcombine_f32(vget_high_f32(ab0),vget_high_f32(cd0));
            float32x4_t k2 = vcombine_f32(vget_low_f32(ab1),vget_low_f32(cd1));
            float32x4_t k3 = vcombine_f32(vget_high_f32(ab1),vget_high_f32(cd1));
            dots = vaddq_f32(dots,vmulq_n_f32(k0,query[i]));
            dots = vaddq_f32(dots,vmulq_n_f32(k1,query[i+1]));
            dots = vaddq_f32(dots,vmulq_n_f32(k2,query[i+2]));
            dots = vaddq_f32(dots,vmulq_n_f32(k3,query[i+3]));
        }
        vst1q_f32(scores + time,vmulq_n_f32(dots,0.08838834764831845f));
        for (size_t lane = 0; lane < 4; ++lane)
            if (scores[time+lane] > max) max = scores[time+lane];
    }
#endif
    for (; time < count; ++time) {
        float dot = -0.0f;
        for (size_t i = 0; i < 128; ++i) dot += query[i] * keys[time * stride + i];
        float score = dot * 0.08838834764831845f;
        scores[time] = score;
        if (score > max) max = score;
    }
    *maximum = max;
    attention_fp_leave(saved);
}
// ------------------------=
// FUNC: infinity_attention_softmax
// DESC: Evaluates one causal head's unchanged libm exponential and serial sum with native FP through a pointer-only ABI.
// ------------------=
void infinity_attention_softmax(float *scores, const float *maximum,
                                size_t count, float *sum) {
    uint64_t saved = attention_fp_enter();
    float total = 0.0f;
    for (size_t i = 0; i < count; ++i) {
        scores[i] = native_expf(scores[i] - *maximum);
        total += scores[i];
    }
    *sum = total;
    attention_fp_leave(saved);
}
// ------------------------=
// FUNC: infinity_attention_values
// DESC: Accumulates one causal value head using independent NEON lanes without reassociation or fused rounding.
// ------------------=
void infinity_attention_values(const float *values, const float *scores,
                               const float *sum, size_t count, size_t stride,
                               float *output) {
    uint64_t saved = attention_fp_enter();
    for (size_t i = 0; i < 128; ++i) output[i] = 0.0f;
    for (size_t time = 0; time < count; ++time) {
        float weight = scores[time] / *sum;
        const float *value = values + time * stride;
        for (size_t i = 0; i < 128; i += 4) {
#if defined(__aarch64__)
            float32x4_t product = vmulq_n_f32(vld1q_f32(value + i), weight);
            vst1q_f32(output + i, vaddq_f32(vld1q_f32(output + i), product));
#else
            for (size_t lane = 0; lane < 4; ++lane)
                output[i + lane] += weight * value[i + lane];
#endif
        }
    }
    attention_fp_leave(saved);
}
#endif
// ------------------------=
// FUNC: qwen_half
// DESC: Decodes unaligned little-endian half precision values.
// ------------------=
static float qwen_half(const uint8_t *p) {
    uint16_t h=(uint16_t)p[0]|(uint16_t)p[1]<<8;
#if defined(__aarch64__) && !defined(QWEN_SCALAR)
    // ARMv8's base floating-point conversion supports half storage even when
    // the optional half-precision arithmetic extension is unavailable.
    union { uint16_t bits; __fp16 value; } half={.bits=h};
    return (float)half.value;
#else
    uint32_t e=(h>>10)&31,f=h&1023,sign=(uint32_t)(h&32768)<<16;
    union {uint32_t u;float f;} v;
    if(!e)return(sign?-1.0f:1.0f)*(float)f*(1.0f/16777216.0f);
    v.u=sign|(e==31?0x7f800000u|f<<13:(e+112)<<23|f<<13);return v.f;
#endif
}
#if defined(__aarch64__) && !defined(QWEN_SCALAR)
// ------------------------=
// FUNC: qwen_dotprod_available
// DESC: Guards freestanding integer-dot execution on ARM CPUs that advertise the extension.
// ------------------=
static int qwen_dotprod_available(void) {
#if defined(__STDC_HOSTED__) && __STDC_HOSTED__
#if defined(__ARM_FEATURE_DOTPROD)
    return 1;
#else
    return 0;
#endif
#else
    uint64_t features;
    __asm__ volatile("mrs %0, id_aa64isar0_el1":"=r"(features));
    return ((features>>44)&15)>=1;
#endif
}

// ------------------------=
// FUNC: qwen_quantize_q8
// DESC: Quantizes one activation vector for fused K-quant dots; optional Q4 offset totals are skipped for Q6.
// ------------------=
static void qwen_quantize_q8(const float *input,size_t width,int8_t *values,float *scales,float *totals) {
    for(size_t block=0;block<width/256;block++) {
        const float *x=input+block*256;
        float32x4_t maximum=vdupq_n_f32(0),maximum1=maximum,maximum2=maximum,maximum3=maximum;
        for(unsigned lane=0;lane<256;lane+=16) {
            maximum=vmaxq_f32(maximum,vabsq_f32(vld1q_f32(x+lane)));
            maximum1=vmaxq_f32(maximum1,vabsq_f32(vld1q_f32(x+lane+4)));
            maximum2=vmaxq_f32(maximum2,vabsq_f32(vld1q_f32(x+lane+8)));
            maximum3=vmaxq_f32(maximum3,vabsq_f32(vld1q_f32(x+lane+12)));
        }
        maximum=vmaxq_f32(vmaxq_f32(maximum,maximum1),vmaxq_f32(maximum2,maximum3));
        float scale=vmaxvq_f32(maximum)*(1.0f/127.0f);
        scales[block]=scale;
        float inverse=scale==0.0f?0.0f:1.0f/scale;
        for(unsigned lane=0;lane<256;lane+=16) {
            int32x4_t a=vcvtnq_s32_f32(vmulq_n_f32(vld1q_f32(x+lane),inverse));
            int32x4_t b=vcvtnq_s32_f32(vmulq_n_f32(vld1q_f32(x+lane+4),inverse));
            int32x4_t c=vcvtnq_s32_f32(vmulq_n_f32(vld1q_f32(x+lane+8),inverse));
            int32x4_t d=vcvtnq_s32_f32(vmulq_n_f32(vld1q_f32(x+lane+12),inverse));
            int16x8_t low=vcombine_s16(vqmovn_s32(a),vqmovn_s32(b));
            int16x8_t high=vcombine_s16(vqmovn_s32(c),vqmovn_s32(d));
            vst1q_s8(values+block*256+lane,vcombine_s8(vqmovn_s16(low),vqmovn_s16(high)));
        }
        for(unsigned g=0;totals && g<8;g++) {
            const int8_t *xq=values+block*256+g*32;
            totals[block*8+g]=(float)(vaddlvq_s8(vld1q_s8(xq))+vaddlvq_s8(vld1q_s8(xq+16)));
        }
    }
}

// ------------------------=
// FUNC: qwen_q4_q8_rows
// DESC: Computes Q4_K blocks with exact integer weighted reductions before applying floating point scales.
// ------------------=
__attribute__((target("dotprod")))
static void qwen_q4_q8_rows(const uint8_t *data,const int8_t *input,const float *scales,const float *totals,
                            size_t width,size_t rows,float *output) {
    size_t stride=width/256*144;
    for(size_t row=0;row<rows;row++) {
        float sum=0.0f;
        for(size_t block=0;block<width/256;block++) {
            const uint8_t *p=data+row*stride+block*144;
            const int8_t *x=input+block*256;
            float d=qwen_half(p),m=qwen_half(p+2),xd=scales[block];
            const uint8_t *s=p+4;
            uint8x8_t s0=vld1_u8(s),s4=vld1_u8(s+4),s8=vld1_u8(s+8);
            // Bounds: weighted <= 256*15*127*63, offset <= 256*127*63.
            // Both fit int32; only final block scaling rounds to float.
            int32x4_t weighted=vdupq_n_s32(0),offset=vdupq_n_s32(0);
            #pragma clang loop unroll(full)
            for(unsigned g=0;g<8;g+=4) {
                uint8x8_t scale=g==0?vand_u8(s0,vdup_n_u8(63)):
                    vorr_u8(vand_u8(s8,vdup_n_u8(15)),vshl_n_u8(vshr_n_u8(s0,6),4));
                uint8x8_t minimum=g==0?vand_u8(s4,vdup_n_u8(63)):
                    vorr_u8(vshr_n_u8(s8,4),vshl_n_u8(vshr_n_u8(s4,6),4));
                const uint8_t *packed=p+16+(g/2)*32;
                int32x4_t dots[4]={vdupq_n_s32(0),vdupq_n_s32(0),vdupq_n_s32(0),vdupq_n_s32(0)};
                #pragma clang loop unroll(full)
                for(unsigned lane=0;lane<32;lane+=16) {
                    uint8x16_t a=vld1q_u8(packed+lane),b=vld1q_u8(packed+32+lane);
                    dots[0]=vdotq_s32(dots[0],vreinterpretq_s8_u8(vandq_u8(a,vdupq_n_u8(15))),vld1q_s8(x+g*32+lane));
                    dots[1]=vdotq_s32(dots[1],vreinterpretq_s8_u8(vshrq_n_u8(a,4)),vld1q_s8(x+(g+1)*32+lane));
                    dots[2]=vdotq_s32(dots[2],vreinterpretq_s8_u8(vandq_u8(b,vdupq_n_u8(15))),vld1q_s8(x+(g+2)*32+lane));
                    dots[3]=vdotq_s32(dots[3],vreinterpretq_s8_u8(vshrq_n_u8(b,4)),vld1q_s8(x+(g+3)*32+lane));
                }
                int32x4_t dot=vpaddq_s32(vpaddq_s32(dots[0],dots[1]),vpaddq_s32(dots[2],dots[3]));
                int32x4_t si=vreinterpretq_s32_u32(vmovl_u16(vget_low_u16(vmovl_u8(scale))));
                int32x4_t mi=vreinterpretq_s32_u32(vmovl_u16(vget_low_u16(vmovl_u8(minimum))));
                weighted=vaddq_s32(weighted,vmulq_s32(si,dot));
                offset=vaddq_s32(offset,vmulq_s32(mi,vcvtq_s32_f32(vld1q_f32(totals+block*8+g))));
            }
            sum+=((float)vaddvq_s32(weighted)*d-(float)vaddvq_s32(offset)*m)*xd;
        }
        output[row]=sum;
    }
}
// ------------------------=
// FUNC: qwen_q6_q8_rows
// DESC: Fuses Q6 decoding with bounded Q8 activation integer dots without materializing float tensors.
// ------------------=
__attribute__((target("dotprod")))
static void qwen_q6_q8_rows(const uint8_t *data,const int8_t *input,const float *scales,
                           size_t width,size_t rows,float *output) {
    size_t stride=width/256*210;
    for(size_t row=0;row<rows;row++) {
        float sum=0;
        for(size_t block=0;block<width/256;block++) {
            const uint8_t *p=data+row*stride+block*210;
            const int8_t *x=input+block*256;
            int32x4_t total=vdupq_n_s32(0);
            for(unsigned part=0;part<2;part++) for(unsigned g=0;g<4;g++) {
                for(unsigned lane=0;lane<32;lane+=16) {
                    uint8x16_t lo=vld1q_u8(p+part*64+(g%2)*32+lane);
                    uint8x16_t hi=vld1q_u8(p+128+part*32+lane);
                    lo=g<2?vandq_u8(lo,vdupq_n_u8(15)):vshrq_n_u8(lo,4);
                    hi=vandq_u8(vshlq_u8(hi,vdupq_n_s8(-(int)(g*2))),vdupq_n_u8(3));
                    int8x16_t q=vsubq_s8(vreinterpretq_s8_u8(vorrq_u8(lo,vshlq_n_u8(hi,4))),vdupq_n_s8(32));
                    int32x4_t dot=vdotq_s32(vdupq_n_s32(0),q,vld1q_s8(x+part*128+g*32+lane));
                    total=vaddq_s32(total,vmulq_n_s32(dot,(int8_t)p[192+part*8+g*2+lane/16]));
                }
            }
            sum+=(float)vaddvq_s32(total)*qwen_half(p+208)*scales[block];
        }
        output[row]=sum;
    }
}
#endif
// ------------------------=
// FUNC: infinity_qwen_dot
// DESC: Fuses K-quant decoding with CPU floating-point dot products through a pointer-only ABI.
// ------------------=
void infinity_qwen_dot(uint32_t kind,const uint8_t *data,const float *input,size_t width,float *output) {
#if defined(__aarch64__) && !defined(QWEN_SCALAR) && !defined(QWEN_EXACT_Q6)
    if(kind==14 && width<=QWEN_MAX_WIDTH && qwen_dotprod_available()) {
        int8_t quantized[QWEN_MAX_WIDTH];
        float scales[QWEN_MAX_WIDTH/256];
        qwen_quantize_q8(input,width,quantized,scales,0);
        qwen_q6_q8_rows(data,quantized,scales,width,1,output);
        return;
    }
#endif
    float sums[4]={0,0,0,0};
#if defined(__aarch64__) && !defined(QWEN_SCALAR)
    float32x4_t accum=vdupq_n_f32(0);
#endif
    for(size_t block=0;block<width/256;block++) {
        const uint8_t *p=data+block*(kind==12?144:210);const float *x=input+block*256;
        if(kind==12) {
            float d=qwen_half(p),m=qwen_half(p+2);const uint8_t *s=p+4;
            for(unsigned g=0;g<8;g++) {
                unsigned scale=g<4?s[g]&63:(s[g+4]&15)|((s[g-4]>>6)<<4);
                unsigned minimum=g<4?s[g+4]&63:(s[g+4]>>4)|((s[g]>>6)<<4);
                float ds=d*(float)scale,dm=m*(float)minimum;
#if defined(__aarch64__) && !defined(QWEN_SCALAR)
                for(unsigned lane=0;lane<32;lane+=4) {
                    const uint8_t *v=p+16+(g/2)*32+lane;
                    uint32x4_t packed={v[0],v[1],v[2],v[3]};
                    uint32x4_t q=(g&1)?vshrq_n_u32(packed,4):vandq_u32(packed,vdupq_n_u32(15));
                    float32x4_t weight=vsubq_f32(vmulq_n_f32(vcvtq_f32_u32(q),ds),vdupq_n_f32(dm));
                    accum=vaddq_f32(accum,vmulq_f32(weight,vld1q_f32(x+g*32+lane)));
                }
#else
                for(unsigned lane=0;lane<32;lane++) {
                    unsigned packed=p[16+(g/2)*32+lane],q=(g&1)?packed>>4:packed&15;
                    sums[lane&3]+=(ds*(float)q-dm)*x[g*32+lane];
                }
#endif
            }
        } else {
            float d=qwen_half(p+208);
#if defined(__aarch64__) && !defined(QWEN_SCALAR)
            for(unsigned part=0;part<2;part++)for(unsigned g=0;g<4;g++)for(unsigned lane=0;lane<32;lane+=8) {
                const uint8_t *lo=p+part*64+(g%2)*32+lane,*hi=p+128+part*32+lane;
                uint8x8_t low=vld1_u8(lo),high=vld1_u8(hi);
                low=g<2?vand_u8(low,vdup_n_u8(15)):vshr_n_u8(low,4);
                high=vand_u8(vshl_u8(high,vdup_n_s8(-(int)(g*2))),vdup_n_u8(3));
                int16x8_t q=vsubq_s16(vreinterpretq_s16_u16(vmovl_u8(vorr_u8(low,vshl_n_u8(high,4)))),vdupq_n_s16(32));
                float ds=d*(float)(int8_t)p[192+part*8+g*2+lane/16];
                float32x4_t weight=vmulq_n_f32(vcvtq_f32_s32(vmovl_s16(vget_low_s16(q))),ds);
                accum=vaddq_f32(accum,vmulq_f32(weight,vld1q_f32(x+part*128+g*32+lane)));
                weight=vmulq_n_f32(vcvtq_f32_s32(vmovl_s16(vget_high_s16(q))),ds);
                accum=vaddq_f32(accum,vmulq_f32(weight,vld1q_f32(x+part*128+g*32+lane+4)));
            }
#else
            for(unsigned part=0;part<2;part++)for(unsigned g=0;g<4;g++)for(unsigned lane=0;lane<32;lane++) {
                unsigned low=p[part*64+(g%2)*32+lane];low=g<2?low&15:low>>4;
                unsigned high=(p[128+part*32+lane]>>(g*2))&3;
                int q=(int)(low|(high<<4))-32,scale=(int8_t)p[192+part*8+g*2+lane/16];
                sums[lane&3]+=d*(float)scale*(float)q*x[part*128+g*32+lane];
            }
#endif
        }
    }
#if defined(__aarch64__) && !defined(QWEN_SCALAR)
    vst1q_f32(sums,accum);
#endif
    *output=(sums[0]+sums[1])+(sums[2]+sums[3]);
}

// ------------------------=
// FUNC: infinity_qwen_dot_rows
// DESC: Dispatches shared-activation integer dots on capable ARM CPUs, retaining exact floating-point fallback kernels.
// ------------------=
void infinity_qwen_dot_rows(uint32_t kind,const uint8_t *data,const float *input,size_t width,size_t rows,float *output) {
    size_t stride=width/256*(kind==12?144:210),row=0;
#if defined(__aarch64__) && !defined(QWEN_SCALAR)
    if((kind==12
#ifndef QWEN_EXACT_Q6
        || kind==14
#endif
        ) && width<=QWEN_MAX_WIDTH && qwen_dotprod_available()) {
        int8_t quantized[QWEN_MAX_WIDTH];
        float scales[QWEN_MAX_WIDTH/256];
        float totals[QWEN_MAX_WIDTH/32];
        qwen_quantize_q8(input,width,quantized,scales,kind==12?totals:0);
        if(kind==14) qwen_q6_q8_rows(data,quantized,scales,width,rows,output);
        else qwen_q4_q8_rows(data,quantized,scales,totals,width,rows,output);
        return;
    }
#endif
#if defined(__aarch64__) && !defined(QWEN_SCALAR)
    for(;(kind==12 || kind==14) && row+4<=rows;row+=4) {
        float32x4_t accum[4]={vdupq_n_f32(0),vdupq_n_f32(0),vdupq_n_f32(0),vdupq_n_f32(0)};
        for(size_t block=0;block<width/256;block++) {
            const uint8_t *p[4]; float d[4],m[4];
            for(unsigned r=0;r<4;r++) {
                p[r]=data+(row+r)*stride+block*(kind==12?144:210);
                d[r]=qwen_half(p[r]+(kind==12?0:208));
                m[r]=kind==12?qwen_half(p[r]+2):0;
            }
            const float *x=input+block*256;
            if(kind==12) {
                for(unsigned g=0;g<8;g++) {
                    float ds[4],dm[4];
                    for(unsigned r=0;r<4;r++) {
                        const uint8_t *s=p[r]+4;
                        unsigned scale=g<4?s[g]&63:(s[g+4]&15)|((s[g-4]>>6)<<4);
                        unsigned minimum=g<4?s[g+4]&63:(s[g+4]>>4)|((s[g]>>6)<<4);
                        ds[r]=d[r]*(float)scale; dm[r]=m[r]*(float)minimum;
                    }
                    for(unsigned lane=0;lane<32;lane+=8) {
                        float32x4_t activation=vld1q_f32(x+g*32+lane);
                        float32x4_t activation_hi=vld1q_f32(x+g*32+lane+4);
                        #pragma clang loop unroll(full)
                        for(unsigned r=0;r<4;r++) {
                            const uint8_t *v=p[r]+16+(g/2)*32+lane;
                            uint8x8_t packed=vld1_u8(v);
                            uint8x8_t q=(g&1)?vshr_n_u8(packed,4):vand_u8(packed,vdup_n_u8(15));
                            uint16x8_t wide=vmovl_u8(q);
                            float32x4_t weight=vsubq_f32(vmulq_n_f32(vcvtq_f32_u32(vmovl_u16(vget_low_u16(wide))),ds[r]),vdupq_n_f32(dm[r]));
                            float32x4_t weight_hi=vsubq_f32(vmulq_n_f32(vcvtq_f32_u32(vmovl_u16(vget_high_u16(wide))),ds[r]),vdupq_n_f32(dm[r]));
                            accum[r]=vaddq_f32(accum[r],vmulq_f32(weight,activation));
                            accum[r]=vaddq_f32(accum[r],vmulq_f32(weight_hi,activation_hi));
                        }
                    }
                }
            } else {
                // Each Q6 scale covers sixteen weights. Decode that group once
                // per row and share its activations across all four rows.
                // Keep four separate adds in original order (no FMA/reduction
                // reassociation), so batched and single-row outputs stay exact.
                for(unsigned part=0;part<2;part++)for(unsigned g=0;g<4;g++)for(unsigned lane=0;lane<32;lane+=16) {
                    float32x4_t activation=vld1q_f32(x+part*128+g*32+lane);
                    float32x4_t activation_hi=vld1q_f32(x+part*128+g*32+lane+4);
                    float32x4_t activation_2=vld1q_f32(x+part*128+g*32+lane+8);
                    float32x4_t activation_3=vld1q_f32(x+part*128+g*32+lane+12);
                    #pragma clang loop unroll(full)
                    for(unsigned r=0;r<4;r++) {
                        const uint8_t *lo=p[r]+part*64+(g%2)*32+lane;
                        const uint8_t *hi=p[r]+128+part*32+lane;
                        uint8x16_t low=vld1q_u8(lo),high=vld1q_u8(hi);
                        low=g<2?vandq_u8(low,vdupq_n_u8(15)):vshrq_n_u8(low,4);
                        high=vandq_u8(vshlq_u8(high,vdupq_n_s8(-(int)(g*2))),vdupq_n_u8(3));
                        uint8x16_t packed=vorrq_u8(low,vshlq_n_u8(high,4));
                        // q * scale fits int16. A finite half's 11-bit
                        // significand times that product fits float32 exactly,
                        // so scaling before conversion preserves each weight.
                        int8x16_t centered=vsubq_s8(vreinterpretq_s8_u8(packed),vdupq_n_s8(32));
                        int8x8_t scale=vdup_n_s8((int8_t)p[r][192+part*8+g*2+lane/16]);
                        int16x8_t q=vmull_s8(vget_low_s8(centered),scale);
                        int16x8_t q_hi=vmull_s8(vget_high_s8(centered),scale);
                        float ds=d[r];
                        float32x4_t weight=vmulq_n_f32(vcvtq_f32_s32(vmovl_s16(vget_low_s16(q))),ds);
                        float32x4_t weight_hi=vmulq_n_f32(vcvtq_f32_s32(vmovl_s16(vget_high_s16(q))),ds);
                        accum[r]=vaddq_f32(accum[r],vmulq_f32(weight,activation));
                        accum[r]=vaddq_f32(accum[r],vmulq_f32(weight_hi,activation_hi));
                        weight=vmulq_n_f32(vcvtq_f32_s32(vmovl_s16(vget_low_s16(q_hi))),ds);
                        weight_hi=vmulq_n_f32(vcvtq_f32_s32(vmovl_s16(vget_high_s16(q_hi))),ds);
                        accum[r]=vaddq_f32(accum[r],vmulq_f32(weight,activation_2));
                        accum[r]=vaddq_f32(accum[r],vmulq_f32(weight_hi,activation_3));
                    }
                }
            }
        }
        for(unsigned r=0;r<4;r++) {
            float sums[4]; vst1q_f32(sums,accum[r]);
            output[row+r]=(sums[0]+sums[1])+(sums[2]+sums[3]);
        }
    }
#endif
    for(;row<rows;row++) infinity_qwen_dot(kind,data+row*stride,input,width,output+row);
}

// ------------------------=
// FUNC: infinity_qwen_dot_rows_cached
// DESC: Reuses engine-owned activation quantization across cooperative row slices; refresh starts each new matrix.
// ------------------=
void infinity_qwen_dot_rows_cached(uint32_t kind,const uint8_t *data,const float *input,
                                  size_t width,size_t rows,float *output,float *scratch,int refresh) {
#if defined(__aarch64__) && !defined(QWEN_SCALAR)
    if((kind==12
#ifndef QWEN_EXACT_Q6
        || kind==14
#endif
        ) && width && width%256==0 && width<=QWEN_MAX_WIDTH && qwen_dotprod_available()) {
        // The engine provides width floats. Values plus scales and totals use
        // less than two bytes per input element, with naturally aligned floats.
        int8_t *values=(int8_t *)scratch;
        float *scales=(float *)(values+width);
        float *totals=scales+width/256;
        if(refresh) qwen_quantize_q8(input,width,values,scales,kind==12?totals:0);
        if(kind==14) qwen_q6_q8_rows(data,values,scales,width,rows,output);
        else qwen_q4_q8_rows(data,values,scales,totals,width,rows,output);
        return;
    }
#endif
    infinity_qwen_dot_rows(kind,data,input,width,rows,output);
}

// ------------------------=
// FUNC: infinity_coder_assist
// DESC: Protects the bounded coding-model tile on the boot CPU while helper CPUs retain their existing register ownership.
// ------------------=
void infinity_coder_assist(uint32_t kind, const uint8_t *data, const float *input, size_t width,
                          size_t rows, float *output, float *scratch, int refresh) {
    uint64_t saved = attention_fp_enter();
    infinity_qwen_dot_rows_cached(kind, data, input, width, rows, output, scratch, refresh);
    attention_fp_leave(saved);
}

// ------------------------=
// FUNC: infinity_qwen_prompt_rows
// DESC: Reuses cache-resident weight tiles and prequantized activations across coding prompt lanes using the unchanged dot kernel.
// ------------------=
void infinity_qwen_prompt_rows(uint32_t kind,const uint8_t *data,const float *input,float *cache,size_t cache_stride,
                              size_t width,size_t rows,size_t lanes,float *output,size_t output_stride) {
    for(size_t n=0;n<lanes;n++) infinity_qwen_dot_rows_cached(kind,data,input+n*width,width,rows,
        output+n*output_stride,cache+n*cache_stride,0);
}

// ------------------------=
// FUNC: infinity_transformer_rope_neox
// DESC: Applies split-half Qwen2 rotary embeddings through the native FP boundary.
// ------------------=
void infinity_transformer_rope_neox(float *values, size_t count, const float *rotary) {
    uint64_t saved = attention_fp_enter();
    for (size_t head = 0; head < count; head += 128) {
        for (size_t i = 0; i < 64; ++i) {
            float a=values[head+i], b=values[head+i+64];
            float s=rotary[2*i], c=rotary[2*i+1];
            values[head+i]=a*c-b*s; values[head+i+64]=a*s+b*c;
        }
    }
    attention_fp_leave(saved);
}
