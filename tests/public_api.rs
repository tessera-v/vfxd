//! Cross-type integration tests exercising only the public API of `vfxd`.
//!
//! The tests cover construction, serialization, zero-copy access,
//! deserialization, public getters, UTF-8 truncation, little-endian `f32`
//! iteration, and semantic archive validation for all six types.

#![cfg(all(
    feature = "prim",
    feature = "binary",
    feature = "fictum",
    feature = "verum",
    feature = "string",
    feature = "big_string"
))]

use vfxd::big_string::BigString;
use vfxd::binary::Binary;
use vfxd::error::VfxdError;
use vfxd::fictum::{FICTUM_DATA_MAX_SIZE, Fictum};
use vfxd::prim::Prim;
use vfxd::string::FixedString;
use vfxd::verum::{VERUM_DATA_MAX_SIZE, Verum};

/// Overwrites `encoded` in the archive at `offset_from_end` bytes before the
/// end of the buffer.
///
/// rkyv places the archived root at the end of the buffer, and the archived
/// length field is the final field of each string type, so the offset can be
/// addressed without accessing private fields.
fn tamper_archived_len(archive: &mut [u8], offset_from_end: usize, encoded: &[u8]) {
    let start = archive
        .len()
        .checked_sub(offset_from_end)
        .expect("offset must lie within the archive");
    let stop = start
        .checked_add(encoded.len())
        .expect("encoded length must not overflow");
    let target = archive
        .get_mut(start..stop)
        .expect("length bytes must lie within the archive");
    target.copy_from_slice(encoded);
}

#[test]
fn prim_round_trip() {
    let value = Prim::new(-42_i64);
    let bytes = value.to_aligned_vec().expect("serialization must succeed");

    let decoded = Prim::<i64>::from_bytes(&bytes).expect("deserialization must succeed");
    assert_eq!(decoded, value);
    assert_eq!(*decoded.value(), -42);

    let archived = Prim::<i64>::access(&bytes).expect("access must succeed");
    assert_eq!(archived.value(), -42);
}

#[test]
fn binary_round_trip_and_f32_iteration() {
    let values = [1.0_f32, -0.0, 2.5];
    let raw: Vec<u8> = values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    let array: [u8; 12] = raw.as_slice().try_into().expect("12 bytes expected");
    let binary = Binary::new(array);

    assert_eq!(binary.iter_f32().collect::<Vec<_>>(), values);
    assert_eq!(binary.bytes(), &array);

    let bytes = binary.to_aligned_vec().expect("serialization must succeed");
    let decoded = Binary::<12>::from_bytes(&bytes).expect("deserialization must succeed");
    assert_eq!(decoded, binary);

    let archived = Binary::<12>::access(&bytes).expect("access must succeed");
    assert_eq!(archived.bytes(), &array);
}

#[test]
fn binary_try_from_short_and_long() {
    let short = Binary::<4>::try_from(&[1, 2][..]).expect("short input must fit");
    assert_eq!(short.bytes(), &[1, 2, 0, 0]);

    let long = Binary::<4>::try_from(&[1, 2, 3, 4, 5][..]);
    assert!(matches!(
        long,
        Err(VfxdError::TooLong { max: 4, actual: 5 })
    ));
}

#[test]
fn fictum_round_trip_and_utf8_truncation() {
    let source = format!("{}é", "a".repeat(FICTUM_DATA_MAX_SIZE - 1));
    let expected = "a".repeat(FICTUM_DATA_MAX_SIZE - 1);
    let value = Fictum::new(&source, 7);

    assert_eq!(value.len(), FICTUM_DATA_MAX_SIZE - 1);
    assert_eq!(value.id(), 7);
    assert_eq!(value.as_str().expect("valid UTF-8"), expected);

    let bytes = value.to_aligned_vec().expect("serialization must succeed");
    let decoded = Fictum::from_bytes(&bytes).expect("deserialization must succeed");
    assert_eq!(decoded, value);

    let archived = Fictum::access(&bytes).expect("access must succeed");
    assert_eq!(archived.len(), FICTUM_DATA_MAX_SIZE - 1);
    assert_eq!(archived.id(), 7);
    assert_eq!(&archived.bytes()[..expected.len()], expected.as_bytes());
    assert_eq!(
        Fictum::as_str_from_archived(archived).expect("valid UTF-8"),
        expected
    );
}

#[test]
fn verum_round_trip_and_utf8_truncation() {
    let source = "é".repeat(1024);
    let expected = "é".repeat(VERUM_DATA_MAX_SIZE / 2);
    let value = Verum::from(source.as_str());

    assert_eq!(value.len(), VERUM_DATA_MAX_SIZE);
    assert_eq!(value.as_str().expect("valid UTF-8"), expected);

    let bytes = value.to_aligned_vec().expect("serialization must succeed");
    let decoded = Verum::from_bytes(&bytes).expect("deserialization must succeed");
    assert_eq!(decoded, value);

    let archived = Verum::access(&bytes).expect("access must succeed");
    assert_eq!(archived.len(), VERUM_DATA_MAX_SIZE);
    assert_eq!(&archived.bytes()[..expected.len()], expected.as_bytes());
    assert_eq!(
        Verum::as_str_from_archived(archived).expect("valid UTF-8"),
        expected
    );
}

#[test]
fn fixed_string_round_trip_and_ascii_mapping() {
    let value = FixedString::<8>::from("café");
    assert_eq!(value.len(), 4);
    assert_eq!(value.as_str().expect("valid UTF-8"), "caf?");

    let bytes = value.to_aligned_vec().expect("serialization must succeed");
    let decoded = FixedString::<8>::from_bytes(&bytes).expect("deserialization must succeed");
    assert_eq!(decoded, value);

    let archived = FixedString::<8>::access(&bytes).expect("access must succeed");
    assert_eq!(archived.len(), 4);
    assert_eq!(&archived.bytes()[..4], b"caf?");
    assert_eq!(
        FixedString::<8>::as_str_from_archived(archived).expect("valid UTF-8"),
        "caf?"
    );
}

#[test]
fn big_string_round_trip_and_short_input() {
    let value = BigString::<16>::from("short");
    assert_eq!(value.len(), 5);
    assert_eq!(value.as_str().expect("valid UTF-8"), "short");

    let bytes = value.to_aligned_vec().expect("serialization must succeed");
    let decoded = BigString::<16>::from_bytes(&bytes).expect("deserialization must succeed");
    assert_eq!(decoded, value);

    let archived = BigString::<16>::access(&bytes).expect("access must succeed");
    assert_eq!(archived.len(), 5);
    assert_eq!(&archived.bytes()[..5], b"short");
    assert_eq!(
        BigString::<16>::as_str_from_archived(archived).expect("valid UTF-8"),
        "short"
    );
}

#[test]
fn big_string_from_bytes_rejects_garbage() {
    assert!(matches!(
        BigString::<8>::from_bytes(b"garbage"),
        Err(VfxdError::Archive(_))
    ));
}

#[test]
fn tampered_lengths_are_rejected_for_string_types() {
    let fictum_actual = FICTUM_DATA_MAX_SIZE + 1;
    let mut fictum_archive = Fictum::new("hello", 7)
        .to_aligned_vec()
        .expect("serialization must succeed");
    tamper_archived_len(
        fictum_archive.as_mut_slice(),
        4,
        &(fictum_actual as u16).to_le_bytes(),
    );
    assert!(matches!(
        Fictum::access(&fictum_archive),
        Err(VfxdError::InvalidLength { max, actual })
            if max == FICTUM_DATA_MAX_SIZE && actual == fictum_actual
    ));
    assert!(matches!(
        Fictum::from_bytes(&fictum_archive),
        Err(VfxdError::InvalidLength { max, actual })
            if max == FICTUM_DATA_MAX_SIZE && actual == fictum_actual
    ));

    let verum_actual = VERUM_DATA_MAX_SIZE + 1;
    let mut verum_archive = Verum::from("hello")
        .to_aligned_vec()
        .expect("serialization must succeed");
    tamper_archived_len(
        verum_archive.as_mut_slice(),
        2,
        &(verum_actual as u16).to_le_bytes(),
    );
    assert!(matches!(
        Verum::access(&verum_archive),
        Err(VfxdError::InvalidLength { max, actual })
            if max == VERUM_DATA_MAX_SIZE && actual == verum_actual
    ));
    assert!(matches!(
        Verum::from_bytes(&verum_archive),
        Err(VfxdError::InvalidLength { max, actual })
            if max == VERUM_DATA_MAX_SIZE && actual == verum_actual
    ));

    let mut fixed_archive = FixedString::<4>::from("abcd")
        .to_aligned_vec()
        .expect("serialization must succeed");
    tamper_archived_len(fixed_archive.as_mut_slice(), 1, &[10]);
    assert!(matches!(
        FixedString::<4>::access(&fixed_archive),
        Err(VfxdError::InvalidLength { max: 4, actual: 10 })
    ));
    assert!(matches!(
        FixedString::<4>::from_bytes(&fixed_archive),
        Err(VfxdError::InvalidLength { max: 4, actual: 10 })
    ));

    let mut big_archive = BigString::<4>::from("abcd")
        .to_aligned_vec()
        .expect("serialization must succeed");
    tamper_archived_len(big_archive.as_mut_slice(), 4, &5_u32.to_le_bytes());
    assert!(matches!(
        BigString::<4>::access(&big_archive),
        Err(VfxdError::InvalidLength { max: 4, actual: 5 })
    ));
    assert!(matches!(
        BigString::<4>::from_bytes(&big_archive),
        Err(VfxdError::InvalidLength { max: 4, actual: 5 })
    ));
}
