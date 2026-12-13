//! Fuzz the HIL backplane's packet parsers: the DHCP responder
//! (`hil_backplane::dhcp`) and the datagram envelope
//! (`hil_backplane::codec::decode_envelope`).
//!
//! Oracles: no panic; an accepted DHCP request yields a response that fits
//! the fixed buffer and echoes the transaction id and client address; an
//! accepted envelope survives a serialize/deserialize round trip (the
//! `request_seq` bytes only carry meaning for responses, so the header bytes
//! themselves are not compared).
#![no_main]
#![forbid(unsafe_code)]

use hil_backplane::codec::decode_envelope;
use hil_backplane::dhcp::{build_response, parse_request, DhcpConfig, DHCP_RESPONSE_MAX};
use hil_backplane::envelope::ENVELOPE_SIZE;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Some(req) = parse_request(data) {
        let mut buf = [0u8; DHCP_RESPONSE_MAX];
        let n = build_response(&req, &DhcpConfig::default(), &mut buf);
        assert!((240..=DHCP_RESPONSE_MAX).contains(&n));
        assert_eq!(buf[4..8], data[4..8], "xid not echoed");
        assert_eq!(buf[28..44], data[28..44], "chaddr not echoed");
    }

    if let Ok((envelope, payload)) = decode_envelope(data) {
        let bytes = envelope.to_bytes();
        assert_eq!(bytes[..13], data[..13], "type_id/seq/source/kind changed");
        assert_eq!(decode_envelope(&bytes).ok().map(|(e, _)| e), Some(envelope));
        assert_eq!(payload, &data[ENVELOPE_SIZE..]);
    }
});
