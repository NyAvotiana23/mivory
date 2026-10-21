//! Banc d'essai LLM (PRD 9.7) :
//! `cargo run --bin llm-bench -- --profiles llm-default,llm-backup [--db <fichier>] [--fixtures <jsonl>] [--out rapport.md]`
//! Lit les profils dans la base de l'application, rejoue les notes de `tests/fixtures/bench/notes.jsonl`
//! (date de reference fixe : mercredi 2026-10-21 09:00 +03:00) et ecrit un rapport Markdown.
use ai_note_lib::ai::schema::{validate, ANALYSIS_SCHEMA};
use ai_note_lib::ai::{registry, LlmRequest};
use ai_note_lib::services::pipeline::{build_user_message, PromptCtx, DEFAULT_PROMPT};
use chrono::DateTime;
use serde::Deserialize;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Deserialize)]
struct Expected {
    /// Mots-cles acceptables dans le titre/la description (variantes FR/EN).
    kw: Vec<String>,
    due: Option<String>,
}

#[derive(Deserialize)]
struct Fixture {
    id: String,
    lang: String,
    text: String,
    expected: Vec<Expected>,
}

#[derive(Default)]
struct Score {
    runs: usize,
    valid: usize,
    tp: usize,
    pred: usize,
    exp: usize,
    mg_tp: usize,
    mg_pred: usize,
    mg_exp: usize,
    dates_ok: usize,
    dates_total: usize,
    latencies: Vec<u128>,
    errors: usize,
}

fn f1(tp: usize, pred: usize, exp: usize) -> f64 {
    if pred + exp == 0 { 1.0 } else { 2.0 * tp as f64 / (pred + exp) as f64 }
}

fn pct(v: &[u128], p: f64) -> u128 {
    if v.is_empty() { return 0 }
    let mut s = v.to_vec();
    s.sort();
    s[(((s.len() as f64) * p).ceil() as usize).clamp(1, s.len()) - 1]
}

fn arg(name: &str) -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == name).and_then(|i| a.get(i + 1).cloned())
}

#[tokio::main]
async fn main() {
    let ids: Vec<String> = arg("--profiles").unwrap_or_default().split(',').filter(|s| !s.is_empty()).map(String::from).collect();
    if ids.is_empty() {
        eprintln!("usage: llm-bench --profiles id1,id2 [--db file] [--fixtures file] [--out report.md] [--limit N]");
        std::process::exit(2);
    }
    let db_path = arg("--db").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("ai-note").join("data").join("ai-note.db")
    });
    let fx_path = arg("--fixtures").unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/bench/notes.jsonl").into());
    let limit: usize = arg("--limit").and_then(|l| l.parse().ok()).unwrap_or(usize::MAX);
    let fixtures: Vec<Fixture> = std::fs::read_to_string(&fx_path)
        .expect("cannot read fixtures")
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).expect("bad fixture line"))
        .take(limit)
        .collect();
    let db = ai_note_lib::db::pool::connect(&db_path).await.expect("cannot open database");
    let now = DateTime::parse_from_rfc3339("2026-10-21T09:00:00+03:00").unwrap();
    let system = DEFAULT_PROMPT.to_string(); // prompt d'origine embarque

    let mut report = format!("# llm-bench\n\n{} notes, reference date 2026-10-21 (Wednesday).\n\n", fixtures.len());
    report.push_str("| profile | model | valid JSON (1st try) | extraction F1 | F1 MG+mixed | dates | p50 ms | p95 ms | HTTP/net errors |\n|---|---|---|---|---|---|---|---|---|\n");
    for id in &ids {
        let prof = registry::get(&db, id).await.unwrap_or_else(|e| panic!("profile {id}: {e}"));
        let llm = registry::build_llm(&prof).unwrap_or_else(|e| panic!("profile {id}: {e}"));
        let mut s = Score::default();
        for f in &fixtures {
            let lang = if f.lang == "mixed" { None } else { Some(f.lang.as_str()) };
            let user = build_user_message(&PromptCtx {
                now, project_name: "Bench", project_description: "", note_language: lang, analysis_language: "fr",
                open_tasks: &[], dictionary: &[], text: &f.text,
            });
            s.runs += 1;
            let t0 = Instant::now();
            let res = llm.complete_json(LlmRequest { system: system.clone(), user }, &ANALYSIS_SCHEMA).await;
            s.latencies.push(t0.elapsed().as_millis());
            let analysis = match res {
                Ok(v) => validate(&v),
                Err(e) => { s.errors += 1; eprintln!("{id} {}: {e}", f.id); continue; }
            };
            let Ok(a) = analysis else { eprintln!("{id} {}: schema rejected", f.id); continue };
            s.valid += 1;
            // Appariement glouton attendu -> predit sur les mots-cles.
            let mut used = vec![false; a.tasks.len()];
            let mut tp = 0;
            for e in &f.expected {
                // kw = alternatives acceptables : 1 suffit (2 si la liste en compte 4 ou plus).
                let need = (e.kw.len() / 2).max(1);
                let hit = a.tasks.iter().enumerate().find(|(i, t)| {
                    let hay = format!("{} {}", t.title, t.description.clone().unwrap_or_default()).to_lowercase();
                    !used[*i] && e.kw.iter().filter(|k| hay.contains(&k.to_lowercase())).count() >= need
                });
                if let Some((i, t)) = hit {
                    used[i] = true;
                    tp += 1;
                    if e.due.is_some() && t.due_date == e.due { s.dates_ok += 1; }
                }
                if e.due.is_some() { s.dates_total += 1; }
            }
            let (pred, exp) = (a.tasks.len(), f.expected.len());
            s.tp += tp; s.pred += pred; s.exp += exp;
            if f.lang == "mg" || f.lang == "mixed" { s.mg_tp += tp; s.mg_pred += pred; s.mg_exp += exp; }
        }
        let pc = |n: usize, d: usize| if d == 0 { "n/a".to_string() } else { format!("{:.0}%", 100.0 * n as f64 / d as f64) };
        report.push_str(&format!(
            "| {id} | {} | {} | {:.2} | {:.2} | {} | {} | {} | {} |\n",
            prof.model, pc(s.valid, s.runs), f1(s.tp, s.pred, s.exp), f1(s.mg_tp, s.mg_pred, s.mg_exp),
            pc(s.dates_ok, s.dates_total), pct(&s.latencies, 0.5), pct(&s.latencies, 0.95), s.errors
        ));
    }
    println!("{report}");
    if let Some(out) = arg("--out") {
        std::fs::write(out, &report).expect("cannot write report");
    }
}
