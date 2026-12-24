//! Fixed output string of up to 507 bytes with an `id` byte.
//!
//! [`Fictum`] stores a UTF-8 payload truncated to the last valid character
//! boundary that fits into [`FICTUM_DATA_MAX_SIZE`] bytes, together with a
//! single `id` byte. All fields are private; reads go through the native or
//! archived getters and the total [`Fictum::as_str`] accessor, which never
//! panics and never substitutes a fallback value.

use rkyv::{Archive, Deserialize, Serialize, rancor, util::AlignedVec};

use crate::error::VfxdError;

/// Maximum payload capacity of [`Fictum`] in bytes.
pub const FICTUM_DATA_MAX_SIZE: usize = 507;

/// Size of [`Fictum`] in bytes (payload plus length and id metadata).
pub const FICTUM_MEM_SIZE: usize = size_of::<Fictum>();

/// A fixed output string of up to 507 UTF-8 bytes with an `id` byte.
///
/// Invariants: `len <= FICTUM_DATA_MAX_SIZE` and `bytes[..len]` is valid
/// UTF-8 for values created through [`Fictum::new`]. Values deserialized from
/// untrusted archives are validated by [`Fictum::access`] and
/// [`Fictum::from_bytes`] before being returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Archive, Deserialize, Serialize)]
#[repr(C)]
pub struct Fictum {
    bytes: [u8; FICTUM_DATA_MAX_SIZE],
    len: u16,
    id: u8,
}

impl Fictum {
    /// Creates a new [`Fictum`] from `s` and stores `id`.
    ///
    /// The payload length is clamped to [`FICTUM_DATA_MAX_SIZE`] bytes and
    /// then moved back to the previous UTF-8 character boundary, so a
    /// multi-byte character is never split. The stored payload is therefore
    /// always valid UTF-8.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::fictum::Fictum;
    ///
    /// let value = Fictum::new("hello", 7);
    /// assert_eq!(value.len(), 5);
    /// assert_eq!(value.id(), 7);
    /// assert_eq!(value.as_str()?, "hello");
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn new(s: &str, id: u8) -> Self {
        let mut len = s.len().min(FICTUM_DATA_MAX_SIZE);
        while len > 0 && !s.is_char_boundary(len) {
            len -= 1;
        }

        let mut bytes = [0_u8; FICTUM_DATA_MAX_SIZE];
        if let Some(source) = s.as_bytes().get(..len) {
            for (destination, source_byte) in bytes.iter_mut().zip(source.iter()) {
                *destination = *source_byte;
            }
        }

        Self {
            bytes,
            // `len <= FICTUM_DATA_MAX_SIZE == 507`, so it always fits in `u16`.
            len: len as u16,
            id,
        }
    }

    /// Returns a shared reference to the underlying payload array.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::fictum::Fictum;
    ///
    /// let value = Fictum::new("abc", 0);
    /// assert_eq!(&value.bytes()[..3], b"abc");
    /// ```
    pub fn bytes(&self) -> &[u8; FICTUM_DATA_MAX_SIZE] {
        &self.bytes
    }

    /// Returns the stored payload length in bytes.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::fictum::Fictum;
    ///
    /// let value = Fictum::new("abc", 0);
    /// assert_eq!(value.len(), 3);
    /// ```
    #[allow(clippy::len_without_is_empty)] // The public API contract exposes `len` only.
    pub fn len(&self) -> usize {
        usize::from(self.len)
    }

    /// Returns the stored `id` byte.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::fictum::Fictum;
    ///
    /// let value = Fictum::new("abc", 9);
    /// assert_eq!(value.id(), 9);
    /// ```
    pub fn id(&self) -> u8 {
        self.id
    }

    /// Returns the stored payload as a string slice.
    ///
    /// The stored length is defensively clamped to [`FICTUM_DATA_MAX_SIZE`]
    /// before slicing. This accessor is total: for any bit pattern it returns
    /// either the text or an error and never panics.
    ///
    /// # Errors
    ///
    /// Returns [`VfxdError::InvalidUtf8`] when the stored payload is not valid
    /// UTF-8, or [`VfxdError::InvalidLength`] if the clamped slice cannot be
    /// resolved (defensive, unreachable for values within capacity).
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::fictum::Fictum;
    ///
    /// let value = Fictum::new("café", 1);
    /// assert_eq!(value.as_str()?, "café");
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn as_str(&self) -> Result<&str, VfxdError> {
        let stored = usize::from(self.len);
        let bound = stored.min(FICTUM_DATA_MAX_SIZE);
        let Some(payload) = self.bytes.get(..bound) else {
            return Err(VfxdError::InvalidLength {
                max: FICTUM_DATA_MAX_SIZE,
                actual: stored,
            });
        };
        let text = core::str::from_utf8(payload)?;
        Ok(text)
    }

    /// Returns the archived payload as a string slice.
    ///
    /// The archived length is clamped to [`FICTUM_DATA_MAX_SIZE`] before
    /// slicing, so forged archive lengths never cause out-of-bounds access.
    ///
    /// # Errors
    ///
    /// Returns [`VfxdError::InvalidUtf8`] when the stored payload is not valid
    /// UTF-8, or [`VfxdError::InvalidLength`] if the clamped slice cannot be
    /// resolved (defensive, unreachable for values within capacity).
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::fictum::Fictum;
    ///
    /// let value = Fictum::new("hello", 7);
    /// let bytes = value.to_aligned_vec()?;
    /// let archived = Fictum::access(&bytes)?;
    /// assert_eq!(Fictum::as_str_from_archived(archived)?, "hello");
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn as_str_from_archived(archived: &ArchivedFictum) -> Result<&str, VfxdError> {
        let stored = usize::from(archived.len.to_native());
        let bound = stored.min(FICTUM_DATA_MAX_SIZE);
        let Some(payload) = archived.bytes.get(..bound) else {
            return Err(VfxdError::InvalidLength {
                max: FICTUM_DATA_MAX_SIZE,
                actual: stored,
            });
        };
        let text = core::str::from_utf8(payload)?;
        Ok(text)
    }

    /// Serializes the value into an aligned rkyv archive.
    ///
    /// # Errors
    ///
    /// Returns [`VfxdError::Archive`] if rkyv serialization fails.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::fictum::Fictum;
    ///
    /// let value = Fictum::new("hello", 7);
    /// let bytes = value.to_aligned_vec()?;
    /// assert_eq!(Fictum::from_bytes(&bytes)?, value);
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn to_aligned_vec(&self) -> Result<AlignedVec, VfxdError> {
        let bytes = rkyv::to_bytes::<rancor::Error>(self)?;
        Ok(bytes)
    }

    /// Deserializes an owned [`Fictum`] from an rkyv archive.
    ///
    /// In addition to rkyv validation, the deserialized `len` is checked to be
    /// at most [`FICTUM_DATA_MAX_SIZE`].
    ///
    /// # Arguments
    ///
    /// * `bytes` - A byte slice containing an rkyv archive.
    ///
    /// # Errors
    ///
    /// Returns [`VfxdError::Archive`] if the archive is malformed or fails
    /// validation, or [`VfxdError::InvalidLength`] if the stored length
    /// exceeds [`FICTUM_DATA_MAX_SIZE`].
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::fictum::Fictum;
    ///
    /// let value = Fictum::new("hello", 7);
    /// let bytes = value.to_aligned_vec()?;
    /// assert_eq!(Fictum::from_bytes(&bytes)?.as_str()?, "hello");
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, VfxdError> {
        let value = rkyv::from_bytes::<Self, rancor::Error>(bytes)?;
        let actual = usize::from(value.len);
        if actual > FICTUM_DATA_MAX_SIZE {
            return Err(VfxdError::InvalidLength {
                max: FICTUM_DATA_MAX_SIZE,
                actual,
            });
        }
        Ok(value)
    }

    /// Validates an archive and borrows the archived [`Fictum`] without
    /// copying.
    ///
    /// In addition to rkyv byte check validation, the archived `len` is
    /// checked to be at most [`FICTUM_DATA_MAX_SIZE`].
    ///
    /// # Arguments
    ///
    /// * `bytes` - A byte slice containing an rkyv archive.
    ///
    /// # Errors
    ///
    /// Returns [`VfxdError::Archive`] if the archive is malformed or fails
    /// validation, or [`VfxdError::InvalidLength`] if the stored length
    /// exceeds [`FICTUM_DATA_MAX_SIZE`].
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::fictum::Fictum;
    ///
    /// let value = Fictum::new("hello", 7);
    /// let bytes = value.to_aligned_vec()?;
    /// let archived = Fictum::access(&bytes)?;
    /// assert_eq!(archived.id(), 7);
    /// assert_eq!(archived.len(), 5);
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn access(bytes: &[u8]) -> Result<&ArchivedFictum, VfxdError> {
        let archived = rkyv::access::<ArchivedFictum, rancor::Error>(bytes)?;
        let actual = usize::from(archived.len.to_native());
        if actual > FICTUM_DATA_MAX_SIZE {
            return Err(VfxdError::InvalidLength {
                max: FICTUM_DATA_MAX_SIZE,
                actual,
            });
        }
        Ok(archived)
    }
}

impl ArchivedFictum {
    /// Returns a shared reference to the archived payload array.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::fictum::Fictum;
    ///
    /// let bytes = Fictum::new("abc", 0).to_aligned_vec()?;
    /// let archived = Fictum::access(&bytes)?;
    /// assert_eq!(&archived.bytes()[..3], b"abc");
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn bytes(&self) -> &[u8; FICTUM_DATA_MAX_SIZE] {
        &self.bytes
    }

    /// Returns the archived payload length in bytes.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::fictum::Fictum;
    ///
    /// let bytes = Fictum::new("abc", 0).to_aligned_vec()?;
    /// let archived = Fictum::access(&bytes)?;
    /// assert_eq!(archived.len(), 3);
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    #[allow(clippy::len_without_is_empty)] // The public API contract exposes `len` only.
    pub fn len(&self) -> usize {
        usize::from(self.len.to_native())
    }

    /// Returns the archived `id` byte.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::fictum::Fictum;
    ///
    /// let bytes = Fictum::new("abc", 9).to_aligned_vec()?;
    /// let archived = Fictum::access(&bytes)?;
    /// assert_eq!(archived.id(), 9);
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn id(&self) -> u8 {
        self.id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Overwrites the archived `len` field of a serialized [`Fictum`].
    fn tamper_archived_len(archive: &mut AlignedVec, new_len: u16) {
        let root = archive
            .len()
            .checked_sub(size_of::<ArchivedFictum>())
            .expect("archive must contain the archived root");
        let len_position = root + core::mem::offset_of!(ArchivedFictum, len);
        let encoded = new_len.to_le_bytes();
        for (offset, byte) in encoded.iter().enumerate() {
            let position = len_position + offset;
            *archive
                .get_mut(position)
                .expect("length field must be inside the archive") = *byte;
        }
    }

    #[test]
    fn new_normal_string() {
        let value = Fictum::new("hello", 42);
        assert_eq!(value.len(), 5);
        assert_eq!(value.id(), 42);
        assert_eq!(value.as_str().expect("valid UTF-8"), "hello");
        assert_eq!(&value.bytes()[..5], b"hello");
    }

    #[test]
    fn new_empty_string() {
        let value = Fictum::new("", 0);
        assert_eq!(value.len(), 0);
        assert_eq!(value.as_str().expect("valid UTF-8"), "");
    }

    #[test]
    fn new_exactly_max_size() {
        let source = "a".repeat(FICTUM_DATA_MAX_SIZE);
        let value = Fictum::new(&source, 1);
        assert_eq!(value.len(), FICTUM_DATA_MAX_SIZE);
        assert_eq!(value.as_str().expect("valid UTF-8"), source);
    }

    #[test]
    fn new_truncates_over_max_size() {
        let source = "a".repeat(FICTUM_DATA_MAX_SIZE + 1);
        let expected = "a".repeat(FICTUM_DATA_MAX_SIZE);
        let value = Fictum::new(&source, 2);
        assert_eq!(value.len(), FICTUM_DATA_MAX_SIZE);
        assert_eq!(value.as_str().expect("valid UTF-8"), expected);
    }

    #[test]
    fn new_keeps_char_boundary_on_truncation() {
        let source = format!("{}é", "a".repeat(FICTUM_DATA_MAX_SIZE - 1));
        assert_eq!(source.len(), FICTUM_DATA_MAX_SIZE + 1);

        let value = Fictum::new(&source, 3);
        assert_eq!(value.len(), FICTUM_DATA_MAX_SIZE - 1);
        let text = value.as_str().expect("valid UTF-8");
        assert_eq!(text, "a".repeat(FICTUM_DATA_MAX_SIZE - 1));
    }

    #[test]
    fn new_never_splits_multibyte_characters() {
        let source = "é".repeat(254);
        assert_eq!(source.len(), 508);

        let value = Fictum::new(&source, 4);
        assert_eq!(value.len(), 506);
        let text = value.as_str().expect("valid UTF-8");
        assert_eq!(text, "é".repeat(253));
    }

    #[test]
    fn new_preserves_id() {
        let value = Fictum::new("payload", 255);
        assert_eq!(value.id(), 255);
    }

    #[test]
    fn round_trip_serialization() {
        let value = Fictum::new("hello", 7);
        let archive = value.to_aligned_vec().expect("serialization must succeed");

        let decoded = Fictum::from_bytes(&archive).expect("deserialization must succeed");
        assert_eq!(decoded, value);
        assert_eq!(decoded.as_str().expect("valid UTF-8"), "hello");
        assert_eq!(decoded.id(), 7);

        let archived = Fictum::access(&archive).expect("access must succeed");
        assert_eq!(archived.len(), 5);
        assert_eq!(archived.id(), 7);
        assert_eq!(&archived.bytes()[..5], b"hello");
        assert_eq!(
            Fictum::as_str_from_archived(archived).expect("valid UTF-8"),
            "hello"
        );
    }

    #[test]
    fn from_bytes_rejects_truncated_and_garbage() {
        assert!(matches!(
            Fictum::from_bytes(&[]),
            Err(VfxdError::Archive(_))
        ));
        assert!(matches!(
            Fictum::from_bytes(b"garbage"),
            Err(VfxdError::Archive(_))
        ));
    }

    #[test]
    fn access_rejects_truncated_and_garbage() {
        assert!(matches!(Fictum::access(&[]), Err(VfxdError::Archive(_))));
        assert!(matches!(
            Fictum::access(b"garbage"),
            Err(VfxdError::Archive(_))
        ));
    }

    #[test]
    fn tampered_len_is_rejected_by_access_and_from_bytes() {
        let mut archive = Fictum::new("hello", 7)
            .to_aligned_vec()
            .expect("serialization must succeed");
        tamper_archived_len(&mut archive, (FICTUM_DATA_MAX_SIZE + 1) as u16);

        assert!(matches!(
            Fictum::access(&archive),
            Err(VfxdError::InvalidLength { max, actual })
                if max == FICTUM_DATA_MAX_SIZE && actual == FICTUM_DATA_MAX_SIZE + 1
        ));
        assert!(matches!(
            Fictum::from_bytes(&archive),
            Err(VfxdError::InvalidLength { max, actual })
                if max == FICTUM_DATA_MAX_SIZE && actual == FICTUM_DATA_MAX_SIZE + 1
        ));
    }

    #[test]
    fn as_str_clamps_forged_native_length() {
        let mut value = Fictum::new("abc", 0);
        value.len = u16::MAX;

        let text = value.as_str().expect("clamped payload is valid UTF-8");
        assert_eq!(text.len(), FICTUM_DATA_MAX_SIZE);
        assert!(text.starts_with("abc"));
    }

    #[test]
    fn as_str_reports_invalid_utf8() {
        let mut value = Fictum::new("abc", 0);
        value.bytes[0] = 0xFF;

        assert!(matches!(value.as_str(), Err(VfxdError::InvalidUtf8(_))));
    }
}
