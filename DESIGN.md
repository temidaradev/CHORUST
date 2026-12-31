# CHRORUST Design

CHRORUST is a CHORAL-inspired, GPU-accelerated x86-64 superoptimizer that
discovers SMT-verified peephole rewrite rules and compiles them offline into
the **gprust** `rustc` codegen backend.

## 1. Motivation and Inspiration

* **CHORAL (Ebcioğlu, 1986/1990):** generate-and-test with early pruning
  ("intelligent backtracking"). Candidates are generated structurally in
  canonical form, pruned by cheap syntactic/dataflow constraints before
  execution, and filtered by fast semantic tests before formal verification.
* **Massalin (1987), STOKE, Souper:** exhaustive enumeration of short
  straight-line machine sequences, fast test-vector filtering, and formal
  equivalence proofs over fixed-width bitvectors (CEGIS loop) before any rule
  enters the rule database.
* **Why GPU:** unlike single-pass code encoding (branchy, PCIe transfer-bound),
  exhaustive superoptimization sends a few hundred bytes of test vectors to the
  GPU, runs billions of independent straight-line ALU evaluations per second
  with zero global memory traffic in the hot loop, and reads back a handful of
  matching candidate IDs.

## 2. Target ISA

Straight-line 64-bit register machine designed to map directly onto x86-64
instructions (and onto `gprust`'s x86-64 emitter):

* **Registers:** 4 × 64-bit (`r0..r3`). On entry, `r0 = x`, `r1 = y` (for
  2-input targets; `r1 = 0` for 1-input targets), `r2 = r3 = 0`. Output is `r0`
  after the last instruction (whose `dst` is fixed to `r0`).
* **20 Opcodes (`so::Op`):**
  * Binary ALU: `ADD`, `SUB`, `AND`, `OR`, `XOR`, `IMUL`
  * Scaled-index LEA: `LEA2` (`a + b*2`), `LEA4` (`a + b*4`), `LEA8` (`a + b*8`)
  * Immediate shifts: `SHL`, `SHR`, `SAR` (shift amount from configurable 9-entry
    table, default `{1, 2, 3, 4, 8, 16, 31, 32, 63}`)
  * High multiply: `MULHU`, `MULHS` (upper 64 bits of unsigned/signed `a * b`)
  * Comparisons: `SLT` (`a <s b`), `SLTU` (`a <u b`)
  * Conditional move: `CMOVNZ` (`dst = (a != 0) ? b : dst`) — directly models
    x86 `test/cmp + cmovcc` so `min`/`max` (signed & unsigned) are discoverable
    at length 2 (`slt/sltu + cmovnz`), fusing into `cmp + cmovcc` on x86-64.
  * Unary: `NEG` (`-a`), `NOT` (`~a`), `SETZ` (`a == 0`)
* **Operands (`b` in `0..9`):**
  * For non-shift ops: `0..3` select registers `r0..r3`; `4..8` select a
    configurable 5-entry immediate table (default `{1, -1, 2, 3, 63}`).
  * For shift ops: `0..8` index the 9-entry shift table.
  * Allowing per-search immediate/shift tables lets targets like `x / 2^k`
    (which require shift `64 - k` or mask `2^k - 1`) or magic-number division
    skeletons be searched without bloating the global opcode/immediate space.

## 3. Canonical Enumeration and Pruning (CHORAL Generate-and-Test)

Naive mixed-radix enumeration over `DIGITS = 20 * 4 * 4 * 9 = 2,880` digits
wastes >99% of threads on non-canonical or dead sequences (and causes warp
divergence on the GPU). CHRORUST eliminates that waste structurally before the
inner loop:

1. **Exact canonical instruction compaction:**
   Every instruction is encoded as a compact `uint16_t` digit in `0..DIGITS`,
   and valid instruction lists are pre-built on the host indexed by the 4-bit
   `written` register mask (`1..15`), enforcing:
   * Unary ops (`NEG`, `NOT`, `SETZ`): `b == 0`.
   * Commutative ops (`ADD`, `AND`, `OR`, `XOR`, `IMUL`, `MULHU`, `MULHS`):
     if `b < 4`, then `a <= b`.
   * Read-before-write: every source register (`a`; `b` if reg and non-shift;
     `dst` for `CMOVNZ`) must already be in `written`.
   * Canonical temp allocation (register renaming symmetry): if `dst` is not in
     `written`, `dst` must be the lowest unwritten register (`ctz(~written)`).
     For 1-input targets (`written = 0b0001`), `k = 0` only writes `r0` or `r1`.
   * Trivial no-op / redundant identity elimination:
     * `AND`/`OR` with `a == b` (reg)
     * `SUB`/`SLT`/`SLTU` with `a == b` (reg) (`XOR r, r, r` is kept as the
       canonical zero-producing idiom)
     * `CMOVNZ` with `b == dst` (reg)
     * `IMUL` with immediate `1`
2. **Dead-write / liveness pruning:**
   For `L >= 2`, the final instruction `p[L - 1]` writes `r0`. Every earlier
   instruction `p[k]` (`k < L - 1`) must write a register that is read by some
   later instruction `j > k` before being overwritten; in particular, `p[L - 1]`
   must read `p[L - 2].dst` (since `p[L - 2]` is dead otherwise).
3. **Host-side prefix tree + GPU-side dense suffix search:**
   * For `L = 1`: single small table of valid final instructions.
   * For `L = 2`: all canonical `(p[0], p[1])` pairs enumerated densely.
   * For `L = 3`: host builds the flat array of valid `p[0]` prefixes (≈200 for
     arity 1, ≈700 for arity 2); for each `written` mask, a dense table of valid
     `(p[1], p[2])` suffixes (where `p[2]` reads `p[1].dst` and `p[0].dst` is
     live!) is uploaded once to persistent device arenas. A single batched SYCL
     kernel processes all prefixes × suffixes in one launch.
   * For `L = 4`: host builds valid `(p[0], p[1])` prefixes (with `p[0]` live
     into `p[1]` or remaining live), groups them by `(written_mask, req_mask)`,
     pre-evaluates prefix register states `(r0..r3)` for the first 4 test
     vectors in a fast prefix kernel (or host buffer), and launches batched
     suffix kernels testing `(p[2], p[3])` against those pre-evaluated states
     before verifying full `n` vectors on match.
   * Candidate identity is a canonical 64-bit packed code of the `L` instruction
     digits (`d0 | (d1 << 12) | (d2 << 24) | (d3 << 36)`), so candidate IDs are
     self-contained, length-independent, and identical across GPU and CPU.

## 4. GPU Kernel Layout and Portability

* **Standard SYCL 2020** (AdaptiveCpp): zero CUDA-only APIs, zero PTX asm, zero
  warp-size assumptions. Tested on both `ACPP_TARGETS=cuda:sm_61` (GTX 1050 Ti)
  and `ACPP_TARGETS=generic` (portable SSCP JIT / Intel Arc B580 Level Zero).
* **Persistent grow-only device arenas** (leaked singleton context, matching
  `gprust_gpu.cpp` to avoid `cudaErrorCudartUnloading` in static destructors):
  zero `malloc_device`/`free` inside steady-state searches.
* **Subgroup-friendly fast reject:** all threads in a work-group share the same
  prefix (or test the exact same suffix index across prefixes) and evaluate test
  vector 0 first. Test vectors are ordered with high-entropy inputs first so
  >99.9% of candidates reject on vector 0 in 1–2 instructions.
* **Determinism:** GPU and CPU execute the exact same canonical candidate set
  and the exact same `so::run` header. Returned hits are sorted by candidate ID
  on the host so GPU and CPU produce identical hit sets.

## 5. Verification (Phase 2 — CEGIS + SMT)

No rule enters the database without a formal proof:

1. **Stage 1 (GPU/CPU search):** 64 test vectors mixing boundary values
   (`0, 1, -1, 2, -2, I64::MIN, I64::MAX, U64::MAX, 2^k ± 1`) and deterministic
   pseudo-random 64-bit values.
2. **Stage 2 (Fast CPU filter):** every surviving candidate is tested against
   1,000,000 edge + random vectors using `so::run` on the CPU. This also guards
   against transient host RAM bit-flips.
3. **Stage 3 (SMT equivalence proof over `(_ BitVec 64)`):**
   Emit a self-contained SMT-LIB2 (`QF_BV`) script asserting
   `(not (= (spec x y) (cand x y)))` (plus any preconditions, e.g. `y != 0` or
   shift range) and check `(check-sat)` with Bitwuzla or Z3:
   * `unsat` → **PROVEN**. Compute SHA-256 hash of the exact `.smt2` script and
     store the script/hash as the proof certificate so `chrorust verify` can
     re-verify the entire database standalone.
   * `sat` → **COUNTEREXAMPLE**. Extract `(x, y)` from `(get-value (x y))`,
     discard the candidate, log the counterexample, and feed `(x, y)` back into
     the search test-vector set (CEGIS loop).

## 6. Cost Model and Rule Database (Phase 3)

* **Pluggable x86-64 cost model** (`CostProfile`: `Zen3` and `Generic`):
  models encoded byte size, critical-path latency (cycles), and reciprocal
  throughput (`uops.info` Zen 3 / generic x86-64 tables), including instruction
  fusion (`slt/sltu + cmovnz` → `cmp + cmovcc`) and register-to-register vs
  immediate encodings.
  Composite score: configurable weighted sum (default `latency * 10 + rthru * 4 + bytes`),
  with ties broken by encoded bytes then instruction count.
* **Rule database (`rules/rules.json`):** versioned JSON storing:
  * `schema_version`, `db_version`, `solver`, `cost_profile`
  * Per rule: `id`, `name`, `arity`, `pattern` (IR / semantic spec),
    `preconditions`, `replacement` (canonical instruction sequence + asm),
    `imms`, `shifts`, `cost` (`bytes`, `latency`, `rthru`, `score`),
    `proof_sha256`, `smt2` (reproducible certificate).
* **Constant generalization:**
  * Multiply by `2^a ± 2^b`, `3*2^a`, `5*2^a`, `9*2^a`, `(2^a+1)*(2^b+1)`
    synthesized from verified LEA/shift/add/sub skeletons.
  * Unsigned & signed division by constant `c > 1`: Hacker's Delight / LLVM
    `DivisionByConstantInfo` computes magic multiplier `M`, shift `s`, and
    add-flag analytically; CHRORUST verifies the instruction skeleton around
    `MULHU`/`MULHS` + shift/add with SMT for every concrete rule emitted.

## 7. Integration into `gprust` (Phase 4)

`gprust` keeps every vreg in `[rbp - 8*(v+1)]` and requires exact up-front
code size prediction (`abi::enc::inst_size` matching `x86_encoder.hpp`).

CHRORUST integrates into `gprust` at two clean, deterministic layers:

1. **IR-level peephole pass (`crates/gprust_ir/src/opt.rs`):**
   Generated deterministically from `CHRORUST/rules/rules.json` (recording the
   DB version and proof hashes). Runs before `Batch::pack()` (gated on
   `GPRUST_PEEPHOLE` or enabled by default when verified safe), performing:
   * Constant propagation / folding within basic blocks
   * Verified algebraic identities (`x + 0`, `x * 1`, `x * 0`, `x & x`, `x ^ x`,
     `x << 0`, `x & (x-1)`, etc.)
   * Strength reduction of `Mul` by verified constants into `Shl`/`Add`/`Sub`
     or specialized fast ops
   * Strength reduction of `Div`/`Rem` by constant powers of two (unsigned shift
     / mask, signed bias + arithmetic shift) and magic-number unsigned/signed
     constant division
   * Pattern recognition for verified idioms (`abs`, `min`/`max`, `sign`,
     `sext32`, `avg`, `x == 0`, `x != 0`).
2. **Specialized fixed-size x86-64 ops in `abi.rs` + `x86_encoder.hpp`:**
   Add compact fixed-size immediate/strength-reduced IR ops where they save both
   bytes and cycles (e.g., `AddImm`, `SubImm`, `AndImm`, `ShlImm`, `ShrImm`,
   `LeaScale`, `MulHi`, `Cmov`) — updating `gprust_ir/src/abi.rs`,
   `gprust_ir/src/interp.rs`, `kernels/include/gprust_ir.h`, and
   `kernels/src/x86_encoder.hpp` in lockstep so fixed-size pre-sizing and
   GPU/CPU byte-identical encoding are strictly preserved.
