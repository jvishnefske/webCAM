//! Fuzz `rustcam::stl::parse_stl` (binary and ASCII STL uploads).
//! Oracles: no panic; a successful parse of a non-"solid" file (always the
//! binary path) yields exactly the triangle count in its header.
#![no_main]
#![forbid(unsafe_code)]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(mesh) = rustcam::stl::parse_stl(data) else {
        return;
    };
    if data.len() >= 84 && !data.starts_with(b"solid") {
        let declared = u32::from_le_bytes([data[80], data[81], data[82], data[83]]);
        assert_eq!(mesh.triangles.len() as u64, u64::from(declared));
    }
});
