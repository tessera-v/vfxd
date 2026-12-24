use rkyv::{Archive, Deserialize, Serialize, rancor, util::AlignedVec};

pub const VERUM_INPUT_DATA_MAX_SIZE: usize = 2042;
pub const VERUM_INPUT_MEM_SIZE: usize = std::mem::size_of::<Verum>();

#[derive( Debug, Archive, Deserialize, Serialize)]
#[repr(C)]
pub struct Verum {
    pub bytes: [u8; VERUM_INPUT_DATA_MAX_SIZE],
    pub len: u32
}

impl Verum {
    pub fn from_str(s: &str) -> Self {
        let mut bytes = [0u8; VERUM_INPUT_DATA_MAX_SIZE];
        let s_bytes = s.as_bytes();
        
        let len = std::cmp::min(s_bytes.len(), VERUM_INPUT_DATA_MAX_SIZE);
        bytes[..len].copy_from_slice(&s_bytes[..len]);

        Self {
            bytes,
            len: len as u32,
        }
    }
    
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len as usize]).unwrap_or("_default_")
    }

    pub fn as_str_from_archived(archived: &ArchivedVerum) -> &str {
        let len = archived.len.to_native() as usize;
        let bound = std::cmp::min(len, VERUM_INPUT_DATA_MAX_SIZE);
        std::str::from_utf8(&archived.bytes[..bound]).unwrap_or("_default_")
    }

    pub fn to_aligned_vec(&self) -> Result<AlignedVec, String> {
        match rkyv::to_bytes::<rancor::Error>(self) {
            Ok(dt) => Ok(dt),
            Err(e) => Err(e.to_string()) 
        }
    }

    pub fn to_archive<'a>(bytes: &'a [u8]) -> Result<&'a ArchivedVerum, String> {
        match rkyv::access::<ArchivedVerum, rancor::Error>(bytes) {
            Ok(dt) => Ok(dt),
            Err(e) => Err(e.to_string())
        }
    }
}