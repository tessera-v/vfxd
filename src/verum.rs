//! Fixed input string of up to 2046 bytes (2 KiB struct).
//!
//! [`Verum`] stores a UTF-8 payload truncated to the last valid character
//! boundary that fits into [`VERUM_DATA_MAX_SIZE`] bytes. All fields are
//! private; reads go through the native or archived getters and the total
//! [`Verum::as_str`] accessor, which never panics and never substitutes a
//! fallback value.

use rkyv::{Archive, Deserialize, Serialize, rancor, util::AlignedVec};

use crate::error::VfxdError;

/// Maximum payload capacity of [`Verum`] in bytes.
pub const VERUM_DATA_MAX_SIZE: usize = 2046;

/// Size of [`Verum`] in bytes (payload plus length metadata).
pub const VERUM_MEM_SIZE: usize = size_of::<Verum>();

/// A fixed input string of up to 2046 UTF-8 bytes.
///
/// With `#[repr(C)]` the struct occupies exactly 2048 bytes (2 KiB):
/// 2046 payload bytes plus a 2-byte length field. Invariants: `len <= 2046`
/// and `bytes[..len]` is valid UTF-8 for values created through
/// [`From<&str>`]. Values deserialized from untrusted archives are validated
/// by [`Verum::access`] and [`Verum::from_bytes`] before being returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Archive, Deserialize, Serialize)]
#[repr(C)]
pub struct Verum {
    bytes: [u8; VERUM_DATA_MAX_SIZE],
    len: u16,
}

impl From<&str> for Verum {
    /// Creates a new [`Verum`] from `s`.
    ///
    /// The payload length is clamped to [`VERUM_DATA_MAX_SIZE`] bytes and
    /// then moved back to the previous UTF-8 character boundary, so a
    /// multi-byte character is never split. The stored payload is therefore
    /// always valid UTF-8.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::verum::Verum;
    ///
    /// let value = Verum::from("hello");
    /// assert_eq!(value.len(), 5);
    /// assert_eq!(value.as_str()?, "hello");
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    fn from(s: &str) -> Self {
        let mut len = s.len().min(VERUM_DATA_MAX_SIZE);
        while len > 0 && !s.is_char_boundary(len) {
            len -= 1;
        }

        let mut bytes = [0_u8; VERUM_DATA_MAX_SIZE];
        if let Some(source) = s.as_bytes().get(..len) {
            for (destination, source_byte) in bytes.iter_mut().zip(source.iter()) {
                *destination = *source_byte;
            }
        }

        Self {
            bytes,
            // `len <= VERUM_DATA_MAX_SIZE == 2046`, so it always fits in `u16`.
            len: len as u16,
        }
    }
}

impl Verum {
    /// Returns a shared reference to the underlying payload array.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::verum::Verum;
    ///
    /// let value = Verum::from("abc");
    /// assert_eq!(&value.bytes()[..3], b"abc");
    /// ```
    pub fn bytes(&self) -> &[u8; VERUM_DATA_MAX_SIZE] {
        &self.bytes
    }

    /// Returns the stored payload length in bytes.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::verum::Verum;
    ///
    /// let value = Verum::from("abc");
    /// assert_eq!(value.len(), 3);
    /// ```
    #[allow(clippy::len_without_is_empty)] // The public API contract exposes `len` only.
    pub fn len(&self) -> usize {
        usize::from(self.len)
    }

    /// Returns the stored payload as a string slice.
    ///
    /// The stored length is defensively clamped to [`VERUM_DATA_MAX_SIZE`]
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
    /// use vfxd::verum::Verum;
    ///
    /// let value = Verum::from("café");
    /// assert_eq!(value.as_str()?, "café");
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn as_str(&self) -> Result<&str, VfxdError> {
        let stored = usize::from(self.len);
        let bound = stored.min(VERUM_DATA_MAX_SIZE);
        let Some(payload) = self.bytes.get(..bound) else {
            return Err(VfxdError::InvalidLength {
                max: VERUM_DATA_MAX_SIZE,
                actual: stored,
            });
        };
        let text = core::str::from_utf8(payload)?;
        Ok(text)
    }

    /// Returns the archived payload as a string slice.
    ///
    /// The archived length is clamped to [`VERUM_DATA_MAX_SIZE`] before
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
    /// use vfxd::verum::Verum;
    ///
    /// let value = Verum::from("hello");
    /// let bytes = value.to_aligned_vec()?;
    /// let archived = Verum::access(&bytes)?;
    /// assert_eq!(Verum::as_str_from_archived(archived)?, "hello");
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn as_str_from_archived(archived: &ArchivedVerum) -> Result<&str, VfxdError> {
        let stored = usize::from(archived.len.to_native());
        let bound = stored.min(VERUM_DATA_MAX_SIZE);
        let Some(payload) = archived.bytes.get(..bound) else {
            return Err(VfxdError::InvalidLength {
                max: VERUM_DATA_MAX_SIZE,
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
    /// use vfxd::verum::Verum;
    ///
    /// let value = Verum::from("hello");
    /// let bytes = value.to_aligned_vec()?;
    /// assert_eq!(Verum::from_bytes(&bytes)?, value);
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn to_aligned_vec(&self) -> Result<AlignedVec, VfxdError> {
        let bytes = rkyv::to_bytes::<rancor::Error>(self)?;
        Ok(bytes)
    }

    /// Deserializes an owned [`Verum`] from an rkyv archive.
    ///
    /// In addition to rkyv validation, the deserialized `len` is checked to be
    /// at most [`VERUM_DATA_MAX_SIZE`].
    ///
    /// # Arguments
    ///
    /// * `bytes` - A byte slice containing an rkyv archive.
    ///
    /// # Errors
    ///
    /// Returns [`VfxdError::Archive`] if the archive is malformed or fails
    /// validation, or [`VfxdError::InvalidLength`] if the stored length
    /// exceeds [`VERUM_DATA_MAX_SIZE`].
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::verum::Verum;
    ///
    /// let value = Verum::from("hello");
    /// let bytes = value.to_aligned_vec()?;
    /// assert_eq!(Verum::from_bytes(&bytes)?.as_str()?, "hello");
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, VfxdError> {
        let value = rkyv::from_bytes::<Self, rancor::Error>(bytes)?;
        let actual = usize::from(value.len);
        if actual > VERUM_DATA_MAX_SIZE {
            return Err(VfxdError::InvalidLength {
                max: VERUM_DATA_MAX_SIZE,
                actual,
            });
        }
        Ok(value)
    }

    /// Validates an archive and borrows the archived [`Verum`] without
    /// copying.
    ///
    /// In addition to rkyv byte check validation, the archived `len` is
    /// checked to be at most [`VERUM_DATA_MAX_SIZE`].
    ///
    /// # Arguments
    ///
    /// * `bytes` - A byte slice containing an rkyv archive.
    ///
    /// # Errors
    ///
    /// Returns [`VfxdError::Archive`] if the archive is malformed or fails
    /// validation, or [`VfxdError::InvalidLength`] if the stored length
    /// exceeds [`VERUM_DATA_MAX_SIZE`].
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::verum::Verum;
    ///
    /// let value = Verum::from("hello");
    /// let bytes = value.to_aligned_vec()?;
    /// let archived = Verum::access(&bytes)?;
    /// assert_eq!(archived.len(), 5);
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn access(bytes: &[u8]) -> Result<&ArchivedVerum, VfxdError> {
        let archived = rkyv::access::<ArchivedVerum, rancor::Error>(bytes)?;
        let actual = usize::from(archived.len.to_native());
        if actual > VERUM_DATA_MAX_SIZE {
            return Err(VfxdError::InvalidLength {
                max: VERUM_DATA_MAX_SIZE,
                actual,
            });
        }
        Ok(archived)
    }
}

impl ArchivedVerum {
    /// Returns a shared reference to the archived payload array.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::verum::Verum;
    ///
    /// let bytes = Verum::from("abc").to_aligned_vec()?;
    /// let archived = Verum::access(&bytes)?;
    /// assert_eq!(&archived.bytes()[..3], b"abc");
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn bytes(&self) -> &[u8; VERUM_DATA_MAX_SIZE] {
        &self.bytes
    }

    /// Returns the archived payload length in bytes.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::verum::Verum;
    ///
    /// let bytes = Verum::from("abc").to_aligned_vec()?;
    /// let archived = Verum::access(&bytes)?;
    /// assert_eq!(archived.len(), 3);
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    #[allow(clippy::len_without_is_empty)] // The public API contract exposes `len` only.
    pub fn len(&self) -> usize {
        usize::from(self.len.to_native())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Overwrites the archived `len` field of a serialized [`Verum`].
    fn tamper_archived_len(archive: &mut AlignedVec, new_len: u16) {
        let root = archive
            .len()
            .checked_sub(size_of::<ArchivedVerum>())
            .expect("archive must contain the archived root");
        let len_position = root + core::mem::offset_of!(ArchivedVerum, len);
        let encoded = new_len.to_le_bytes();
        for (offset, byte) in encoded.iter().enumerate() {
            let position = len_position + offset;
            *archive
                .get_mut(position)
                .expect("length field must be inside the archive") = *byte;
        }
    }

    #[test]
    fn struct_size_is_two_kib() {
        assert_eq!(size_of::<Verum>(), 2048);
        assert_eq!(VERUM_MEM_SIZE, 2048);
    }

    #[test]
    fn from_normal_string() {
        let value = Verum::from("hello");
        assert_eq!(value.len(), 5);
        assert_eq!(value.as_str().expect("valid UTF-8"), "hello");
        assert_eq!(&value.bytes()[..5], b"hello");
    }

    #[test]
    fn from_empty_string() {
        let value = Verum::from("");
        assert_eq!(value.len(), 0);
        assert_eq!(value.as_str().expect("valid UTF-8"), "");
    }

    #[test]
    fn from_exactly_max_size() {
        let source = "a".repeat(VERUM_DATA_MAX_SIZE);
        let value = Verum::from(source.as_str());
        assert_eq!(value.len(), VERUM_DATA_MAX_SIZE);
        assert_eq!(value.as_str().expect("valid UTF-8"), source);
    }

    #[test]
    fn from_truncates_over_max_size() {
        let source = "a".repeat(VERUM_DATA_MAX_SIZE + 1);
        let expected = "a".repeat(VERUM_DATA_MAX_SIZE);
        let value = Verum::from(source.as_str());
        assert_eq!(value.len(), VERUM_DATA_MAX_SIZE);
        assert_eq!(value.as_str().expect("valid UTF-8"), expected);
    }

    #[test]
    fn from_keeps_char_boundary_on_truncation() {
        let source = format!("{}é", "a".repeat(VERUM_DATA_MAX_SIZE - 1));
        assert_eq!(source.len(), VERUM_DATA_MAX_SIZE + 1);

        let value = Verum::from(source.as_str());
        assert_eq!(value.len(), VERUM_DATA_MAX_SIZE - 1);
        let text = value.as_str().expect("valid UTF-8");
        assert_eq!(text, "a".repeat(VERUM_DATA_MAX_SIZE - 1));
    }

    #[test]
    fn from_never_splits_multibyte_characters() {
        let source = "é".repeat(1024);
        assert_eq!(source.len(), 2048);

        let value = Verum::from(source.as_str());
        assert_eq!(value.len(), VERUM_DATA_MAX_SIZE);
        let text = value.as_str().expect("valid UTF-8");
        assert_eq!(text, "é".repeat(VERUM_DATA_MAX_SIZE / 2));
    }

    #[test]
    fn round_trip_serialization() {
        let value = Verum::from("hello");
        let archive = value.to_aligned_vec().expect("serialization must succeed");

        let decoded = Verum::from_bytes(&archive).expect("deserialization must succeed");
        assert_eq!(decoded, value);
        assert_eq!(decoded.as_str().expect("valid UTF-8"), "hello");

        let archived = Verum::access(&archive).expect("access must succeed");
        assert_eq!(archived.len(), 5);
        assert_eq!(&archived.bytes()[..5], b"hello");
        assert_eq!(
            Verum::as_str_from_archived(archived).expect("valid UTF-8"),
            "hello"
        );
    }

    #[test]
    fn from_bytes_rejects_truncated_and_garbage() {
        assert!(matches!(Verum::from_bytes(&[]), Err(VfxdError::Archive(_))));
        assert!(matches!(
            Verum::from_bytes(b"garbage"),
            Err(VfxdError::Archive(_))
        ));
    }

    #[test]
    fn access_rejects_truncated_and_garbage() {
        assert!(matches!(Verum::access(&[]), Err(VfxdError::Archive(_))));
        assert!(matches!(
            Verum::access(b"garbage"),
            Err(VfxdError::Archive(_))
        ));
    }

    #[test]
    fn tampered_len_is_rejected_by_access_and_from_bytes() {
        let mut archive = Verum::from("hello")
            .to_aligned_vec()
            .expect("serialization must succeed");
        tamper_archived_len(&mut archive, (VERUM_DATA_MAX_SIZE + 1) as u16);

        assert!(matches!(
            Verum::access(&archive),
            Err(VfxdError::InvalidLength { max, actual })
                if max == VERUM_DATA_MAX_SIZE && actual == VERUM_DATA_MAX_SIZE + 1
        ));
        assert!(matches!(
            Verum::from_bytes(&archive),
            Err(VfxdError::InvalidLength { max, actual })
                if max == VERUM_DATA_MAX_SIZE && actual == VERUM_DATA_MAX_SIZE + 1
        ));
    }

    #[test]
    fn as_str_clamps_forged_native_length() {
        let mut value = Verum::from("abc");
        value.len = u16::MAX;

        let text = value.as_str().expect("clamped payload is valid UTF-8");
        assert_eq!(text.len(), VERUM_DATA_MAX_SIZE);
        assert!(text.starts_with("abc"));
    }

    #[test]
    fn as_str_reports_invalid_utf8() {
        let mut value = Verum::from("abc");
        value.bytes[0] = 0xFF;

        assert!(matches!(value.as_str(), Err(VfxdError::InvalidUtf8(_))));
    }
}
