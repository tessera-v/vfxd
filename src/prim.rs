//! Fixed-size wrapper around a single numeric primitive.
//!
//! [`Prim`] stores one numeric value using a private tuple field and exposes
//! zero-copy rkyv serialization, validation and deserialization. The set of
//! supported primitives is closed through a sealed [`Number`] trait.

use rkyv::{Archive, Deserialize, Serialize, rancor, util::AlignedVec};

use crate::error::VfxdError;

/// Private sealing module for [`Number`].
///
/// The trait is public inside this private module so that implementations can
/// be written in this file, while downstream crates cannot name it and cannot
/// implement [`Number`] for their own types.
mod sealed {
    /// Conversion from an archived primitive back to its native value.
    pub trait Sealed {
        /// The archived representation of this primitive.
        type Archived;

        /// Converts `archived` back into the native primitive value.
        fn from_archived(archived: &Self::Archived) -> Self;
    }
}

macro_rules! impl_sealed_copy {
    ($($ty:ty),* $(,)?) => {
        $(
            impl sealed::Sealed for $ty {
                type Archived = <$ty as Archive>::Archived;

                fn from_archived(archived: &Self::Archived) -> Self {
                    *archived
                }
            }
        )*
    };
}

macro_rules! impl_sealed_native {
    ($($ty:ty),* $(,)?) => {
        $(
            impl sealed::Sealed for $ty {
                type Archived = <$ty as Archive>::Archived;

                fn from_archived(archived: &Self::Archived) -> Self {
                    archived.to_native()
                }
            }
        )*
    };
}

// Single-byte primitives archive to themselves (`ArchivedU8 = u8`, no wrapper).
impl_sealed_copy!(u8, i8);

// Multibyte primitives archive to little-endian `rend` newtypes with
// `to_native()`.
impl_sealed_native!(u16, u32, u64, u128, i16, i32, i64, i128, f32, f64);

/// Marker trait for primitive types supported by [`Prim`].
///
/// This trait is sealed: it is implemented only for the twelve primitive
/// numeric types (`u8`, `u16`, `u32`, `u64`, `u128`, `i8`, `i16`, `i32`,
/// `i64`, `i128`, `f32`, `f64`) and cannot be implemented downstream.
pub trait Number: sealed::Sealed {}

macro_rules! impl_number {
    ($($ty:ty),* $(,)?) => {
        $(
            impl Number for $ty {}
        )*
    };
}

impl_number!(u8, u16, u32, u64, u128, i8, i16, i32, i64, i128, f32, f64);

/// A fixed-size wrapper around a single numeric primitive.
///
/// The wrapped value is private and accessible through [`Prim::value`] on the
/// native type or [`ArchivedPrim::value`] on the archived type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Archive, Serialize, Deserialize)]
pub struct Prim<T: Number>(T);

impl<T: Number> Prim<T> {
    /// Creates a new [`Prim`] wrapping `value`.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::prim::Prim;
    ///
    /// let value = Prim::new(42_u32);
    /// assert_eq!(*value.value(), 42);
    /// ```
    pub fn new(value: T) -> Self {
        Self(value)
    }

    /// Returns a shared reference to the wrapped native value.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::prim::Prim;
    ///
    /// let value = Prim::new(-1_i8);
    /// assert_eq!(*value.value(), -1);
    /// ```
    pub fn value(&self) -> &T {
        &self.0
    }
}

/// Serialization, validation and deserialization methods for [`Prim`].
///
/// The `where` clause mirrors the bounds required by rkyv's high-level API:
/// `T` must serialize into an [`AlignedVec`] through the high serializer,
/// and `T::Archived` must deserialize through the high deserializer and
/// implement byte check validation through the high validator. These bounds
/// hold for all twelve primitive types implementing [`Number`].
impl<T> Prim<T>
where
    T: Number,
    T: for<'a> Serialize<
        rkyv::api::high::HighSerializer<
            AlignedVec,
            rkyv::ser::allocator::ArenaHandle<'a>,
            rancor::Error,
        >,
    >,
    <T as Archive>::Archived:
        rkyv::Deserialize<T, rkyv::api::high::HighDeserializer<rancor::Error>>,
    <T as Archive>::Archived:
        for<'a> rkyv::bytecheck::CheckBytes<rkyv::api::high::HighValidator<'a, rancor::Error>>,
{
    /// Deserializes an owned [`Prim`] from an rkyv archive.
    ///
    /// # Arguments
    ///
    /// * `bytes` - A validated archive produced by [`Self::to_aligned_vec`].
    ///
    /// # Errors
    ///
    /// Returns [`VfxdError::Archive`] if the archive is malformed or fails
    /// validation.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::prim::Prim;
    ///
    /// let value = Prim::new(7_u16);
    /// let bytes = value.to_aligned_vec()?;
    /// assert_eq!(Prim::<u16>::from_bytes(&bytes)?, value);
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, VfxdError> {
        let value = rkyv::from_bytes::<Self, rancor::Error>(bytes)?;
        Ok(value)
    }

    /// Serializes the value into an aligned rkyv archive buffer.
    ///
    /// # Errors
    ///
    /// Returns [`VfxdError::Archive`] if rkyv serialization fails.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::prim::Prim;
    ///
    /// let value = Prim::new(1.5_f64);
    /// let bytes = value.to_aligned_vec()?;
    /// assert_eq!(Prim::<f64>::from_bytes(&bytes)?, value);
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn to_aligned_vec(&self) -> Result<AlignedVec, VfxdError> {
        let bytes = rkyv::to_bytes::<rancor::Error>(self)?;
        Ok(bytes)
    }

    /// Validates an archive and borrows the archived [`Prim`] without copying.
    ///
    /// # Arguments
    ///
    /// * `bytes` - A byte slice containing an rkyv archive.
    ///
    /// # Errors
    ///
    /// Returns [`VfxdError::Archive`] if the archive is malformed or fails
    /// byte check validation.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::prim::Prim;
    ///
    /// let value = Prim::new(9_i32);
    /// let bytes = value.to_aligned_vec()?;
    /// let archived = Prim::<i32>::access(&bytes)?;
    /// assert_eq!(archived.value(), 9);
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn access(bytes: &[u8]) -> Result<&ArchivedPrim<T>, VfxdError> {
        let archived = rkyv::access::<ArchivedPrim<T>, rancor::Error>(bytes)?;
        Ok(archived)
    }
}

impl<T> ArchivedPrim<T>
where
    T: Number + Archive<Archived = <T as sealed::Sealed>::Archived>,
{
    /// Returns the native value stored in the archived [`Prim`].
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::prim::Prim;
    ///
    /// let bytes = Prim::new(3_u32).to_aligned_vec()?;
    /// let archived = Prim::<u32>::access(&bytes)?;
    /// assert_eq!(archived.value(), 3_u32);
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn value(&self) -> T {
        <T as sealed::Sealed>::from_archived(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_number_types_implement_marker() {
        fn assert_number<T: Number>() {}

        assert_number::<u8>();
        assert_number::<u16>();
        assert_number::<u32>();
        assert_number::<u64>();
        assert_number::<u128>();
        assert_number::<i8>();
        assert_number::<i16>();
        assert_number::<i32>();
        assert_number::<i64>();
        assert_number::<i128>();
        assert_number::<f32>();
        assert_number::<f64>();
    }

    #[test]
    fn round_trip_u8() {
        let prim = Prim::new(0xA5_u8);
        let bytes = prim.to_aligned_vec().expect("serialization must succeed");

        let decoded = Prim::<u8>::from_bytes(&bytes).expect("deserialization must succeed");
        assert_eq!(decoded, prim);
        assert_eq!(*decoded.value(), 0xA5);

        let archived = Prim::<u8>::access(&bytes).expect("access must succeed");
        assert_eq!(archived.value(), 0xA5);
    }

    #[test]
    fn round_trip_i32() {
        let prim = Prim::new(-123_456_i32);
        let bytes = prim.to_aligned_vec().expect("serialization must succeed");

        let decoded = Prim::<i32>::from_bytes(&bytes).expect("deserialization must succeed");
        assert_eq!(decoded, prim);
        assert_eq!(*decoded.value(), -123_456);

        let archived = Prim::<i32>::access(&bytes).expect("access must succeed");
        assert_eq!(archived.value(), -123_456);
    }

    #[test]
    fn round_trip_f64() {
        let prim = Prim::new(2.5_f64);
        let bytes = prim.to_aligned_vec().expect("serialization must succeed");

        let decoded = Prim::<f64>::from_bytes(&bytes).expect("deserialization must succeed");
        assert_eq!(decoded, prim);
        assert_eq!(*decoded.value(), 2.5);

        let archived = Prim::<f64>::access(&bytes).expect("access must succeed");
        assert_eq!(archived.value(), 2.5);
    }

    #[test]
    fn from_bytes_rejects_empty_and_garbage() {
        let empty = Prim::<i32>::from_bytes(&[]);
        assert!(matches!(empty, Err(VfxdError::Archive(_))));

        let garbage = Prim::<f64>::from_bytes(&[0xFF, 0x00, 0xAB]);
        assert!(matches!(garbage, Err(VfxdError::Archive(_))));
    }

    #[test]
    fn access_rejects_empty_and_garbage() {
        let empty = Prim::<i32>::access(&[]);
        assert!(matches!(empty, Err(VfxdError::Archive(_))));

        let garbage = Prim::<f64>::access(&[0xFF, 0x00, 0xAB]);
        assert!(matches!(garbage, Err(VfxdError::Archive(_))));
    }

    #[test]
    fn access_borrows_archived_value() {
        let prim = Prim::new(11_u32);
        let bytes = prim.to_aligned_vec().expect("serialization must succeed");
        let archived = Prim::<u32>::access(&bytes).expect("access must succeed");
        assert_eq!(archived.value(), 11);
    }
}
