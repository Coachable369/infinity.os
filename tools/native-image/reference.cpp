/* Diagnostic host reference only; never linked into or used by InfinityOS. */
#include "stable-diffusion.h"
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <chrono>
#include <cmath>
#include <string>
extern "C" int image_reference_decode(const char *,const char *,const char *,const char *,int,int);

static std::string latent_path;
// ------------------------=
// FUNC: image_reference_values
// DESC: Locates the first invalid conditioning or denoising output in a host diagnostic without altering native inference.
// ------------------=
void image_reference_values(const char *stage, const float *values, size_t count) {
    float minimum=INFINITY, maximum=-INFINITY;size_t invalid=0;
    for(size_t i=0;i<count;++i) {
        if(!std::isfinite(values[i])) {++invalid;continue;}
        minimum=std::fmin(minimum,values[i]);maximum=std::fmax(maximum,values[i]);
    }
    std::fprintf(stderr,"stage=%s values=%zu nonfinite=%zu min=%g max=%g\n",stage,count,invalid,minimum,maximum);
    if(invalid&&std::getenv("IMAGE_REFERENCE_STOP_NONFINITE")) std::exit(7);
    if(const char *directory=std::getenv("IMAGE_REFERENCE_VALUES_DIR")) {
        auto path=std::string(directory)+"/"+stage+".f32";
        auto *file=std::fopen(path.c_str(),"wb");
        if(!file||std::fwrite(values,sizeof(float),count,file)!=count||std::fclose(file)) std::exit(8);
        if(std::string(stage)=="pooled"&&std::getenv("IMAGE_REFERENCE_CONDITION_ONLY")) std::exit(0);
    }

}
// ------------------------=
// FUNC: image_reference_latent
// DESC: Records finite latent diagnostics before decoding so model failures can be separated from VAE output failures.
// ------------------=
bool image_reference_latent(const float *values, size_t count) {
    float minimum=INFINITY, maximum=-INFINITY;size_t invalid=0;
    for(size_t i=0;i<count;++i) {
        if(!std::isfinite(values[i])) {++invalid;continue;}
        minimum=std::fmin(minimum,values[i]);maximum=std::fmax(maximum,values[i]);
    }
    std::fprintf(stderr,"latent_values=%zu nonfinite=%zu min=%g max=%g\n",count,invalid,minimum,maximum);
    auto *file=std::fopen(latent_path.c_str(),"wb");
    if(!file) std::abort();
    if(std::fwrite(values,sizeof(float),count,file)!=count||std::fclose(file)!=0) std::abort();
    return std::getenv("IMAGE_REFERENCE_LATENT_ONLY")==nullptr;
}

// ------------------------=
// FUNC: main
// DESC: Measures the pinned CPU engine against the same model, seed and prompt as the native probe and saves its actual pixels.
// ------------------=
int main(int argc, char **argv) {
    if(argc==8&&std::string(argv[1])=="--decode") {
        int size=std::atoi(argv[6]),threads=std::atoi(argv[7]);
        if((size!=256&&size!=512&&size!=1024)||threads<1||threads>16) return 2;
        auto start=std::chrono::steady_clock::now();
        int result=image_reference_decode(argv[2],argv[3],argv[4],argv[5],size,threads);
        auto milliseconds=std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::steady_clock::now()-start).count();
        std::fprintf(stderr,"host_decode_ms=%lld status=%d\n",(long long)milliseconds,result);
        return result;
    }
    if(argc!=5&&argc!=6) return 2;
    latent_path=std::string(argv[2])+".latent";
    int size=std::atoi(argv[3]), threads=std::atoi(argv[4]);
    if((size!=256&&size!=512&&size!=1024)||threads<1||threads>16) return 2;
    auto start=std::chrono::steady_clock::now();
    auto *context=new_sd_ctx(argv[1],argc==6?argv[5]:"","","","","","",true,false,true,threads,
        SD_TYPE_Q4_0,CUDA_RNG,DISCRETE,true,true,true);
    if(!context) return 3;
    const char *prompt=std::getenv("IMAGE_REFERENCE_PROMPT");
    if(!prompt) prompt="A lighthouse on a rocky coast at sunset, watercolor painting";
    if(!*prompt||std::strlen(prompt)>4096) {free_sd_ctx(context);return 2;}
    auto *images=txt2img(context,prompt,"",-1,
        0.0f,size,size,EULER,4,42,1,nullptr,0.0f,0.0f,false,"");
    if(!images||!images[0].data) {
        free_sd_ctx(context);
        if(std::getenv("IMAGE_REFERENCE_LATENT_ONLY")) {
            auto milliseconds=std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::steady_clock::now()-start).count();
            std::fprintf(stderr,"host_latent_ms=%lld size=%d threads=%d image_generated=false\n",(long long)milliseconds,size,threads);
            return 0;
        }
        return 4;
    }
    auto *file=std::fopen(argv[2],"wb");
    if(!file) return 5;
    std::fprintf(file,"P6\n%d %d\n255\n",size,size);
    size_t length=(size_t)size*size*3;
    bool saved=std::fwrite(images[0].data,1,length,file)==length;
    saved=std::fclose(file)==0&&saved;
    std::free(images[0].data);std::free(images);free_sd_ctx(context);
    auto milliseconds=std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::steady_clock::now()-start).count();
    std::fprintf(stderr,"host_reference_ms=%lld size=%d threads=%d\n",(long long)milliseconds,size,threads);
    return saved?0:6;
}
