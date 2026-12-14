//! The core's checker held to the flow checker (ADR-0156 decision 4): every
//! check `scripts/check-flows.py`'s run makes, over the design's modules and
//! every plant of its self-test, exported to `tests/plants` with what it
//! found, run again through the core and compared by file, line, severity,
//! code and message, for the codes `COVERED` and `COVERED_IN_EXAMPLES` list.

#![allow(clippy::expect_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use objectflow_core::check::{Severity, checked_as};
use serde_json::Value;

/// The codes of the steps the core runs in a module: 1 to 3 (C1), the load,
/// the schemas, the expressions and the imports, the names and relationships
/// of a module, its migration, and the notices beside them; 4 (C2), the
/// sixty-four checks; and 5 (C3), the contradictions within one type.
const COVERED: &[&str] = &[
    "yaml",
    "schema",
    "syntax",
    "imports",
    "names",
    "order",
    "required",
    "migration",
    "metric",
    "audit",
    "warn",
    "self_serviceable",
    // a correction's free-text reason an erasure leaves (production review F7)
    "reason_kept",
    "unknown",
    "before",
    // an invariant that can only refuse others' changes (ADR-0176)
    "veto",
    // a version's transitions open to agents, and who may act named no
    // longer or widened against the previous version (ADR-0189)
    "agent_open",
    "taken_by_dropped",
    // an optional attribute of an owned type nothing writes (D557)
    "unwritten",
    // an assignment whose value can be absent (ADR-0201 decision 7)
    "absent",
    // a version an agent may approve, and a reach no invariant bounds
    // (ADR-0190)
    "publishing_open",
    "unbounded_reach",
    // the rules a version loosens (ADR-0191)
    "rule_changed",
    // an attribute a version no longer marks personal (ADR-0196)
    "personal_dropped",
    // a member a type declares named like one an object answers by a path
    // alone, which it hides on that type (ADR-0216)
    "hides_member",
    // step 4 (C2)
    "check 2",
    "check 7",
    "check 8",
    "check 11",
    "check 13",
    "check 15",
    "check 17",
    "check 18",
    "check 20",
    "check 21",
    "check 26",
    "check 29",
    "check 35",
    "check 41",
    "check 47",
    "check 53",
    "check 54",
    "check 55",
    "check 56",
    "check 57",
    "check 58",
    "check 59",
    "check 60",
    "check 61",
    "check 62",
    "check 64",
    // step 5 (C3)
    "contradiction",
    "neverpasses",
    "undecided",
    // step 4 (C2): a type's states, creation and tracking (`model.rs`'s
    // `state_checks`)
    "check 16",
    "check 19",
    "check 31",
    "check 34",
    "check 40",
    "check 42",
    "check 43",
];
/// In an examples file, its load, its shape, what its setups and examples
/// name, with the transitions no example requests and the rules none sees
/// act (ADR-0304), and each example run (C4).
const COVERED_IN_EXAMPLES: &[&str] = &[
    "yaml",
    "schema",
    "names",
    "order",
    "coverage",
    "rule_coverage",
    "example",
    "notrun",
];

/// The codes `COVERED` lists that no case makes, a plant or a design module,
/// so the oracle compares none of them yet: each leaves the list once a
/// plant makes it (`TODO.md`).
const UNPLANTED: &[&str] = &[
    "check 2", "check 16", "check 21", "check 26", "check 29", "check 35", "check 42", "check 43",
    "check 47", "check 55", "check 60",
];
/// The codes `COVERED_IN_EXAMPLES` lists that no case makes.
const UNPLANTED_IN_EXAMPLES: &[&str] = &["yaml"];

/// The codes compared without their messages: an example's failure, which
/// the core's engine and the reference runner each explain in their own
/// words, and what each does not yet run (ADR-0156 decision 4).
const UNWORDED: &[&str] = &["example", "notrun"];

/// A finding's message as the oracle compares it.
fn worded(code: &str, message: &str) -> String {
    if UNWORDED.contains(&code) {
        String::new()
    } else {
        message.to_string()
    }
}

fn covered(file: &str, code: &str) -> bool {
    if file.ends_with(".examples.yaml") {
        COVERED_IN_EXAMPLES.contains(&code)
    } else {
        COVERED.contains(&code)
    }
}

fn plants() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/plants")
}

/// The flow checker's cases, as `scripts/check-flows.py --export-plants`
/// wrote them.
fn cases() -> Vec<Value> {
    serde_json::from_str(
        &std::fs::read_to_string(plants().join("cases.json")).expect("the exported plants"),
    )
    .expect("cases.json")
}

/// Each code the oracle covers is made by some case, so the oracle compares
/// it, or is named unplanted; a named one a case makes leaves the list, so it
/// holds only what is not yet compared.
#[test]
fn every_covered_code_is_made_by_a_case_or_named_unplanted() {
    let mut made = BTreeSet::new();
    for case in &cases() {
        for f in case["findings"].as_array().expect("findings") {
            let file = f[0].as_str().unwrap_or_default();
            let code = f[3].as_str().unwrap_or_default();
            made.insert((file.ends_with(".examples.yaml"), code.to_string()));
        }
    }
    let mut wrong = Vec::new();
    for (examples, listed, unplanted) in [
        (false, COVERED, UNPLANTED),
        (true, COVERED_IN_EXAMPLES, UNPLANTED_IN_EXAMPLES),
    ] {
        for code in listed {
            match (
                made.contains(&(examples, code.to_string())),
                unplanted.contains(code),
            ) {
                (true, true) => {
                    wrong.push(format!("{code}: a case makes it, so it is not unplanted"))
                }
                (false, false) => wrong.push(format!("{code}: covered, and no case makes it")),
                _ => {}
            }
        }
        for code in unplanted {
            if !listed.contains(code) {
                wrong.push(format!("{code}: named unplanted, and not covered"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The service checks a description on a request's thread, whose stack is
/// 16 MiB (`objectflow-service`'s `WORKER_STACK`), so the cases run on one as
/// large: a chain of derived attributes at the depth bound took all but
/// 16 KiB of a debug test thread's 2 MiB, measured 2026-12-14.
#[test]
fn the_core_finds_what_the_flow_checker_finds() {
    let ran = std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(compare_every_case)
        .expect("a thread for the cases")
        .join();
    if let Err(panic) = ran {
        std::panic::resume_unwind(panic);
    }
}

fn compare_every_case() {
    let dir = plants();
    let cases = cases();
    let blob = |key: &str| {
        std::fs::read_to_string(dir.join("blobs").join(format!("{key}.yaml"))).expect("a blob")
    };
    let mut wrong = Vec::new();
    let mut compared = 0;
    for case in &cases {
        let label = case["label"].as_str().unwrap_or_default();
        let files: Vec<(String, String)> = case["files"]
            .as_array()
            .expect("files")
            .iter()
            .map(|f| {
                (
                    f[0].as_str().unwrap_or_default().to_string(),
                    blob(f[1].as_str().unwrap_or_default()),
                )
            })
            .collect();
        let previous: BTreeMap<String, String> = case["previous"]
            .as_object()
            .expect("previous")
            .iter()
            .map(|(n, k)| (n.clone(), blob(k.as_str().unwrap_or_default())))
            .collect();
        // the files beside the examples files that their `publish` steps
        // read, which the core reads the same (ADR-0166 decision 3)
        let reads: BTreeMap<String, String> = case
            .get("reads")
            .and_then(Value::as_object)
            .map(|m| {
                m.iter()
                    .map(|(n, k)| (n.clone(), blob(k.as_str().unwrap_or_default())))
                    .collect()
            })
            .unwrap_or_default();
        let read = |name: &str| reads.get(name).cloned();
        // `previous` a store's installed version where the plant says so, as
        // a publish checks a change (ADR-0230)
        let installed = case
            .get("installed")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let checks = checked_as(&files, &previous, &read, installed);
        // each type's count of the guard conditions step 5 decided in full
        let counts: BTreeMap<String, (usize, usize)> = case["analysed"]
            .as_object()
            .expect("analysed")
            .iter()
            .map(|(tn, c)| {
                let n = |i: usize| {
                    usize::try_from(c[i].as_u64().unwrap_or_default()).unwrap_or_default()
                };
                (tn.clone(), (n(0), n(1)))
            })
            .collect();
        if checks.analysed != counts {
            wrong.push(format!(
                "{label}: step 5 decided {:?}, and the flow checker {counts:?}",
                checks.analysed
            ));
        }
        // each invariant's form, which a publish report states
        let forms: BTreeMap<String, String> = case["forms"]
            .as_object()
            .expect("forms")
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string()))
            .collect();
        if checks.forms != forms {
            wrong.push(format!(
                "{label}: the invariants' forms {:?}, and the flow checker's {forms:?}",
                checks.forms
            ));
        }
        // the transitions that could violate each invariant
        let violators: BTreeMap<String, Vec<String>> = case["could_violate"]
            .as_object()
            .expect("could_violate")
            .iter()
            .map(|(k, v)| {
                let names = v.as_array().into_iter().flatten();
                (
                    k.clone(),
                    names
                        .map(|n| n.as_str().unwrap_or_default().to_string())
                        .collect(),
                )
            })
            .collect();
        if checks.violators != violators {
            wrong.push(format!(
                "{label}: the invariants' violators {:?}, and the flow checker's {violators:?}",
                checks.violators
            ));
        }
        let found = checks.findings;
        // each finding by its file, line, severity, code and message, so
        // findings sharing a line are told apart and a message the core words
        // differently is a difference, and counted, so a finding the core
        // makes twice where the flow checker makes it once is one too
        let mut want: BTreeMap<(String, u64, String, String), usize> = BTreeMap::new();
        for k in case["findings"]
            .as_array()
            .expect("findings")
            .iter()
            .filter(|f| {
                covered(
                    f[0].as_str().unwrap_or_default(),
                    f[3].as_str().unwrap_or_default(),
                )
            })
            .map(|f| {
                (
                    f[0].as_str().unwrap_or_default().to_string(),
                    f[1].as_u64().unwrap_or_default(),
                    format!(
                        "{} {}",
                        f[2].as_str().unwrap_or_default(),
                        f[3].as_str().unwrap_or_default()
                    ),
                    worded(
                        f[3].as_str().unwrap_or_default(),
                        f[4].as_str().unwrap_or_default(),
                    ),
                )
            })
        {
            *want.entry(k).or_default() += 1;
        }
        let mut got: BTreeMap<(String, u64, String, String), usize> = BTreeMap::new();
        for k in found
            .into_iter()
            .filter(|f| covered(&f.file, &f.code))
            .map(|f| {
                let sev = if f.severity == Severity::Fatal {
                    "fatal"
                } else {
                    "notice"
                };
                let message = worded(&f.code, &f.message);
                (f.file, f.line as u64, format!("{sev} {}", f.code), message)
            })
        {
            *got.entry(k).or_default() += 1;
        }
        compared += want.values().sum::<usize>();
        for (k, n) in &want {
            let m = got.get(k).copied().unwrap_or_default();
            if m < *n {
                wrong.push(format!("{label}: missed {k:?}, {} of {n}", n - m));
            }
        }
        for (k, m) in &got {
            let n = want.get(k).copied().unwrap_or_default();
            if *m > n {
                wrong.push(format!("{label}: extra {k:?}, {} beyond {n}", m - n));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} differences over {} cases ({compared} findings of the covered codes expected):\n{}",
        wrong.len(),
        cases.len(),
        wrong.join("\n")
    );
}
