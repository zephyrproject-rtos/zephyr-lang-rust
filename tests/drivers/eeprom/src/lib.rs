// Copyright (c) 2026 Canonical Limited
// SPDX-License-Identifier: Apache-2.0

#![no_std]

use zephyr::{
    device::eeprom::Eeprom,
    printkln,
    raw::{off_t, EINVAL},
    Error, Result,
};
use zephyr_panic as _;

#[no_mangle]
extern "C" fn rust_main() {
    let mut eeprom =
        zephyr::devicetree::aliases::eeprom_0::get_instance().expect("No eeprom alias");

    assert!(eeprom.is_ready(), "EEPROM device is not ready");

    test_roundtrip(&mut eeprom);
    test_read_errors(&mut eeprom);
    test_write_errors(&mut eeprom);
    test_slicing(&mut eeprom);

    printkln!("All tests passed");
}

/// Assert that `result` failed with `errno`.
fn expect_errno(result: Result<()>, errno: u32, what: &str) {
    match result {
        Err(Error(code)) if code == errno => {}
        other => panic!("{}: expected errno {}, got {:?}", what, errno, other),
    }
}

fn test_roundtrip(eeprom: &mut Eeprom) {
    let message = b"Hello EEPROM";
    let mut buf = [0u8; 256];

    // roundtrip test
    eeprom.write(0, message).expect("roundtrip write");
    eeprom
        .read(0, &mut buf[..message.len()])
        .expect("roundtrip read");
    assert_eq!(&buf[..message.len()], message, "EEPROM roundtrip mismatch");
    printkln!("EEPROM Roundtrip pass");
}

/// The first offset past the end of the EEPROM.
fn end_offset(eeprom: &Eeprom) -> off_t {
    off_t::try_from(eeprom.size()).expect("EEPROM size fits in off_t")
}

fn test_read_errors(eeprom: &mut Eeprom) {
    let end = end_offset(eeprom);
    let mut buf = [0u8; 4];

    // Rejected in Rust, before the driver is called.
    expect_errno(
        eeprom.read(-1, &mut buf),
        EINVAL,
        "read at a negative offset",
    );
    // Rejected by the driver's range check.
    expect_errno(
        eeprom.read(end, &mut buf[..1]),
        EINVAL,
        "read starting at the end",
    );
    expect_errno(
        eeprom.read(end - 2, &mut buf),
        EINVAL,
        "read straddling the end",
    );

    printkln!("EEPROM read errors pass");
}

fn test_write_errors(eeprom: &mut Eeprom) {
    let end = end_offset(eeprom);
    let data = [0x5Au8; 4];

    expect_errno(
        eeprom.write(-1, &data),
        EINVAL,
        "write at a negative offset",
    );
    expect_errno(
        eeprom.write(end, &data[..1]),
        EINVAL,
        "write starting at the end",
    );

    // A write straddling the end fails as a whole. The simulator checks the
    // range before copying, so the in-range bytes are untouched. Drivers that
    // write page by page may leave a partial write instead (see the `write`
    // docs).
    eeprom
        .write(end - 2, &[0u8; 2])
        .expect("write the last two bytes");
    expect_errno(
        eeprom.write(end - 2, &data),
        EINVAL,
        "write straddling the end",
    );
    let mut tail = [0xFFu8; 2];
    eeprom
        .read(end - 2, &mut tail)
        .expect("read the last two bytes");
    assert_eq!(tail, [0u8; 2], "failed write modified the EEPROM");

    // EACCES (read-only device) is not tested: the simulator supports a single
    // instance, and it must be writable for the other tests.
    printkln!("EEPROM write errors pass");
}

fn test_slicing(eeprom: &mut Eeprom) {
    const BASE: off_t = 64;
    let pattern: [u8; 16] = core::array::from_fn(|i| i as u8);
    eeprom.write(BASE, &pattern).expect("write the pattern");

    // Reading into a sub-slice fills only that sub-slice: the bytes around it
    // keep their sentinel.
    let mut buf = [0xAAu8; 16];
    eeprom
        .read(BASE + 4, &mut buf[8..12])
        .expect("read into a sub-slice");
    assert_eq!(
        buf[8..12],
        pattern[4..8],
        "sub-slice read returned the wrong bytes"
    );
    assert!(
        buf[..8].iter().chain(&buf[12..]).all(|&b| b == 0xAA),
        "read wrote outside the sub-slice"
    );

    // Writing a sub-slice writes only those bytes.
    eeprom
        .write(BASE, &pattern[12..14])
        .expect("write a sub-slice");
    let mut back = [0u8; 4];
    eeprom
        .read(BASE, &mut back)
        .expect("read back the sub-slice write");
    assert_eq!(
        back,
        [12, 13, 2, 3],
        "sub-slice write wrote the wrong bytes"
    );

    // A slice that ends exactly at the end of the EEPROM fits, and an empty slice is a no-op.
    let end = end_offset(eeprom);
    eeprom
        .read(end - 4, &mut buf[..4])
        .expect("read the last four bytes");
    eeprom
        .read(end, &mut buf[..0])
        .expect("empty read at the end");
    eeprom.write(end, &[]).expect("empty write at the end");

    printkln!("EEPROM slicing pass");
}
