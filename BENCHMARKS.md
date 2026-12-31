# CHRORUST Benchmarks

## Machine

* **GPU:** NVIDIA GeForce GTX 1050 Ti (Pascal `sm_61`, 768 CUDA cores, 4 GiB GDDR5, driver 580.196.07)
* **CPU:** AMD Ryzen 7 5700X (Zen 3, 8 cores / 16 threads)
* **OS / Toolchain:** NixOS, AdaptiveCpp 25.10.0, CUDA 12.8, Clang 20.1.8, Rust nightly 1.103.0

## Kernel Optimization Progression (`L=4`, `arity=1`, 4,593,716,101 canonical candidates)

Target: `sdiv_4` (`x / 4` signed, 64 test vectors, exact canonical + dead-write-pruned enumeration).

| Build | GPU ms | GPU Mcand/s | CPU-16 ms | CPU-16 Mcand/s | GPU / CPU-16 |
|---|---:|---:|---:|---:|---:|
| Baseline (`cuda:sm_61`, `r[4]` array, 2D `range<2>`) | 15,349.03 | 299.3 | 3,554.97 | 1,292.2 | 0.23× |
| Optimized (`cuda:sm_61`, scalar `Regs`, `s0`-factored `s1` loop, flat 1D) | 1,060.69 | 4,330.9 | 2,301.95 | 1,995.6 | **2.17×** |
| Portable SSCP (`generic`, JIT specialized constants) | **727.38** | **6,315.5** | 2,242.57 | 2,048.4 | **3.08×** |

Why the baseline GPU lost to the CPU (0.23×) and how it was fixed (**14.5×–21.1× GPU speedup**):
1. **Local-memory spills:** indexing `uint64_t r[4]` and `cfg.imm[5]` by runtime operand indices forced NVPTX to spill the register file to local memory. Replacing `r[4]` with 4 scalar fields (`so::Regs`) and branchless `get_reg`/`set_reg`/`get_imm`/`get_shift` kept the entire state in registers.
2. **Global memory bandwidth & redundant `s0` work:** factoring suffixes by `s0` (`so::S0Group`) lets each work-item load prefix state once, execute `s0` once, and evaluate 50–250 `s1` candidates in registers (1 ALU op/candidate, >50× less memory traffic).
3. **Subgroup uniformity:** flat 1D `range<1>{Gc * Pc_pad}` (padded to 128 along `pi`) avoids AdaptiveCpp's 16×16 2D work-group splitting and ensures every subgroup shares the exact same `(s0, s1)` opcode with coalesced SoA prefix loads and zero switch-case divergence.
4. **High-multiply:** `unsigned __int128` / `__int128` emits native `mul.hi.u64` / `mul.hi.s64` instead of 4×32-bit emulation.
5. **SSCP JIT specialization (`generic`):** AdaptiveCpp's portable SSCP backend JIT-specializes `len`, `n_fast`, and `want0`, boosting `L=4` throughput further to **6.32 billion candidates/s** (warm; first-run cold JIT adds ~125–478 ms on `L=2..3`).

## GPU vs CPU Scaling Across `L = 1..4` (`cuda:sm_61`)

### Arity 1 (`sdiv_4`)

Command: `LC_ALL=C ./target/release/chrorust bench --max-len 4 --arity 1`

| L | Canonical candidates | GPU ms | GPU Mcand/s | CPU-16 ms | CPU-16 Mcand/s | Speedup | Hits (GPU == CPU) |
|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | 107 | 0.08 | 1.4 | 0.02 | 4.3 | 0.31× | 0 (identical) |
| 2 | 25,099 | 0.87 | 28.8 | 1.69 | 14.8 | 1.94× | 0 (identical) |
| 3 | 8,776,643 | 4.31 | 2,036.0 | 6.56 | 1,337.1 | **1.52×** | 0 (identical) |
| 4 | 4,593,716,101 | 1,067.64 | **4,302.7** | 2,416.25 | 1,901.2 | **2.26×** | 322 (identical) |

Against 1 CPU thread (`--threads 1`, `L=3`): GPU **3.32 ms (2,647 Mcand/s)** vs CPU-1 **35.87 ms (244.6 Mcand/s)** — **10.82×** speedup (at `L=4`, ~18× over 1 core on `cuda:sm_61` and ~26× on `generic`).

### Arity 2 (`floor_avg`)

Command: `LC_ALL=C ./target/release/chrorust bench --max-len 4 --arity 2`

| L | Canonical candidates | GPU ms | GPU Mcand/s | CPU-16 ms | CPU-16 Mcand/s | Speedup | Hits (GPU == CPU) |
|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | 237 | 0.06 | 3.8 | 0.02 | 11.4 | 0.33× | 0 (identical) |
| 2 | 96,759 | 1.56 | 61.8 | 1.29 | 75.1 | 0.82× | 0 (identical) |
| 3 | 53,315,793 | 14.42 | **3,696.9** | 27.69 | 1,925.2 | **1.92×** | 0 (identical) |
| 4 | 39,334,741,749 | 8,981.75 | **4,379.4** | 19,568.21 | 2,010.1 | **2.18×** | 24 (identical) |

## GPU Utilization (`nvidia-smi -lms 500`)

Sampled during `chrorust search --target floor_avg --device gpu --no-smt --no-million` (39.39B candidates, 8.86 s wall):

* **Compute utilization (`utilization.gpu`):** sustained **100%** across all 17 active 500 ms samples (`100 %` on every sample after launch).
* **Memory controller (`utilization.memory`):** **12–28%**, confirming the kernel is **compute-bound**, not memory- or PCIe-bound.
* **SM clock:** 1582–1708 MHz.

## Phase 4: `gprust` Integration Deltas

Verified CHRORUST rules (`rules/rules.json` v0.1.0, 61 SMT-proven rules) compiled offline into `gprust_ir::chrorust_rules` + `gprust_ir::opt` + 9 fixed-size x86-64 encodings in `x86_encoder.hpp`.

| Benchmark | Baseline (`GPRUST_NO_PEEPHOLE=1`) | CHRORUST peephole | Delta |
|---|---:|---:|---:|
| `bench -- 100000 42` x86-64 code size | 57.41 MiB | 46.48 MiB | **−19.0%** |
| `bench -- 100000 42` ELF `.o` size | 67.31 MiB | 56.38 MiB | **−16.2%** |
| `bench -- 100000 42` warm pipeline total | 487.59 ms | 452.26 ms | **−7.2%** |
| `chrorust_peephole` (43 mul/div/imm fns) | 3,022 B | 2,582 B | **−14.6%** |
| `workload_mul_div` (`GPRUST_OPT=1`) size | 2,780 B (`0xadc`) | 2,563 B (`0xa03`) | **−7.8%** |
| `workload_mul_div` (`GPRUST_OPT=1`) runtime | 4,846.6 ms | 4,610.9 ms | **−4.9%** |
| `digit_sum_loop` (`GPRUST_OPT=1`) size | 1,578 B (`0x62a`) | 1,503 B (`0x5df`) | **−4.8%** |
| `digit_sum_loop` (`GPRUST_OPT=1`) runtime | 1,962.4 ms | 1,898.3 ms | **−3.3%** |

All `divq`/`idivq` and memory `imulq` instructions in `workload_mul_div` (9 total) were replaced by verified `mul`/`imul` magic-number, `SDivPow2`, `AndImm`, and `MulFast` LEA/shift sequences. Remaining runtime in `gprust`-compiled Rust functions is dominated by `SlotAddr` stack-pointer indirections (~60/iter in `workload_mul_div`), which is why stock `rustc -O` runs in 98.3 ms / 62.9 ms.

