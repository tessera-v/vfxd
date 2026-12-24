use rkyv::{Archive, Deserialize, Serialize, rancor, util::AlignedVec};

#[derive( Debug, Clone, Copy, PartialEq, Eq, Archive, Deserialize, Serialize)]
#[repr(C)]
pub struct FixedString<const N: usize> {
    pub bytes: [u8; N],
    pub len: u8
}

impl <const N: usize> FixedString<N> {
    pub fn from_str(s: &str) -> Self {
        if N > u8::MAX as usize {
            panic!("[FixedString] String length cannot exceed 255 bytes");
        }
        let mut bytes = [0u8; N];
        let s_bytes = s.as_bytes();
        let len = std::cmp::min(s_bytes.len(), N);

        for i in 0..len {
            let byte = s_bytes[i];
            if byte.is_ascii() {
                bytes[i] = byte;
            } else {
                bytes[i] = b'?';
            }
        }

        Self {
            bytes,
            len: len as u8,
        }
    }
    
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len as usize]).unwrap_or("_default_")
    }

    pub fn as_str_from_archived(archived: &ArchivedFixedString<N>) -> &str {
        let len = archived.len as usize;
        let bound = std::cmp::min(len, N);
        std::str::from_utf8(&archived.bytes[..bound]).unwrap_or("_default_")
    }

    pub fn to_aligned_vec(&self) -> Result<AlignedVec, String> {
        match rkyv::to_bytes::<rancor::Error>(self) {
            Ok(dt) => Ok(dt),
            Err(e) => return Err(e.to_string())
        }
    }
}