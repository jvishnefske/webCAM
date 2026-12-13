//! Fuzz the `.flow` PEG parser with a printer round trip.
//!
//! The printer emits a canonical form: connections sorted (stably) by source
//! block and port, named config entries sorted (stably) by key. Oracles: for
//! any text that parses, the printed text parses back to the same AST up to
//! that canonical ordering, and printing it again is a fixed point.
#![no_main]
#![forbid(unsafe_code)]

use libfuzzer_sys::fuzz_target;
use parser::ast::{Config, Graph};

fn canonical(graph: &Graph) -> Graph {
    let mut g = graph.clone();
    g.connections.sort_by(|a, b| {
        a.from_block
            .cmp(&b.from_block)
            .then(a.from_port.cmp(&b.from_port))
    });
    for block in &mut g.blocks {
        if let Config::Named(entries) = &mut block.config {
            entries.sort_by(|a, b| a.0.cmp(&b.0));
        }
    }
    g
}

fuzz_target!(|data: &[u8]| {
    let Ok(source) = core::str::from_utf8(data) else {
        return;
    };
    let Ok(ast) = parser::parse(source) else {
        return;
    };
    let printed = parser::serialize(&ast);
    let reparsed = parser::parse(&printed)
        .unwrap_or_else(|e| panic!("printer output does not parse: {e:?}\n{printed}"));
    assert_eq!(
        canonical(&ast),
        reparsed,
        "round trip changed the AST:\n{printed}"
    );
    assert_eq!(
        printed,
        parser::serialize(&reparsed),
        "printing is not stable"
    );
});
