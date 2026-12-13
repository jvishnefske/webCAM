//! Fuzz the DAG runtime's HTTP handler (`dag_runtime::serve::handle_request`),
//! which parses the request line, extracts the body, decodes CBOR DAGs and
//! ticks them. Several requests run against one executor so a loaded DAG
//! gets ticked.
//!
//! Oracles: no panic; every response is `HTTP/1.1 <status> ...` with a
//! `Content-Length` equal to the body length.
#![no_main]
#![forbid(unsafe_code)]

use dag_runtime::channels::MapChannels;
use dag_runtime::executor::DagExecutor;
use dag_runtime::pubsub::SimplePubSub;
use dag_runtime::serve::handle_request;
use libfuzzer_sys::fuzz_target;

const SEPARATOR: &[u8] = b"\0\0REQ\0\0";

fn check_response(resp: &[u8]) {
    let split = resp
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("response has a header terminator");
    let head = core::str::from_utf8(&resp[..split]).expect("headers are UTF-8");
    assert!(head.starts_with("HTTP/1.1 "), "bad status line: {head}");
    let len: usize = head
        .lines()
        .find_map(|l| l.strip_prefix("Content-Length: "))
        .expect("Content-Length header")
        .parse()
        .expect("numeric Content-Length");
    assert_eq!(len, resp.len() - split - 4, "Content-Length mismatch");
}

fuzz_target!(|data: &[u8]| {
    let mut executor = DagExecutor::new();
    let mut channels = MapChannels::new();
    let mut pubsub = SimplePubSub::new();
    let mut rest = data;
    for _ in 0..8 {
        let (request, tail) = match rest.windows(SEPARATOR.len()).position(|w| w == SEPARATOR) {
            Some(i) => (&rest[..i], &rest[i + SEPARATOR.len()..]),
            None => (rest, &[][..]),
        };
        let resp = handle_request(request, &mut executor, &mut channels, &mut pubsub);
        check_response(&resp);
        if tail.is_empty() {
            break;
        }
        rest = tail;
    }
});
