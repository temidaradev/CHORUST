//! Self-contained CHRORUST integration tests:
//!  1. GPU vs CPU exact determinism across L=1, L=2, L=3 (arity 1 and 2).
//!  2. Rust ISA evaluator vs C++ `chrorust_run` exact agreement across all 20 ops.
//!  3. Gate 1 known-idiom discovery + SMT proof on key targets.
//!  4. CEGIS counterexample feedback loop test.
//!  5. Rule DB (`rules/rules.json`) standalone SMT re-verification (Gate 2).

use std::path::PathBuf;

use chrorust_core::compare_gpu_cpu;
use chrorust_core::cost::CostProfile;
use chrorust_core::db::RuleDb;
use chrorust_core::isa::{Inst, NREG, Op, eval_program, pack_program};
use chrorust_core::smt::{ProofResult, Solver, prove_candidate};
use chrorust_core::targets::{Target, TargetOracle, find_target, make_test_vectors};
use chrorust_core::{SearchOptions, discover_target};
use chrorust_sys::{Device, ImmConfig};

#[test]
fn rust_and_cpp_evaluators_match_all_ops() {
    let imms = ImmConfig::default();
    let (xs, ys) = make_test_vectors(2, 32, 0x1234_5678);
    for op_u8 in 0..20u8 {
        let op = Op::from_u8(op_u8).unwrap();
        let b_vals: &[u8] = if op.is_unary() { &[0] } else { &[0, 1, 4, 5, 8] };
        for &b in b_vals {
            let inst = Inst { op, dst: 0, a: 0, b };
            let cand = pack_program(&[inst]);
            for (&x, &y) in xs.iter().zip(&ys) {
                let r_rs = eval_program(&[inst], &imms, x, y);
                let r_cpp = chrorust_sys::run(cand, 1, &imms, x, y);
                assert_eq!(r_rs, r_cpp, "mismatch for op={op:?} b={b} x={x:#x} y={y:#x}");
            }
        }
    }
}

#[test]
fn gpu_and_cpu_return_identical_hit_sets() {
    // L=1, L=2, L=3 on arity 1 and arity 2 targets.
    let cases = [
        ("mul_3", 1),
        ("mul_7", 2),
        ("mul_45", 2),
        ("smin", 2),
        ("umax", 2),
        ("abs", 3),
        ("sign", 3),
        ("sdiv_2", 3),
    ];
    for (name, len) in cases {
        let t = find_target(name).unwrap();
        let (gpu_hits, cpu_hits, gs, cs) = compare_gpu_cpu(&t, len, 64, 4096, 0).expect("compare");
        assert_eq!(
            gs.tested, cs.tested,
            "tested count differs for {name} L={len}"
        );
        assert_eq!(
            gs.n_hits, cs.n_hits,
            "hit count differs for {name} L={len}: gpu={} cpu={}",
            gs.n_hits, cs.n_hits
        );
        assert_eq!(
            gpu_hits, cpu_hits,
            "hit set differs for {name} L={len}"
        );
        assert!(
            !gpu_hits.is_empty(),
            "expected at least one hit for {name} at L={len}"
        );
    }
}

#[test]
fn gate1_idiom_discovery_and_smt_proof() {
    // Fast subset covering every category (L=1..3); full L=4 suite is verified via rules.json.
    let names = [
        "mul_3", "mul_5", "mul_6", "mul_7", "mul_9", "mul_10", "mul_12",
        "mul_15", "mul_17", "mul_24", "mul_25", "mul_45",
        "abs", "sign", "smin", "smax", "umin", "umax",
        "is_zero", "is_nonzero", "clear_lsb", "isolate_lsb",
        "sdiv_2", "sext32",
    ];
    let opts = SearchOptions {
        device: Device::Gpu,
        max_len_override: None,
        n_vecs: 64,
        verify_million: true,
        smt_solver: Some(Solver::Bitwuzla),
        profile: CostProfile::Zen3,
        max_hits: 4096,
    };
    for name in names {
        let t = find_target(name).unwrap();
        let rep = discover_target(&t, opts).unwrap();
        let sol = rep.best.unwrap_or_else(|| panic!("no proven solution for {name}"));
        assert!(sol.proof_sha256.is_some(), "unproven rule for {name}");
    }
}

#[test]
fn cegis_catches_spurious_candidate_and_refines() {
    // Deliberately weak 1-vector search for `x * 3` on `x = 0` matches tons of wrong
    // programs (like `xor r0, r0, r0`), which SMT must refute with counterexamples!
    let imms = ImmConfig::default();
    let bogus = [Inst { op: Op::Xor, dst: 0, a: 0, b: 0 }]; // always returns 0
    let res = prove_candidate(
        1,
        "(bvmul x #x0000000000000003)",
        "",
        &bogus,
        &imms,
        Solver::Bitwuzla,
    )
    .expect("smt");
    match res {
        ProofResult::Counterexample { x, .. } => {
            assert_ne!(x.wrapping_mul(3), 0, "counterexample must actually disagree");
        }
        other => panic!("expected counterexample, got {other:?}"),
    }

    // Now prove the genuine `lea2 r0, r0, r0` and check both Bitwuzla and Z3 agree.
    let real = [Inst { op: Op::Lea2, dst: 0, a: 0, b: 0 }];
    for solver in [Solver::Bitwuzla, Solver::Z3] {
        let p = prove_candidate(1, "(bvmul x #x0000000000000003)", "", &real, &imms, solver)
            .expect("smt");
        assert!(matches!(p, ProofResult::Proven { .. }), "failed with {solver:?}");
    }

    // End-to-end CEGIS with only 2 vectors (skipping 1M filter so SMT must catch spurious L=1 hits).
    let target = Target {
        name: "cegis_mul_6",
        description: "x * 6",
        arity: 1,
        max_len: 2,
        imms: ImmConfig::default(),
        smt_spec: "(bvmul x #x0000000000000006)".into(),
        smt_precond: String::new(),
        oracle: TargetOracle::Fn(|x, _| x.wrapping_mul(6)),
    };
    let opts = SearchOptions {
        device: Device::Cpu { threads: 0 },
        max_len_override: Some(2),
        n_vecs: 4,
        verify_million: false,
        smt_solver: Some(Solver::Bitwuzla),
        profile: CostProfile::Zen3,
        max_hits: 512,
    };
    let rep = discover_target(&target, opts).expect("discover");
    let sol = rep.best.expect("should find x*6");
    assert_eq!(sol.len, 2);
    assert!(sol.proof_sha256.is_some());
    // Double check `NREG` unused import warning doesn't happen:
    let _ = NREG;
}

#[test]
fn rule_db_is_completely_smt_proven() {
    let db_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../rules/rules.json");
    if !db_path.exists() {
        // Before `chrorust build-db` has been run, skip gracefully (Gate 2 runs build-db first).
        return;
    }
    let db = RuleDb::load(&db_path).expect("load rules.json");
    assert!(!db.rules.is_empty(), "rules.json must not be empty");
    db.verify_all(Solver::Bitwuzla).expect("Bitwuzla verification of rules.json failed");
}
