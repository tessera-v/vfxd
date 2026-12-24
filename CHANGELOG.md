# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Unified `VfxdError` type in `src/error.rs` with `Display`, `Error::source`, and `From` conversions for rkyv and UTF-8 errors.

### Changed

- Formatted the `rkyv` dependency declaration in `Cargo.toml`.
- Added crate-level documentation, the always-compiled `error` module, and a feature-gated usage example to `src/lib.rs`. `#![warn(missing_docs)]` is intentionally omitted because existing modules are not yet documented.
- Migrated `src/prim.rs` to a sealed `Number` trait, private `Prim` field, unified `VfxdError` API, archived `value()` getter, Rustdoc documentation, and unit tests.
- Migrated `src/binary.rs` to private bytes, `Binary::new`, `TryFrom<&[u8]>`, unified `VfxdError` API, zero-allocation little-endian `iter_f32`, documentation, and boundary tests.
- Migrated `src/fictum.rs` to private fields, UTF-8-safe truncation in `Fictum::new`, native/archived getters, total `as_str`/`as_str_from_archived`, `access`/`from_bytes` with semantic length checks, documentation, and boundary tests.
- Migrated `src/verum.rs` to a 2046-byte payload with `u16` length (2048-byte struct), `From<&str>` with UTF-8-safe truncation, private fields, native/archived getters, total string accessors, validated archive APIs, documentation, and boundary tests.
- Migrated `src/string.rs` to private fields, compile-time `N <= u8::MAX` capacity guard, per-character `'?'` replacement in `From<&str>`, native/archived getters, total string accessors, `access`/`from_bytes` with `InvalidLength` post-checks, documentation, and boundary tests.
- Migrated `src/big_string.rs` to private fields, compile-time `N <= u32::MAX` capacity guard, UTF-8-safe `From<&str>` (fixing the short-input panic), native/archived getters, total string accessors, unified `VfxdError` archive APIs with `InvalidLength` checks, documentation, and boundary tests.
- Added `tests/public_api.rs` with cross-type public API round-trip, truncation, `TryFrom`, `iter_f32`, and tampered-length validation tests.