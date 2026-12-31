//! Phase 2: SMT-LIB2 (`QF_BV`) equivalence verification via Bitwuzla or Z3,
//! with counterexample extraction for the CEGIS feedback loop and SHA-256
//! proof certificates.

use std::io::Write;
use std::process::{Command, Stdio};

use chrorust_sys::ImmConfig;
use sha2::{Digest, Sha256};

use crate::isa::{Inst, NREG, Op};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Solver {
    Bitwuzla,
    Z3,
}

impl Solver {
    pub fn bin(self) -> &'static str {
        match self {
            Solver::Bitwuzla => "bitwuzla",
            Solver::Z3 => "z3",
        }
    }

    pub fn name(self) -> &'static str {
        self.bin()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProofResult {
    Proven {
        smt2: String,
        proof_sha256: String,
        solver: &'static str,
    },
    Counterexample {
        x: u64,
        y: u64,
        smt2: String,
    },
    Unknown(String),
}

fn bv64(v: u64) -> String {
    format!("#x{v:016x}")
}

/// Emit a standalone SMT-LIB2 (`QF_BV`) script asserting that there exists
/// `(x, y)` (satisfying `precond`) where `cand(x, y) != spec(x, y)`.
/// The script is `unsat` iff `cand` and `spec` are equivalent for ALL 64-bit inputs.
pub fn build_smt2(
    arity: u32,
    smt_spec: &str,
    smt_precond: &str,
    insts: &[Inst],
    imms: &ImmConfig,
) -> String {
    let mut s = String::new();
    s.push_str("(set-logic QF_BV)\n");
    s.push_str("(declare-const x (_ BitVec 64))\n");
    if arity == 2 {
        s.push_str("(declare-const y (_ BitVec 64))\n");
    } else {
        s.push_str("(define-fun y () (_ BitVec 64) #x0000000000000000)\n");
    }

    // Track current SSA name for each of the 4 registers.
    let mut regs = [
        "x".to_string(),
        "y".to_string(),
        "#x0000000000000000".to_string(),
        "#x0000000000000000".to_string(),
    ];

    for (k, &inst) in insts.iter().enumerate() {
        let a = &regs[inst.a as usize];
        let b = if inst.b < NREG {
            regs[inst.b as usize].clone()
        } else {
            bv64(imms.imm[(inst.b - NREG) as usize] as u64)
        };
        let sh = bv64((imms.shift[inst.b as usize] & 63) as u64);
        let dst_old = &regs[inst.dst as usize];

        let expr = match inst.op {
            Op::Add => format!("(bvadd {a} {b})"),
            Op::Sub => format!("(bvsub {a} {b})"),
            Op::And => format!("(bvand {a} {b})"),
            Op::Or => format!("(bvor {a} {b})"),
            Op::Xor => format!("(bvxor {a} {b})"),
            Op::Imul => format!("(bvmul {a} {b})"),
            Op::Lea2 => format!("(bvadd {a} (bvshl {b} #x0000000000000001))"),
            Op::Lea4 => format!("(bvadd {a} (bvshl {b} #x0000000000000002))"),
            Op::Lea8 => format!("(bvadd {a} (bvshl {b} #x0000000000000003))"),
            Op::Shl => format!("(bvshl {a} {sh})"),
            Op::Shr => format!("(bvlshr {a} {sh})"),
            Op::Sar => format!("(bvashr {a} {sh})"),
            Op::Mulhu => format!(
                "((_ extract 127 64) (bvmul ((_ zero_extend 64) {a}) ((_ zero_extend 64) {b})))"
            ),
            Op::Mulhs => format!(
                "((_ extract 127 64) (bvmul ((_ sign_extend 64) {a}) ((_ sign_extend 64) {b})))"
            ),
            Op::Slt => format!("(ite (bvslt {a} {b}) #x0000000000000001 #x0000000000000000)"),
            Op::Sltu => format!("(ite (bvult {a} {b}) #x0000000000000001 #x0000000000000000)"),
            Op::Cmovnz => format!("(ite (= {a} #x0000000000000000) {dst_old} {b})"),
            Op::Neg => format!("(bvneg {a})"),
            Op::Not => format!("(bvnot {a})"),
            Op::Setz => format!("(ite (= {a} #x0000000000000000) #x0000000000000001 #x0000000000000000)"),
        };

        let name = format!("t{k}");
        s.push_str(&format!("(define-fun {name} () (_ BitVec 64) {expr})\n"));
        regs[inst.dst as usize] = name;
    }

    s.push_str(&format!("(define-fun spec () (_ BitVec 64) {smt_spec})\n"));
    s.push_str(&format!("(define-fun cand () (_ BitVec 64) {})\n", regs[0]));
    if !smt_precond.trim().is_empty() {
        s.push_str(&format!("(assert {smt_precond})\n"));
    }
    s.push_str("(assert (distinct spec cand))\n");
    s.push_str("(check-sat)\n");
    s
}

pub fn sha256_hex(text: &str) -> String {
    let mut h = Sha256::new();
    h.update(text.as_bytes());
    let out = h.finalize();
    out.iter().map(|b| format!("{b:02x}")).collect()
}

fn parse_bv_literal(tok: &str) -> Option<u64> {
    let t = tok.trim_matches(|c: char| c == '(' || c == ')' || c.is_whitespace());
    if let Some(hex) = t.strip_prefix("#x") {
        u64::from_str_radix(hex, 16).ok()
    } else if let Some(bin) = t.strip_prefix("#b") {
        u64::from_str_radix(bin, 2).ok()
    } else {
        None
    }
}

fn extract_var_from_model(output: &str, var: &str) -> Option<u64> {
    // Matches `((x #x...))` or `(x #b...)` emitted by `(get-value (x y))`
    let needle = format!("({var} ");
    let idx = output.find(&needle)?;
    let rest = &output[idx + needle.len()..];
    let tok = rest.split_whitespace().next()?;
    parse_bv_literal(tok)
}

/// Run an SMT-LIB2 script through `solver`. Supports both `QF_BV` (Bitwuzla or Z3)
/// and `QF_LIA` (Z3). If `sat`, extracts counterexample `(x, y)` for `QF_BV`.
pub fn verify_smt2(smt2: &str, solver: Solver) -> Result<ProofResult, String> {
    let is_lia = smt2.contains("QF_LIA");
    let eff_solver = if is_lia { Solver::Z3 } else { solver };

    let mut script = String::new();
    if !is_lia {
        script.push_str("(set-option :produce-models true)\n");
    }
    script.push_str(smt2);
    if !is_lia {
        script.push_str("(get-value (x y))\n");
    }

    let mut cmd = Command::new(eff_solver.bin());
    match eff_solver {
        Solver::Bitwuzla => {
            cmd.arg("--lang").arg("smt2");
        }
        Solver::Z3 => {
            cmd.arg("-smt2").arg("-in");
        }
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed to spawn {}: {e}", eff_solver.bin()))?;

    {
        let stdin = child.stdin.as_mut().ok_or("missing solver stdin")?;
        stdin
            .write_all(script.as_bytes())
            .map_err(|e| format!("failed to write smt2: {e}"))?;
    }

    let out = child
        .wait_with_output()
        .map_err(|e| format!("solver wait failed: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let first_line = stdout.lines().next().unwrap_or("").trim();

    match first_line {
        "unsat" => Ok(ProofResult::Proven {
            proof_sha256: sha256_hex(smt2),
            smt2: smt2.to_string(),
            solver: eff_solver.name(),
        }),
        "sat" => {
            let x = extract_var_from_model(&stdout, "x").unwrap_or(0);
            let y = extract_var_from_model(&stdout, "y").unwrap_or(0);
            Ok(ProofResult::Counterexample {
                x,
                y,
                smt2: smt2.to_string(),
            })
        }
        other => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            Ok(ProofResult::Unknown(format!(
                "solver {} returned {:?} (stderr: {})",
                eff_solver.bin(),
                other,
                stderr.trim()
            )))
        }
    }
}

pub fn prove_candidate(
    arity: u32,
    smt_spec: &str,
    smt_precond: &str,
    insts: &[Inst],
    imms: &ImmConfig,
    solver: Solver,
) -> Result<ProofResult, String> {
    let smt2 = build_smt2(arity, smt_spec, smt_precond, insts, imms);
    verify_smt2(&smt2, solver)
}
