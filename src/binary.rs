//! Fixed-size raw byte buffer with little-endian `f32` iteration.
//!
//! [`Binary`] owns an inline `[u8; N]` array. It can be constructed from an
//! exact array via [`Binary::new`] or from a byte slice via
//! [`TryFrom<&[u8]>`], serialized with [`Binary::to_aligned_vec`], validated
//! with [`Binary::access`], and deserialized with [`Binary::from_bytes`].

use rkyv::{Archive, Deserialize, Serialize, rancor, util::AlignedVec};

use crate::error::VfxdError;

/// A fixed-size raw byte buffer of length `N`.
///
/// The byte array is private and exposed through [`Binary::bytes`] (native)
/// and [`ArchivedBinary::bytes`] (archived).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Archive, Deserialize, Serialize)]
#[repr(C)]
pub struct Binary<const N: usize> {
    bytes: [u8; N],
}

impl<const N: usize> Binary<N> {
    /// Creates a new [`Binary`] from an exact byte array.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::binary::Binary;
    ///
    /// let binary = Binary::new([1, 2, 3, 4]);
    /// assert_eq!(binary.bytes(), &[1, 2, 3, 4]);
    /// ```
    pub const fn new(bytes: [u8; N]) -> Self {
        Self { bytes }
    }

    /// Returns a shared reference to the underlying byte array.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::binary::Binary;
    ///
    /// let binary = Binary::new([0xAA, 0xBB]);
    /// assert_eq!(binary.bytes(), &[0xAA, 0xBB]);
    /// ```
    pub fn bytes(&self) -> &[u8; N] {
        &self.bytes
    }

    /// Serializes the buffer into an aligned rkyv archive.
    ///
    /// # Errors
    ///
    /// Returns [`VfxdError::Archive`] if rkyv serialization fails.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::binary::Binary;
    ///
    /// let binary = Binary::new([1, 2, 3, 4]);
    /// let bytes = binary.to_aligned_vec()?;
    /// assert_eq!(Binary::<4>::from_bytes(&bytes)?, binary);
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn to_aligned_vec(&self) -> Result<AlignedVec, VfxdError> {
        let bytes = rkyv::to_bytes::<rancor::Error>(self)?;
        Ok(bytes)
    }

    /// Deserializes an owned [`Binary`] from an rkyv archive.
    ///
    /// # Arguments
    ///
    /// * `bytes` - A byte slice containing an rkyv archive.
    ///
    /// # Errors
    ///
    /// Returns [`VfxdError::Archive`] if the archive is malformed or fails
    /// validation.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::binary::Binary;
    ///
    /// let binary = Binary::new([5, 6, 7, 8]);
    /// let bytes = binary.to_aligned_vec()?;
    /// assert_eq!(Binary::<4>::from_bytes(&bytes)?.bytes(), &[5, 6, 7, 8]);
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, VfxdError> {
        let binary = rkyv::from_bytes::<Self, rancor::Error>(bytes)?;
        Ok(binary)
    }

    /// Validates an archive and borrows the archived [`Binary`] without copying.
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
    /// use vfxd::binary::Binary;
    ///
    /// let binary = Binary::new([9, 10, 11, 12]);
    /// let bytes = binary.to_aligned_vec()?;
    /// let archived = Binary::<4>::access(&bytes)?;
    /// assert_eq!(archived.bytes(), &[9, 10, 11, 12]);
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn access(bytes: &[u8]) -> Result<&ArchivedBinary<N>, VfxdError> {
        let archived = rkyv::access::<ArchivedBinary<N>, rancor::Error>(bytes)?;
        Ok(archived)
    }

    /// Iterates over the buffer as little-endian `f32` values.
    ///
    /// The wire format is little-endian: each consecutive group of four bytes
    /// is interpreted with [`u32::from_le_bytes`] and converted with
    /// [`f32::from_bits`]. The iterator yields `floor(N / 4)` values and
    /// ignores the trailing `N % 4` bytes. It performs no allocation.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::binary::Binary;
    ///
    /// let binary = Binary::new([0, 0, 128, 63]);
    /// assert_eq!(binary.iter_f32().collect::<Vec<_>>(), vec![1.0_f32]);
    /// ```
    pub fn iter_f32(&self) -> impl Iterator<Item = f32> + '_ {
        self.bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|chunk| f32::from_bits(u32::from_le_bytes(*chunk)))
    }
}

impl<const N: usize> TryFrom<&[u8]> for Binary<N> {
    type Error = VfxdError;

    /// Copies `bytes` into a new [`Binary`], zero-padding the remaining bytes.
    ///
    /// # Errors
    ///
    /// Returns [`VfxdError::TooLong`] when `bytes.len() > N`; input is never
    /// silently truncated.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::binary::Binary;
    /// use vfxd::error::VfxdError;
    ///
    /// let short = Binary::<4>::try_from(&[1, 2][..])?;
    /// assert_eq!(short.bytes(), &[1, 2, 0, 0]);
    ///
    /// let long = Binary::<4>::try_from(&[1, 2, 3, 4, 5][..]);
    /// assert!(matches!(
    ///     long,
    ///     Err(VfxdError::TooLong { max: 4, actual: 5 })
    /// ));
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    fn try_from(bytes: &[u8]) -> Result<Self, Self::Error> {
        let actual = bytes.len();
        if actual > N {
            return Err(VfxdError::TooLong { max: N, actual });
        }

        let mut out = [0_u8; N];
        for (destination, source) in out.iter_mut().zip(bytes.iter()) {
            *destination = *source;
        }
        Ok(Self { bytes: out })
    }
}

impl<const N: usize> ArchivedBinary<N> {
    /// Returns a shared reference to the archived byte array.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::binary::Binary;
    ///
    /// let bytes = Binary::new([1, 2, 3, 4]).to_aligned_vec()?;
    /// let archived = Binary::<4>::access(&bytes)?;
    /// assert_eq!(archived.bytes(), &[1, 2, 3, 4]);
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn bytes(&self) -> &[u8; N] {
        &self.bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn le_bytes(values: &[f32]) -> Vec<u8> {
        values
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect()
    }

    #[test]
    fn new_and_bytes_expose_exact_array() {
        let binary = Binary::new([1, 2, 3, 4]);
        assert_eq!(binary.bytes(), &[1, 2, 3, 4]);
    }

    #[test]
    fn try_from_short_zero_pads() {
        let binary = Binary::<4>::try_from(&[7, 8][..]).expect("short input must fit");
        assert_eq!(binary.bytes(), &[7, 8, 0, 0]);
    }

    #[test]
    fn try_from_exact_copies_all_bytes() {
        let binary = Binary::<4>::try_from(&[1, 2, 3, 4][..]).expect("exact input must fit");
        assert_eq!(binary.bytes(), &[1, 2, 3, 4]);
    }

    #[test]
    fn try_from_long_returns_too_long() {
        let result = Binary::<4>::try_from(&[1, 2, 3, 4, 5][..]);
        assert!(matches!(
            result,
            Err(VfxdError::TooLong { max: 4, actual: 5 })
        ));
    }

    #[test]
    fn try_from_empty_slice_zero_pads() {
        let binary = Binary::<3>::try_from(&[][..]).expect("empty input must fit");
        assert_eq!(binary.bytes(), &[0, 0, 0]);
    }

    #[test]
    fn zero_capacity_accepts_empty_and_rejects_long() {
        let binary = Binary::<0>::try_from(&[][..]).expect("empty input must fit");
        assert_eq!(binary.bytes(), &[]);

        let result = Binary::<0>::try_from(&[1][..]);
        assert!(matches!(
            result,
            Err(VfxdError::TooLong { max: 0, actual: 1 })
        ));
    }

    #[test]
    fn iter_f32_reads_little_endian_values() {
        let values = [1.0_f32, -0.0, 2.5];
        let raw = le_bytes(&values);
        let bytes: [u8; 12] = raw.as_slice().try_into().expect("12 bytes expected");
        let binary = Binary::new(bytes);

        let decoded: Vec<f32> = binary.iter_f32().collect();
        assert_eq!(decoded, values);
        assert!(decoded[1].is_sign_negative());
    }

    #[test]
    fn iter_f32_ignores_trailing_bytes() {
        let mut raw = le_bytes(&[1.0_f32, 2.5]);
        raw.extend_from_slice(&[0xAA, 0xBB]);
        let bytes: [u8; 10] = raw.as_slice().try_into().expect("10 bytes expected");
        let binary = Binary::new(bytes);

        let decoded: Vec<f32> = binary.iter_f32().collect();
        assert_eq!(decoded, vec![1.0_f32, 2.5]);
    }

    #[test]
    fn iter_f32_on_zero_capacity_is_empty() {
        let binary = Binary::<0>::new([]);
        assert_eq!(binary.iter_f32().count(), 0);
    }

    #[test]
    fn round_trip_serialization_and_deserialization() {
        let binary = Binary::new([1, 2, 3, 4, 5, 6, 7, 8]);
        let archive = binary.to_aligned_vec().expect("serialization must succeed");

        let decoded = Binary::<8>::from_bytes(&archive).expect("deserialization must succeed");
        assert_eq!(decoded, binary);

        let archived = Binary::<8>::access(&archive).expect("access must succeed");
        assert_eq!(archived.bytes(), binary.bytes());
    }

    #[test]
    fn from_bytes_rejects_empty_and_garbage() {
        assert!(matches!(
            Binary::<8>::from_bytes(&[]),
            Err(VfxdError::Archive(_))
        ));
        assert!(matches!(
            Binary::<8>::from_bytes(b"garbage"),
            Err(VfxdError::Archive(_))
        ));
    }

    #[test]
    fn access_rejects_empty_and_garbage() {
        assert!(matches!(
            Binary::<8>::access(&[]),
            Err(VfxdError::Archive(_))
        ));
        assert!(matches!(
            Binary::<8>::access(b"garbage"),
            Err(VfxdError::Archive(_))
        ));
    }
}
