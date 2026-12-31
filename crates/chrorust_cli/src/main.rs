//! CHRORUST CLI: `info`, `search`, `bench`, `build-db`, `verify`, `export-gprust`.

use std::path::PathBuf;
use std::process::ExitCode;

use chrorust_core::cost::CostProfile;
use chrorust_core::db::{
    RuleDb, build_mul_two_pow_rule, build_sdiv_const_rule, build_udiv_const_rule, generate_gprust_rules_rs,
};
use chrorust_core::smt::Solver;
use chrorust_core::targets::{find_target, gate1_targets, make_test_vectors};
use chrorust_core::{SearchOptions, discover_target, solution_to_rule};
use chrorust_sys::Device;

fn usage() {
    eprintln!(
        "Usage: chrorust <command> [options]

Commands:
  info                                   Print SYCL GPU device info
  search [options]                       Search targets (default: --all-gate1)
    --target <name>                      Single target name (e.g. mul_7, abs, sign, smin, floor_avg, sdiv_8)
    --all-gate1                          Run all Gate 1 targets
    --device gpu|cpu                     Backend device (default: gpu)
    --threads <N>                        CPU thread count (0 = all)
    --max-len <1..4>                     Override target max search length
    --solver bitwuzla|z3                 SMT solver (default: bitwuzla)
    --profile zen3|generic               x86-64 cost profile (default: zen3)
    --no-million                         Skip 1M-vector CPU pre-filter
    --no-smt                             Skip SMT proof (Phase 1 quick mode)
  bench [options]                        Benchmark GPU vs CPU throughput (L=1..max-len)
    --max-len <1..4>                     Max length (default: 4)
    --arity <1|2>                        Target arity (default: 1)
    --threads <N>                        CPU threads (default: 0 = all)
  build-db [options]                     Discover, prove, generalize, and save rules.json
    --out <path>                         Output DB path (default: rules/rules.json)
    --device gpu|cpu                     Search device (default: gpu)
    --solver bitwuzla|z3                 SMT solver (default: bitwuzla)
  verify [path] [--solver bitwuzla|z3]   Re-verify every rule in rules.json with SMT
  export-gprust [--db path] [--out path] Emit deterministic Rust rule table for gprust"
    );
}

fn parse_solver(s: &str) -> Result<Solver, String> {
    match s {
        "bitwuzla" => Ok(Solver::Bitwuzla),
        "z3" => Ok(Solver::Z3),
        _ => Err(format!("unknown solver {s:?} (expected bitwuzla or z3)")),
    }
}

fn parse_profile(s: &str) -> Result<CostProfile, String> {
    match s {
        "zen3" => Ok(CostProfile::Zen3),
        "generic" => Ok(CostProfile::Generic),
        _ => Err(format!("unknown profile {s:?} (expected zen3 or generic)")),
    }
}

fn cmd_info() -> Result<(), String> {
    let name = chrorust_sys::gpu_init()?;
    println!("GPU device: {name}");
    Ok(())
}

fn cmd_search(args: &[String]) -> Result<(), String> {
    let mut target_name: Option<String> = None;
    let mut device = Device::Gpu;
    let mut cpu_threads = 0u32;
    let mut max_len_override = None;
    let mut solver = Some(Solver::Bitwuzla);
    let mut verify_million = true;
    let mut profile = CostProfile::Zen3;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--target" => {
                i += 1;
                target_name = Some(args.get(i).ok_or("missing --target value")?.clone());
            }
            "--all-gate1" => target_name = None,
            "--device" => {
                i += 1;
                match args.get(i).map(|s| s.as_str()) {
                    Some("gpu") => device = Device::Gpu,
                    Some("cpu") => device = Device::Cpu { threads: cpu_threads },
                    other => return Err(format!("bad --device: {other:?}")),
                }
            }
            "--threads" => {
                i += 1;
                cpu_threads = args
                    .get(i)
                    .ok_or("missing --threads")?
                    .parse()
                    .map_err(|e| format!("bad --threads: {e}"))?;
                if matches!(device, Device::Cpu { .. }) {
                    device = Device::Cpu { threads: cpu_threads };
                }
            }
            "--max-len" => {
                i += 1;
                max_len_override = Some(
                    args.get(i)
                        .ok_or("missing --max-len")?
                        .parse()
                        .map_err(|e| format!("bad --max-len: {e}"))?,
                );
            }
            "--solver" => {
                i += 1;
                solver = Some(parse_solver(args.get(i).ok_or("missing --solver")?)?);
            }
            "--profile" => {
                i += 1;
                profile = parse_profile(args.get(i).ok_or("missing --profile")?)?;
            }
            "--no-smt" => solver = None,
            "--no-million" => verify_million = false,
            other => return Err(format!("unknown option {other:?}")),
        }
        i += 1;
    }

    if matches!(device, Device::Gpu) {
        let dev_name = chrorust_sys::gpu_init()?;
        println!("device: {dev_name}");
    } else {
        println!("device: CPU (threads={cpu_threads})");
    }

    let targets = if let Some(ref name) = target_name {
        vec![find_target(name).ok_or_else(|| format!("unknown target {name:?}"))?]
    } else {
        gate1_targets()
    };

    let opts = SearchOptions {
        device,
        max_len_override,
        n_vecs: 64,
        verify_million,
        smt_solver: solver,
        profile,
        max_hits: 4096,
    };

    println!(
        "{:<12} {:>2} {:>12} {:>8} {:>5} {:>5} {:>5}  {:<10} {}",
        "target", "L", "tested", "ms", "bytes", "lat", "score", "proof", "x86-64 asm"
    );
    let mut missing = 0usize;
    for t in &targets {
        let rep = discover_target(t, opts)?;
        if let Some(sol) = rep.best {
            let c = match profile {
                CostProfile::Zen3 => sol.cost_zen3,
                CostProfile::Generic => sol.cost_generic,
            };
            let proof = sol
                .proof_sha256
                .as_deref()
                .map(|h| &h[..8])
                .unwrap_or("unverified");
            println!(
                "{:<12} {:>2} {:>12} {:>8.2} {:>5} {:>5.1} {:>5}  {:<10} {}   [ir: {}]",
                rep.target_name,
                sol.len,
                rep.total_tested,
                rep.total_ms,
                c.bytes,
                c.latency_x10 as f64 / 10.0,
                c.score,
                proof,
                sol.x86_asm,
                sol.ir_asm
            );
        } else {
            missing += 1;
            println!(
                "{:<12} {:>2} {:>12} {:>8.2}   NOT FOUND (cegis_rounds={} rej_1m={} rej_smt={})",
                rep.target_name,
                max_len_override.unwrap_or(t.max_len),
                rep.total_tested,
                rep.total_ms,
                rep.cegis_rounds,
                rep.rejected_by_million,
                rep.rejected_by_smt
            );
        }
    }
    if missing > 0 {
        return Err(format!("{missing} target(s) not found"));
    }
    Ok(())
}

fn cmd_bench(args: &[String]) -> Result<(), String> {
    let mut max_len = 4u32;
    let mut arity = 1u32;
    let mut threads = 0u32;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--max-len" => {
                i += 1;
                max_len = args
                    .get(i)
                    .ok_or("missing --max-len")?
                    .parse()
                    .map_err(|e| format!("bad --max-len: {e}"))?;
            }
            "--arity" => {
                i += 1;
                arity = args
                    .get(i)
                    .ok_or("missing --arity")?
                    .parse()
                    .map_err(|e| format!("bad --arity: {e}"))?;
            }
            "--threads" => {
                i += 1;
                threads = args
                    .get(i)
                    .ok_or("missing --threads")?
                    .parse()
                    .map_err(|e| format!("bad --threads: {e}"))?;
            }
            other => return Err(format!("unknown option {other:?}")),
        }
        i += 1;
    }

    let dev_name = chrorust_sys::gpu_init()?;
    println!("GPU device: {dev_name}");
    println!("arity={arity}, cpu_threads={threads} (0=all)");

    // Use a hard target (abs for arity 1, floor_avg for arity 2) so all lengths run full canonical space.
    let target = if arity == 1 {
        find_target("sdiv_4").unwrap()
    } else {
        find_target("floor_avg").unwrap()
    };
    let (xs, ys) = make_test_vectors(arity, 64, 0xB34C_0001);
    let want = target.eval_many(&xs, &ys);

    // Warm up GPU context/JIT with L=1.
    let _ = chrorust_sys::search(Device::Gpu, 1, arity, target.imms, &xs, &ys, &want, 1024)?;

    println!(
        "{:>2} {:>14} | {:>10} {:>12} | {:>10} {:>12} | {:>8} | hits (eq?)",
        "L", "candidates", "GPU ms", "GPU Mcand/s", "CPU ms", "CPU Mcand/s", "speedup"
    );
    for len in 1..=max_len {
        let gpu = chrorust_sys::search(Device::Gpu, len, arity, target.imms, &xs, &ys, &want, 4096)?;
        let cpu = chrorust_sys::search(
            Device::Cpu { threads },
            len,
            arity,
            target.imms,
            &xs,
            &ys,
            &want,
            4096,
        )?;
        let eq = gpu.stats.n_hits == cpu.stats.n_hits && gpu.hits == cpu.hits;
        let gpu_mc = gpu.stats.tested as f64 / (gpu.stats.total_ms * 1e3);
        let cpu_mc = cpu.stats.tested as f64 / (cpu.stats.total_ms * 1e3);
        let speedup = cpu.stats.total_ms / gpu.stats.total_ms;
        println!(
            "{:>2} {:>14} | {:>10.2} {:>12.1} | {:>10.2} {:>12.1} | {:>7.2}x | {} ({})",
            len,
            gpu.stats.tested,
            gpu.stats.total_ms,
            gpu_mc,
            cpu.stats.total_ms,
            cpu_mc,
            speedup,
            gpu.stats.n_hits,
            if eq { "identical" } else { "MISMATCH!" }
        );
        if !eq {
            return Err(format!(
                "GPU vs CPU mismatch at L={len}: gpu_hits={} cpu_hits={}",
                gpu.stats.n_hits, cpu.stats.n_hits
            ));
        }
    }
    Ok(())
}

fn cmd_build_db(args: &[String]) -> Result<(), String> {
    let mut out_path = PathBuf::from("rules/rules.json");
    let mut device = Device::Gpu;
    let mut solver = Solver::Bitwuzla;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => {
                i += 1;
                out_path = PathBuf::from(args.get(i).ok_or("missing --out")?);
            }
            "--device" => {
                i += 1;
                match args.get(i).map(|s| s.as_str()) {
                    Some("gpu") => device = Device::Gpu,
                    Some("cpu") => device = Device::Cpu { threads: 0 },
                    other => return Err(format!("bad --device: {other:?}")),
                }
            }
            "--solver" => {
                i += 1;
                solver = parse_solver(args.get(i).ok_or("missing --solver")?)?;
            }
            other => return Err(format!("unknown option {other:?}")),
        }
        i += 1;
    }

    if matches!(device, Device::Gpu) {
        let dev = chrorust_sys::gpu_init()?;
        println!("GPU device: {dev}");
    }

    let mut db = RuleDb::new("0.1.0", CostProfile::Zen3);
    let opts = SearchOptions {
        device,
        max_len_override: None,
        n_vecs: 64,
        verify_million: true,
        smt_solver: Some(solver),
        profile: CostProfile::Zen3,
        max_hits: 4096,
    };

    // 1. Discover and SMT-prove all Gate 1 targets.
    for target in gate1_targets() {
        let rep = discover_target(&target, opts)?;
        let sol = rep
            .best
            .ok_or_else(|| format!("no proven solution found for {}", target.name))?;
        let rule = solution_to_rule(&target, &sol)?;
        println!(
            "  [PROVEN {:>8}] {:<12} L={} bytes={:<2} lat={:.1}  {}",
            &rule.proof_sha256[..8],
            rule.id,
            rule.insts.len(),
            rule.cost_zen3.bytes,
            rule.cost_zen3.latency_x10 as f64 / 10.0,
            rule.x86_asm
        );
        db.rules.push(rule);
    }

    // 2. Generalized x * (2^a +- 2^b) rules (common non-Gate-1 multipliers in real code).
    let gen_muls: &[(u32, u32, bool)] = &[
        (4, 1, false), // 18
        (4, 2, false), // 20
        (5, 0, true),  // 31
        (5, 0, false), // 33
        (5, 2, false), // 36
        (5, 3, false), // 40
        (6, 0, true),  // 63
        (6, 0, false), // 65
        (6, 4, true),  // 48
        (7, 4, true),  // 112
        (7, 5, false), // 160
        (10, 4, true), // 1008
    ];
    for &(a, b, sub) in gen_muls {
        let rule = build_mul_two_pow_rule(a, b, sub, solver)?;
        println!(
            "  [PROVEN {:>8}] {:<12} L={} bytes={:<2} lat={:.1}  {}",
            &rule.proof_sha256[..8],
            rule.id,
            rule.insts.len(),
            rule.cost_zen3.bytes,
            rule.cost_zen3.latency_x10 as f64 / 10.0,
            rule.x86_asm
        );
        db.rules.push(rule);
    }

    // 3. Magic-number unsigned & signed division by common constants (Hacker's Delight + SMT proof).
    for &d in &[3u64, 5, 6, 7, 9, 10, 12, 15, 24, 25, 60, 100, 1000] {
        let rule = build_udiv_const_rule(d, solver)?;
        println!(
            "  [PROVEN {:>8}] {:<12} L={} bytes={:<2} lat={:.1}  {}",
            &rule.proof_sha256[..8],
            rule.id,
            rule.insts.len(),
            rule.cost_zen3.bytes,
            rule.cost_zen3.latency_x10 as f64 / 10.0,
            rule.x86_asm
        );
        db.rules.push(rule);
    }
    for &d in &[3i64, 5, 7, 10, 12, 60, 100, 1000] {
        let rule = build_sdiv_const_rule(d, solver)?;
        println!(
            "  [PROVEN {:>8}] {:<12} L={} bytes={:<2} lat={:.1}  {}",
            &rule.proof_sha256[..8],
            rule.id,
            rule.insts.len(),
            rule.cost_zen3.bytes,
            rule.cost_zen3.latency_x10 as f64 / 10.0,
            rule.x86_asm
        );
        db.rules.push(rule);
    }

    db.save(&out_path)?;
    println!("Saved {} SMT-proven rules to {}", db.rules.len(), out_path.display());
    Ok(())
}

fn cmd_verify(args: &[String]) -> Result<(), String> {
    let mut path = PathBuf::from("rules/rules.json");
    let mut solver = Solver::Bitwuzla;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--solver" => {
                i += 1;
                solver = parse_solver(args.get(i).ok_or("missing --solver")?)?;
            }
            s if !s.starts_with('-') => path = PathBuf::from(s),
            other => return Err(format!("unknown option {other:?}")),
        }
        i += 1;
    }

    let db = RuleDb::load(&path)?;
    match db.verify_all(solver) {
        Ok(()) => {
            println!(
                "VERIFIED: all {} rules in {} passed {} QF_BV proof + SHA-256 check",
                db.rules.len(),
                path.display(),
                solver.name()
            );
            Ok(())
        }
        Err(errs) => {
            for e in &errs {
                eprintln!("FAIL: {e}");
            }
            Err(format!("{} rule(s) failed verification", errs.len()))
        }
    }
}

fn cmd_export_gprust(args: &[String]) -> Result<(), String> {
    let mut db_path = PathBuf::from("rules/rules.json");
    let mut out_path: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--db" => {
                i += 1;
                db_path = PathBuf::from(args.get(i).ok_or("missing --db")?);
            }
            "--out" => {
                i += 1;
                out_path = Some(PathBuf::from(args.get(i).ok_or("missing --out")?));
            }
            other => return Err(format!("unknown option {other:?}")),
        }
        i += 1;
    }
    let db = RuleDb::load(&db_path)?;
    let code = generate_gprust_rules_rs(&db);
    if let Some(p) = out_path {
        std::fs::write(&p, &code).map_err(|e| format!("write {}: {e}", p.display()))?;
        println!("Exported {} rules to {}", db.rules.len(), p.display());
    } else {
        print!("{code}");
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
        return ExitCode::FAILURE;
    }
    let res = match args[0].as_str() {
        "info" => cmd_info(),
        "search" => cmd_search(&args[1..]),
        "bench" => cmd_bench(&args[1..]),
        "build-db" => cmd_build_db(&args[1..]),
        "verify" => cmd_verify(&args[1..]),
        "export-gprust" => cmd_export_gprust(&args[1..]),
        "-h" | "--help" => {
            usage();
            Ok(())
        }
        other => {
            usage();
            Err(format!("unknown command {other:?}"))
        }
    };
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
