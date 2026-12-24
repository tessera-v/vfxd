use rkyv::{Archive, Deserialize, Serialize, rancor::{self, Error}, util::AlignedVec};

pub trait Number {}

impl Number for u8 {}
impl Number for u16 {}
impl Number for u32 {}
impl Number for u64 {}
impl Number for u128 {}

impl Number for i8 {}
impl Number for i16 {}
impl Number for i32 {}
impl Number for i64 {}
impl Number for i128 {}

impl Number for f32 {}
impl Number for f64 {}

#[derive(Debug, Archive, Serialize, Deserialize)]
pub struct Prim<T: Number>(pub T);

impl<T> Prim<T> 
where 
    T: Number,
    T: for<'a> Serialize<rkyv::api::high::HighSerializer<AlignedVec, rkyv::ser::allocator::ArenaHandle<'a>,  Error>>,
    T::Archived: rkyv::Deserialize<T, rkyv::api::high::HighDeserializer<Error>>,
    T::Archived: for<'a> rkyv::bytecheck::CheckBytes<rkyv::api::high::HighValidator<'a, Error>>
{
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        match rkyv::from_bytes::<Self, rancor::Error>(bytes) {
            Ok(dt) => Ok(dt),
            Err(e) => Err(e.to_string())
        }
    }

    pub fn to_bytes<'a>(&'a self) -> Result<AlignedVec, String> {
        match rkyv::to_bytes::<rancor::Error>(self) {
            Ok(dt) => Ok(dt),
            Err(e) => Err(e.to_string())
        }
    }

    pub fn access<'a>(bytes: &'a[u8]) -> Result<&'a ArchivedPrim<T>, String> {
        match rkyv::access::<ArchivedPrim<T>, rancor::Error>(bytes) {
            Ok(dt) => Ok(dt),
            Err(e) => Err(e.to_string())
        } 
    }    
}