use crate::chord::{ChordSpec, Degree, Inversion};
use crate::pitch::{Key, Pitch};

/// Embedded authentic BSL rule base (RC12628-style first-order logic predicates).
pub const DEFAULT_BSL_RULES: &str = include_str!("../../../rules/choral.bsl");

#[derive(Debug, Clone)]
pub enum BslExpr {
    Not(Box<BslExpr>),
    And(Vec<BslExpr>),
    Or(Vec<BslExpr>),
    Implies(Box<BslExpr>, Box<BslExpr>),
    ForAllVoice(String, Box<BslExpr>),
    ExistsVoice(String, Box<BslExpr>),
    ForAllPairs(String, String, Box<BslExpr>),
    Pred(String, Vec<String>),
}

#[derive(Debug, Clone)]
pub struct BslRule {
    pub name: String,
    pub expr: BslExpr,
}

#[derive(Debug, Clone)]
pub struct BslHeuristic {
    pub name: String,
    pub weight: i32,
    pub expr: BslExpr,
}

#[derive(Debug, Clone)]
pub struct BslProgram {
    pub rules: Vec<BslRule>,
    pub heuristics: Vec<BslHeuristic>,
}

/// Evaluation context for a Chord Skeleton transition `(prev -> curr)` in BSL.
pub struct BslContext {
    pub prev_pitches: Option<[Pitch; 4]>,
    pub curr_pitches: [Pitch; 4],
    pub prev_spec: Option<ChordSpec>,
    pub curr_spec: ChordSpec,
    pub home_key: Key,
    pub is_fermata: bool,
    pub is_phrase_start: bool,
}

impl BslProgram {
    pub fn parse(src: &str) -> Result<Self, String> {
        let tokens = tokenize(src);
        let mut i = 0usize;
        let mut rules = Vec::new();
        let mut heuristics = Vec::new();
        while i < tokens.len() {
            match tokens[i].as_str() {
                "RULE" => {
                    i += 1;
                    let name = tokens.get(i).ok_or("expected RULE name")?.clone();
                    i += 1;
                    let expr = parse_expr(&tokens, &mut i)?;
                    rules.push(BslRule { name, expr });
                }
                "HEURISTIC" => {
                    i += 1;
                    let weight: i32 = tokens
                        .get(i)
                        .ok_or("expected HEURISTIC weight")?
                        .parse()
                        .map_err(|_| "invalid HEURISTIC weight")?;
                    i += 1;
                    let name = tokens.get(i).ok_or("expected HEURISTIC name")?.clone();
                    i += 1;
                    let expr = parse_expr(&tokens, &mut i)?;
                    heuristics.push(BslHeuristic { name, weight, expr });
                }
                other => return Err(format!("unexpected BSL token: {other}")),
            }
        }
        Ok(Self { rules, heuristics })
    }

    pub fn default_program() -> Self {
        Self::parse(DEFAULT_BSL_RULES).expect("embedded choral.bsl must parse")
    }

    /// Check all hard BSL `RULE` predicates; returns `Err(rule_name)` on first violation.
    pub fn check_rules(&self, ctx: &BslContext) -> Result<(), &'static str> {
        let mut env = [0usize; 2];
        let mut names = [""; 2];
        for r in &self.rules {
            if !eval(&r.expr, ctx, &names[..0], &env[..0]) {
                // Static name lookup for stats
                return Err(match r.name.as_str() {
                    "BSL_no_voice_crossing" => "BSL.no_voice_crossing",
                    "BSL_no_parallel_fifths" => "BSL.no_parallel_fifths",
                    "BSL_no_parallel_octaves" => "BSL.no_parallel_octaves",
                    "BSL_no_doubled_leading_tone" => "BSL.no_doubled_leading_tone",
                    _ => "BSL.rule",
                });
            }
        }
        let _ = (&mut env, &mut names);
        Ok(())
    }

    /// Evaluate all soft BSL `HEURISTIC` predicates and return `(score_delta, fired_labels)`.
    pub fn score_heuristics(&self, ctx: &BslContext) -> (i32, Vec<String>) {
        let mut total = 0i32;
        let mut fired = Vec::new();
        for h in &self.heuristics {
            if eval(&h.expr, ctx, &[], &[]) {
                total += h.weight;
                if h.weight > 0 {
                    fired.push(format!("BSL {} (+{})", h.name, h.weight));
                }
            }
        }
        (total, fired)
    }
}

fn tokenize(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in src.lines() {
        let code = line.split(';').next().unwrap_or("");
        let mut cur = String::new();
        for ch in code.chars() {
            match ch {
                '(' | ')' => {
                    if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                    out.push(ch.to_string());
                }
                c if c.is_whitespace() => {
                    if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                }
                c => cur.push(c),
            }
        }
        if !cur.is_empty() {
            out.push(cur);
        }
    }
    out
}

fn parse_expr(toks: &[String], i: &mut usize) -> Result<BslExpr, String> {
    if toks.get(*i).map(|s| s.as_str()) != Some("(") {
        return Err("expected '(' in BSL expression".into());
    }
    *i += 1;
    let head = toks.get(*i).ok_or("unexpected EOF in BSL")?.clone();
    *i += 1;

    let expr = match head.as_str() {
        "not" => BslExpr::Not(Box::new(parse_expr(toks, i)?)),
        "and" => {
            let mut v = Vec::new();
            while toks.get(*i).map(|s| s.as_str()) != Some(")") {
                v.push(parse_expr(toks, i)?);
            }
            BslExpr::And(v)
        }
        "or" => {
            let mut v = Vec::new();
            while toks.get(*i).map(|s| s.as_str()) != Some(")") {
                v.push(parse_expr(toks, i)?);
            }
            BslExpr::Or(v)
        }
        "=>" => {
            let a = parse_expr(toks, i)?;
            let b = parse_expr(toks, i)?;
            BslExpr::Implies(Box::new(a), Box::new(b))
        }
        "A" => {
            let var = toks.get(*i).ok_or("expected var")?.clone();
            *i += 1;
            BslExpr::ForAllVoice(var, Box::new(parse_expr(toks, i)?))
        }
        "E" => {
            let var = toks.get(*i).ok_or("expected var")?.clone();
            *i += 1;
            BslExpr::ExistsVoice(var, Box::new(parse_expr(toks, i)?))
        }
        "A2" => {
            let v1 = toks.get(*i).ok_or("expected v1")?.clone();
            *i += 1;
            let v2 = toks.get(*i).ok_or("expected v2")?.clone();
            *i += 1;
            BslExpr::ForAllPairs(v1, v2, Box::new(parse_expr(toks, i)?))
        }
        pred => {
            let mut args = Vec::new();
            while toks.get(*i).map(|s| s.as_str()) != Some(")") {
                args.push(toks.get(*i).ok_or("unexpected EOF")?.clone());
                *i += 1;
            }
            BslExpr::Pred(pred.to_string(), args)
        }
    };

    if toks.get(*i).map(|s| s.as_str()) != Some(")") {
        return Err("expected ')' in BSL expression".into());
    }
    *i += 1;
    Ok(expr)
}

fn eval(expr: &BslExpr, ctx: &BslContext, vars: &[&str], vals: &[usize]) -> bool {
    match expr {
        BslExpr::Not(e) => !eval(e, ctx, vars, vals),
        BslExpr::And(es) => es.iter().all(|e| eval(e, ctx, vars, vals)),
        BslExpr::Or(es) => es.iter().any(|e| eval(e, ctx, vars, vals)),
        BslExpr::Implies(a, b) => !eval(a, ctx, vars, vals) || eval(b, ctx, vars, vals),
        BslExpr::ForAllVoice(v, body) => (0..4).all(|idx| {
            let mut nv = vars.to_vec();
            let mut nl = vals.to_vec();
            nv.push(v.as_str());
            nl.push(idx);
            eval(body, ctx, &nv, &nl)
        }),
        BslExpr::ExistsVoice(v, body) => (0..4).any(|idx| {
            let mut nv = vars.to_vec();
            let mut nl = vals.to_vec();
            nv.push(v.as_str());
            nl.push(idx);
            eval(body, ctx, &nv, &nl)
        }),
        BslExpr::ForAllPairs(v1, v2, body) => (0..4).all(|a| {
            ((a + 1)..4).all(|b| {
                let mut nv = vars.to_vec();
                let mut nl = vals.to_vec();
                nv.push(v1.as_str());
                nl.push(a);
                nv.push(v2.as_str());
                nl.push(b);
                eval(body, ctx, &nv, &nl)
            })
        }),
        BslExpr::Pred(name, args) => eval_pred(name, args, ctx, vars, vals),
    }
}

fn resolve(arg: &str, vars: &[&str], vals: &[usize]) -> usize {
    for (k, &v) in vars.iter().enumerate() {
        if v == arg {
            return vals[k];
        }
    }
    match arg {
        "bass" => 0,
        "tenor" => 1,
        "alto" => 2,
        "soprano" => 3,
        _ => 0,
    }
}

fn eval_pred(name: &str, args: &[String], ctx: &BslContext, vars: &[&str], vals: &[usize]) -> bool {
    match name {
        "crossing" => {
            let v1 = resolve(&args[0], vars, vals);
            let v2 = resolve(&args[1], vars, vals);
            v1 < v2 && ctx.curr_pitches[v1] > ctx.curr_pitches[v2]
        }
        "p5_par" => {
            let Some(prev) = ctx.prev_pitches else { return false };
            let v1 = resolve(&args[0], vars, vals);
            let v2 = resolve(&args[1], vars, vals);
            let da = prev[v1].semitone_diff(ctx.curr_pitches[v1]);
            let db = prev[v2].semitone_diff(ctx.curr_pitches[v2]);
            (da != 0 || db != 0)
                && prev[v1].is_perfect_fifth(prev[v2])
                && ctx.curr_pitches[v1].is_perfect_fifth(ctx.curr_pitches[v2])
        }
        "p8_par" => {
            let Some(prev) = ctx.prev_pitches else { return false };
            let v1 = resolve(&args[0], vars, vals);
            let v2 = resolve(&args[1], vars, vals);
            let da = prev[v1].semitone_diff(ctx.curr_pitches[v1]);
            let db = prev[v2].semitone_diff(ctx.curr_pitches[v2]);
            (da != 0 || db != 0)
                && prev[v1].is_perfect_octave_or_unison(prev[v2])
                && ctx.curr_pitches[v1].is_perfect_octave_or_unison(ctx.curr_pitches[v2])
        }
        "lt_doubled" => {
            matches!(ctx.curr_spec.degree, Degree::V | Degree::VII)
                && ctx
                    .curr_pitches
                    .iter()
                    .filter(|&&p| ctx.curr_spec.key.is_leading_tone(p))
                    .count()
                    > 1
        }
        "outer_contrary" => {
            let Some(prev) = ctx.prev_pitches else { return false };
            if ctx.is_phrase_start {
                return false;
            }
            let db = prev[0].diatonic_diff(ctx.curr_pitches[0]);
            let ds = prev[3].diatonic_diff(ctx.curr_pitches[3]);
            db != 0 && ds != 0 && db.signum() == -ds.signum()
        }
        "bass_step" => {
            let Some(prev) = ctx.prev_pitches else { return false };
            !ctx.is_phrase_start && prev[0].generic_interval(ctx.curr_pitches[0]) == 1
        }
        "bass_third" => {
            let Some(prev) = ctx.prev_pitches else { return false };
            !ctx.is_phrase_start && prev[0].generic_interval(ctx.curr_pitches[0]) == 2
        }
        "all_same_dir" => {
            let Some(prev) = ctx.prev_pitches else { return false };
            if ctx.is_phrase_start {
                return false;
            }
            let d0 = prev[0].diatonic_diff(ctx.curr_pitches[0]).signum();
            d0 != 0
                && (1..4).all(|v| prev[v].diatonic_diff(ctx.curr_pitches[v]).signum() == d0)
        }
        "circle_of_fifths" => {
            let Some(ps) = ctx.prev_spec else { return false };
            (ps.root_letter_acc().0 + 7 - ctx.curr_spec.root_letter_acc().0) % 7 == 4
        }
        "fermata" => ctx.is_fermata,
        "root_pos" => ctx.curr_spec.inversion == Inversion::Root,
        "first_inv" => ctx.curr_spec.inversion == Inversion::First,
        "tonic_key" => ctx.curr_spec.key == ctx.home_key,
        _ => false,
    }
}
