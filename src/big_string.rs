use rkyv::{Archive, Deserialize, Serialize, rancor, util::AlignedVec};

#[derive(Archive, Debug, Deserialize, Serialize)]
#[repr(C)]
pub struct BigString<const N: usize> {
    pub bytes: [u8; N],
    pub len: u32
}

impl<const N: usize> BigString<N> {
    pub fn from_str(s: &str) -> Self {
        let mut bytes = [0u8; N];
        let s_bytes = s.as_bytes();
        let len = std::cmp::min(s_bytes.len(), N);
        bytes[..N].copy_from_slice(&s_bytes[..len]);

        Self {
            bytes,
            len: len as u32,
        }
    }
    
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len as usize]).unwrap_or("_default_")
    }

    pub fn as_str_from_archived(archived: &ArchivedBigString<N>) -> &str {
        let len = archived.len.to_native() as usize;
        let bound = std::cmp::min(len, N);
        std::str::from_utf8(&archived.bytes[..bound]).unwrap_or("_default_")
    }

    pub fn to_aligned_vec(&self) -> Result<AlignedVec, Box<dyn std::error::Error>> {
        let res = rkyv::to_bytes::<rancor::Error>(self)?;
        Ok(res)
    }

    pub fn access<'a>(b: &'a [u8]) -> Result<&'a ArchivedBigString<N>, Box<dyn std::error::Error>> {
        let res = rkyv::access::<ArchivedBigString<N>, rancor::Error>(b)?;
        Ok(res)
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Result<BigString<N>, Vec<u8>> {
        match rkyv::from_bytes::<BigString<N>, rancor::Error>(&bytes) {
            Ok(dt) => Ok(dt),
            Err(_) => Err(bytes)
        }
    }
}
