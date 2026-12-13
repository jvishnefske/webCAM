# Fuzzing

libFuzzer targets (via [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz)) for every
parser that reads files or network input.

| Target | Entry point | Oracles |
| --- | --- | --- |
| `rustcam_gcode` | `rustcam::gcode_parser::parse_line` | no panic; case-insensitive (line and its uppercase parse the same) |
| `rustcam_svg` | `rustcam::svg::parse_svg` | no panic; `Ok` carries at least one polyline |
| `rustcam_stl` | `rustcam::stl::parse_stl` | no panic; a binary parse yields the header's triangle count |
| `flow_roundtrip` | `parser::parse` + `parser::serialize` | parse -> print -> parse gives the same AST up to the printer's canonical ordering; printing is a fixed point |
| `dag_decode` | `dag_core::cbor::decode_dag`, `dag_core::json::decode_dag_json`, `Dag::evaluate` | no panic; CBOR re-encode is byte-stable; JSON round trip keeps every op (constants bit-exact) |
| `dag_http` | `dag_runtime::serve::handle_request` (several requests on one executor) | no panic; well-formed `HTTP/1.1` response with a correct `Content-Length` |
| `backplane_packets` | `hil_backplane::dhcp::parse_request`/`build_response`, `hil_backplane::codec::decode_envelope` | no panic; DHCP reply fits its buffer and echoes xid/chaddr; envelope survives a round trip |

`fuzz/` is its own Cargo workspace on nightly (`fuzz/rust-toolchain.toml`); the main
workspace stays on stable.

## Run locally

```bash
rustup toolchain install nightly --profile minimal
cargo install cargo-fuzz --locked
make fuzz                                  # every target, FUZZ_SECONDS (default 60) each
cd fuzz && cargo fuzz run rustcam_svg -- -max_total_time=60 -dict=rustcam_svg.dict
```

A crash is written to `fuzz/artifacts/<target>/`; reproduce it with
`cargo fuzz run <target> fuzz/artifacts/<target>/<file>`, fix the library code, and add the
input as a unit test next to the code it broke.

## Corpus and dictionaries

`corpus/<target>/seed-*` are checked-in seeds taken from the crates' unit tests (plus a few
hand-made STL, DHCP and envelope packets). Everything else the fuzzer adds is ignored by git.
`<target>.dict` files hold grammar tokens for the text formats.

## CI

`.github/workflows/fuzz.yml` runs every target for 60 s on pull requests and pushes to
`main`, for 10 minutes daily (with corpus minimization), and on demand
(`workflow_dispatch`, seconds per target as input). The corpus is kept in the Actions cache
so scheduled runs build on each other; crashes are uploaded as the `fuzz-artifacts-<target>`
artifact.
