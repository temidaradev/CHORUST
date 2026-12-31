//! Real x86-64 cost model (Zen 3 and Generic profiles) based on uops.info tables.
//!
//! Models encoded instruction bytes, critical-path latency (cycles), and
//! reciprocal throughput (in tenths of a cycle to avoid float drift), including
//! two-address move overhead (`dst != a`) and `cmp + cmovcc` fusion.

use chrorust_sys::ImmConfig;
use serde::{Deserialize, Serialize};

use crate::isa::{Inst, NREG, Op};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CostProfile {
    Zen3,
    Generic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cost {
    pub bytes: u32,
    /// Critical-path latency in cycles (x10 for 0.1-cycle precision).
    pub latency_x10: u32,
    /// Sum of reciprocal throughputs in cycles (x10).
    pub rthru_x10: u32,
    pub inst_count: u32,
    /// Composite ranking score (lower is better).
    pub score: u32,
}

struct OpCost {
    bytes_rr: u32,
    bytes_ri: u32,
    lat_x10: u32,
    rthru_x10: u32,
    /// True if x86-64 instruction is destructive 2-address (`dst = dst op src`),
    /// needing a 3-byte `mov dst, a` when `dst != a`.
    two_addr: bool,
}

fn op_cost(op: Op, profile: CostProfile, b_imm: Option<i64>) -> OpCost {
    let imm_extra = match b_imm {
        Some(v) if (-128..=127).contains(&v) => 1, // imm8
        Some(v) if (i32::MIN as i64..=i32::MAX as i64).contains(&v) => 4, // imm32
        Some(_) => 10, // needs movabs r64, imm64 + reg op
        None => 0,
    };

    match profile {
        // AMD Zen 3 (Ryzen 7 5700X) uops.info latency & reciprocal throughput (x10).
        CostProfile::Zen3 => match op {
            Op::Add | Op::Sub | Op::And | Op::Or | Op::Xor => OpCost {
                bytes_rr: 3,
                bytes_ri: if imm_extra <= 4 { 3 + imm_extra } else { 10 + 3 },
                lat_x10: 10,
                rthru_x10: 3, // 0.25 -> 0.3 rounded
                two_addr: true,
            },
            Op::Imul => OpCost {
                bytes_rr: 4,
                bytes_ri: if imm_extra <= 4 { 3 + imm_extra } else { 10 + 4 },
                lat_x10: 30,
                rthru_x10: 10,
                two_addr: b_imm.is_none(), // imul r64, r64, imm is 3-addr!
            },
            // Zen 3 fast LEA (scale 2/4/8 with base+index): 1-2 cyc latency, 0.5 rthru, 4 bytes, 3-addr!
            Op::Lea2 | Op::Lea4 | Op::Lea8 => OpCost {
                bytes_rr: 4,
                bytes_ri: 7, // lea [a + imm] or scaled
                lat_x10: 20, // slow-ish 3-component / scaled LEA on Zen 3 is 2 cyc (1 cyc for simple)
                rthru_x10: 5,
                two_addr: false,
            },
            Op::Shl | Op::Shr | Op::Sar => OpCost {
                bytes_rr: 4,
                bytes_ri: 4, // REX.W + C1 + ModRM + imm8 (3 bytes if imm == 1)
                lat_x10: 10,
                rthru_x10: 5,
                two_addr: true,
            },
            Op::Mulhu | Op::Mulhs => OpCost {
                // mov rax, a; mul/imul b; mov dst, rdx (+ movabs if imm)
                bytes_rr: 3 + 3 + 3,
                bytes_ri: 10 + 3 + 3 + 3,
                lat_x10: 40,
                rthru_x10: 20,
                two_addr: false,
            },
            Op::Slt | Op::Sltu => OpCost {
                // cmp a, b; setcc al; movzx dst, al
                bytes_rr: 3 + 3 + 3,
                bytes_ri: (if imm_extra <= 4 { 3 + imm_extra } else { 10 + 3 }) + 3 + 3,
                lat_x10: 20,
                rthru_x10: 10,
                two_addr: false,
            },
            Op::Cmovnz => OpCost {
                // test a, a; cmovnz dst, b
                bytes_rr: 3 + 4,
                bytes_ri: 3 + 5 + 4, // mov tmp, imm; cmovnz
                lat_x10: 20,
                rthru_x10: 6,
                two_addr: false, // reads dst natively
            },
            Op::Neg | Op::Not => OpCost {
                bytes_rr: 3,
                bytes_ri: 3,
                lat_x10: 10,
                rthru_x10: 3,
                two_addr: true,
            },
            Op::Setz => OpCost {
                // test a, a; setz al; movzx dst, al
                bytes_rr: 3 + 3 + 3,
                bytes_ri: 9,
                lat_x10: 20,
                rthru_x10: 8,
                two_addr: false,
            },
        },
        // Generic x86-64 baseline profile (conservative Intel/AMD average).
        CostProfile::Generic => match op {
            Op::Add | Op::Sub | Op::And | Op::Or | Op::Xor => OpCost {
                bytes_rr: 3,
                bytes_ri: if imm_extra <= 4 { 3 + imm_extra } else { 10 + 3 },
                lat_x10: 10,
                rthru_x10: 3,
                two_addr: true,
            },
            Op::Imul => OpCost {
                bytes_rr: 4,
                bytes_ri: if imm_extra <= 4 { 3 + imm_extra } else { 10 + 4 },
                lat_x10: 30,
                rthru_x10: 10,
                two_addr: b_imm.is_none(),
            },
            Op::Lea2 | Op::Lea4 | Op::Lea8 => OpCost {
                bytes_rr: 4,
                bytes_ri: 7,
                lat_x10: 30, // Intel 3-cycle slow LEA / scaled
                rthru_x10: 10,
                two_addr: false,
            },
            Op::Shl | Op::Shr | Op::Sar => OpCost {
                bytes_rr: 4,
                bytes_ri: 4,
                lat_x10: 10,
                rthru_x10: 5,
                two_addr: true,
            },
            Op::Mulhu | Op::Mulhs => OpCost {
                bytes_rr: 9,
                bytes_ri: 19,
                lat_x10: 40,
                rthru_x10: 20,
                two_addr: false,
            },
            Op::Slt | Op::Sltu => OpCost {
                bytes_rr: 9,
                bytes_ri: (if imm_extra <= 4 { 3 + imm_extra } else { 13 }) + 6,
                lat_x10: 20,
                rthru_x10: 10,
                two_addr: false,
            },
            Op::Cmovnz => OpCost {
                bytes_rr: 7,
                bytes_ri: 12,
                lat_x10: 20,
                rthru_x10: 10,
                two_addr: false,
            },
            Op::Neg | Op::Not => OpCost {
                bytes_rr: 3,
                bytes_ri: 3,
                lat_x10: 10,
                rthru_x10: 3,
                two_addr: true,
            },
            Op::Setz => OpCost {
                bytes_rr: 9,
                bytes_ri: 9,
                lat_x10: 20,
                rthru_x10: 10,
                two_addr: false,
            },
        },
    }
}

/// Evaluate exact x86-64 cost of a straight-line program under `profile`.
pub fn estimate_cost(insts: &[Inst], imms: &ImmConfig, profile: CostProfile) -> Cost {
    let mut ready = [0u32; 4]; // cycle (x10) when each register becomes ready
    let mut total_bytes = 0u32;
    let mut total_rthru = 0u32;
    let mut k = 0;

    while k < insts.len() {
        let i = insts[k];
        // Check `slt/sltu tmp, a, b; cmovnz dst, tmp, src` fusion -> `cmp a, b; cmovcc dst, src`
        if k + 1 < insts.len() && matches!(i.op, Op::Slt | Op::Sltu) {
            let next = insts[k + 1];
            if next.op == Op::Cmovnz && next.a == i.dst && next.dst != i.dst {
                let cmp_bytes = if i.b < NREG { 3 } else { 4 };
                let cmov_bytes = if next.b < NREG { 4 } else { 9 };
                total_bytes += cmp_bytes + cmov_bytes;
                total_rthru += 8; // cmp (0.25) + cmov (0.5)
                let mut dep = ready[i.a as usize].max(ready[next.dst as usize]);
                if i.b < NREG {
                    dep = dep.max(ready[i.b as usize]);
                }
                if next.b < NREG {
                    dep = dep.max(ready[next.b as usize]);
                }
                ready[next.dst as usize] = dep + 20; // cmp (1) + cmov (1)
                k += 2;
                continue;
            }
        }

        let b_imm = if !i.op.is_unary() && !i.op.is_shift() && i.b >= NREG {
            Some(imms.imm[(i.b - NREG) as usize])
        } else {
            None
        };
        let c = op_cost(i.op, profile, b_imm);
        let mut bytes = if b_imm.is_some() { c.bytes_ri } else { c.bytes_rr };
        // Special-case shift by 1 (3-byte encoding on x86-64: REX.W D1 /r)
        if i.op.is_shift() && imms.shift[i.b as usize] == 1 {
            bytes = 3;
        }
        // Special-case `xor r, r, r` (zero idiom: 2-byte `xor eXX, eXX`, 0 latency!)
        let is_zero_idiom = i.op == Op::Xor && i.b < NREG && i.a == i.b;
        let (lat, rthru) = if is_zero_idiom {
            bytes = 2;
            (0, 2)
        } else {
            // Destructive 2-address op needs `mov dst, a` if `dst != a` (unless commutative & dst == b).
            let needs_mov = c.two_addr && i.dst != i.a && !(i.op.is_comm() && i.b < NREG && i.dst == i.b);
            if needs_mov {
                bytes += 3;
            }
            // Note: LEA with a == b on Lea2 (`lea [a + a*2]`) is still scaled, 4 bytes.
            (c.lat_x10, c.rthru_x10)
        };

        let mut dep = if is_zero_idiom { 0 } else { ready[i.a as usize] };
        if !is_zero_idiom && !i.op.is_unary() && !i.op.is_shift() && i.b < NREG {
            dep = dep.max(ready[i.b as usize]);
        }
        if i.op == Op::Cmovnz {
            dep = dep.max(ready[i.dst as usize]);
        }
        ready[i.dst as usize] = dep + lat;
        total_bytes += bytes;
        total_rthru += rthru;
        k += 1;
    }

    let latency_x10 = ready[0];
    // Weighted composite score: prioritize latency, then throughput, then encoded size.
    let score = latency_x10 * 3 + total_rthru * 2 + total_bytes * 2;
    Cost {
        bytes: total_bytes,
        latency_x10,
        rthru_x10: total_rthru,
        inst_count: insts.len() as u32,
        score,
    }
}
