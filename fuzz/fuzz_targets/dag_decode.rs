//! Fuzz the DAG decoders (`dag_core::cbor::decode_dag` and
//! `dag_core::json::decode_dag_json`) and evaluate whatever they accept.
//!
//! Oracles: no panic in decode or evaluation; a decoded DAG re-encodes to
//! CBOR that decodes and re-encodes byte-identically; it survives a JSON
//! round trip op-for-op (constants bit-exact, except that JSON cannot carry
//! a NaN payload, so any NaN matches any NaN).
#![no_main]
#![forbid(unsafe_code)]

use dag_core::eval::{NullChannels, NullPubSub};
use dag_core::op::{Dag, Op};
use libfuzzer_sys::fuzz_target;

fn same_op(a: &Op, b: &Op) -> bool {
    match (a, b) {
        (Op::Const(x), Op::Const(y)) => x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan()),
        _ => a == b,
    }
}

fn check(dag: &Dag) {
    let cbor = dag_core::cbor::encode_dag(dag);
    let again = dag_core::cbor::decode_dag(&cbor).expect("re-encoded CBOR must decode");
    assert_eq!(cbor, dag_core::cbor::encode_dag(&again), "CBOR not stable");

    let json = dag_core::json::encode_dag_json(dag);
    let again = dag_core::json::decode_dag_json(&json).expect("re-encoded JSON must decode");
    assert_eq!(dag.len(), again.len());
    for (a, b) in dag.nodes().iter().zip(again.nodes()) {
        assert!(same_op(a, b), "JSON round trip changed {a:?} into {b:?}");
    }

    let mut values = vec![0.0; dag.len()];
    let _ = dag.evaluate(&NullChannels, &NullPubSub, &mut values);
}

fuzz_target!(|data: &[u8]| {
    let Some((&selector, bytes)) = data.split_first() else {
        return;
    };
    let decoded = if selector & 1 == 0 {
        dag_core::cbor::decode_dag(bytes).ok()
    } else {
        dag_core::json::decode_dag_json(bytes).ok()
    };
    if let Some(dag) = decoded {
        check(&dag);
    }
});
