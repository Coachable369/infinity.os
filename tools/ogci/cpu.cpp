// Standalone CPU adapter for the llama.cpp C API. Input is mode-tab-text.
// Independent sequence IDs and cleared cache between groups. No answer keys.
#include "llama.h"
#ifdef OGCI_BLAS
#include "ggml-blas.h"
#endif
#include <algorithm>
#include <cmath>
#include <iostream>
#include <string>
#include <vector>
#include <stdexcept>

using namespace std;

// ------------------------=
// FUNC: tokens
// DESC: Encode one isolated prompt or candidate without injecting special tokens from prose.
// ------------------=
vector<llama_token> tokens(const llama_vocab *v, const string &s, bool frame) {
    vector<llama_token> out(s.size()+16);
    int n=llama_tokenize(v,s.data(),s.size(),out.data(),out.size(),frame,frame);
    if(n<=0) throw runtime_error("encoding failure");
    out.resize(n);
    return out;
}

// ------------------------=
// FUNC: main
// DESC: Evaluate two constrained label logits or a bounded greedy continuation in CPU memory.
// ------------------=
int main(int argc,char **argv) {
    if(argc!=3) return 2;
#ifdef OGCI_BLAS
    ggml_backend_register(ggml_backend_blas_reg());
#endif
    llama_backend_init();
    auto mp=llama_model_default_params();
    mp.n_gpu_layers=0;
#ifdef OGCI_BLAS
    mp.use_extra_bufts=false;
#endif
    auto model=llama_model_load_from_file(argv[1],mp);
    if(!model) return 3;
    auto vocab=llama_model_get_vocab(model);
    auto cp=llama_context_default_params();
    constexpr int cap=4096, lanes=32;
    cp.n_ctx=cap; cp.n_batch=cap; cp.n_ubatch=2048;
    cp.n_seq_max=lanes; cp.kv_unified=true;
    cp.offload_kqv=false; cp.op_offload=false;
    cp.n_threads=cp.n_threads_batch=stoi(argv[2]);
    auto ctx=llama_init_from_model(model,cp);
    if(!ctx) return 4;
    auto a=tokens(vocab,"A",false),b=tokens(vocab,"B",false);
    if(a.size()!=1||b.size()!=1||a==b) return 5;
    const char* tmpl=llama_model_chat_template(model,nullptr);
    if(!tmpl) return 6;
    cout<<llama_model_n_params(model)<<' '<<llama_model_size(model)<<endl;
    auto batch=llama_batch_init(cap,0,1);
    string line;
    while(getline(cin,line)) {
        int count=stoi(line);
        if(count<1||count>lanes) return 7;
        batch.n_tokens=0;
        llama_memory_clear(llama_get_memory(ctx),false);
        vector<int> sizes;
        int limit=0;
        for(int i=0;i<count;i++){
            if(!getline(cin,line)||line.size()>65536||line.find('\t')==string::npos) return 8;
            limit=stoi(line.substr(0,line.find('\t')));
            if(limit<0||limit>128||(count>1&&limit)) return 9;
            string text=line.substr(line.find('\t')+1);
            llama_chat_message msg={"user",text.c_str()};
            string s(text.size()+4096,' ');
            int len=llama_chat_apply_template(tmpl,&msg,1,true,s.data(),s.size());
            if(len<1||len>int(s.size())) return 10;
            s.resize(len);
            auto ids=tokens(vocab,s,true);
            if(batch.n_tokens+ids.size()+limit>cap) return 11;
            sizes.push_back(ids.size());
            for(int pos=0;pos<int(ids.size());pos++){
                int j=batch.n_tokens++;
                batch.token[j]=ids[pos]; batch.pos[j]=pos;
                batch.n_seq_id[j]=1; batch.seq_id[j][0]=i;
                batch.logits[j]=pos==int(ids.size())-1;
            }
        }
        if(llama_decode(ctx,batch)!=0) return 12;
        if(!limit){
            for(int i=0;i<count;i++){
                auto y=llama_get_logits_ith(ctx,i-count);
                if(!y||!isfinite(y[a[0]]-y[b[0]])) return 13;
                cout<<sizes[i]<<" 0 "<<y[a[0]]-y[b[0]]<<'\n';
            }
        }else{
            int used=0;
            string reply;
            for(int j=0;j<limit;j++){
                auto y=llama_get_logits_ith(ctx,-1);
                auto id=llama_token(max_element(y,y+llama_vocab_n_tokens(vocab))-y);
                if(llama_vocab_is_eog(vocab,id)) break;
                char buf[1024];
                int n=llama_token_to_piece(vocab,id,buf,sizeof(buf),0,false);
                if(n<0) return 14;
                reply.append(buf,n); used++;
                if(reply.find('\n')!=string::npos||j+1==limit) break;
                batch.n_tokens=1;batch.token[0]=id;batch.pos[0]=sizes[0]+j;
                batch.logits[0]=1;
                if(llama_decode(ctx,batch)!=0) return 15;
            }
            cout<<sizes[0]<<' '<<used<<' ';
            for(unsigned char c:reply) cout<<"0123456789abcdef"[c>>4]<<"0123456789abcdef"[c&15];
            cout<<'\n';
        }
        cout.flush();
    }
    llama_batch_free(batch);
    llama_free(ctx);
    llama_model_free(model);
    llama_backend_free();
}
