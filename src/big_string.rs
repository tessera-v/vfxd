//! Large fixed string with a `u32` length field.
//!
//! [`BigString`] has a capacity `N` capped at `u32::MAX` at compile time.
//! Construction from `&str` truncates to the last valid UTF-8 character
//! boundary that fits into `N` bytes. All fields are private; reads go
//! through the native or archived getters and the total
//! [`BigString::as_str`] accessor, which never panics and never substitutes a
//! fallback value.

use rkyv::{Archive, Deserialize, Serialize, rancor, util::AlignedVec};

use crate::error::VfxdError;

/// A large fixed string with a capacity of `N` bytes and a `u32` length.
///
/// `N` must not exceed `u32::MAX`; this is enforced at compile time when
/// [`From<&str>`] is instantiated. Invariants: `len <= N` and `bytes[..len]`
/// is valid UTF-8 for values created through [`From<&str>`]. Values
/// deserialized from untrusted archives are validated by [`BigString::access`]
/// and [`BigString::from_bytes`] before being returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Archive, Deserialize, Serialize)]
#[repr(C)]
pub struct BigString<const N: usize> {
    bytes: [u8; N],
    len: u32,
}

impl<const N: usize> BigString<N> {
    /// Compile-time capacity guard referenced by [`From<&str>`].
    ///
    /// Referencing this associated constant with `let () = Self::N_LIMIT;`
    /// makes instantiating the conversion with `N > u32::MAX` a compile error.
    const N_LIMIT: () = assert!(
        N <= u32::MAX as usize,
        "BigString capacity cannot exceed u32::MAX"
    );
}

impl<const N: usize> From<&str> for BigString<N> {
    /// Creates a new [`BigString`] from `s`.
    ///
    /// The payload length is clamped to `N` bytes and then moved back to the
    /// previous UTF-8 character boundary, so a multi-byte character is never
    /// split. Any input length is handled without panicking: bytes beyond
    /// `len` remain zero and the stored payload is always valid UTF-8.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::big_string::BigString;
    ///
    /// let value = BigString::<8>::from("hello");
    /// assert_eq!(value.len(), 5);
    /// assert_eq!(value.as_str()?, "hello");
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    fn from(s: &str) -> Self {
        let () = Self::N_LIMIT;

        let mut len = s.len().min(N);
        while len > 0 && !s.is_char_boundary(len) {
            len -= 1;
        }

        let mut bytes = [0_u8; N];
        if let Some(source) = s.as_bytes().get(..len) {
            for (destination, source_byte) in bytes.iter_mut().zip(source.iter()) {
                *destination = *source_byte;
            }
        }

        Self {
            bytes,
            // `len <= N <= u32::MAX`, so it always fits in `u32`.
            len: len as u32,
        }
    }
}

impl<const N: usize> BigString<N> {
    /// Returns a shared reference to the underlying payload array.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::big_string::BigString;
    ///
    /// let value = BigString::<8>::from("abc");
    /// assert_eq!(&value.bytes()[..3], b"abc");
    /// ```
    pub fn bytes(&self) -> &[u8; N] {
        &self.bytes
    }

    /// Returns the stored payload length in bytes.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::big_string::BigString;
    ///
    /// let value = BigString::<8>::from("abc");
    /// assert_eq!(value.len(), 3);
    /// ```
    #[allow(clippy::len_without_is_empty)] // The public API contract exposes `len` only.
    pub fn len(&self) -> usize {
        self.len as usize
    }

    /// Returns the stored payload as a string slice.
    ///
    /// The stored length is defensively clamped to `N` before slicing. This
    /// accessor is total: for any bit pattern it returns either the text or an
    /// error and never panics.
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
    /// use vfxd::big_string::BigString;
    ///
    /// let value = BigString::<8>::from("café");
    /// assert_eq!(value.as_str()?, "café");
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn as_str(&self) -> Result<&str, VfxdError> {
        let stored = self.len as usize;
        let bound = stored.min(N);
        let Some(payload) = self.bytes.get(..bound) else {
            return Err(VfxdError::InvalidLength {
                max: N,
                actual: stored,
            });
        };
        let text = core::str::from_utf8(payload)?;
        Ok(text)
    }

    /// Returns the archived payload as a string slice.
    ///
    /// The archived length is clamped to `N` before slicing, so forged
    /// archive lengths never cause out-of-bounds access.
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
    /// use vfxd::big_string::BigString;
    ///
    /// let value = BigString::<8>::from("hello");
    /// let bytes = value.to_aligned_vec()?;
    /// let archived = BigString::<8>::access(&bytes)?;
    /// assert_eq!(BigString::<8>::as_str_from_archived(archived)?, "hello");
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn as_str_from_archived(archived: &ArchivedBigString<N>) -> Result<&str, VfxdError> {
        let stored = archived.len.to_native() as usize;
        let bound = stored.min(N);
        let Some(payload) = archived.bytes.get(..bound) else {
            return Err(VfxdError::InvalidLength {
                max: N,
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
    /// use vfxd::big_string::BigString;
    ///
    /// let value = BigString::<8>::from("hello");
    /// let bytes = value.to_aligned_vec()?;
    /// assert_eq!(BigString::<8>::from_bytes(&bytes)?, value);
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn to_aligned_vec(&self) -> Result<AlignedVec, VfxdError> {
        let bytes = rkyv::to_bytes::<rancor::Error>(self)?;
        Ok(bytes)
    }

    /// Deserializes an owned [`BigString`] from an rkyv archive.
    ///
    /// In addition to rkyv validation, the deserialized `len` is checked to be
    /// at most `N`.
    ///
    /// # Arguments
    ///
    /// * `bytes` - A byte slice containing an rkyv archive.
    ///
    /// # Errors
    ///
    /// Returns [`VfxdError::Archive`] if the archive is malformed or fails
    /// validation, or [`VfxdError::InvalidLength`] if the stored length
    /// exceeds `N`.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::big_string::BigString;
    ///
    /// let value = BigString::<8>::from("hello");
    /// let bytes = value.to_aligned_vec()?;
    /// assert_eq!(BigString::<8>::from_bytes(&bytes)?.as_str()?, "hello");
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, VfxdError> {
        let value = rkyv::from_bytes::<Self, rancor::Error>(bytes)?;
        let actual = value.len as usize;
        if actual > N {
            return Err(VfxdError::InvalidLength { max: N, actual });
        }
        Ok(value)
    }

    /// Validates an archive and borrows the archived [`BigString`] without
    /// copying.
    ///
    /// In addition to rkyv byte check validation, the archived `len` is
    /// checked to be at most `N`.
    ///
    /// # Arguments
    ///
    /// * `bytes` - A byte slice containing an rkyv archive.
    ///
    /// # Errors
    ///
    /// Returns [`VfxdError::Archive`] if the archive is malformed or fails
    /// validation, or [`VfxdError::InvalidLength`] if the stored length
    /// exceeds `N`.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::big_string::BigString;
    ///
    /// let value = BigString::<8>::from("hello");
    /// let bytes = value.to_aligned_vec()?;
    /// let archived = BigString::<8>::access(&bytes)?;
    /// assert_eq!(archived.len(), 5);
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn access(bytes: &[u8]) -> Result<&ArchivedBigString<N>, VfxdError> {
        let archived = rkyv::access::<ArchivedBigString<N>, rancor::Error>(bytes)?;
        let actual = archived.len.to_native() as usize;
        if actual > N {
            return Err(VfxdError::InvalidLength { max: N, actual });
        }
        Ok(archived)
    }
}

impl<const N: usize> ArchivedBigString<N> {
    /// Returns a shared reference to the archived payload array.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::big_string::BigString;
    ///
    /// let bytes = BigString::<8>::from("abc").to_aligned_vec()?;
    /// let archived = BigString::<8>::access(&bytes)?;
    /// assert_eq!(&archived.bytes()[..3], b"abc");
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn bytes(&self) -> &[u8; N] {
        &self.bytes
    }

    /// Returns the archived payload length in bytes.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::big_string::BigString;
    ///
    /// let bytes = BigString::<8>::from("abc").to_aligned_vec()?;
    /// let archived = BigString::<8>::access(&bytes)?;
    /// assert_eq!(archived.len(), 3);
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    #[allow(clippy::len_without_is_empty)] // The public API contract exposes `len` only.
    pub fn len(&self) -> usize {
        self.len.to_native() as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Overwrites the archived `len` field of a serialized [`BigString`].
    fn tamper_archived_len<const N: usize>(archive: &mut AlignedVec, new_len: u32) {
        let root = archive
            .len()
            .checked_sub(size_of::<ArchivedBigString<N>>())
            .expect("archive must contain the archived root");
        let len_position = root + core::mem::offset_of!(ArchivedBigString<N>, len);
        let encoded = new_len.to_le_bytes();
        for (offset, byte) in encoded.iter().enumerate() {
            let position = len_position + offset;
            *archive
                .get_mut(position)
                .expect("length field must be inside the archive") = *byte;
        }
    }

    #[test]
    fn from_short_string_does_not_panic() {
        let value = BigString::<16>::from("hi");
        assert_eq!(value.len(), 2);
        assert_eq!(value.as_str().expect("valid UTF-8"), "hi");
        assert_eq!(&value.bytes()[..2], b"hi");
    }

    #[test]
    fn from_empty_string() {
        let value = BigString::<8>::from("");
        assert_eq!(value.len(), 0);
        assert_eq!(value.as_str().expect("valid UTF-8"), "");
    }

    #[test]
    fn from_exactly_capacity() {
        let value = BigString::<5>::from("abcde");
        assert_eq!(value.len(), 5);
        assert_eq!(value.as_str().expect("valid UTF-8"), "abcde");
    }

    #[test]
    fn from_truncates_when_over_capacity() {
        let value = BigString::<4>::from("abcdef");
        assert_eq!(value.len(), 4);
        assert_eq!(value.as_str().expect("valid UTF-8"), "abcd");
    }

    #[test]
    fn from_keeps_char_boundary_on_truncation() {
        let value = BigString::<5>::from("abcdé");
        assert_eq!(value.len(), 4);
        assert_eq!(value.as_str().expect("valid UTF-8"), "abcd");
    }

    #[test]
    fn from_large_short_input_copies_exact_len() {
        let value = BigString::<1024>::from("short");
        assert_eq!(value.len(), 5);
        assert_eq!(value.as_str().expect("valid UTF-8"), "short");
    }

    #[test]
    fn round_trip_serialization() {
        let value = BigString::<8>::from("hello");
        let archive = value.to_aligned_vec().expect("serialization must succeed");

        let decoded = BigString::<8>::from_bytes(&archive).expect("deserialization must succeed");
        assert_eq!(decoded, value);
        assert_eq!(decoded.as_str().expect("valid UTF-8"), "hello");

        let archived = BigString::<8>::access(&archive).expect("access must succeed");
        assert_eq!(archived.len(), 5);
        assert_eq!(&archived.bytes()[..5], b"hello");
        assert_eq!(
            BigString::<8>::as_str_from_archived(archived).expect("valid UTF-8"),
            "hello"
        );
    }

    #[test]
    fn from_bytes_rejects_empty_and_garbage() {
        assert!(matches!(
            BigString::<8>::from_bytes(&[]),
            Err(VfxdError::Archive(_))
        ));
        assert!(matches!(
            BigString::<8>::from_bytes(b"garbage"),
            Err(VfxdError::Archive(_))
        ));
    }

    #[test]
    fn access_rejects_empty_and_garbage() {
        assert!(matches!(
            BigString::<8>::access(&[]),
            Err(VfxdError::Archive(_))
        ));
        assert!(matches!(
            BigString::<8>::access(b"garbage"),
            Err(VfxdError::Archive(_))
        ));
    }

    #[test]
    fn tampered_len_is_rejected_by_access_and_from_bytes() {
        let mut archive = BigString::<4>::from("abcd")
            .to_aligned_vec()
            .expect("serialization must succeed");
        tamper_archived_len::<4>(&mut archive, 5);

        assert!(matches!(
            BigString::<4>::access(&archive),
            Err(VfxdError::InvalidLength { max: 4, actual: 5 })
        ));
        assert!(matches!(
            BigString::<4>::from_bytes(&archive),
            Err(VfxdError::InvalidLength { max: 4, actual: 5 })
        ));
    }

    #[test]
    fn as_str_clamps_forged_native_length() {
        let mut value = BigString::<4>::from("abc");
        value.len = u32::MAX;

        let text = value.as_str().expect("clamped payload is valid UTF-8");
        assert_eq!(text.len(), 4);
        assert!(text.starts_with("abc"));
    }

    #[test]
    fn as_str_reports_invalid_utf8_for_forged_payload() {
        let mut value = BigString::<4>::from("abc");
        value.bytes[0] = 0xFF;

        assert!(matches!(value.as_str(), Err(VfxdError::InvalidUtf8(_))));
    }
}
