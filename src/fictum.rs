use rkyv::{Archive, Deserialize, Serialize, rancor, util::AlignedVec};

pub const FICTUM_OUTPUT_DATA_MAX_SIZE: usize = 507;
pub const FICTUM_MEM_SIZE: usize = size_of::<Fictum>();

#[derive( Debug, Archive, Deserialize, Serialize)]
#[repr(C)]
pub struct Fictum {
    pub bytes: [u8; FICTUM_OUTPUT_DATA_MAX_SIZE],
    pub len: u16,
    pub id: u8,
}

impl Fictum {
    pub fn from_str(s: &str, id: u8) -> Self {
        let mut bytes = [0u8; FICTUM_OUTPUT_DATA_MAX_SIZE];
        let s_bytes = s.as_bytes();
        
        let len = std::cmp::min(s_bytes.len(), FICTUM_OUTPUT_DATA_MAX_SIZE);
        bytes[..len].copy_from_slice(&s_bytes[..len]);

        Self {
            bytes,
            len: len as u16,
            id
        }
    }
    
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len as usize]).unwrap_or("_default_")
    }

    pub fn as_str_from_archived(archived: &ArchivedFictum) -> &str {
        let len = archived.len.to_native() as usize;
        let bound = std::cmp::min(len, FICTUM_OUTPUT_DATA_MAX_SIZE);
        std::str::from_utf8(&archived.bytes[..bound]).unwrap_or("_default_")
    }

    pub fn to_aligned_vec(&self) -> Result<AlignedVec, String> {
        match rkyv::to_bytes::<rancor::Error>(self) {
            Ok(dt) => Ok(dt),
            Err(e) => Err(e.to_string()) 
        }
    }

    pub fn to_archive<'a>(bytes: &'a [u8]) -> Result<&'a ArchivedFictum, String> {
        match rkyv::access::<ArchivedFictum, rancor::Error>(bytes) {
            Ok(dt) => Ok(dt),
            Err(e) => Err(e.to_string())
        }
    }

}