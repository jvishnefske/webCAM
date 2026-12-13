//! Fuzz `rustcam::svg::parse_svg` (user-supplied SVG files).
//! Oracles: no panic; `Ok` always carries at least one polyline (the parser
//! reports "no paths" as an error).
#![no_main]
#![forbid(unsafe_code)]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(svg) = core::str::from_utf8(data) else {
        return;
    };
    if let Ok(polylines) = rustcam::svg::parse_svg(svg) {
        assert!(!polylines.is_empty(), "Ok(..) must hold at least one path");
    }
});
