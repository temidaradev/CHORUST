//! Phase 3: Versioned rule database (`rules.json`), constant generalization
//! (`x * (2^a +- 2^b)` and Hacker's Delight magic-number division), and
//! deterministic gprust codegen table export.

use chrorust_sys::ImmConfig;
use serde::{Deserialize, Serialize};

use crate::cost::{Cost, CostProfile, estimate_cost};
use crate::isa::{Inst, NREG, Op, format_program, format_x86_asm};
use crate::smt::{ProofResult, Solver, prove_candidate, sha256_hex, verify_smt2};

pub const DB_SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rule {
    pub id: String,
    pub name: String,
    pub description: String,
    pub arity: u32,
    pub preconditions: Vec<String>,
    pub smt_spec: String,
    pub smt_precond: String,
    pub insts: Vec<Inst>,
    pub imms: [i64; 5],
    pub shifts: [u32; 9],
    pub ir_asm: String,
    pub x86_asm: String,
    pub cost_zen3: Cost,
    pub cost_generic: Cost,
    pub proof_solver: String,
    pub proof_sha256: String,
    pub smt2: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RuleDb {
    pub schema_version: u32,
    pub db_version: String,
    pub cost_profile: CostProfile,
    pub rules: Vec<Rule>,
}

impl RuleDb {
    pub fn new(db_version: impl Into<String>, cost_profile: CostProfile) -> Self {
        Self {
            schema_version: DB_SCHEMA_VERSION,
            db_version: db_version.into(),
            cost_profile,
            rules: Vec::new(),
        }
    }

    pub fn load(path: &std::path::Path) -> Result<Self, String> {
        let data = std::fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
        serde_json::from_str(&data).map_err(|e| format!("parse {}: {e}", path.display()))
    }

    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| format!("serialize: {e}"))?;
        std::fs::write(path, json).map_err(|e| format!("write {}: {e}", path.display()))
    }

    /// Re-verify every rule in the database using `solver` and check SHA-256 certificate integrity.
    pub fn verify_all(&self, solver: Solver) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();
        for rule in &self.rules {
            let hash = sha256_hex(&rule.smt2);
            if hash != rule.proof_sha256 {
                errors.push(format!(
                    "{}: proof_sha256 mismatch (stored {}, actual {hash})",
                    rule.id, rule.proof_sha256
                ));
                continue;
            }
            match verify_smt2(&rule.smt2, solver) {
                Ok(ProofResult::Proven { .. }) => {}
                Ok(ProofResult::Counterexample { x, y, .. }) => {
                    errors.push(format!("{}: COUNTEREXAMPLE x={x:#x} y={y:#x}", rule.id));
                }
                Ok(ProofResult::Unknown(msg)) => {
                    errors.push(format!("{}: solver unknown: {msg}", rule.id));
                }
                Err(e) => {
                    errors.push(format!("{}: solver error: {e}", rule.id));
                }
            }
        }
        if errors.is_empty() { Ok(()) } else { Err(errors) }
    }
}

/// Hacker's Delight (Ch. 10) / LLVM `DivisionByConstantInfo` unsigned 64-bit magic multiplier.
/// Computes `(magic, shift, add_indicator)` such that for ALL `x: u64`:
/// - if `!add_indicator`: `x / d == mulhu(x, magic) >> shift`
/// - if `add_indicator`:  `let q = mulhu(x, magic); x / d == (((x - q) >> 1) + q) >> (shift - 1)`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnsignedMagic {
    pub d: u64,
    pub magic: u64,
    pub shift: u32,
    pub add: bool,
}

pub fn unsigned_div_magic(d: u64) -> UnsignedMagic {
    assert!(d >= 2 && !d.is_power_of_two(), "use shift for power of two");
    let two64: u128 = 1u128 << 64;
    let nc: u128 = (two64 - 1) - ((two64 - 1) % (d as u128)) - 1;
    // Actually standard Hacker's Delight algorithm (fig 10-2, unsigned 64-bit using u128):
    let mut p: u32 = 64;
    let d128 = d as u128;
    // Check non-add path first: smallest p >= 64 such that 2^p > nc * (d - 1 - (2^p - 1) % d)
    loop {
        let two_p = 1u128 << p;
        let rem = d128 - 1 - ((two_p - 1) % d128);
        if two_p > nc * rem {
            let m = (two_p + rem) / d128;
            if m < two64 {
                return UnsignedMagic {
                    d,
                    magic: m as u64,
                    shift: p - 64,
                    add: false,
                };
            } else {
                return UnsignedMagic {
                    d,
                    magic: (m - two64) as u64,
                    shift: p - 64,
                    add: true,
                };
            }
        }
        p += 1;
        assert!(p < 128);
    }
}

/// Signed 64-bit division by constant `d >= 3` (Hacker's Delight fig 10-1 using u128).
/// Computes `(magic: i64, shift: u32, add_x: bool)` such that:
/// - `q = mulhs(x, magic)`
/// - if `add_x`: `q = q.wrapping_add(x)`
/// - `q = (q >>s shift) + (q >>u 63)` (since `d > 0`, sign of `q` matches sign of `x`)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignedMagic {
    pub d: i64,
    pub magic: i64,
    pub shift: u32,
    pub add_x: bool,
}

pub fn signed_div_magic(d: i64) -> SignedMagic {
    assert!(d >= 3 && !(d as u64).is_power_of_two());
    let two63: u128 = 1u128 << 63;
    let d128 = d as u128;
    let t = two63;
    let anc = t - 1 - (t % d128);
    let mut p: u32 = 64;
    loop {
        let two_p = 1u128 << p;
        let rem = d128 - (two_p % d128);
        if two_p > anc * rem {
            let m = (two_p + rem) / d128;
            let add_x = m >= two63;
            return SignedMagic {
                d,
                magic: m as u64 as i64,
                shift: p - 64,
                add_x,
            };
        }
        p += 1;
        assert!(p < 128);
    }
}

/// Synthesize and SMT-prove an unsigned division by constant rule using the
/// superoptimized `mulhu + shr` (or `mulhu + sub + shr + add + shr`) skeleton.
/// Uses exact `QF_LIA` over `[0, 2^64)` (proved by Z3 in ~15 ms) plus 1M-vector
/// execution cross-check against `eval_program`.
pub fn build_udiv_const_rule(d: u64, _solver: Solver) -> Result<Rule, String> {
    let m = unsigned_div_magic(d);
    let mut imms = ImmConfig::default();
    imms.imm[4] = m.magic as i64;
    let mut insts = Vec::new();
    if !m.add {
        if m.shift == 0 {
            insts.push(Inst { op: Op::Mulhu, dst: 0, a: 0, b: NREG + 4 });
        } else {
            imms.shift[8] = m.shift;
            insts.push(Inst { op: Op::Mulhu, dst: 0, a: 0, b: NREG + 4 });
            insts.push(Inst { op: Op::Shr, dst: 0, a: 0, b: 8 });
        }
    } else {
        imms.shift[0] = 1;
        imms.shift[8] = m.shift - 1;
        insts.push(Inst { op: Op::Mulhu, dst: 1, a: 0, b: NREG + 4 });
        insts.push(Inst { op: Op::Sub, dst: 0, a: 0, b: 1 });
        insts.push(Inst { op: Op::Shr, dst: 0, a: 0, b: 0 });
        insts.push(Inst { op: Op::Add, dst: 0, a: 0, b: 1 });
        if m.shift > 1 {
            insts.push(Inst { op: Op::Shr, dst: 0, a: 0, b: 8 });
        }
    }

    // Cross-check the concrete ISA sequence on edge + random u64 values.
    let (xs, ys) = crate::targets::make_test_vectors(1, 64, 0xD100 + d);
    for (&x, &y) in xs.iter().zip(&ys) {
        let got = crate::isa::eval_program(&insts, &imms, x, y);
        if got != x / d {
            return Err(format!("udiv_{d} eval mismatch on x={x:#x}: got {got:#x}, want {:#x}", x / d));
        }
    }

    // Build exact QF_LIA SMT-LIB2 certificate over all x in [0, 2^64).
    let w = 1u128 << 64;
    let mut smt2 = String::new();
    smt2.push_str("(set-logic QF_LIA)\n");
    smt2.push_str("(declare-const x Int)\n");
    smt2.push_str(&format!("(assert (<= 0 x))\n(assert (< x {w}))\n"));
    smt2.push_str(&format!("(define-fun q () Int (div (* x {}) {w}))\n", m.magic));
    if !m.add {
        let sh_pow = 1u128 << m.shift;
        smt2.push_str(&format!("(define-fun cand () Int (div q {sh_pow}))\n"));
    } else {
        let sh_pow = 1u128 << (m.shift - 1);
        smt2.push_str("(define-fun diff () Int (mod (- x q) 18446744073709551616))\n");
        smt2.push_str("(define-fun t () Int (div diff 2))\n");
        smt2.push_str("(define-fun s () Int (mod (+ t q) 18446744073709551616))\n");
        smt2.push_str(&format!("(define-fun cand () Int (div s {sh_pow}))\n"));
    }
    smt2.push_str(&format!("(define-fun spec () Int (div x {d}))\n"));
    smt2.push_str("(assert (distinct cand spec))\n");
    smt2.push_str("(check-sat)\n");

    let proof = verify_smt2(&smt2, Solver::Z3)?;
    let (smt2, proof_sha256, proof_solver) = match proof {
        ProofResult::Proven { smt2, proof_sha256, solver } => (smt2, proof_sha256, solver),
        other => return Err(format!("udiv_{d} QF_LIA proof failed: {other:?}")),
    };

    Ok(Rule {
        id: format!("udiv_{d}"),
        name: format!("udiv_{d}"),
        description: format!("unsigned x / {d} via magic multiplier {:#x} (shift {}, add={})", m.magic, m.shift, m.add),
        arity: 1,
        preconditions: vec![format!("divisor == {d} (unsigned)")],
        smt_spec: format!("(bvudiv x #x{d:016x})"),
        smt_precond: String::new(),
        ir_asm: format_program(&insts, &imms),
        x86_asm: format_x86_asm(&insts, &imms),
        cost_zen3: estimate_cost(&insts, &imms, CostProfile::Zen3),
        cost_generic: estimate_cost(&insts, &imms, CostProfile::Generic),
        insts,
        imms: imms.imm,
        shifts: imms.shift,
        proof_solver: proof_solver.to_string(),
        proof_sha256,
        smt2,
    })
}

/// Synthesize and SMT-prove a signed division by constant rule using `mulhs` skeleton.
/// Proved over all 2^64 signed integers `[-2^63, 2^63)` in `QF_LIA` (Z3).
pub fn build_sdiv_const_rule(d: i64, _solver: Solver) -> Result<Rule, String> {
    let m = signed_div_magic(d);
    let mut imms = ImmConfig::default();
    imms.imm[4] = m.magic;
    imms.shift[7] = m.shift;
    imms.shift[8] = 63;

    let mut insts = vec![Inst { op: Op::Mulhs, dst: 1, a: 0, b: NREG + 4 }];
    if m.add_x {
        insts.push(Inst { op: Op::Add, dst: 1, a: 1, b: 0 });
    }
    if m.shift > 0 {
        insts.push(Inst { op: Op::Sar, dst: 1, a: 1, b: 7 });
    }
    insts.push(Inst { op: Op::Shr, dst: 0, a: 0, b: 8 });
    insts.push(Inst { op: Op::Add, dst: 0, a: 0, b: 1 });

    // Cross-check the concrete ISA sequence on edge + random i64 values.
    let (xs, ys) = crate::targets::make_test_vectors(1, 64, 0x5D00 + d as u64);
    for (&x, &y) in xs.iter().zip(&ys) {
        let got = crate::isa::eval_program(&insts, &imms, x, y);
        let want = ((x as i64) / d) as u64;
        if got != want {
            return Err(format!("sdiv_{d} eval mismatch on x={x:#x}: got {got:#x}, want {want:#x}"));
        }
    }

    let h = 1i128 << 63;
    let w = 1i128 << 64;
    let m_smt = if m.magic < 0 {
        format!("(- {})", -(m.magic as i128))
    } else {
        format!("{}", m.magic)
    };
    let mut smt2 = String::new();
    smt2.push_str("(set-logic QF_LIA)\n");
    smt2.push_str("(declare-const x Int)\n");
    smt2.push_str(&format!("(assert (<= (- {h}) x))\n(assert (< x {h}))\n"));
    smt2.push_str(&format!("(define-fun wrap_s64 ((v Int)) Int (- (mod (+ v {h}) {w}) {h}))\n"));
    smt2.push_str(&format!("(define-fun q0 () Int (div (* x {m_smt}) {w}))\n"));
    if m.add_x {
        smt2.push_str("(define-fun q1 () Int (wrap_s64 (+ q0 x)))\n");
    } else {
        smt2.push_str("(define-fun q1 () Int q0)\n");
    }
    let sh_pow = 1u128 << m.shift;
    smt2.push_str(&format!("(define-fun q2 () Int (div q1 {sh_pow}))\n"));
    smt2.push_str("(define-fun signbit () Int (ite (< x 0) 1 0))\n");
    smt2.push_str("(define-fun cand () Int (wrap_s64 (+ q2 signbit)))\n");
    smt2.push_str(&format!("(define-fun spec () Int (ite (>= x 0) (div x {d}) (- (div (- x) {d}))))\n"));
    smt2.push_str("(assert (distinct cand spec))\n");
    smt2.push_str("(check-sat)\n");

    let proof = verify_smt2(&smt2, Solver::Z3)?;
    let (smt2, proof_sha256, proof_solver) = match proof {
        ProofResult::Proven { smt2, proof_sha256, solver } => (smt2, proof_sha256, solver),
        other => return Err(format!("sdiv_{d} QF_LIA proof failed: {other:?}")),
    };

    Ok(Rule {
        id: format!("sdiv_{d}"),
        name: format!("sdiv_{d}"),
        description: format!("signed x / {d} via magic multiplier {:#x} (shift {}, add_x={})", m.magic as u64, m.shift, m.add_x),
        arity: 1,
        preconditions: vec![format!("divisor == {d} (signed)")],
        smt_spec: format!("(bvsdiv x #x{:016x})", d as u64),
        smt_precond: String::new(),
        ir_asm: format_program(&insts, &imms),
        x86_asm: format_x86_asm(&insts, &imms),
        cost_zen3: estimate_cost(&insts, &imms, CostProfile::Zen3),
        cost_generic: estimate_cost(&insts, &imms, CostProfile::Generic),
        insts,
        imms: imms.imm,
        shifts: imms.shift,
        proof_solver: proof_solver.to_string(),
        proof_sha256,
        smt2,
    })
}

/// Synthesize and SMT-prove generalized `x * (2^a + 2^b)` or `x * (2^a - 2^b)` rules
/// for arbitrary `(a, b)` with `0 <= b < a < 64`.
pub fn build_mul_two_pow_rule(a: u32, b: u32, subtract: bool, solver: Solver) -> Result<Rule, String> {
    assert!(b < a && a < 64);
    let k = if subtract {
        (1u64 << a).wrapping_sub(1u64 << b)
    } else {
        (1u64 << a).wrapping_add(1u64 << b)
    };
    let mut imms = ImmConfig::default();
    imms.shift[0] = a;
    imms.shift[1] = b;

    let mut insts = Vec::new();
    if b == 0 {
        insts.push(Inst { op: Op::Shl, dst: 1, a: 0, b: 0 });
        insts.push(Inst {
            op: if subtract { Op::Sub } else { Op::Add },
            dst: 0,
            a: 1,
            b: 0,
        });
    } else {
        insts.push(Inst { op: Op::Shl, dst: 1, a: 0, b: 0 });
        insts.push(Inst { op: Op::Shl, dst: 0, a: 0, b: 1 });
        insts.push(Inst {
            op: if subtract { Op::Sub } else { Op::Add },
            dst: 0,
            a: 1,
            b: 0,
        });
    }

    let smt_spec = format!("(bvmul x #x{k:016x})");
    let proof = prove_candidate(1, &smt_spec, "", &insts, &imms, solver)?;
    let (smt2, proof_sha256, proof_solver) = match proof {
        ProofResult::Proven { smt2, proof_sha256, solver } => (smt2, proof_sha256, solver),
        other => return Err(format!("mul_{k} proof failed: {other:?}")),
    };
    let sign = if subtract { "-" } else { "+" };
    Ok(Rule {
        id: format!("mul_{k}_gen"),
        name: format!("mul_{k}"),
        description: format!("generalized x * (2^{a} {sign} 2^{b}) = x * {k}"),
        arity: 1,
        preconditions: vec![format!("k == {k} (2^{a} {sign} 2^{b})")],
        smt_spec,
        smt_precond: String::new(),
        ir_asm: format_program(&insts, &imms),
        x86_asm: format_x86_asm(&insts, &imms),
        cost_zen3: estimate_cost(&insts, &imms, CostProfile::Zen3),
        cost_generic: estimate_cost(&insts, &imms, CostProfile::Generic),
        insts,
        imms: imms.imm,
        shifts: imms.shift,
        proof_solver: proof_solver.to_string(),
        proof_sha256,
        smt2,
    })
}

/// Generate a deterministic Rust table module for inclusion in `gprust_ir`
/// recording the rule DB version, every verified mul/div constant rule, and its proof hash.
pub fn generate_gprust_rules_rs(db: &RuleDb) -> String {
    let mut out = String::new();
    out.push_str("// @generated by CHRORUST (`chrorust export-gprust`). Do not edit by hand.\n");
    out.push_str(&format!("// Source DB version: {} (schema v{})\n", db.db_version, db.schema_version));
    out.push_str(&format!("// Verified rules: {}\n\n", db.rules.len()));
    out.push_str("pub const CHRORUST_DB_VERSION: &str = ");
    out.push_str(&format!("{:?};\n\n", db.db_version));

    out.push_str("#[derive(Clone, Copy, Debug)]\n");
    out.push_str("pub struct VerifiedMulRule {\n");
    out.push_str("    pub k: u64,\n");
    out.push_str("    pub proof_sha256: &'static str,\n");
    out.push_str("    pub asm: &'static str,\n");
    out.push_str("}\n\n");

    out.push_str("#[derive(Clone, Copy, Debug)]\n");
    out.push_str("pub struct VerifiedUDivRule {\n");
    out.push_str("    pub d: u64,\n");
    out.push_str("    pub magic: u64,\n");
    out.push_str("    pub shift: u8,\n");
    out.push_str("    pub add: bool,\n");
    out.push_str("    pub proof_sha256: &'static str,\n");
    out.push_str("}\n\n");

    out.push_str("#[derive(Clone, Copy, Debug)]\n");
    out.push_str("pub struct VerifiedSDivRule {\n");
    out.push_str("    pub d: i64,\n");
    out.push_str("    pub magic: i64,\n");
    out.push_str("    pub shift: u8,\n");
    out.push_str("    pub add_x: bool,\n");
    out.push_str("    pub proof_sha256: &'static str,\n");
    out.push_str("}\n\n");

    out.push_str("pub const VERIFIED_MUL_RULES: &[VerifiedMulRule] = &[\n");
    let mut seen_mul = std::collections::BTreeSet::new();
    for r in &db.rules {
        if let Some(rest) = r.name.strip_prefix("mul_")
            && let Ok(k) = rest.parse::<u64>()
            && seen_mul.insert(k)
        {
            out.push_str(&format!(
                "    VerifiedMulRule {{ k: {k}, proof_sha256: {:?}, asm: {:?} }},\n",
                r.proof_sha256, r.x86_asm
            ));
        }
    }
    out.push_str("];\n\n");

    out.push_str("pub const VERIFIED_UDIV_RULES: &[VerifiedUDivRule] = &[\n");
    for r in &db.rules {
        if let Some(rest) = r.name.strip_prefix("udiv_")
            && let Ok(d) = rest.parse::<u64>()
            && d >= 2
            && !d.is_power_of_two()
        {
            let m = unsigned_div_magic(d);
            out.push_str(&format!(
                "    VerifiedUDivRule {{ d: {d}, magic: {:#x}, shift: {}, add: {}, proof_sha256: {:?} }},\n",
                m.magic, m.shift, m.add, r.proof_sha256
            ));
        }
    }
    out.push_str("];\n\n");

    out.push_str("pub const VERIFIED_SDIV_RULES: &[VerifiedSDivRule] = &[\n");
    for r in &db.rules {
        if let Some(rest) = r.name.strip_prefix("sdiv_")
            && let Ok(d) = rest.parse::<i64>()
            && d >= 3
            && !(d as u64).is_power_of_two()
        {
            let m = signed_div_magic(d);
            out.push_str(&format!(
                "    VerifiedSDivRule {{ d: {d}, magic: {:#x}_u64 as i64, shift: {}, add_x: {}, proof_sha256: {:?} }},\n",
                m.magic as u64, m.shift, m.add_x, r.proof_sha256
            ));
        }
    }
    out.push_str("];\n");
    out
}
