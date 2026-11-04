//! Measurement entry point. Visit/store management joins this group in task 8.1.
use crate::CliError;
use clap::Subcommand;
use helm_core::suggestions::{
    evaluate::{
        corpus_hash, evaluate_scripted, evaluate_trace, Scenario, TraceVisit, EVALUATOR_VERSION,
    },
    recorded_gate, GateRecord, GateVerdict,
};
use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
};

#[derive(Debug, Subcommand)]
pub enum SuggestionsAction {
    /// Replay local scenarios or an opt-in trace; print aggregates only.
    Evaluate {
        /// Builtin seeded corpus (dev-fixtures) or a directory of JSONL files.
        #[arg(long, value_name = "builtin|DIR")]
        scenarios: Option<String>,
        /// Local trace. With no --scenarios, evaluate only this trace.
        #[arg(long, value_name = "FILE")]
        trace: Option<PathBuf>,
        /// Decay half-life in days (defaults to the registered value).
        #[arg(long, value_name = "D", value_parser = clap::value_parser!(u32).range(1..))]
        half_life: Option<u32>,
        #[arg(long)]
        json: bool,
    },
}

fn invalid(message: &str) -> CliError {
    CliError::Msg(message.into())
}

/// Bound reads before decoding, accept the writer's exact terminal marker,
/// and omit parser/source text from errors to protect folder names.
fn read_trace(path: &Path, gate: &GateRecord) -> Result<Vec<TraceVisit>, CliError> {
    let file = fs::File::open(path)?;
    let mut reader = BufReader::new(file.take(gate.trace.max_bytes.saturating_add(1)));
    let mut events = Vec::new();
    let mut bytes = 0;
    let mut lines = 0;
    let mut ended = false;
    loop {
        let mut line = String::new();
        let count = reader.read_line(&mut line)?;
        if count == 0 {
            break;
        }
        bytes += count as u64;
        lines += 1;
        if bytes > gate.trace.max_bytes || lines > gate.trace.max_lines {
            return Err(invalid("trace exceeds registered limits"));
        }
        if ended {
            return Err(invalid("trace contains data after the limit marker"));
        }
        let line = line.trim_end_matches(['\r', '\n']);
        if line == gate.trace.final_marker_line {
            ended = true;
            continue;
        }
        let event =
            serde_json::from_str(line).map_err(|_| invalid("invalid trace visit format"))?;
        events.push(event);
    }
    Ok(events)
}

#[cfg(feature = "dev-fixtures")]
fn builtin(gate: &GateRecord) -> Result<Vec<Scenario>, CliError> {
    Ok(helm_testkit::suggestions_corpus::generate(gate))
}
#[cfg(not(feature = "dev-fixtures"))]
fn builtin(_gate: &GateRecord) -> Result<Vec<Scenario>, CliError> {
    Err(invalid(
        "builtin corpus requires dev-fixtures; use --scenarios DIR or --trace FILE",
    ))
}

fn scenarios(source: &str, gate: &GateRecord) -> Result<Vec<Scenario>, CliError> {
    if source == "builtin" {
        return builtin(gate);
    }
    let mut paths = fs::read_dir(source)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()?;
    paths.retain(|path| path.extension().is_some_and(|ext| ext == "jsonl"));
    paths.sort();
    paths
        .iter()
        .enumerate()
        .map(|(i, path)| {
            Ok(Scenario {
                family: format!("scenario-{}", i + 1),
                events: read_trace(path, gate)?,
            })
        })
        .collect()
}

pub fn run(action: SuggestionsAction) -> Result<(), CliError> {
    let SuggestionsAction::Evaluate {
        scenarios: source,
        trace,
        half_life,
        json: as_json,
    } = action;
    let gate = recorded_gate().map_err(|_| invalid("invalid compiled gate record"))?;
    let half_life = half_life.unwrap_or(gate.constants.half_life_days);
    let scripted = if source.is_some() || trace.is_none() {
        let corpus = scenarios(source.as_deref().unwrap_or("builtin"), &gate)?;
        Some(evaluate_scripted(&corpus, half_life, &gate).map_err(|e| invalid(&e.to_string()))?)
    } else {
        None
    };
    let events = trace
        .as_deref()
        .map(|path| read_trace(path, &gate))
        .transpose()?;
    let trace_result = events
        .as_ref()
        .map(|events| evaluate_trace(events, half_life, &gate).map_err(|e| invalid(&e.to_string())))
        .transpose()?;
    let scripted_pass = scripted
        .as_ref()
        .map(|s| s.status == "pass")
        .unwrap_or(gate.scripted.status == GateVerdict::Pass);
    let verdict = if !scripted_pass {
        "fail"
    } else {
        match &trace_result {
            None => "pending",
            Some(result) if result.status == "insufficient" => "pending",
            Some(result) if result.status == "pass" => "pass",
            Some(_) => "fail",
        }
    };
    let hash = scripted
        .as_ref()
        .map(|s| s.corpus_hash.clone())
        .unwrap_or_else(|| {
            corpus_hash(&[Scenario {
                family: "trace".into(),
                events: events.unwrap_or_default(),
            }])
        });
    let report = json!({"verdict":verdict,"half_life_days":half_life,"evaluator_version":EVALUATOR_VERSION,"corpus_hash":hash,"scripted":scripted,"trace":trace_result});
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report)
                .map_err(|_| invalid("unable to encode evaluation aggregates"))?
        );
    } else {
        print_human(&report);
    }
    Ok(())
}

fn print_metrics(label: &str, metrics: &Value) {
    print!("{label}");
    for (key, label) in [("f", "F"), ("r", "R"), ("session_only", "8b")] {
        let m = &metrics[key];
        print!(
            " {label}={:.4} hit@5={:.4} MRR={:.4}",
            m["mean_cost"].as_f64().unwrap_or(0.0),
            m["hit_at_5"].as_f64().unwrap_or(0.0),
            m["mrr"].as_f64().unwrap_or(0.0)
        );
    }
    println!();
}

fn print_human(report: &Value) {
    println!(
        "verdict={} H={} evaluator={} corpus_hash={}",
        report["verdict"].as_str().unwrap_or("pending"),
        report["half_life_days"],
        report["evaluator_version"].as_str().unwrap_or(""),
        report["corpus_hash"].as_str().unwrap_or("")
    );
    if let Some(families) = report["scripted"]["families"].as_array() {
        for family in families {
            print_metrics(
                family["family"].as_str().unwrap_or("scenario"),
                &family["metrics"],
            );
        }
        print_metrics("scripted aggregate", &report["scripted"]["aggregate"]);
        println!(
            "scripted verdict={}",
            report["scripted"]["status"].as_str().unwrap_or("pending")
        );
    }
    if !report["trace"].is_null() {
        let trace = &report["trace"];
        print_metrics("trace aggregate", &trace["metrics"]);
        println!("trace verdict={} days={} tasks={} bootstrap_seed={} resamples={} confidence={} interval={}", trace["status"].as_str().unwrap_or("insufficient"), trace["days"], trace["tasks"], trace["bootstrap_seed"], trace["bootstrap_resamples"], trace["bootstrap_confidence"], trace["mean_difference_interval"]);
    }
}
