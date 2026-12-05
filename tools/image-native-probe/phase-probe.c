/* Real VAE decoder and reset fixtures; their latent is test-owned, not text-generated. */
#define main unused_full_image_probe_main
#include "probe.c"
#undef main

#define REFERENCE_ADDRESS UINT64_C(0x50000000)
#ifdef IMAGE_DECODER_ONLY
#define FIXTURE_WIDTH 1024u
#define FIXTURE_DEADLINE UINT64_C(800000000000)
#else
#define FIXTURE_WIDTH 256u
#define FIXTURE_DEADLINE UINT64_C(300000000000)
#endif
#define FIXTURE_BYTES (FIXTURE_WIDTH * FIXTURE_WIDTH * 3u)
#define LATENT_OFFSET (3u * 1024u * 1024u)
#define LATENT_CAPACITY (256u * 1024u)
static unsigned wrapper_calls;
static uint64_t reference_ns, reference_peak;
extern int native_decode(const float *,size_t,uint32_t,uint32_t,unsigned char *,size_t)
    __asm__("infinity_image_private_image_decode_latent");
extern void *private_malloc(size_t) __asm__("infinity_image_private_malloc");
extern void private_free(void *) __asm__("infinity_image_private_free");

// ------------------------=
// FUNC: __wrap_infinity_image_private_image_generate_latent
// DESC: Supplies exact test-owned latent bits and optionally obtains reference pixels before the normal C-port reset.
// ------------------=
int __wrap_infinity_image_private_image_generate_latent(const char *prompt,uint64_t seed,
        uint32_t width,uint32_t height,float *latent,size_t capacity_bytes) {
    (void)prompt;(void)seed;wrapper_calls++;
    size_t elements=(size_t)(width/8)*(height/8)*4,bytes=elements*sizeof(float);
    require(width==FIXTURE_WIDTH && height==FIXTURE_WIDTH && bytes<=capacity_bytes,101);
    require((uintptr_t)latent==ARENA_ADDRESS+LATENT_OFFSET,102);
#ifdef IMAGE_LATENT_FILE
    for(size_t index=0;index<elements;index++) latent[index]=((const float *)REFERENCE_ADDRESS)[index];
#else
    for(size_t index=0;index<elements;index++) {
        int value=(int)((index*17+index/31)%257)-128;
        latent[index]=(float)value*(1.0f/64.0f);
    }
#endif
    /* The first decode intentionally retains extra scratch. Its high-water
       must survive reset even when the second phase uses less memory. */
    const size_t scratch_bytes=256u*1024u*1024u;
    volatile unsigned char *scratch=private_malloc(scratch_bytes);require(scratch!=NULL,103);
    for(size_t index=0;index<512;index++) {scratch[index]=0xa5;scratch[scratch_bytes-1-index]=0x5a;}
    int result=IMAGE_OK;
#ifndef IMAGE_DECODER_ONLY
    uint64_t began=now();
    result=native_decode(latent,bytes,width,height,(unsigned char *)REFERENCE_ADDRESS,FIXTURE_BYTES);
    reference_ns=now()-began;
#endif
    struct image_snapshot state;image_snapshot(&state);reference_peak=state.peak_bytes;
    require(scratch[0]==0xa5 && scratch[scratch_bytes-1]==0x5a,104);
    private_free((void *)scratch);
    return result;
}

// ------------------------=
// FUNC: main
// DESC: Runs real VAE decoding through heap/global reset, optionally compares reference pixels, and verifies private-data retirement.
// ------------------=
void main(void) {
    platform_setup();fp_contract();
    require(image_configure((void *)MODEL_ADDRESS,MODEL_BYTES,(void *)ARENA_ADDRESS,ARENA_BYTES,clock_ns)==IMAGE_OK,110);
    static const char fixture[]="Native VAE phase-reset fixture";
    current_id=10;last_stage=last_step=99;
    require(image_prepare(current_id,fixture,sizeof(fixture)-1,42,FIXTURE_WIDTH,FIXTURE_WIDTH,
        now()+FIXTURE_DEADLINE)==IMAGE_OK,111);
    image_execute();
    struct image_snapshot state;image_snapshot(&state);snapshot(2,&state);
    require(wrapper_calls==1,112);
    require(state.stage==IMAGE_READY && state.error==IMAGE_OK,113);
    require(state.peak_bytes>=reference_peak && state.peak_bytes<=ARENA_BYTES,114);
    size_t bytes=0;const unsigned char *pixels=image_rgb(current_id,&bytes);
    require(pixels && bytes==FIXTURE_BYTES,115);
    size_t mismatches=0;unsigned char minimum=255,maximum=0;
    for(size_t index=0;index<bytes;index++) {
#ifndef IMAGE_DECODER_ONLY
        mismatches+=pixels[index]!=((const unsigned char *)REFERENCE_ADDRESS)[index];
#endif
        if(pixels[index]<minimum)minimum=pixels[index];
        if(pixels[index]>maximum)maximum=pixels[index];
    }
    require(mismatches==0 && minimum<maximum,116);
    volatile uint64_t *latent=(void *)(ARENA_ADDRESS+LATENT_OFFSET);
    for(size_t index=0;index<LATENT_CAPACITY/8;index++)require(latent[index]==0,117);
    record(11,64);number(FIXTURE_WIDTH);number(FIXTURE_WIDTH);number(bytes);number(reference_ns);
    number(now());number(state.peak_bytes);number(mismatches);number(wrapper_calls);
    record(3,bytes);for(size_t index=0;index<bytes;index++)put(pixels[index]);
    retired(current_id,IMAGE_READY,IMAGE_OK);
    record(4,8);number(1);finish();
}
