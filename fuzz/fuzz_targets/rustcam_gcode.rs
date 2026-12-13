//! Fuzz `rustcam::gcode_parser::parse_line` (G-code imported into the CAM
//! tool). Oracles: no panic; the parse is case-insensitive, so the line and
//! its uppercased form parse the same.
#![no_main]
#![forbid(unsafe_code)]

use libfuzzer_sys::fuzz_target;
use rustcam::gcode_parser::parse_line;

fuzz_target!(|data: &[u8]| {
    let Ok(line) = core::str::from_utf8(data) else {
        return;
    };
    let parsed = parse_line(line);
    assert_eq!(
        parsed,
        parse_line(&line.to_uppercase()),
        "case changed the parse of {line:?}"
    );
});
