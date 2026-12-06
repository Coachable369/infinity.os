#include <assert.h>
#include <stdlib.h>
#include <string.h>
#include "../boot/common/image_model.h"

typedef struct {
    uint8_t header[80];
    uint8_t *model;
    unsigned allocations, releases, reads, fail_allocate, fail_read;
    uint8_t absent,fragmented;
    uint64_t free_ranges[2];
} Fixture;
// ------------------------=
// FUNC: put64
// DESC: Encodes controlled boot-fixture fields independently of native structure alignment.
// ------------------=
static void put64(uint8_t *p,uint64_t value) {
    for(unsigned i=0;i<8;++i) p[i]=(uint8_t)(value>>(8*i));
}
// ------------------------=
// FUNC: fixture
// DESC: Creates a valid bounded image payload descriptor without allocating the production work arena.
// ------------------=
static Fixture fixture(void) {
    Fixture f={0};memcpy(f.header,"ISDXL4\0\0",8);
    put64(f.header+8,(UINT64_C(4096)<<32)|1);
    put64(f.header+16,1048576);put64(f.header+24,UINT64_C(8)<<30);
    put64(f.header+64,(UINT64_C(1024)<<32)|1024);put64(f.header+72,4);
    return f;
}
// ------------------------=
// FUNC: read_fixture
// DESC: Supplies controlled model bytes and injects absent, malformed and interrupted payload reads.
// ------------------=
static uint64_t read_fixture(void *context,uint64_t offset,size_t length,void *out) {
    Fixture *f=context;++f->reads;
    if(f->absent || f->reads==f->fail_read) return 1;
    if(offset==0) {assert(length==80);memcpy(out,f->header,length);return 0;}
    assert(offset==4096 && (length==4 || length==1048576));
    memset(out,0x5a,length);memcpy(out,"GGUF",4);return 0;
}
// ------------------------=
// FUNC: allocate_fixture
// DESC: Tracks separate model and work ownership while avoiding an eight-GiB host test allocation.
// ------------------=
static uint64_t allocate_fixture(void *context,uint64_t length) {
    Fixture *f=context;++f->allocations;
    if(f->allocations==f->fail_allocate) return 0;
    if(f->fragmented) {
        unsigned region=0;while(region<2 && f->free_ranges[region]<length) ++region;
        if(region==2) return 0;
        f->free_ranges[region]-=length;
    }
    if(f->allocations==2) {assert(length==1048576);f->model=malloc(length);assert(f->model);return (uintptr_t)f->model;}
    assert(length==(UINT64_C(8)<<30));return UINT64_C(0x4000000000);
}
// ------------------------=
// FUNC: release_fixture
// DESC: Verifies failed image loading releases exactly the allocations it owns.
// ------------------=
static void release_fixture(void *context,uint64_t address,uint64_t length) {
    Fixture *f=context;++f->releases;
    if(address==(uintptr_t)f->model) {assert(length==1048576);free(f->model);f->model=NULL;}
    else {assert(address==UINT64_C(0x4000000000) && length==(UINT64_C(8)<<30));}
}
// ------------------------=
// FUNC: load
// DESC: Runs the production optional-loader contract against controlled allocator and payload adapters.
// ------------------=
static InfinityImageResources load(Fixture *f) {
    InfinityImageResources r={0};
    infinity_image_load(read_fixture,allocate_fixture,release_fixture,f,&r);return r;
}
// ------------------------=
// FUNC: main
// DESC: Verifies complete loading, bounded descriptors and failure cleanup leave required boot resources untouched.
// ------------------=
int main(void) {
    Fixture f=fixture();InfinityImageResources r=load(&f);
    assert(r.status==1 && r.model_bytes==1048576 && r.work_bytes==(UINT64_C(8)<<30));
    assert(r.model_address==(uintptr_t)f.model && f.model[4000]==0x5a && f.allocations==2 && f.releases==0);
    free(f.model);
    /* One 8GiB region and a separate 2MiB region can host both resources.
       Allocating the small model in the first region would destroy that fit. */
    f=fixture();f.fragmented=1;f.free_ranges[0]=UINT64_C(8)<<30;f.free_ranges[1]=UINT64_C(2)<<20;
    r=load(&f);assert(r.status==1 && f.free_ranges[0]==0 && f.free_ranges[1]==1048576);free(f.model);
    f=fixture();f.absent=1;r=load(&f);assert(r.status==0 && f.allocations==0);
    f=fixture();f.header[0]='X';r=load(&f);assert(r.status==2 && f.allocations==0);
    f=fixture();put64(f.header+16,UINT64_MAX);r=load(&f);assert(r.status==2 && f.allocations==0);
    f=fixture();put64(f.header+24,UINT64_C(64)<<30);r=load(&f);assert(r.status==2 && f.allocations==0);
    f=fixture();f.fail_allocate=1;r=load(&f);assert(r.status==3 && f.releases==0 && !r.model_address);
    f=fixture();f.fail_allocate=2;r=load(&f);assert(r.status==3 && f.releases==1 && !r.model_address);
    f=fixture();f.fail_read=3;r=load(&f);assert(r.status==4 && f.releases==2 && !r.model_address && !r.work_address);
    return 0;
}
