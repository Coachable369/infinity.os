//! Bounded Qwen-only prompt tiles. Every attention lane sees its own causal prefix.
use super::*;
use core::sync::atomic::{AtomicUsize, Ordering};
pub(super) const TOKENS: usize = 8;
pub(super) const WORK_FLOATS: usize = TOKENS * (WIDTH * 4 + KV_WIDTH * 2 + HIDDEN * 3 + 128);

pub(super) struct Batch<'a> {
    pub count: usize,
    rotary: &'a mut [[[f32; 2]; 64]],
    layer: usize, phase: u8, lane: usize, cursor: usize,
    x: &'a mut [f32], norm: &'a mut [f32], q: &'a mut [f32], attention: &'a mut [f32],
    k: &'a mut [f32], v: &'a mut [f32], gate: &'a mut [f32], up: &'a mut [f32], cache: &'a mut [f32],
}
impl<'a> Batch<'a> {
    // ------------------------=
    // FUNC: new
    // DESC: Partitions caller-owned scratch once; no inference allocation or global mutable activations.
    // ------------------=
    pub fn new(work: &'a mut [f32], w: &Weights<'_>) -> Self {
        let (angles, work) = work.split_at_mut(TOKENS * 128);
        let (pairs, _) = angles.as_chunks_mut::<2>();
        let (rotary, _) = pairs.as_chunks_mut::<64>();
        let (x, rest)=work.split_at_mut(TOKENS*w.width);
        let (norm, rest)=rest.split_at_mut(TOKENS*w.width);
        let (q, rest)=rest.split_at_mut(TOKENS*w.heads*128);
        let (attention, rest)=rest.split_at_mut(TOKENS*w.heads*128);
        let (k, rest)=rest.split_at_mut(TOKENS*w.kv_width);
        let (v, rest)=rest.split_at_mut(TOKENS*w.kv_width);
        let (gate, rest)=rest.split_at_mut(TOKENS*w.hidden);
        let (up, rest)=rest.split_at_mut(TOKENS*w.hidden);
        let (cache, _)=rest.split_at_mut(TOKENS*HIDDEN);
        Self{rotary,count:0,layer:0,phase:0,lane:0,cursor:0,x,norm,q,attention,k,v,gate,up,cache}
    }
    // ------------------------=
    // FUNC: begin
    // DESC: Validates all token IDs before staging one nonpredictive batch.
    // ------------------=
    pub fn begin(&mut self,w:&Weights<'_>,tokens:&[u32],position:usize,freq:&[f32;64])->Result<(),Error> {
        if tokens.len()>TOKENS || tokens.iter().any(|id|*id as usize>=w.vocabulary){return Err(Error::Format);}
        for (lane,token) in tokens.iter().enumerate() {
            self.rotary[lane] = core::array::from_fn(|i| {
                let angle = (position + lane) as f32 * freq[i];
                [libm::sinf(angle), libm::cosf(angle)]
            });
            quant::row(w.embedding,*token as usize,&mut self.x[lane*w.width..(lane+1)*w.width])?;
        }
        self.count=tokens.len();self.layer=0;self.phase=0;self.lane=0;self.cursor=0;Ok(())
    }
    // ------------------------=
    // FUNC: step
    // DESC: Advances one bounded projection tile or one token-local phase; positions commit only after every layer succeeds.
    // ------------------=
    pub fn step(&mut self,w:&Weights<'_>,kv:&mut[f32],capacity:usize,position:usize)->Result<bool,Error> {
        let layer=w.layers[self.layer];let lane=self.lane;
        let x=lane*w.width..(lane+1)*w.width;let h=lane*w.hidden..(lane+1)*w.hidden;
        let a=lane*w.heads*128..(lane+1)*w.heads*128;
        let k=lane*w.kv_width..(lane+1)*w.kv_width;
        let matrix=match self.phase {
            1=>Some((layer.q,&*self.norm,&mut *self.q)),
            2=>Some((layer.k,&*self.norm,&mut *self.k)),
            3=>Some((layer.v,&*self.norm,&mut *self.v)),
            6=>Some((layer.attention,&*self.attention,&mut *self.norm)),
            8=>Some((layer.gate,&*self.norm,&mut *self.gate)),
            9=>Some((layer.up,&*self.norm,&mut *self.up)),
            11=>Some((layer.down,&*self.gate,&mut *self.norm)),_=>None,
        };
        if let Some((tensor,input,output))=matrix {
            if rows(tensor,input,output,self.cache,self.count,&mut self.cursor)? {self.phase+=1;}
            return Ok(false);
        }
        match self.phase {
            0=>rms_epsilon(&self.x[x.clone()],&mut self.norm[x.clone()],layer.norm,1e-6)?,
            4=>{
                let mut scratch=[0f32;WIDTH];
                if let Some(bias)=layer.biases {
                    projection_bias(&mut self.q[a.clone()],bias[0],&mut scratch)?;
                    projection_bias(&mut self.k[k.clone()],bias[1],&mut scratch)?;
                    projection_bias(&mut self.v[k.clone()],bias[2],&mut scratch)?;
                }
                neox_rope(&mut self.q[a.clone()], &self.rotary[lane]);
                neox_rope(&mut self.k[k.clone()], &self.rotary[lane]);
                let offset=(self.layer*capacity+position+lane)*w.kv_width*2;
                kv[offset..offset+w.kv_width].copy_from_slice(&self.k[k.clone()]);
                kv[offset+w.kv_width..offset+2*w.kv_width].copy_from_slice(&self.v[k]);
            },
            5=>{
                let end=(self.cursor+6).min(w.heads);
                attend_coder_batch(&self.q[a.clone()],&kv[self.layer*capacity*w.kv_width*2..],
                    &mut self.attention[a],position+lane,self.cursor,end,w.kv_width);
                self.cursor=end;
                if end<w.heads {return Ok(false);}self.cursor=0;
            },
            7=>{
                residual_add(&mut self.x[x.clone()],&self.norm[x.clone()]);
                rms_epsilon(&self.x[x.clone()],&mut self.norm[x],layer.ffn_norm,1e-6)?;
            },
            10=>{
                #[cfg(target_arch="aarch64")]
                unsafe {
                    extern "C" {
                        // ------------------------=
                        // FUNC: infinity_swiglu
                        // DESC: Calls the shared native gated activation kernel.
                        // ------------------=
                        fn infinity_swiglu(gate:*mut f32,up:*const f32,count:usize);
                    }
                    infinity_swiglu(self.gate[h.clone()].as_mut_ptr(),self.up[h].as_ptr(),w.hidden);
                }
                #[cfg(not(target_arch="aarch64"))]
                for i in h {self.gate[i]=self.up[i]*self.gate[i]/(1.0+libm::expf(-self.gate[i]));}
            },
            12=>residual_add(&mut self.x[x.clone()],&self.norm[x]),
            _=>return Err(Error::Format),
        }
        self.lane+=1;
        if self.lane==self.count {
            self.lane=0;self.phase+=1;
            if self.phase==13 {self.layer+=1;self.phase=0;return Ok(self.layer==w.layer_count);}
        }
        Ok(false)
    }
}

// ------------------------=
// FUNC: rows
// DESC: Reuses cache-resident weight rows across prompt lanes, joining all disjoint outputs before yielding through the unchanged worker reservation policy.
// ------------------=
fn rows(t:Tensor<'_>,input:&[f32],output:&mut[f32],cache:&mut[f32],count:usize,cursor:&mut usize)->Result<bool,Error> {
    let width=t.dimensions[0];let height=t.dimensions[1];
    if width>HIDDEN || input.len()<width*count || output.len()<height*count || !matches!(t.kind,12|14){return Err(Error::Format);}
    struct Job<'a>{t:Tensor<'a>,input:&'a[f32],output:*mut f32,cache:*mut f32,count:usize,next:AtomicUsize,end:usize}
    // ------------------------=
    // FUNC: tile
    // DESC: Claims unique sixteen-row tiles; all workers read the same immutable per-lane activation cache.
    // ------------------=
    unsafe extern "C" fn tile(context:*mut core::ffi::c_void) {
        let job=&*(context as *const Job<'_>);let width=job.t.dimensions[0];let height=job.t.dimensions[1];
        #[cfg(not(target_arch="aarch64"))]
        let mut scratch=[0f32;HIDDEN];
        loop {
            let row=job.next.fetch_add(16,Ordering::Relaxed);if row>=job.end{return;}
            let rows=(job.end-row).min(16);
            #[cfg(target_arch="aarch64")]
            {
                extern "C" {
                    // ------------------------=
                    // FUNC: infinity_qwen_prompt_rows
                    // DESC: Projects prompt lanes through the shared cached native dot kernel.
                    // ------------------=
                    fn infinity_qwen_prompt_rows(kind:u32,data:*const u8,input:*const f32,cache:*mut f32,cache_stride:usize,width:usize,rows:usize,lanes:usize,output:*mut f32,output_stride:usize);
                }
                let bytes=if job.t.kind==12{144}else{210};
                infinity_qwen_prompt_rows(job.t.kind,job.t.data.as_ptr().add(row*(width/256)*bytes),
                    job.input.as_ptr(),job.cache,HIDDEN,width,rows,job.count,job.output.add(row),height);
            }
            #[cfg(not(target_arch="aarch64"))]
            for r in row..row+rows {
                quant::row(job.t,r,&mut scratch[..width]).unwrap();
                for lane in 0..job.count {
                    let value=scratch[..width].iter().zip(&job.input[lane*width..(lane+1)*width]).map(|(a,b)|a*b).sum();
                    job.output.add(lane*height+r).write(value);
                }
            }
        }
    }
    #[cfg(target_arch="aarch64")]
    if *cursor==0 {
        unsafe {
            extern "C" {
                // ------------------------=
                // FUNC: infinity_qwen_dot_rows_cached
                // DESC: Prepares lane-local activation quantization before parallel read-only projection.
                // ------------------=
                fn infinity_qwen_dot_rows_cached(kind:u32,data:*const u8,input:*const f32,width:usize,rows:usize,output:*mut f32,scratch:*mut f32,refresh:i32);
            }
            for lane in 0..count {
                infinity_qwen_dot_rows_cached(t.kind,t.data.as_ptr(),input.as_ptr().add(lane*width),width,0,
                    output.as_mut_ptr(),cache.as_mut_ptr().add(lane*HIDDEN),1);
            }
        }
    }
    let end=(*cursor+4096.min(16384 / count)).min(height);
    let mut job=Job{t,input,output:output.as_mut_ptr(),cache:cache.as_mut_ptr(),count,next:AtomicUsize::new(*cursor),end};
    unsafe{super::super::workers::bonsai_parallel(tile,(&mut job as *mut Job<'_>).cast());}
    *cursor=if end==height{0}else{end};Ok(end==height)
}
