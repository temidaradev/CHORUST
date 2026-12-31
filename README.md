# CHORUST

A CHORAL-inspired, GPU-accelerated x86-64 superoptimizer (AdaptiveCpp SYCL 2020 + Rust)
that discovers SMT-proven peephole rewrite rules offline and exports them into the
[`gprust`](https://github.com/temidaradev/gprust) `rustc` codegen backend.

## How to Use CHORUST

CHORUST is an **offline rule-discovery and verification tool** — you never run the
superoptimizer during normal Rust builds. Its workflow has two modes:

### 1. Everyday use (already active inside `gprust`)

The 61 SMT-proven rules discovered by CHORUST are already exported into
`~/gprust/crates/gprust_ir/src/chorust_rules.rs` and run automatically whenever you
compile Rust code with `gprust`:

```sh
cd ~/gprust
nix develop
cargo build --release -p gprust_cli -p gprust_backend -p gprust_gpu --bins --lib
export PATH="$PWD/target/release:$PATH"

# Compile any Cargo project or standalone .rs file (CHORUST peepholes run automatically)
gprust build
GPRUST_OPT=1 gprust build --release

# A/B test with CHORUST peepholes disabled
GPRUST_NO_PEEPHOLE=1 gprust build
```

### 2. Discovering, verifying, and updating rules with `chorust`

```sh
cd ~/CHORUST
nix develop                                   # CUDA 12.8 + AdaptiveCpp, Rust nightly, Bitwuzla, Z3
# or: nix develop .#intel                     # Portable SSCP / Level Zero (Intel Arc)

cargo build --release
```

Common CLI commands:

```sh
# Check which SYCL GPU device is detected
./target/release/chorust info

# Search for optimal x86-64 sequences for one target or all 28 Gate 1 targets
# (runs GPU search -> 1M-vector CPU filter -> Bitwuzla/Z3 SMT proof + CEGIS)
./target/release/chorust search --target abs
./target/release/chorust search --target mul_45 --profile generic
./target/release/chorust search --all-gate1

# Run on CPU threads instead of GPU, or swap SMT solver
./target/release/chorust search --target sdiv_8 --device cpu --threads 16 --solver z3

# Benchmark GPU vs CPU search throughput for L=1..4 (checks identical hit sets)
LC_ALL=C ./target/release/chorust bench --max-len 4 --arity 1
LC_ALL=C ./target/release/chorust bench --max-len 4 --arity 2

# Rebuild the full rule database (all Gate 1 + generalized muls + magic-number divisions)
./target/release/chorust build-db --out rules/rules.json

# Independently re-verify every rule and SHA-256 certificate in rules/rules.json
./target/release/chorust verify rules/rules.json --solver bitwuzla
./target/release/chorust verify rules/rules.json --solver z3

# Export verified rules into gprust after adding new targets to crates/chorust_core/src/targets.rs
./target/release/chorust export-gprust \
  --db rules/rules.json \
  --out ~/gprust/crates/gprust_ir/src/chorust_rules.rs

# Run the full self-contained test suite (GPU==CPU determinism, Gate 1, CEGIS, Gate 2 DB)
cargo test --release
```

To build the portable SSCP JIT kernel (works on both GTX 1050 Ti and Intel Arc Level Zero):

```sh
CHORUST_ACPP_TARGETS=generic cargo build --release
```

## Layout

| Path | Description |
|---|---|
| `kernels/` | Standalone AdaptiveCpp SYCL + host CPU library (`libchorust_gpu.so`) |
| `crates/chorust_sys` | Safe Rust FFI wrapper (CMake/Ninja build, `CHORUST_ACPP_TARGETS=cuda:sm_61` or `generic`) |
| `crates/chorust_core` | ISA mirror, targets (pure + `gprust_ir::interp`), x86-64 cost model (Zen 3 / Generic), SMT CEGIS prover, rule DB & generalizer |
| `crates/chorust_cli` | `chorust` CLI and self-contained integration tests |
| `rules/rules.json` | 61 SMT-proven rules with Zen 3 / Generic costs and SHA-256 proof certificates |
| `DESIGN.md` | Architecture, ISA, canonical pruning, GPU kernel layout, SMT verification, cost model, gprust integration |
| `BENCHMARKS.md` | GPU vs CPU search throughput, GPU utilization, and `gprust` Phase 4 code-size / runtime deltas |
