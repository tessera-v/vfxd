use rkyv::{Archive, Deserialize, Serialize, util::AlignedVec};


#[derive(Debug, Clone, Copy, Archive, Deserialize, Serialize)]
#[repr(C)]
pub struct Binary<const N: usize> {
    pub bytes: [u8; N],
}

impl <const N: usize> Binary<N> {
    pub fn to_aligned_vec(&self) -> Result<AlignedVec, String> {
        match rkyv::to_bytes::<rkyv::rancor::Error>(self) {
            Ok(dt) => Ok(dt),
            Err(e) => return Err(e.to_string())
        }
    }

    pub fn save(b: Vec<u8>) -> Self {
        let mut bytes = [0u8; N];

        bytes.copy_from_slice(&b[..N]);

        Self { bytes }
    } 

    pub fn from_bytes(b: &[u8]) -> Result<Binary<N>, String> {
        match rkyv::from_bytes::<Binary<N>, rkyv::rancor::Error>(b) {
            Ok(dt) => Ok(dt),
            Err(e) => return Err(e.to_string())
        }
    }

    pub fn to_f32(&self) -> Vec<f32> {
        self.bytes.chunks_exact(4)
            .map(|chunk| {
                let bits = u32::from_le_bytes(chunk.try_into().unwrap());
                f32::from_bits(bits)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_aligned_vec_success() {
        let array = [1u8; 384];
        let binary = Binary { bytes: array};
        let res = binary.to_aligned_vec();
        assert!(matches!(res, Ok(_)));
    }

    #[test]
    fn save_success() {
        let b =[1u8; 384];
        let b_vec = [1u8; 384].to_vec();
        let bin = Binary::<384>::save(b_vec);
        assert_eq!(bin.bytes, b);
    }
    
    #[test]
    fn to_f32_le_input_success() {
        let f_array = [1f32; 384];
        let f_vec = f_array.to_vec();
        let array: Vec<u8> = f_array.iter().flat_map(|f| f.to_le_bytes()).collect();
        let binary = Binary::<1536>::save(array);
        let res = binary.to_f32();

        assert_eq!(f_vec, res);
    }

    #[test]
    fn to_f32_ne_input_success() {
        let f_array = [1f32; 384];
        let f_vec = f_array.to_vec();
        let array: Vec<u8> = f_array.iter().flat_map(|f| f.to_ne_bytes()).collect();
        let binary = Binary::<1536>::save(array);
        let res = binary.to_f32();

        assert_eq!(f_vec, res);
    }

    #[test]
    fn to_f32_be_input_failed() {
        let f_array = [1f32; 384];
        let f_vec = f_array.to_vec();
        let array: Vec<u8> = f_array.iter().flat_map(|f| f.to_be_bytes()).collect();
        let binary = Binary::<1536>::save(array);
        let res = binary.to_f32();

        assert_ne!(f_vec, res);
    }
}