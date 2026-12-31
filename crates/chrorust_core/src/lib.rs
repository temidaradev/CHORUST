//! CHRORUST core library: search orchestration with iterative deepening,
//! fast 1M-vector filtering, and CEGIS SMT verification loop.

pub mod cost;
pub mod db;
pub mod isa;
pub mod smt;
pub mod targets;

use chrorust_sys::{Device, SearchStats};

use crate::cost::{Cost, CostProfile, estimate_cost};
use crate::db::Rule;
use crate::isa::{Inst, format_program, format_x86_asm, unpack_program};
use crate::smt::{ProofResult, Solver, prove_candidate};
use crate::targets::{Target, make_million_vectors, make_test_vectors};

#[derive(Clone, Debug)]
pub struct FoundSolution {
    pub cand: u64,
    pub len: u32,
    pub insts: Vec<Inst>,
    pub ir_asm: String,
    pub x86_asm: String,
    pub cost_zen3: Cost,
    pub cost_generic: Cost,
    pub proof_sha256: Option<String>,
    pub proof_solver: Option<String>,
    pub smt2: Option<String>,
}

#[derive(Clone, Debug)]
pub struct DiscoveryReport {
    pub target_name: String,
    pub best: Option<FoundSolution>,
    pub total_tested: u64,
    pub total_ms: f64,
    pub search_hits_at_best_len: u64,
    pub cegis_rounds: u32,
    pub rejected_by_million: u32,
    pub rejected_by_smt: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct SearchOptions {
    pub device: Device,
    pub max_len_override: Option<u32>,
    pub n_vecs: usize,
    pub verify_million: bool,
    pub smt_solver: Option<Solver>,
    pub profile: CostProfile,
    pub max_hits: u32,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            device: Device::Gpu,
            max_len_override: None,
            n_vecs: 64,
            verify_million: true,
            smt_solver: Some(Solver::Bitwuzla),
            profile: CostProfile::Zen3,
            max_hits: 4096,
        }
    }
}

/// Iterative deepening search (L = 1..=max_len) with optional 1M-vector CPU filter
/// and SMT CEGIS verification loop. Returns the lowest-cost proven solution at the
/// shortest length where a valid solution exists.
pub fn discover_target(target: &Target, opts: SearchOptions) -> Result<DiscoveryReport, String> {
    let max_len = opts.max_len_override.unwrap_or(target.max_len);
    let (mut xs, mut ys) = make_test_vectors(target.arity, opts.n_vecs, 0xC407_0057_0001);
    let mut want = target.eval_many(&xs, &ys);

    // Lazily materialize 1M filter vectors only when we have candidate hits to filter.
    let mut million_vecs: Option<(Vec<u64>, Vec<u64>, Vec<u64>)> = None;

    let mut total_tested = 0u64;
    let mut total_ms = 0.0f64;
    let mut cegis_rounds = 0u32;
    let mut rejected_by_million = 0u32;
    let mut rejected_by_smt = 0u32;

    for len in 1..=max_len {
        let mut round = 0u32;
        loop {
            round += 1;
            cegis_rounds += 1;
            let res = chrorust_sys::search(
                opts.device,
                len,
                target.arity,
                target.imms,
                &xs,
                &ys,
                &want,
                opts.max_hits,
            )?;
            total_tested += res.stats.tested;
            total_ms += res.stats.total_ms;

            if res.hits.is_empty() {
                break; // No solution at this length; deepen to len + 1.
            }

            // Rank candidates by real x86-64 cost so we prove the best ones first!
            let mut scored: Vec<(u64, Vec<Inst>, Cost, Cost)> = res
                .hits
                .iter()
                .map(|&cand| {
                    let insts = unpack_program(cand, len as usize);
                    let cz = estimate_cost(&insts, &target.imms, CostProfile::Zen3);
                    let cg = estimate_cost(&insts, &target.imms, CostProfile::Generic);
                    (cand, insts, cz, cg)
                })
                .collect();
            scored.sort_by_key(|(_, _, cz, cg)| match opts.profile {
                CostProfile::Zen3 => (cz.score, cz.bytes, cz.inst_count),
                CostProfile::Generic => (cg.score, cg.bytes, cg.inst_count),
            });

            let mut new_counterexample: Option<(u64, u64)> = None;

            for (cand, insts, cz, cg) in scored {
                // Stage 2a: fast 1M-vector CPU filter.
                if opts.verify_million {
                    let (mxs, mys, mwant) = million_vecs.get_or_insert_with(|| {
                        let (a, b) = make_million_vectors(target.arity, 1_000_000, 0x100_0001);
                        let w = target.eval_many(&a, &b);
                        (a, b, w)
                    });
                    if let Err(fail_idx) = chrorust_sys::filter_batch(cand, len, &target.imms, mxs, mys, mwant) {
                        rejected_by_million += 1;
                        if new_counterexample.is_none() {
                            new_counterexample = Some((mxs[fail_idx], mys[fail_idx]));
                        }
                        continue;
                    }
                }

                // Stage 2b: SMT equivalence proof.
                if let Some(solver) = opts.smt_solver {
                    match prove_candidate(
                        target.arity,
                        &target.smt_spec,
                        &target.smt_precond,
                        &insts,
                        &target.imms,
                        solver,
                    )? {
                        ProofResult::Proven { smt2, proof_sha256, solver } => {
                            let ir_asm = format_program(&insts, &target.imms);
                            let x86_asm = format_x86_asm(&insts, &target.imms);
                            return Ok(DiscoveryReport {
                                target_name: target.name.to_string(),
                                best: Some(FoundSolution {
                                    cand,
                                    len,
                                    insts,
                                    ir_asm,
                                    x86_asm,
                                    cost_zen3: cz,
                                    cost_generic: cg,
                                    proof_sha256: Some(proof_sha256),
                                    proof_solver: Some(solver.to_string()),
                                    smt2: Some(smt2),
                                }),
                                total_tested,
                                total_ms,
                                search_hits_at_best_len: res.stats.n_hits,
                                cegis_rounds,
                                rejected_by_million,
                                rejected_by_smt,
                            });
                        }
                        ProofResult::Counterexample { x, y, .. } => {
                            rejected_by_smt += 1;
                            if new_counterexample.is_none() {
                                new_counterexample = Some((x, y));
                            }
                        }
                        ProofResult::Unknown(msg) => {
                            return Err(format!("SMT unknown for {}: {msg}", target.name));
                        }
                    }
                } else {
                    // Unverified mode (for quick Phase 1 testing).
                    let ir_asm = format_program(&insts, &target.imms);
                    let x86_asm = format_x86_asm(&insts, &target.imms);
                    return Ok(DiscoveryReport {
                        target_name: target.name.to_string(),
                        best: Some(FoundSolution {
                            cand,
                            len,
                            insts,
                            ir_asm,
                            x86_asm,
                            cost_zen3: cz,
                            cost_generic: cg,
                            proof_sha256: None,
                            proof_solver: None,
                            smt2: None,
                        }),
                        total_tested,
                        total_ms,
                        search_hits_at_best_len: res.stats.n_hits,
                        cegis_rounds,
                        rejected_by_million,
                        rejected_by_smt,
                    });
                }
            }

            // Every candidate in `res.hits` was refuted! If we hit `max_hits` truncation,
            // feed counterexample into test vectors and re-run CEGIS (up to 4 rounds).
            if let Some((cx, cy)) = new_counterexample
                && res.stats.n_hits > opts.max_hits as u64
                && round < 4
            {
                // Replace the last random slot (keep high-entropy slot 0..3 intact).
                let slot = xs.len() - 1;
                xs[slot] = cx;
                ys[slot] = if target.arity == 2 { cy } else { 0 };
                want[slot] = target.eval(xs[slot], ys[slot]);
                continue;
            }
            // Otherwise all candidates at `len` were spurious; advance to `len + 1`.
            if let Some((cx, cy)) = new_counterexample {
                let slot = xs.len() - 1;
                xs[slot] = cx;
                ys[slot] = if target.arity == 2 { cy } else { 0 };
                want[slot] = target.eval(xs[slot], ys[slot]);
            }
            break;
        }
    }

    Ok(DiscoveryReport {
        target_name: target.name.to_string(),
        best: None,
        total_tested,
        total_ms,
        search_hits_at_best_len: 0,
        cegis_rounds,
        rejected_by_million,
        rejected_by_smt,
    })
}

pub fn solution_to_rule(target: &Target, sol: &FoundSolution) -> Result<Rule, String> {
    let proof_sha256 = sol
        .proof_sha256
        .clone()
        .ok_or_else(|| format!("refusing to add unproven rule for {}", target.name))?;
    let smt2 = sol
        .smt2
        .clone()
        .ok_or_else(|| format!("missing smt2 proof for {}", target.name))?;
    let proof_solver = sol.proof_solver.clone().unwrap_or_else(|| "bitwuzla".into());

    Ok(Rule {
        id: target.name.to_string(),
        name: target.name.to_string(),
        description: target.description.to_string(),
        arity: target.arity,
        preconditions: if target.smt_precond.is_empty() {
            vec![]
        } else {
            vec![target.smt_precond.clone()]
        },
        smt_spec: target.smt_spec.clone(),
        smt_precond: target.smt_precond.clone(),
        insts: sol.insts.clone(),
        imms: target.imms.imm,
        shifts: target.imms.shift,
        ir_asm: sol.ir_asm.clone(),
        x86_asm: sol.x86_asm.clone(),
        cost_zen3: sol.cost_zen3,
        cost_generic: sol.cost_generic,
        proof_solver,
        proof_sha256,
        smt2,
    })
}

/// Run a single-length search on both GPU and CPU and return `(gpu_hits, cpu_hits, gpu_stats, cpu_stats)`.
pub fn compare_gpu_cpu(
    target: &Target,
    len: u32,
    n_vecs: usize,
    max_hits: u32,
    cpu_threads: u32,
) -> Result<(Vec<u64>, Vec<u64>, SearchStats, SearchStats), String> {
    let (xs, ys) = make_test_vectors(target.arity, n_vecs, 0xBEEF_0001 + len as u64);
    let want = target.eval_many(&xs, &ys);
    let gpu = chrorust_sys::search(
        Device::Gpu,
        len,
        target.arity,
        target.imms,
        &xs,
        &ys,
        &want,
        max_hits,
    )?;
    let cpu = chrorust_sys::search(
        Device::Cpu { threads: cpu_threads },
        len,
        target.arity,
        target.imms,
        &xs,
        &ys,
        &want,
        max_hits,
    )?;
    Ok((gpu.hits, cpu.hits, gpu.stats, cpu.stats))
}
