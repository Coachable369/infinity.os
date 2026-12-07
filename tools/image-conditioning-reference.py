#!/usr/bin/env python3
"""Independent CPU CLIP reference from original checkpoint; diagnostic only, never an OS dependency."""
import json, os, urllib.request
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
WORK=ROOT/'builds/validation/generation-usability-dec06'
# ------------------------=
# FUNC: main
# DESC: Compares original-checkpoint Transformers CLIP activations with the production engine's exported conditioning, without generating an image or changing native inputs.
# ------------------=
def main():
    assert os.environ.get('INFINITY_BUILD_KIT_ACTIVE')=='1'
    os.environ['HF_HOME']=str(ROOT/'builds/.studio-work/huggingface')
    import numpy as np
    import torch
    from safetensors import safe_open
    from transformers import CLIPTextConfig, CLIPTextModel, CLIPTextModelWithProjection
    torch.set_num_threads(4)
    outputs=[]
    with safe_open(ROOT/'model-cache/sdxl_lightning_4step.safetensors',framework='pt',device='cpu') as source:
        for index in [0,1]:
            folder='text_encoder' if index==0 else 'text_encoder_2'
            config=WORK/(folder+'-config.json')
            if not config.exists():
                config.write_bytes(urllib.request.urlopen('https://huggingface.co/stabilityai/stable-diffusion-xl-base-1.0/resolve/main/'+folder+'/config.json').read())
            cfg=CLIPTextConfig.from_json_file(config)
            model=(CLIPTextModel(cfg) if index==0 else CLIPTextModelWithProjection(cfg)).eval()
            state={}
            prefix='conditioner.embedders.0.transformer.' if index==0 else 'conditioner.embedders.1.model.'
            for key in source.keys():
                if not key.startswith(prefix):continue
                name=key[len(prefix):]
                if name.endswith('position_ids') or name=='logit_scale':continue
                value=source.get_tensor(key).float()
                if index==0:state[name]=value;continue
                if name=='token_embedding.weight':target='text_model.embeddings.token_embedding.weight'
                elif name=='positional_embedding':target='text_model.embeddings.position_embedding.weight'
                elif name=='text_projection':target='text_projection.weight';value=value.T.contiguous()
                elif name.startswith('ln_final.'):target='text_model.final_layer_norm.'+name.split('.')[-1]
                elif name.startswith('transformer.resblocks.'):
                    parts=name.split('.');base='text_model.encoder.layers.'+parts[2]+'.';suffix='.'.join(parts[3:])
                    if suffix.startswith('attn.in_proj_'):
                        ending=suffix.split('_')[-1]
                        for projection,part in zip(['q_proj','k_proj','v_proj'],value.chunk(3,dim=0)):
                            state[base+'self_attn.'+projection+'.'+ending]=part.contiguous()
                        continue
                    target=base+suffix.replace('ln_1.','layer_norm1.').replace('ln_2.','layer_norm2.').replace('attn.out_proj.','self_attn.out_proj.').replace('mlp.c_fc.','mlp.fc1.').replace('mlp.c_proj.','mlp.fc2.')
                else:raise AssertionError(name)
                state[target]=value
            expected_keys=set(model.state_dict())
            state={k.removeprefix("text_model.") if k not in expected_keys and k.removeprefix("text_model.") in expected_keys else k:v for k,v in state.items()}
            model.load_state_dict(state,strict=True);model.float();del state
            # Exact official CLIP IDs for "A dog riding a horse", no tokenizer inference shortcut.
            ids=[49406,320,1929,6765,320,4558,49407]+[49407 if index==0 else 0]*70
            with torch.no_grad():result=model(torch.tensor([ids]),output_hidden_states=True)
            outputs.append(result.hidden_states[-2][0].numpy().copy())
            if index==1:pooled=result.text_embeds[0].numpy().copy()
            del model,result
    expected=np.concatenate(outputs,axis=-1)
    actual=np.fromfile(WORK/'conditioning.f32',dtype='<f4').reshape(77,2048)
    pooled_actual=np.fromfile(WORK/'pooled.f32',dtype='<f4')[:1280]
    evidence={}
    for name,a,b in [('clip_l',actual[:,:768],expected[:,:768]),('clip_g',actual[:,768:],expected[:,768:]),('pooled',pooled_actual,pooled)]:
        evidence[name]={'relative_rms':float(np.linalg.norm(a-b)/np.linalg.norm(b)),'max_abs':float(np.max(np.abs(a-b))),
            'reference_min':float(b.min()),'reference_max':float(b.max()),'actual_min':float(a.min()),'actual_max':float(a.max())}
    expected.astype('<f4').tofile(WORK/'conditioning-torch.f32');pooled.astype('<f4').tofile(WORK/'pooled-torch.f32')
    (WORK/'conditioning-reference.json').write_text(json.dumps(evidence,indent=2)+'\n');print(json.dumps(evidence))
if __name__=='__main__':main()
