/* Host-only numerical diagnostic; included after the pinned engine definitions. */
// ------------------------=
// FUNC: image_reference_values
// DESC: Shares the host-only tensor diagnostic using its original C++ linkage.
// ------------------=
extern void image_reference_values(const char *,const float *,size_t);
// ------------------------=
// FUNC: image_reference_decode
// DESC: Decodes identical saved denoiser values with a chosen VAE to isolate image corruption without repeating sampling.
// ------------------=
extern "C" int image_reference_decode(const char *model, const char *vae, const char *latent_path,
                                     const char *output_path, int size, int threads) {
    auto *owner=new_sd_ctx(model,vae,"","","","","",true,false,true,threads,
        SD_TYPE_Q4_0,CUDA_RNG,DISCRETE,true,true,true);
    if(!owner) return 3;
    auto *work=ggml_init({size_t(16*1024*1024+size*size*3*sizeof(float)),nullptr,false});
    if(!work) {free_sd_ctx(owner);return 4;}
    auto *latent=ggml_new_tensor_4d(work,GGML_TYPE_F32,size/8,size/8,4,1);
    FILE *input=std::fopen(latent_path,"rb");
    if(!input||std::fread(latent->data,1,ggml_nbytes(latent),input)!=ggml_nbytes(latent)) return 5;
    std::fclose(input);
    auto *decoded=owner->sd->decode_first_stage(work,latent);
    image_reference_values("decoded",static_cast<const float *>(decoded->data),ggml_nelements(decoded));
    auto *pixels=sd_tensor_to_image(decoded);
    FILE *output=std::fopen(output_path,"wb");
    if(!pixels||!output) return 6;
    std::fprintf(output,"P6\n%d %d\n255\n",size,size);
    const size_t count=size_t(size)*size*3;
    bool saved=std::fwrite(pixels,1,count,output)==count;
    saved=std::fclose(output)==0&&saved;
    free(pixels);ggml_free(work);free_sd_ctx(owner);
    return saved?0:7;
}
