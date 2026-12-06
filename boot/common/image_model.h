#ifndef INFINITY_IMAGE_MODEL_H
#define INFINITY_IMAGE_MODEL_H
#include <stdint.h>
#include <stddef.h>

/* Optional, separate allocations. A missing image model never prevents login. */
typedef struct {
    uint64_t model_address, model_bytes, work_address, work_bytes, status;
} InfinityImageResources;
typedef uint64_t (*InfinityImageRead)(void *, uint64_t, size_t, void *);
typedef uint64_t (*InfinityImageAllocate)(void *, uint64_t);
typedef void (*InfinityImageRelease)(void *, uint64_t, uint64_t);

// ------------------------=
// FUNC: infinity_image_u64
// DESC: Decodes unaligned little-endian descriptor fields without trusting native layout.
// ------------------=
static inline uint64_t infinity_image_u64(const uint8_t *p) {
    uint64_t value=0;
    for (unsigned i=0;i<8;++i) value|=(uint64_t)p[i]<<(i*8);
    return value;
}

// ------------------------=
// FUNC: infinity_image_load
// DESC: Loads an optional bounded SDXL payload into independent memory, releasing every allocation on failure.
// ------------------=
static inline void infinity_image_load(InfinityImageRead read, InfinityImageAllocate allocate,
    InfinityImageRelease release, void *context, InfinityImageResources *out) {
    *out=(InfinityImageResources){0};
    uint8_t header[80];
    if (read(context,0,sizeof(header),header)) return;
    static const uint8_t magic[8]={'I','S','D','X','L','4',0,0};
    for(unsigned i=0;i<8;++i) if(header[i]!=magic[i]) {out->status=2;return;}
    uint64_t length=infinity_image_u64(header+16), work=infinity_image_u64(header+24);
    if(infinity_image_u64(header+8)!=(UINT64_C(4096)<<32|1)
        || length<UINT64_C(1048576) || length>UINT64_C(8)*1024*1024*1024
        || work!=UINT64_C(8)*1024*1024*1024
        || infinity_image_u64(header+64)!=(UINT64_C(1024)<<32|1024)
        || infinity_image_u64(header+72)!=4) {out->status=2;return;}
    uint8_t prefix[4];
    if(read(context,4096,4,prefix) || prefix[0]!='G' || prefix[1]!='G'
        || prefix[2]!='U' || prefix[3]!='F') {out->status=2;return;}
    /* Reserve the largest contiguous range first. Smaller firmware/model
       allocations must not split the only range that can hold the workspace. */
    uint64_t arena=allocate(context,work);
    if(!arena) {out->status=3;return;}
    uint64_t model=allocate(context,length);
    if(!model) {release(context,arena,work);out->status=3;return;}
    for(uint64_t offset=0;offset<length;) {
        size_t count=(size_t)((length-offset)>1048576?1048576:(length-offset));
        if(read(context,4096+offset,count,(void *)(uintptr_t)(model+offset))) {
            release(context,arena,work);release(context,model,length);out->status=4;return;
        }
        offset+=count;
    }
    *out=(InfinityImageResources){model,length,arena,work,1};
}
#endif
