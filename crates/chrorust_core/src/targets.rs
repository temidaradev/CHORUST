//! Target specifications (pure functions and `gprust_ir` snippets evaluated via
//! `gprust_ir::interp`) plus deterministic edge+PRNG test vector generation.

use chrorust_sys::ImmConfig;
use gprust_ir::interp::{Interp, NoExterns};
use gprust_ir::{Batch, Cond, ExtKind, FuncBuilder, Op as IrOp, Ty};

pub enum TargetOracle {
    /// Direct pure Rust reference function.
    Fn(fn(u64, u64) -> u64),
    /// A `gprust_ir` batch whose function `target` is evaluated by `gprust_ir::interp`.
    GprustIr(Batch),
}

pub struct Target {
    pub name: &'static str,
    pub description: &'static str,
    pub arity: u32,
    pub max_len: u32,
    pub imms: ImmConfig,
    /// SMT-LIB2 expression in terms of 64-bit bitvectors `x` (and `y` if arity==2).
    pub smt_spec: String,
    /// Optional SMT-LIB2 precondition (e.g. `(not (= x #x8000000000000000))`), or empty.
    pub smt_precond: String,
    pub oracle: TargetOracle,
}

impl Target {
    pub fn eval(&self, x: u64, y: u64) -> u64 {
        match &self.oracle {
            TargetOracle::Fn(f) => f(x, y),
            TargetOracle::GprustIr(batch) => {
                let mut interp = Interp::new(batch, NoExterns);
                let args = if self.arity == 1 { &[x][..] } else { &[x, y][..] };
                interp.call_by_name("target", args).expect("gprust_ir interp")
            }
        }
    }

    pub fn eval_many(&self, xs: &[u64], ys: &[u64]) -> Vec<u64> {
        match &self.oracle {
            TargetOracle::Fn(f) => xs.iter().zip(ys).map(|(&x, &y)| f(x, y)).collect(),
            TargetOracle::GprustIr(batch) => {
                let mut interp = Interp::new(batch, NoExterns);
                let fi = batch.func_by_name("target").expect("target fn");
                xs.iter()
                    .zip(ys)
                    .map(|(&x, &y)| {
                        interp.fuel = 10_000_000;
                        let args = if self.arity == 1 { &[x][..] } else { &[x, y][..] };
                        interp.call(fi, args, 0).expect("gprust_ir interp")
                    })
                    .collect()
            }
        }
    }
}

/// Deterministic xorshift64* PRNG for test vector generation.
pub struct Rng(pub u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
    }
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

/// Generate `n` (up to 64) test vectors.
/// IMPORTANT: indices 0..4 are high-entropy non-trivial random values so that
/// >99.999% of wrong candidates fail immediately on vector 0 in the GPU hot loop;
/// indices 4..n include all key edge cases (0, 1, -1, MIN, MAX, 2^k +- 1) plus randoms.
pub fn make_test_vectors(arity: u32, n: usize, seed: u64) -> (Vec<u64>, Vec<u64>) {
    let mut rng = Rng::new(seed);
    let mut xs = Vec::with_capacity(n);
    let mut ys = Vec::with_capacity(n);

    // First 4 vectors: high-entropy random values for maximum fast-reject power.
    for _ in 0..4.min(n) {
        xs.push(rng.next_u64());
        ys.push(if arity == 2 { rng.next_u64() } else { 0 });
    }

    let edges: &[u64] = &[
        0,
        1,
        u64::MAX,        // -1
        2,
        (-2i64) as u64,
        3,
        (-3i64) as u64,
        7,
        (-7i64) as u64,
        8,
        (-8i64) as u64,
        15,
        16,
        (-16i64) as u64,
        31,
        32,
        63,
        64,
        0x7FFF_FFFF,
        0x8000_0000,
        0xFFFF_FFFF,
        0x1_0000_0000,
        i64::MAX as u64,
        i64::MIN as u64,
        (i64::MIN + 1) as u64,
        (i64::MAX - 1) as u64,
        0x5555_5555_5555_5555,
        0xAAAA_AAAA_AAAA_AAAA,
        0x0000_0001_8000_0000,
        0xFFFF_FFFF_8000_0000,
    ];

    if arity == 1 {
        for &e in edges {
            if xs.len() >= n {
                break;
            }
            xs.push(e);
            ys.push(0);
        }
        while xs.len() < n {
            xs.push(rng.next_u64());
            ys.push(0);
        }
    } else {
        // Pair interesting edges (including equal, opposite, min/max, overflow boundaries).
        let pairs: &[(u64, u64)] = &[
            (0, 0),
            (0, 1),
            (1, 0),
            (1, 1),
            (u64::MAX, u64::MAX),
            (u64::MAX, 0),
            (0, u64::MAX),
            (u64::MAX, 1),
            (1, u64::MAX),
            (i64::MIN as u64, i64::MAX as u64),
            (i64::MAX as u64, i64::MIN as u64),
            (i64::MIN as u64, i64::MIN as u64),
            (i64::MAX as u64, i64::MAX as u64),
            (i64::MIN as u64, 0),
            (0, i64::MIN as u64),
            ((-5i64) as u64, 5),
            (5, (-5i64) as u64),
            ((-10i64) as u64, (-3i64) as u64),
            ((-3i64) as u64, (-10i64) as u64),
            (0xFFFF_FFFF_FFFF_FFFE, 0xFFFF_FFFF_FFFF_FFFF),
            (0x8000_0000_0000_0001, 0x7FFF_FFFF_FFFF_FFFF),
            (42, 42),
            (100, 3),
            (3, 100),
            (0x5555_5555_5555_5555, 0xAAAA_AAAA_AAAA_AAAA),
            (0xAAAA_AAAA_AAAA_AAAA, 0x5555_5555_5555_5555),
        ];
        for &(a, b) in pairs {
            if xs.len() >= n {
                break;
            }
            xs.push(a);
            ys.push(b);
        }
        while xs.len() < n {
            xs.push(rng.next_u64());
            ys.push(rng.next_u64());
        }
    }
    (xs, ys)
}

/// Generate `n` (e.g. 1,000,000) verification vectors for Phase 2 fast CPU filtering.
pub fn make_million_vectors(arity: u32, n: usize, seed: u64) -> (Vec<u64>, Vec<u64>) {
    let (mut xs, mut ys) = make_test_vectors(arity, 64.min(n), seed);
    let mut rng = Rng::new(seed ^ 0xDEAD_BEEF_CAFE_BABE);
    xs.reserve(n - xs.len());
    ys.reserve(n - ys.len());
    while xs.len() < n {
        xs.push(rng.next_u64());
        ys.push(if arity == 2 { rng.next_u64() } else { 0 });
    }
    (xs, ys)
}

// --- Helper builders for gprust_ir semantic oracles ---

fn ir_mul_const(k: u64) -> Batch {
    let mut b = Batch::new();
    let sym = b.symbol("target");
    let mut fb = FuncBuilder::new(sym, &[Ty::U64], Ty::U64);
    let x = fb.param(0);
    let c = fb.konst(Ty::U64, k as i64);
    let r = fb.mul(x, c);
    fb.ret(r);
    b.add_function(fb.finish());
    b
}

fn ir_sdiv_const(d: i64) -> Batch {
    let mut b = Batch::new();
    let sym = b.symbol("target");
    let mut fb = FuncBuilder::new(sym, &[Ty::I64], Ty::I64);
    let x = fb.param(0);
    let c = fb.konst(Ty::I64, d);
    let r = fb.var(Ty::I64);
    fb.binop_into(IrOp::Div, r, x, c);
    fb.ret(r);
    b.add_function(fb.finish());
    b
}

fn ir_sext32() -> Batch {
    let mut b = Batch::new();
    let sym = b.symbol("target");
    let mut fb = FuncBuilder::new(sym, &[Ty::I64], Ty::I64);
    let x = fb.param(0);
    let r = fb.var(Ty::I64);
    fb.ext_into(ExtKind::S32, r, x);
    fb.ret(r);
    b.add_function(fb.finish());
    b
}

fn ir_cmp_zero(cond: Cond) -> Batch {
    let mut b = Batch::new();
    let sym = b.symbol("target");
    let mut fb = FuncBuilder::new(sym, &[Ty::U64], Ty::Bool);
    let x = fb.param(0);
    let z = fb.konst(Ty::U64, 0);
    let r = fb.cmp(cond, x, z);
    fb.ret(r);
    b.add_function(fb.finish());
    b
}

fn ir_clear_lsb() -> Batch {
    let mut b = Batch::new();
    let sym = b.symbol("target");
    let mut fb = FuncBuilder::new(sym, &[Ty::U64], Ty::U64);
    let x = fb.param(0);
    let one = fb.konst(Ty::U64, 1);
    let xm1 = fb.sub(x, one);
    let r = fb.var(Ty::U64);
    fb.binop_into(IrOp::And, r, x, xm1);
    fb.ret(r);
    b.add_function(fb.finish());
    b
}

fn ir_floor_avg() -> Batch {
    let mut b = Batch::new();
    let sym = b.symbol("target");
    let mut fb = FuncBuilder::new(sym, &[Ty::U64, Ty::U64], Ty::U64);
    let x = fb.param(0);
    let y = fb.param(1);
    let and_xy = fb.var(Ty::U64);
    fb.binop_into(IrOp::And, and_xy, x, y);
    let xor_xy = fb.var(Ty::U64);
    fb.binop_into(IrOp::Xor, xor_xy, x, y);
    let one = fb.konst(Ty::U64, 1);
    let half = fb.var(Ty::U64);
    fb.binop_into(IrOp::Shr, half, xor_xy, one);
    let r = fb.add(and_xy, half);
    fb.ret(r);
    b.add_function(fb.finish());
    b
}

fn smt_bv64(v: u64) -> String {
    format!("#x{v:016x}")
}

fn mul_target(name: &'static str, k: u64, max_len: u32) -> Target {
    Target {
        name,
        description: "multiply by constant",
        arity: 1,
        max_len,
        imms: ImmConfig::default(),
        smt_spec: format!("(bvmul x {})", smt_bv64(k)),
        smt_precond: String::new(),
        oracle: TargetOracle::GprustIr(ir_mul_const(k)),
    }
}

fn sdiv_pow2_target(name: &'static str, k: u32) -> Target {
    let d = 1i64 << k;
    let mut imms = ImmConfig::default();
    if k > 1 {
        // Put 64-k in shifts and (2^k - 1) in imms so both shift-bias and mask-bias idioms are searchable.
        imms.shift[6] = 64 - k; // replaces 31
        imms.imm[3] = d - 1;    // replaces 3
        if !imms.shift.contains(&k) {
            imms.shift[5] = k;
        }
    }
    Target {
        name,
        description: "signed division by 2^k (round toward zero)",
        arity: 1,
        max_len: if k == 1 { 3 } else { 4 },
        imms,
        smt_spec: format!("(bvsdiv x {})", smt_bv64(d as u64)),
        smt_precond: String::new(),
        oracle: TargetOracle::GprustIr(ir_sdiv_const(d)),
    }
}

/// Complete suite of all Gate 1 targets.
pub fn gate1_targets() -> Vec<Target> {
    vec![
        // x * k for k in {3,5,6,7,9,10,12,15,17,24,25,45}
        mul_target("mul_3", 3, 2),
        mul_target("mul_5", 5, 2),
        mul_target("mul_6", 6, 2),
        mul_target("mul_7", 7, 2),
        mul_target("mul_9", 9, 2),
        mul_target("mul_10", 10, 2),
        mul_target("mul_12", 12, 2),
        mul_target("mul_15", 15, 2),
        mul_target("mul_17", 17, 2),
        mul_target("mul_24", 24, 2),
        mul_target("mul_25", 25, 2),
        mul_target("mul_45", 45, 2),
        // abs(x) (signed 64-bit, wrapping at i64::MIN)
        Target {
            name: "abs",
            description: "signed absolute value (wrapping i64::MIN)",
            arity: 1,
            max_len: 3,
            imms: ImmConfig::default(),
            smt_spec: "(ite (bvslt x #x0000000000000000) (bvneg x) x)".into(),
            smt_precond: String::new(),
            oracle: TargetOracle::Fn(|x, _| (x as i64).wrapping_abs() as u64),
        },
        // sign(x) (-1, 0, +1)
        Target {
            name: "sign",
            description: "signed signum (-1, 0, +1)",
            arity: 1,
            max_len: 3,
            imms: ImmConfig::default(),
            smt_spec: "(ite (bvslt x #x0000000000000000) #xffffffffffffffff (ite (= x #x0000000000000000) #x0000000000000000 #x0000000000000001))".into(),
            smt_precond: String::new(),
            oracle: TargetOracle::Fn(|x, _| {
                let s = x as i64;
                if s < 0 { (-1i64) as u64 } else if s > 0 { 1 } else { 0 }
            }),
        },
        // min/max signed & unsigned
        Target {
            name: "smin",
            description: "signed min(x, y)",
            arity: 2,
            max_len: 2,
            imms: ImmConfig::default(),
            smt_spec: "(ite (bvslt x y) x y)".into(),
            smt_precond: String::new(),
            oracle: TargetOracle::Fn(|x, y| (x as i64).min(y as i64) as u64),
        },
        Target {
            name: "smax",
            description: "signed max(x, y)",
            arity: 2,
            max_len: 2,
            imms: ImmConfig::default(),
            smt_spec: "(ite (bvsgt x y) x y)".into(),
            smt_precond: String::new(),
            oracle: TargetOracle::Fn(|x, y| (x as i64).max(y as i64) as u64),
        },
        Target {
            name: "umin",
            description: "unsigned min(x, y)",
            arity: 2,
            max_len: 2,
            imms: ImmConfig::default(),
            smt_spec: "(ite (bvult x y) x y)".into(),
            smt_precond: String::new(),
            oracle: TargetOracle::Fn(|x, y| x.min(y)),
        },
        Target {
            name: "umax",
            description: "unsigned max(x, y)",
            arity: 2,
            max_len: 2,
            imms: ImmConfig::default(),
            smt_spec: "(ite (bvugt x y) x y)".into(),
            smt_precond: String::new(),
            oracle: TargetOracle::Fn(|x, y| x.max(y)),
        },
        // x != 0, x == 0
        Target {
            name: "is_zero",
            description: "x == 0",
            arity: 1,
            max_len: 2,
            imms: ImmConfig::default(),
            smt_spec: "(ite (= x #x0000000000000000) #x0000000000000001 #x0000000000000000)".into(),
            smt_precond: String::new(),
            oracle: TargetOracle::GprustIr(ir_cmp_zero(Cond::Eq)),
        },
        Target {
            name: "is_nonzero",
            description: "x != 0",
            arity: 1,
            max_len: 2,
            imms: ImmConfig::default(),
            smt_spec: "(ite (= x #x0000000000000000) #x0000000000000000 #x0000000000000001)".into(),
            smt_precond: String::new(),
            oracle: TargetOracle::GprustIr(ir_cmp_zero(Cond::Ne)),
        },
        // (x & y) + ((x ^ y) >> 1) (unsigned floor average without overflow)
        Target {
            name: "floor_avg",
            description: "unsigned floor((x + y) / 2) without overflow",
            arity: 2,
            max_len: 4,
            imms: ImmConfig::default(),
            smt_spec: "(bvadd (bvand x y) (bvlshr (bvxor x y) #x0000000000000001))".into(),
            smt_precond: String::new(),
            oracle: TargetOracle::GprustIr(ir_floor_avg()),
        },
        // x & (x - 1), x & -x
        Target {
            name: "clear_lsb",
            description: "x & (x - 1) (clear lowest set bit)",
            arity: 1,
            max_len: 2,
            imms: ImmConfig::default(),
            smt_spec: "(bvand x (bvsub x #x0000000000000001))".into(),
            smt_precond: String::new(),
            oracle: TargetOracle::GprustIr(ir_clear_lsb()),
        },
        Target {
            name: "isolate_lsb",
            description: "x & -x (isolate lowest set bit)",
            arity: 1,
            max_len: 2,
            imms: ImmConfig::default(),
            smt_spec: "(bvand x (bvneg x))".into(),
            smt_precond: String::new(),
            oracle: TargetOracle::Fn(|x, _| x & x.wrapping_neg()),
        },
        // signed x / 2^k with round-toward-zero
        sdiv_pow2_target("sdiv_2", 1),
        sdiv_pow2_target("sdiv_4", 2),
        sdiv_pow2_target("sdiv_8", 3),
        sdiv_pow2_target("sdiv_16", 4),
        // sign-extension from 32 bits
        Target {
            name: "sext32",
            description: "sign-extend low 32 bits to 64 bits",
            arity: 1,
            max_len: 2,
            imms: ImmConfig::default(),
            smt_spec: "((_ sign_extend 32) ((_ extract 31 0) x))".into(),
            smt_precond: String::new(),
            oracle: TargetOracle::GprustIr(ir_sext32()),
        },
    ]
}

pub fn find_target(name: &str) -> Option<Target> {
    gate1_targets().into_iter().find(|t| t.name == name)
}
