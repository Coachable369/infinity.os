// Native host component benchmark; this is not installed response latency.
#include <assert.h>
#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
typedef void (*Score)(const float *,const float *,size_t,size_t,float *,float *);
// ------------------------=
// FUNC: infinity_attention_scores
// DESC: Declares the production native score kernel.
// ------------------=
void infinity_attention_scores(const float *,const float *,size_t,size_t,float *,float *);
// ------------------------=
// FUNC: baseline_attention_scores
// DESC: Declares the separately compiled committed scalar score kernel.
// ------------------=
void baseline_attention_scores(const float *,const float *,size_t,size_t,float *,float *);
// ------------------------=
// FUNC: measure
// DESC: Measures only repeated score arithmetic after allocations and warmup.
// ------------------=
static double measure(Score kernel,const float *query,const float *keys,size_t count,float *scores,unsigned repeats) {
    struct timespec begin,end;float maximum;
    assert(clock_gettime(CLOCK_MONOTONIC,&begin)==0);
    for(unsigned i=0;i<repeats;i++)kernel(query,keys,count,2048,scores,&maximum);
    assert(clock_gettime(CLOCK_MONOTONIC,&end)==0);
    return (end.tv_sec-begin.tv_sec)+(end.tv_nsec-begin.tv_nsec)/1e9;
}
// ------------------------=
// FUNC: median
// DESC: Chooses the middle of seven alternating paired timing samples.
// ------------------=
static double median(double *v) {
    for(unsigned i=1;i<7;i++)for(unsigned j=i;j&&v[j]<v[j-1];j--){double t=v[j];v[j]=v[j-1];v[j-1]=t;}
    return v[3];
}
// ------------------------=
// FUNC: main
// DESC: Requires bit-identical causal scores and untouched tail guards before timing unchanged native work.
// ------------------=
int main(void) {
    float *keys=malloc((4096*2048+1)*sizeof(float)),query[128],before[4097],after[4097];
    assert(keys);
    for(size_t i=0;i<4096*2048+1;i++)keys[i]=((int)(i*17%251)-125)/127.0f;
    for(unsigned i=0;i<128;i++)query[i]=((int)(i*31%127)-63)/63.0f;
    const size_t counts[]={1,2,3,4,5,7,32,128,512,2048,4096};
    for(unsigned ci=0;ci<sizeof(counts)/sizeof(counts[0]);ci++){
        size_t count=counts[ci];float a,b;
        for(unsigned offset=0;offset<2;offset++){
            before[count]=after[count]=12345;
            baseline_attention_scores(query,keys+offset,count,2048,before,&a);
            infinity_attention_scores(query,keys+offset,count,2048,after,&b);
            assert(memcmp(before,after,(count+1)*sizeof(float))==0);
            assert(memcmp(&a,&b,sizeof(float))==0);
        }
        if(count<32)continue;
        unsigned repeats=100000/count;double old[7],current[7];
        for(unsigned trial=0;trial<7;trial++){
            if(trial&1){current[trial]=measure(infinity_attention_scores,query,keys,count,after,repeats);old[trial]=measure(baseline_attention_scores,query,keys,count,before,repeats);}
            else{old[trial]=measure(baseline_attention_scores,query,keys,count,before,repeats);current[trial]=measure(infinity_attention_scores,query,keys,count,after,repeats);}
            assert(memcmp(before,after,count*sizeof(float))==0);
        }
        double o=median(old),n=median(current);
        printf("{\"positions\":%zu,\"trials\":7,\"repeats\":%u,\"baseline_seconds\":%.9f,\"candidate_seconds\":%.9f,\"ratio\":%.6f}\n",count,repeats,o,n,o/n);
    }
    free(keys);return 0;
}
