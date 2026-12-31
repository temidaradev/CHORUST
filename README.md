# CHRORUST

A CHORAL-inspired, GPU-accelerated x86-64 superoptimizer (AdaptiveCpp SYCL 2020 + Rust)
that discovers SMT-proven peephole rewrite rules and compiles them offline into the
`gprust` `rustc` backend.

## Quick start

```sh
nix develop                                   # CUDA 12.8 + AdaptiveCpp, Rust nightly, Bitwuzla, Z3
nix develop .#intel                           # Portable SSCP / Level Zero (Intel Arc)

cargo build --release
./target/release/chrorust info
./target/release/chrorust search --all-gate1  # Discover + 1M-filter + SMT-prove all Gate 1 idioms
./target/release/chrorust bench --max-len 4   # GPU vs CPU throughput benchmark (L=1..4)
./target/release/chrorust build-db            # Build rules/rules.json (61 SMT-proven rules)
./target/release/chrorust verify              # Independently re-verify every rule in rules/rules.json
./target/release/chrorust export-gprust       # Emit deterministic Rust rule table for gprust
cargo test --release                          # Self-contained test suite (GPU==CPU, Gate 1, CEGIS, Gate 2 DB)
```

## Layout

| Path | Description |
|---|---|
| `kernels/` | Standalone AdaptiveCpp SYCL + host CPU library (`libchrorust_gpu.so`) |
| `crates/chrorust_sys` | Safe Rust FFI wrapper (CMake/Ninja build, `CHRORUST_ACPP_TARGETS=cuda:sm_61` or `generic`) |
| `crates/chrorust_core` | ISA mirror, targets (pure + `gprust_ir::interp`), x86-64 cost model (Zen 3 / Generic), SMT CEGIS prover, rule DB & generalizer |
| `crates/chrorust_cli` | `chrorust` CLI and self-contained integration tests |
| `rules/rules.json` | 61 SMT-proven rules with Zen 3 / Generic costs and SHA-256 proof certificates |
| `DESIGN.md` | Architecture, ISA, canonical pruning, GPU kernel layout, SMT verification, cost model, gprust integration |
| `BENCHMARKS.md` | GPU vs CPU search throughput, GPU utilization, and `gprust` Phase 4 code-size / runtime deltas |
