//! Unified error type for every fallible `vfxd` operation.
//!
//! All modules of the crate report failures through [`VfxdError`], which
//! preserves the underlying cause instead of converting it into a string.
//! The type is always compiled and is not gated behind any feature flag.

use core::fmt;
use core::str::Utf8Error;

use rkyv::rancor;

/// The single error type returned by all fallible `vfxd` operations.
///
/// The enum is `#[non_exhaustive]`, so downstream matches must include a
/// wildcard arm. It implements [`core::fmt::Display`] and [`std::error::Error`],
/// delegating to the wrapped error where one exists.
#[derive(Debug)]
#[non_exhaustive]
pub enum VfxdError {
    /// rkyv archive validation, serialization or deserialization failure.
    Archive(rancor::Error),

    /// A fixed string payload does not contain valid UTF-8.
    InvalidUtf8(Utf8Error),

    /// An input slice is longer than the target fixed capacity.
    TooLong {
        /// Maximum supported capacity in bytes.
        max: usize,
        /// Actual input length in bytes.
        actual: usize,
    },

    /// An archived or deserialized value stores a length larger than its capacity.
    InvalidLength {
        /// Maximum supported capacity in bytes.
        max: usize,
        /// Actual stored length in bytes.
        actual: usize,
    },
}

impl fmt::Display for VfxdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Archive(source) => write!(f, "archive error: {source}"),
            Self::InvalidUtf8(source) => write!(f, "invalid UTF-8 payload: {source}"),
            Self::TooLong { max, actual } => {
                write!(f, "input length {actual} exceeds maximum capacity {max}")
            }
            Self::InvalidLength { max, actual } => {
                write!(f, "stored length {actual} exceeds maximum capacity {max}")
            }
        }
    }
}

impl std::error::Error for VfxdError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Archive(source) => Some(source),
            Self::InvalidUtf8(source) => Some(source),
            Self::TooLong { .. } | Self::InvalidLength { .. } => None,
        }
    }
}

impl From<rancor::Error> for VfxdError {
    /// Wraps an rkyv archive error as [`VfxdError::Archive`].
    ///
    /// # Examples
    ///
    /// ```
    /// use rkyv::rancor::{Error, Source};
    /// use vfxd::error::VfxdError;
    ///
    /// let archive_error = Error::new(core::fmt::Error);
    /// let error = VfxdError::from(archive_error);
    /// assert!(matches!(error, VfxdError::Archive(_)));
    /// ```
    fn from(error: rancor::Error) -> Self {
        Self::Archive(error)
    }
}

impl From<Utf8Error> for VfxdError {
    /// Wraps a UTF-8 validation error as [`VfxdError::InvalidUtf8`].
    ///
    /// # Examples
    ///
    /// ```
    /// use vfxd::error::VfxdError;
    ///
    /// let bytes = vec![0xFF];
    /// let Err(utf8_error) = core::str::from_utf8(&bytes) else {
    ///     unreachable!("the byte sequence is invalid UTF-8");
    /// };
    /// let error = VfxdError::from(utf8_error);
    /// assert!(matches!(error, VfxdError::InvalidUtf8(_)));
    /// ```
    fn from(error: Utf8Error) -> Self {
        Self::InvalidUtf8(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rkyv::rancor::Source;
    use std::error::Error as _;

    /// Builds a `Utf8Error` without triggering the `invalid_from_utf8` lint.
    fn invalid_utf8_error() -> Utf8Error {
        let Err(error) = String::from_utf8(vec![0xFF]) else {
            panic!("the byte sequence is invalid UTF-8");
        };
        error.utf8_error()
    }

    #[test]
    fn display_too_long_contains_bounds() {
        let error = VfxdError::TooLong { max: 8, actual: 12 };
        let message = error.to_string();
        assert!(message.contains("8"), "message was: {message}");
        assert!(message.contains("12"), "message was: {message}");
    }

    #[test]
    fn display_invalid_length_contains_bounds() {
        let error = VfxdError::InvalidLength {
            max: 2046,
            actual: 5000,
        };
        let message = error.to_string();
        assert!(message.contains("2046"), "message was: {message}");
        assert!(message.contains("5000"), "message was: {message}");
    }

    #[test]
    fn from_rancor_error_yields_archive() {
        let archive_error = rancor::Error::new(core::fmt::Error);
        let error = VfxdError::from(archive_error);
        assert!(matches!(error, VfxdError::Archive(_)));
    }

    #[test]
    fn from_utf8_error_yields_invalid_utf8() {
        let error = VfxdError::from(invalid_utf8_error());
        assert!(matches!(error, VfxdError::InvalidUtf8(_)));
    }

    #[test]
    fn source_delegates_for_wrapped_errors() {
        let archive_wrapper = VfxdError::Archive(rancor::Error::new(core::fmt::Error));
        assert!(archive_wrapper.source().is_some());

        let utf8_wrapper = VfxdError::InvalidUtf8(invalid_utf8_error());
        assert!(utf8_wrapper.source().is_some());
    }

    #[test]
    fn source_is_none_for_length_errors() {
        assert!(VfxdError::TooLong { max: 1, actual: 2 }.source().is_none());
        assert!(
            VfxdError::InvalidLength { max: 1, actual: 2 }
                .source()
                .is_none()
        );
    }

    #[test]
    fn error_is_send_sync_static() {
        fn assert_bounds<T: Send + Sync + 'static>() {}
        assert_bounds::<VfxdError>();
    }
}
