//! Rust mirror of the CHRORUST straight-line ISA (`kernels/include/superopt.hpp`).

use chrorust_sys::ImmConfig;
use serde::{Deserialize, Serialize};

pub const NREG: u8 = 4;
pub const NB: u8 = 9;
pub const N_OPS: u8 = 20;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Op {
    Add = 0,
    Sub = 1,
    And = 2,
    Or = 3,
    Xor = 4,
    Imul = 5,
    Lea2 = 6,
    Lea4 = 7,
    Lea8 = 8,
    Shl = 9,
    Shr = 10,
    Sar = 11,
    Mulhu = 12,
    Mulhs = 13,
    Slt = 14,
    Sltu = 15,
    Cmovnz = 16,
    Neg = 17,
    Not = 18,
    Setz = 19,
}

impl Op {
    pub fn from_u8(v: u8) -> Option<Self> {
        if v < N_OPS {
            // SAFETY: Op is repr(u8) with contiguous discriminants 0..N_OPS.
            Some(unsafe { core::mem::transmute::<u8, Op>(v) })
        } else {
            None
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Op::Add => "add",
            Op::Sub => "sub",
            Op::And => "and",
            Op::Or => "or",
            Op::Xor => "xor",
            Op::Imul => "imul",
            Op::Lea2 => "lea2",
            Op::Lea4 => "lea4",
            Op::Lea8 => "lea8",
            Op::Shl => "shl",
            Op::Shr => "shr",
            Op::Sar => "sar",
            Op::Mulhu => "mulhu",
            Op::Mulhs => "mulhs",
            Op::Slt => "slt",
            Op::Sltu => "sltu",
            Op::Cmovnz => "cmovnz",
            Op::Neg => "neg",
            Op::Not => "not",
            Op::Setz => "setz",
        }
    }

    pub fn is_unary(self) -> bool {
        matches!(self, Op::Neg | Op::Not | Op::Setz)
    }

    pub fn is_shift(self) -> bool {
        matches!(self, Op::Shl | Op::Shr | Op::Sar)
    }

    pub fn is_comm(self) -> bool {
        matches!(
            self,
            Op::Add | Op::And | Op::Or | Op::Xor | Op::Imul | Op::Mulhu | Op::Mulhs
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Inst {
    pub op: Op,
    pub dst: u8,
    pub a: u8,
    pub b: u8,
}

impl Inst {
    pub fn encode_digit(self) -> u32 {
        (((self.op as u32) * NREG as u32 + self.dst as u32) * NREG as u32 + self.a as u32) * NB as u32
            + self.b as u32
    }

    pub fn decode_digit(mut d: u32) -> Self {
        let b = (d % NB as u32) as u8;
        d /= NB as u32;
        let a = (d % NREG as u32) as u8;
        d /= NREG as u32;
        let dst = (d % NREG as u32) as u8;
        d /= NREG as u32;
        let op = Op::from_u8(d as u8).expect("valid op digit");
        Self { op, dst, a, b }
    }

    pub fn format(self, imms: &ImmConfig) -> String {
        let name = self.op.name();
        if self.op.is_unary() {
            format!("{name} r{}, r{}", self.dst, self.a)
        } else if self.op.is_shift() {
            format!("{name} r{}, r{}, {}", self.dst, self.a, imms.shift[self.b as usize])
        } else if self.b < NREG {
            format!("{name} r{}, r{}, r{}", self.dst, self.a, self.b)
        } else {
            format!(
                "{name} r{}, r{}, {}",
                self.dst,
                self.a,
                imms.imm[(self.b - NREG) as usize]
            )
        }
    }
}

pub fn pack_program(insts: &[Inst]) -> u64 {
    let mut c = 0u64;
    for (k, &i) in insts.iter().enumerate() {
        c |= (i.encode_digit() as u64) << (12 * k);
    }
    c
}

pub fn unpack_program(cand: u64, len: usize) -> Vec<Inst> {
    (0..len)
        .map(|k| Inst::decode_digit(((cand >> (12 * k)) & 0xFFF) as u32))
        .collect()
}

pub fn format_program(insts: &[Inst], imms: &ImmConfig) -> String {
    insts
        .iter()
        .map(|i| i.format(imms))
        .collect::<Vec<_>>()
        .join("; ")
}

/// Format an ISA sequence as idiomatic x86-64 pseudo-assembly (including cmp+cmovcc fusion).
pub fn format_x86_asm(insts: &[Inst], imms: &ImmConfig) -> String {
    const REGS: [&str; 4] = ["rax", "rcx", "rdx", "rsi"];
    let mut out = Vec::new();
    let mut k = 0;
    while k < insts.len() {
        let i = insts[k];
        // Fuse `slt/sltu tmp, x, y; cmovnz dst, tmp, src` -> `cmp x, y; cmovl/cmovb dst, src`
        if k + 1 < insts.len() && matches!(i.op, Op::Slt | Op::Sltu) {
            let next = insts[k + 1];
            if next.op == Op::Cmovnz && next.a == i.dst && next.dst != i.dst {
                let cmp_rhs = if i.b < NREG {
                    REGS[i.b as usize].to_string()
                } else {
                    format!("{}", imms.imm[(i.b - NREG) as usize])
                };
                let cmov_src = if next.b < NREG {
                    REGS[next.b as usize].to_string()
                } else {
                    format!("{}", imms.imm[(next.b - NREG) as usize])
                };
                let cc = if i.op == Op::Slt { "cmovl" } else { "cmovb" };
                out.push(format!("cmp {}, {}; {cc} {}, {}", REGS[i.a as usize], cmp_rhs, REGS[next.dst as usize], cmov_src));
                k += 2;
                continue;
            }
        }
        let d = REGS[i.dst as usize];
        let a = REGS[i.a as usize];
        let b_str = || {
            if i.b < NREG {
                REGS[i.b as usize].to_string()
            } else {
                format!("{}", imms.imm[(i.b - NREG) as usize])
            }
        };
        let s = match i.op {
            Op::Lea2 => format!("lea {d}, [{a} + {}*2]", b_str()),
            Op::Lea4 => format!("lea {d}, [{a} + {}*4]", b_str()),
            Op::Lea8 => format!("lea {d}, [{a} + {}*8]", b_str()),
            Op::Shl => format!("shl {d}, {a}, {}", imms.shift[i.b as usize]),
            Op::Shr => format!("shr {d}, {a}, {}", imms.shift[i.b as usize]),
            Op::Sar => format!("sar {d}, {a}, {}", imms.shift[i.b as usize]),
            Op::Neg => format!("neg {d}, {a}"),
            Op::Not => format!("not {d}, {a}"),
            Op::Setz => format!("test {a}, {a}; setz {d}"),
            Op::Slt => format!("cmp {a}, {}; setl {d}", b_str()),
            Op::Sltu => format!("cmp {a}, {}; setb {d}", b_str()),
            Op::Cmovnz => format!("test {a}, {a}; cmovnz {d}, {}", b_str()),
            Op::Mulhu => format!("mulhu {d}, {a}, {}", b_str()),
            Op::Mulhs => format!("mulhs {d}, {a}, {}", b_str()),
            _ => format!("{} {d}, {a}, {}", i.op.name(), b_str()),
        };
        out.push(s);
        k += 1;
    }
    out.join("; ")
}

/// Pure Rust reference evaluator (must match C++/SYCL `so::run`).
pub fn eval_program(insts: &[Inst], imms: &ImmConfig, x: u64, y: u64) -> u64 {
    let mut r = [x, y, 0u64, 0u64];
    for &i in insts {
        let a = r[i.a as usize];
        let b = if i.b < NREG {
            r[i.b as usize]
        } else {
            imms.imm[(i.b - NREG) as usize] as u64
        };
        let sh = imms.shift[i.b as usize] & 63;
        let v = match i.op {
            Op::Add => a.wrapping_add(b),
            Op::Sub => a.wrapping_sub(b),
            Op::And => a & b,
            Op::Or => a | b,
            Op::Xor => a ^ b,
            Op::Imul => a.wrapping_mul(b),
            Op::Lea2 => a.wrapping_add(b.wrapping_mul(2)),
            Op::Lea4 => a.wrapping_add(b.wrapping_mul(4)),
            Op::Lea8 => a.wrapping_add(b.wrapping_mul(8)),
            Op::Shl => a << sh,
            Op::Shr => a >> sh,
            Op::Sar => ((a as i64) >> sh) as u64,
            Op::Mulhu => (((a as u128) * (b as u128)) >> 64) as u64,
            Op::Mulhs => (((a as i64 as i128) * (b as i64 as i128)) >> 64) as u64,
            Op::Slt => u64::from((a as i64) < (b as i64)),
            Op::Sltu => u64::from(a < b),
            Op::Cmovnz => if a != 0 { b } else { r[i.dst as usize] },
            Op::Neg => 0u64.wrapping_sub(a),
            Op::Not => !a,
            Op::Setz => u64::from(a == 0),
        };
        r[i.dst as usize] = v;
    }
    r[0]
}
