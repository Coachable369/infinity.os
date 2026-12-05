// Host-only independent reference. Not linked or packaged in InfinityOS.
#include "llama.h"
#include <algorithm>
#include <chrono>
#include <fstream>
#include <iostream>
#include <vector>
// ------------------------=
// FUNC: main
// DESC: Evaluates exact token IDs in the pinned Prism runtime and exports independent F32 logits.
// ------------------=
int main(int argc,char **argv) {
    if(argc!=4) return 2;
    std::ifstream input(argv[2]); std::vector<llama_token> tokens;
    llama_token value;while(input>>value) tokens.push_back(value);
    if(tokens.empty()||tokens.size()>4096) return 3;
    llama_backend_init();auto mp=llama_model_default_params();mp.n_gpu_layers=0;
    auto *model=llama_model_load_from_file(argv[1],mp);if(!model)return 4;
    auto cp=llama_context_default_params();cp.n_ctx=4096;cp.n_batch=1;cp.n_ubatch=1;
    cp.n_threads=4;cp.n_threads_batch=4;cp.type_k=GGML_TYPE_F32;cp.type_v=GGML_TYPE_F32;
    cp.flash_attn_type=LLAMA_FLASH_ATTN_TYPE_DISABLED;
    auto *context=llama_init_from_model(model,cp);if(!context)return 5;
    const auto started=std::chrono::steady_clock::now();
    for(auto token:tokens) {auto batch=llama_batch_get_one(&token,1);if(llama_decode(context,batch))return 6;}
    float *logits=llama_get_logits_ith(context,-1);if(!logits)return 7;
    const int count=llama_vocab_n_tokens(llama_model_get_vocab(model));
    std::ofstream output(argv[3],std::ios::binary);output.write(reinterpret_cast<char*>(logits),count*sizeof(float));
    if(!output)return 8;
    std::cout<<"argmax="<<(std::max_element(logits,logits+count)-logits)<<" vocabulary="<<count
             <<" decode_ms="<<std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::steady_clock::now()-started).count()<<"\n";
    llama_free(context);llama_model_free(model);llama_backend_free();return 0;
}
