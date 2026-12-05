//! Activation lookup matvec for Prism PQ2_0; shared across native architectures.
//! A byte selects the sum of four signed activation lanes. Quantized weights stay packed.
use super::{Error, Tensor};
pub const TABLE_FLOATS: usize = 17408 * 64;

// ------------------------=
// FUNC: prepare
// DESC: Builds at most sixteen four-lane lookup groups per call, bounding both work and scratch to the admitted matrix width.
// ------------------=
pub fn prepare(input: &[f32], table: &mut [f32], cursor: &mut usize) -> Result<bool, Error> {
    let groups=input.len()/4;
    if input.is_empty() || input.len()%128!=0 || input.len()>17408
        || table.len()<input.len()*64 || *cursor>groups { return Err(Error::Format); }
    let end=(*cursor+16).min(groups);
    for group in *cursor..end {
        let values=&input[group*4..group*4+4];
        if !values.iter().all(|v|v.is_finite()) {return Err(Error::Format);}
        let mut left=[0f32;16];let mut right=[0f32;16];
        for code in 0..16 {
            let a=((code&3) as i32-1) as f32;
            let b=((code>>2) as i32-1) as f32;
            left[code]=values[0]*a+values[1]*b;
            right[code]=values[2]*a+values[3]*b;
        }
        let target=&mut table[group*256..group*256+256];
        for high in 0..16 {
            for low in 0..16 {
                target[high*16+low]=left[low]+right[high];
            }
        }
    }
    *cursor=end;
    Ok(end==groups)
}

// ------------------------=
// FUNC: row
// DESC: Computes a packed row with four independent accumulators per 128-weight block and no weight expansion.
// ------------------=
pub fn row(tensor:Tensor<'_>,index:usize,table:&[f32])->Result<f32,Error> {
    let width=tensor.dimensions[0];
    if tensor.kind!=142 || tensor.rank!=2 || width==0 || width>17408 || width%128!=0
        || index>=tensor.dimensions[1] || table.len()<width*64 {return Err(Error::Format);}
    let stride=width/128*34;
    let bytes=tensor.data.get(index*stride..(index+1)*stride).ok_or(Error::Truncated)?;
    let mut total=0f64;
    for (block,data) in bytes.chunks_exact(34).enumerate() {
        let scale=super::super::quant::half(u16::from_le_bytes([data[0],data[1]])) as f64;
        let mut sums=[0f64;4];
        for lane in (0..32).step_by(4) {
            let group=block*32+lane;
            sums[0]+=table[group*256+data[2+lane] as usize] as f64;
            sums[1]+=table[(group+1)*256+data[3+lane] as usize] as f64;
            sums[2]+=table[(group+2)*256+data[4+lane] as usize] as f64;
            sums[3]+=table[(group+3)*256+data[5+lane] as usize] as f64;
        }
        total+=((sums[0]+sums[1])+(sums[2]+sums[3]))*scale;
    }
    let result=total as f32;
    if result.is_finite() {Ok(result)} else {Err(Error::Format)}
}

#[cfg(test)]
mod tests {
    use super::*;
    // ------------------------=
    // FUNC: packed_lookup_matches_independent_dequantization
    // DESC: Checks full packed code coverage, non-unit scales, matrix row boundaries and bounded table preparation against expanded-weight dot products.
    // ------------------=
    #[test]
    fn packed_lookup_matches_independent_dequantization() {
        for width in [128,5120,17408] {
            let mut bytes=vec![0u8;width/128*34*3];
            for (i,block) in bytes.chunks_exact_mut(34).enumerate() {
                block[..2].copy_from_slice(&[0x3555u16,0xbc00,0x4200][i%3].to_le_bytes());
                for (j,byte) in block[2..].iter_mut().enumerate() {*byte=(i*37+j*13) as u8;}
            }
            let input:Vec<f32>=(0..width).map(|i|((i*67%101) as f32-50.)/37.).collect();
            let mut table=vec![f32::NAN;width*64];let mut cursor=0;
            loop {
                let previous=cursor;let ready=prepare(&input,&mut table,&mut cursor).unwrap();
                assert!(cursor>previous&&cursor-previous<=16);
                if ready {break;}
            }
            let tensor=Tensor{name:b"matrix",dimensions:[width,3,1,1],rank:2,kind:142,data:&bytes};
            let mut expanded=vec![0.;width];
            for index in 0..3 {
                super::super::super::quant::row(tensor,index,&mut expanded).unwrap();
                let expected=expanded.iter().zip(&input).map(|(w,x)|(*w**x) as f64).sum::<f64>() as f32;
                let actual=row(tensor,index,&table).unwrap();
                assert!((actual-expected).abs()<0.0002*(1.+expected.abs()),"width={width} actual={actual} expected={expected}");
            }
            assert_eq!(row(tensor,3,&table),Err(Error::Format));
            assert_eq!(row(tensor,0,&table[..table.len()-1]),Err(Error::Format));
        }
        assert_eq!(prepare(&[f32::NAN;128],&mut [0.;8192],&mut 0),Err(Error::Format));
    }
}
