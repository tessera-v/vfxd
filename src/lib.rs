//! `vfxd` provides fixed-size value types that serialize zero-copy into an
//! rkyv archive and validate their payload before access.
//!
//! # Types
//!
//! - [`prim::Prim`]: wrapper around a single numeric primitive.
//! - [`binary::Binary`]: fixed raw-byte buffer with little-endian `f32` iteration.
//! - [`fictum::Fictum`]: fixed output string of up to 507 bytes with an `id: u8`.
//! - [`verum::Verum`]: fixed input string of up to 2046 bytes (2 KiB struct).
//! - [`string::FixedString`]: ASCII fixed string with capacity capped at 255.
//! - [`big_string::BigString`]: large fixed string with capacity capped at `u32::MAX`.
//!
//! Every fallible operation reports failures through [`error::VfxdError`].
//!
//! # Feature flags
//!
//! The crate keeps `default = []`; each type module is gated by its own empty
//! feature flag: `prim`, `binary`, `fictum`, `verum`, `string`, `big_string`.
//! The `full` feature enables all six of them.
//!
//! Because `default = []`, all verification gates must be run with
//! `--all-features` (for example `cargo test --all-features`).
//!
//! # Examples
//!
//! ```
//! # #[cfg(feature = "full")]
//! # fn main() {
//! use core::mem::size_of;
//! use vfxd::big_string::BigString;
//! use vfxd::binary::Binary;
//! use vfxd::fictum::Fictum;
//! use vfxd::prim::Prim;
//! use vfxd::string::FixedString;
//! use vfxd::verum::Verum;
//!
//! // All six type modules are available with the `full` feature.
//! let sizes = (
//!     size_of::<Prim<u32>>(),
//!     size_of::<Binary<4>>(),
//!     size_of::<Fictum>(),
//!     size_of::<Verum>(),
//!     size_of::<FixedString<4>>(),
//!     size_of::<BigString<4>>(),
//! );
//! assert!(sizes.0 > 0);
//! # }
//! # #[cfg(not(feature = "full"))]
//! # fn main() {}
//! ```

/// The unified crate error type.
pub mod error;

/// Wrapper around a single numeric primitive.
#[cfg(feature = "prim")]
pub mod prim;

/// Fixed raw-byte buffer and little-endian `f32` iteration.
#[cfg(feature = "binary")]
pub mod binary;

/// Fixed output string of up to 507 bytes with an `id` byte.
#[cfg(feature = "fictum")]
pub mod fictum;

/// Fixed input string of up to 2046 bytes.
#[cfg(feature = "verum")]
pub mod verum;

/// Fixed ASCII string with a `u8` length field.
#[cfg(feature = "string")]
pub mod string;

/// Large fixed string with a `u32` length field.
#[cfg(feature = "big_string")]
pub mod big_string;
