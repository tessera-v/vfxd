English | [Русский](README.ru.md)

# vfxd

Fixed-size value types that serialize into an rkyv archive and validate their payload before access.

## Overview

**vfxd** provides six value types with inline storage: numeric primitives, raw byte buffers, and fixed-capacity strings. Each type is a plain value record with private fields, read-only getters, and a uniform archive contract:

- construction from a value, byte array, byte slice, or string;
- **to_aligned_vec** for rkyv serialization;
- **access** for validated zero-copy borrowing of the archived value;
- **from_bytes** for validated deserialization into an owned value.

Strings are truncated to the last valid UTF-8 character boundary that fits the capacity (or mapped per character in **FixedString**), and never use fallback values. All fallible operations report failures through the single **VfxdError** type.

Release history is tracked in [CHANGELOG.md](CHANGELOG.md).

## Types

| Type | Module | Payload | Capacity | Length field | Notes |
|---|---|---|---|---|---|
| **Prim\<T\>** | **vfxd::prim** | One numeric primitive **T: Number** | **size_of::\<T\>()** | None | **u8**, **u16**, **u32**, **u64**, **u128**, **i8**, **i16**, **i32**, **i64**, **i128**, **f32**, **f64**; **Number** is sealed |
| **Binary\<N\>** | **vfxd::binary** | Raw bytes **[u8; N]** | **N** | None | **Binary::new**, **TryFrom<&[u8]>** (zero-pads short input, **TooLong** on long input), **iter_f32** |
| **Fictum** | **vfxd::fictum** | UTF-8 string | 507 bytes (**FICTUM_DATA_MAX_SIZE**) | **u16** | Additional **id: u8** field; constructed with **Fictum::new(&str, u8)** |
| **Verum** | **vfxd::verum** | UTF-8 string | 2046 bytes (**VERUM_DATA_MAX_SIZE**) | **u16** | Struct size is 2048 bytes (2 KiB, **VERUM_MEM_SIZE**) |
| **FixedString\<N\>** | **vfxd::string** | ASCII string | **N**, with **N <= u8::MAX** enforced at compile time | **u8** | Each non-ASCII character becomes **'?'** |
| **BigString\<N\>** | **vfxd::big_string** | UTF-8 string | **N**, with **N <= u32::MAX** enforced at compile time | **u32** | Constructed with **From<&str>** |

All six types derive **Debug, Clone, Copy, PartialEq, Eq, Archive, Serialize, Deserialize** and keep their fields private. Native and archived getters expose **value** (**Prim**), **bytes** (**Binary** and string types), **len** and **id** (string types where applicable). String types additionally provide **as_str** and **as_str_from_archived -> Result<&str, VfxdError>**; **Binary::iter_f32** yields little-endian **f32** values from consecutive four-byte groups and ignores the trailing **N % 4** bytes.

## Feature Flags

Every type module is gated by its own empty feature flag:

| Feature | Module | Contents |
|---|---|---|
| **prim** | **vfxd::prim** | **Prim\<T\>** and the sealed **Number** trait |
| **binary** | **vfxd::binary** | **Binary\<N\>** |
| **fictum** | **vfxd::fictum** | **Fictum** |
| **verum** | **vfxd::verum** | **Verum** |
| **string** | **vfxd::string** | **FixedString\<N\>** |
| **big_string** | **vfxd::big_string** | **BigString\<N\>** |
| **full** | All six modules | Enables **prim**, **binary**, **fictum**, **verum**, **string**, and **big_string** |

**default = []**: without enabled features, only the always-compiled **vfxd::error** module is available. Use the **full** feature or **--all-features** in build and test commands.

## Usage

### Combined Example

```rust
use vfxd::big_string::BigString;
use vfxd::binary::Binary;
use vfxd::error::VfxdError;
use vfxd::fictum::Fictum;
use vfxd::prim::Prim;
use vfxd::string::FixedString;
use vfxd::verum::Verum;

fn main() -> Result<(), VfxdError> {
    // Prim: serialize, borrow the archived value, deserialize the owned value.
    let prim = Prim::new(42_i32);
    let archive = prim.to_aligned_vec()?;
    let archived_prim = Prim::<i32>::access(&archive)?;
    assert_eq!(archived_prim.value(), 42);
    assert_eq!(Prim::<i32>::from_bytes(&archive)?, prim);

    // Binary: raw bytes, little-endian f32 iteration, zero-padded TryFrom.
    let binary = Binary::new([0, 0, 128, 63]); // 1.0_f32 in little-endian
    assert_eq!(binary.iter_f32().collect::<Vec<_>>(), vec![1.0_f32]);
    let short = Binary::<4>::try_from(&[1, 2][..])?;
    assert_eq!(short.bytes(), &[1, 2, 0, 0]);
    let archive = binary.to_aligned_vec()?;
    let archived_binary = Binary::<4>::access(&archive)?;
    assert_eq!(archived_binary.bytes(), &[0, 0, 128, 63]);

    // Fictum: UTF-8 string with an id byte.
    let fictum = Fictum::new("hello", 7);
    assert_eq!(fictum.as_str()?, "hello");
    assert_eq!(fictum.id(), 7);
    let archive = fictum.to_aligned_vec()?;
    let archived_fictum = Fictum::access(&archive)?;
    assert_eq!(Fictum::as_str_from_archived(archived_fictum)?, "hello");
    assert_eq!(Fictum::from_bytes(&archive)?, fictum);

    // Verum: UTF-8 string up to 2046 bytes.
    let verum = Verum::from("hello");
    let archive = verum.to_aligned_vec()?;
    let archived_verum = Verum::access(&archive)?;
    assert_eq!(archived_verum.len(), 5);
    assert_eq!(Verum::from_bytes(&archive)?, verum);

    // FixedString: ASCII string with per-character '?' replacement.
    let fixed = FixedString::<8>::from("café");
    assert_eq!(fixed.as_str()?, "caf?");
    let archive = fixed.to_aligned_vec()?;
    let archived_fixed = FixedString::<8>::access(&archive)?;
    assert_eq!(archived_fixed.len(), 4);
    assert_eq!(FixedString::<8>::from_bytes(&archive)?, fixed);

    // BigString: UTF-8 string with arbitrary capacity up to u32::MAX.
    let big = BigString::<16>::from("hello");
    let archive = big.to_aligned_vec()?;
    let archived_big = BigString::<16>::access(&archive)?;
    assert_eq!(archived_big.len(), 5);
    assert_eq!(BigString::<16>::from_bytes(&archive)?, big);

    Ok(())
}
```

### Error Handling Example

```rust
use vfxd::error::VfxdError;
use vfxd::fictum::Fictum;
use vfxd::binary::Binary;

// Input longer than the target fixed capacity.
assert!(matches!(
    Binary::<4>::try_from(&[1, 2, 3, 4, 5][..]),
    Err(VfxdError::TooLong { max: 4, actual: 5 })
));

// Untrusted or corrupted archive bytes.
assert!(matches!(
    Fictum::from_bytes(b"not an archive"),
    Err(VfxdError::Archive(_))
));
```

## Validation and Errors

**access** and **from_bytes** first run rkyv byte check validation and then perform a semantic post-check for the string types: the stored length must not exceed the type capacity (**N**, **FICTUM_DATA_MAX_SIZE**, or **VERUM_DATA_MAX_SIZE**). Violations are reported as **VfxdError::InvalidLength**. The string accessors **as_str** and **as_str_from_archived** defensively clamp the stored length and validate UTF-8; they are total and never panic.

All fallible operations return **Result<_, VfxdError>**. The error type is defined in **src/error.rs**, is always compiled, and is marked **#[non_exhaustive]**:

| Variant | Meaning |
|---|---|
| **Archive(rkyv::rancor::Error)** | rkyv archive validation, serialization, or deserialization failure |
| **InvalidUtf8(core::str::Utf8Error)** | A fixed string payload is not valid UTF-8 |
| **TooLong { max, actual }** | An input slice is longer than the target fixed capacity |
| **InvalidLength { max, actual }** | An archived or deserialized value stores a length larger than its capacity |

**VfxdError** implements **core::fmt::Display** and **std::error::Error**; **source()** delegates to the wrapped error for **Archive** and **InvalidUtf8**. Conversions from **rkyv::rancor::Error** and **core::str::Utf8Error** are implemented through **From**, so **?** preserves the underlying cause.

## Requirements and Verification

- Rust edition 2024, minimum supported Rust version **1.98.1**, **std**.
- Single runtime dependency: **rkyv** (requirement **0.8.17**, feature **bytecheck**). **rancor::Error** is re-exported by rkyv as **rkyv::rancor**.

Because **default = []**, verification gates must be run with all features enabled:

```text
cargo check --all-features
cargo fmt --check
cargo clippy --all-features --all-targets
cargo test --all-features
```

**cargo test --all-features** also runs the Rustdoc examples in all modules.

## License

This project is licensed under the MIT License. See [LICENSE](LICENSE).

Copyright (c) 2026 tessera-v
