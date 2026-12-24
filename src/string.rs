//! Fixed ASCII string with a `u8` length field.
//!
//! [`FixedString`] has a capacity `N` capped at `u8::MAX` at compile time.
//! Construction from `&str` keeps one ASCII byte per character and replaces
//! every non-ASCII character with `'?'`, so the stored payload is always
//! pure ASCII. All fields are private; reads go through the native or
//! archived getters and the total [`FixedString::as_str`] accessor.

use rkyv::{Archive, Deserialize, Serialize, rancor, util::AlignedVec};

use crate::error::VfxdError;

/// A fixed ASCII string with a capacity of `N` bytes and a `u8` length.
///
/// `N` must not exceed `u8::MAX`; this is enforced at compile time when
/// [`From<&str>`] is instantiated. Invariants: `len <= N` and the payload is
/// ASCII for values created through `From<&str>`. Values deserialized from
/// untrusted archives are validated by [`FixedString::access`] and
/// [`FixedString::from_bytes`] before being returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Archive, Deserialize, Serialize)]
#[repr(C)]
pub struct FixedString<const N: usize> {
    bytes: [u8; N],
    len: u8,
}

impl<const N: usize> FixedString<N> {
    /// Compile-time capacity guard referenced by [`From<&str>`].
    ///
    /// Referencing this associated constant with `let () = Self::N_LIMIT;`
    /// makes instantiating the conversion with `N > u8::MAX` a compile error.
    const N_LIMIT: () = assert!(
        N <= u8::MAX as usize,
        "FixedString capacity cannot exceed u8::MAX"
    );
}

impl<const N: usize> From<&str> for FixedString<N> {
    /// Creates a new [`FixedString`] from `s`.
    ///
    /// Each character produces exactly one output byte: ASCII characters are
    /// stored as their byte value and non-ASCII characters become `b'?'`.
    /// Writing stops once `N` output bytes are filled, so the conversion never
    /// splits a character and never panics.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::string::FixedString;
    ///
    /// let value = FixedString::<8>::from("café");
    /// assert_eq!(value.as_str()?, "caf?");
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    fn from(s: &str) -> Self {
        let () = Self::N_LIMIT;

        let mut bytes = [0_u8; N];
        let mut len = 0_usize;
        for character in s.chars() {
            let Some(slot) = bytes.get_mut(len) else {
                break;
            };
            *slot = if character.is_ascii() {
                // `character.is_ascii()` guarantees the value fits in `u8`.
                character as u8
            } else {
                b'?'
            };
            len += 1;
        }

        Self {
            bytes,
            // Output `len <= N <= u8::MAX`, so it always fits in `u8`.
            len: len as u8,
        }
    }
}

impl<const N: usize> FixedString<N> {
    /// Returns a shared reference to the underlying payload array.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::string::FixedString;
    ///
    /// let value = FixedString::<4>::from("abc");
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
    /// use vfxd::string::FixedString;
    ///
    /// let value = FixedString::<4>::from("abc");
    /// assert_eq!(value.len(), 3);
    /// ```
    #[allow(clippy::len_without_is_empty)] // The public API contract exposes `len` only.
    pub fn len(&self) -> usize {
        usize::from(self.len)
    }

    /// Returns the stored payload as a string slice.
    ///
    /// The payload is expected to be ASCII, which is a valid UTF-8 subset.
    /// This accessor is total: for any bit pattern it returns either the text
    /// or an error and never panics.
    ///
    /// # Errors
    ///
    /// Returns [`VfxdError::InvalidUtf8`] when the stored payload is not valid
    /// UTF-8, or [`VfxdError::InvalidLength`] if the stored length cannot be
    /// resolved inside the capacity.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::string::FixedString;
    ///
    /// let value = FixedString::<8>::from("hello");
    /// assert_eq!(value.as_str()?, "hello");
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn as_str(&self) -> Result<&str, VfxdError> {
        let stored = usize::from(self.len);
        let Some(payload) = self.bytes.get(..stored) else {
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
    /// use vfxd::string::FixedString;
    ///
    /// let value = FixedString::<8>::from("hello");
    /// let bytes = value.to_aligned_vec()?;
    /// let archived = FixedString::<8>::access(&bytes)?;
    /// assert_eq!(FixedString::<8>::as_str_from_archived(archived)?, "hello");
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn as_str_from_archived(archived: &ArchivedFixedString<N>) -> Result<&str, VfxdError> {
        let stored = usize::from(archived.len);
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
    /// use vfxd::string::FixedString;
    ///
    /// let value = FixedString::<8>::from("hello");
    /// let bytes = value.to_aligned_vec()?;
    /// assert_eq!(FixedString::<8>::from_bytes(&bytes)?, value);
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn to_aligned_vec(&self) -> Result<AlignedVec, VfxdError> {
        let bytes = rkyv::to_bytes::<rancor::Error>(self)?;
        Ok(bytes)
    }

    /// Deserializes an owned [`FixedString`] from an rkyv archive.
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
    /// use vfxd::string::FixedString;
    ///
    /// let value = FixedString::<8>::from("hello");
    /// let bytes = value.to_aligned_vec()?;
    /// assert_eq!(FixedString::<8>::from_bytes(&bytes)?.as_str()?, "hello");
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, VfxdError> {
        let value = rkyv::from_bytes::<Self, rancor::Error>(bytes)?;
        let actual = usize::from(value.len);
        if actual > N {
            return Err(VfxdError::InvalidLength { max: N, actual });
        }
        Ok(value)
    }

    /// Validates an archive and borrows the archived [`FixedString`] without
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
    /// use vfxd::string::FixedString;
    ///
    /// let value = FixedString::<8>::from("hello");
    /// let bytes = value.to_aligned_vec()?;
    /// let archived = FixedString::<8>::access(&bytes)?;
    /// assert_eq!(archived.len(), 5);
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    pub fn access(bytes: &[u8]) -> Result<&ArchivedFixedString<N>, VfxdError> {
        let archived = rkyv::access::<ArchivedFixedString<N>, rancor::Error>(bytes)?;
        let actual = usize::from(archived.len);
        if actual > N {
            return Err(VfxdError::InvalidLength { max: N, actual });
        }
        Ok(archived)
    }
}

impl<const N: usize> ArchivedFixedString<N> {
    /// Returns a shared reference to the archived payload array.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::string::FixedString;
    ///
    /// let bytes = FixedString::<4>::from("abc").to_aligned_vec()?;
    /// let archived = FixedString::<4>::access(&bytes)?;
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
    /// use vfxd::string::FixedString;
    ///
    /// let bytes = FixedString::<4>::from("abc").to_aligned_vec()?;
    /// let archived = FixedString::<4>::access(&bytes)?;
    /// assert_eq!(archived.len(), 3);
    /// # Ok::<(), vfxd::error::VfxdError>(())
    /// ```
    #[allow(clippy::len_without_is_empty)] // The public API contract exposes `len` only.
    pub fn len(&self) -> usize {
        usize::from(self.len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Overwrites the archived `len` field of a serialized [`FixedString`].
    fn tamper_archived_len<const N: usize>(archive: &mut AlignedVec, new_len: u8) {
        let root = archive
            .len()
            .checked_sub(size_of::<ArchivedFixedString<N>>())
            .expect("archive must contain the archived root");
        let len_position = root + core::mem::offset_of!(ArchivedFixedString<N>, len);
        *archive
            .get_mut(len_position)
            .expect("length field must be inside the archive") = new_len;
    }

    #[test]
    fn from_empty_string() {
        let value = FixedString::<8>::from("");
        assert_eq!(value.len(), 0);
        assert_eq!(value.as_str().expect("valid UTF-8"), "");
    }

    #[test]
    fn from_short_string() {
        let value = FixedString::<8>::from("hello");
        assert_eq!(value.len(), 5);
        assert_eq!(value.as_str().expect("valid UTF-8"), "hello");
        assert_eq!(&value.bytes()[..5], b"hello");
    }

    #[test]
    fn from_exactly_capacity() {
        let value = FixedString::<5>::from("abcde");
        assert_eq!(value.len(), 5);
        assert_eq!(value.as_str().expect("valid UTF-8"), "abcde");
    }

    #[test]
    fn from_truncates_when_over_capacity() {
        let value = FixedString::<4>::from("abcdef");
        assert_eq!(value.len(), 4);
        assert_eq!(value.as_str().expect("valid UTF-8"), "abcd");
    }

    #[test]
    fn non_ascii_character_becomes_question_mark() {
        let value = FixedString::<8>::from("é");
        assert_eq!(value.len(), 1);
        assert_eq!(value.as_str().expect("valid UTF-8"), "?");
    }

    #[test]
    fn mixed_ascii_and_non_ascii_characters() {
        let value = FixedString::<8>::from("café");
        assert_eq!(value.len(), 4);
        assert_eq!(value.as_str().expect("valid UTF-8"), "caf?");
    }

    #[test]
    fn maximum_capacity_255_works() {
        let source = "a".repeat(255);
        let value = FixedString::<255>::from(source.as_str());
        assert_eq!(value.len(), 255);
        assert_eq!(value.as_str().expect("valid UTF-8"), source);
        assert_eq!(value.len(), usize::from(u8::MAX));
    }

    #[test]
    fn multibyte_input_at_exact_boundary_uses_one_question_mark_per_char() {
        let value = FixedString::<4>::from("éééé");
        assert_eq!(value.len(), 4);
        assert_eq!(value.as_str().expect("valid UTF-8"), "????");
    }

    #[test]
    fn round_trip_serialization() {
        let value = FixedString::<8>::from("hello");
        let archive = value.to_aligned_vec().expect("serialization must succeed");

        let decoded = FixedString::<8>::from_bytes(&archive).expect("deserialization must succeed");
        assert_eq!(decoded, value);
        assert_eq!(decoded.as_str().expect("valid UTF-8"), "hello");

        let archived = FixedString::<8>::access(&archive).expect("access must succeed");
        assert_eq!(archived.len(), 5);
        assert_eq!(&archived.bytes()[..5], b"hello");
        assert_eq!(
            FixedString::<8>::as_str_from_archived(archived).expect("valid UTF-8"),
            "hello"
        );
    }

    #[test]
    fn from_bytes_rejects_truncated_and_garbage() {
        assert!(matches!(
            FixedString::<8>::from_bytes(&[]),
            Err(VfxdError::Archive(_))
        ));
        assert!(matches!(
            FixedString::<8>::from_bytes(b"garbage!"),
            Err(VfxdError::Archive(_))
        ));
    }

    #[test]
    fn access_rejects_truncated_and_garbage() {
        assert!(matches!(
            FixedString::<8>::access(&[]),
            Err(VfxdError::Archive(_))
        ));
        assert!(matches!(
            FixedString::<8>::access(b"garbage!"),
            Err(VfxdError::Archive(_))
        ));
    }

    #[test]
    fn tampered_len_is_rejected_by_access_and_from_bytes() {
        let mut archive = FixedString::<4>::from("abcd")
            .to_aligned_vec()
            .expect("serialization must succeed");
        tamper_archived_len::<4>(&mut archive, 10);

        assert!(matches!(
            FixedString::<4>::access(&archive),
            Err(VfxdError::InvalidLength { max: 4, actual: 10 })
        ));
        assert!(matches!(
            FixedString::<4>::from_bytes(&archive),
            Err(VfxdError::InvalidLength { max: 4, actual: 10 })
        ));
    }

    #[test]
    fn as_str_reports_invalid_utf8_for_forged_payload() {
        let mut value = FixedString::<4>::from("abc");
        value.bytes[0] = 0xFF;

        assert!(matches!(value.as_str(), Err(VfxdError::InvalidUtf8(_))));
    }

    #[test]
    fn as_str_reports_invalid_length_for_forged_native_length() {
        let mut value = FixedString::<4>::from("abc");
        value.len = 10;

        assert!(matches!(
            value.as_str(),
            Err(VfxdError::InvalidLength { max: 4, actual: 10 })
        ));
    }
}
