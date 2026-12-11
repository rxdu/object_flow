//! The harness's row 4 (`adversarial-harness.md` §1, ADR-0147, ADR-0299):
//! a part alive under a whole in a final state, but one the import wrote so
//! while its type was a mirror, until a request writes the whole or the
//! part.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;

use objectflow_core::import::{ImportBatch, ImportedObject, import_batch};
use objectflow_core::model::{DECLARATION_CHANGE, Library, OPERATOR};
use objectflow_core::request::{Request, request};
use objectflow_core::store::{Event, Store};
use objectflow_core::verdict::Verdict;
use objectflow_harness::stranded;
use serde_json::{Value as Json, json};

/// An order and its lines, both kept by the legacy system.
const PORTED: &str = r#"
module: shop
categories: [live, closed]
types:
  Order:
    description: An order, kept by the legacy system.
    mirror: true
    tracking: record
    attributes:
      code: { type: string, external: erp }
      lines: { reference: "Line[]", opposite: order, aggregation: composite }
    states:
      OPEN: { category: live, description: Open. }
      DONE: { category: closed, final: true, description: Done. }
  Line:
    description: A line of an order, kept by the legacy system.
    mirror: true
    tracking: record
    attributes:
      code: { type: string, external: erp }
      order: { reference: Order, opposite: lines }
      note: { type: string, optional: true }
    states:
      OPEN: { category: live, description: Open. }
      SHUT: { category: closed, final: true, description: Shut. }
"#;

/// `PORTED` cut over: both this store's own, an order's close shutting its
/// lines.
fn owned() -> String {
    PORTED
        .replace("    description: An order, kept by the legacy system.\n    mirror: true\n", "    description: An order, this store's own.\n")
        .replace("    description: A line of an order, kept by the legacy system.\n    mirror: true\n", "    description: A line of an order, this store's own.\n")
        .replace(
            "      lines: { reference: \"Line[]\", opposite: order, aggregation: composite }\n",
            "      lines: { reference: \"Line[]\", opposite: order, aggregation: composite, cascade: [ { on: [close], transition: shut, limit: 100 } ] }\n",
        )
        .replace(
            "      DONE: { category: closed, final: true, description: Done. }\n",
            "      DONE: { category: closed, final: true, description: Done. }\n    transitions:\n      open: { kind: initial, to: OPEN, required_inputs: [code], description: Opens it. }\n      add_line: { kind: internal, from: [OPEN], inputs: { line_code: { type: string } }, effect: [ { create: { type: Line, transition: add, inputs: { code: inputs.line_code, order: this } } } ], description: Adds a line. }\n      close: { kind: external, from: [OPEN], to: DONE, description: Closes it. }\n",
        )
        .replace(
            "      SHUT: { category: closed, final: true, description: Shut. }\n",
            "      SHUT: { category: closed, final: true, description: Shut. }\n    transitions:\n      add: { kind: initial, to: OPEN, required_inputs: [code, order], only_via: [Order.add_line], description: Adds one. }\n      remark: { kind: internal, from: [OPEN], optional_inputs: [note], description: Notes it. }\n      shut: { kind: external, from: [OPEN], to: SHUT, description: Shuts it. }\n",
        )
}

fn ask(s: &mut Store, xn: &str, target: (&str, bool), inputs: Json) -> Verdict {
    let (object_id, type_) = if target.1 {
        (None, Some(target.0.to_string()))
    } else {
        (Some(target.0.to_string()), None)
    };
    let r = Request {
        transition: xn.into(),
        actor: OPERATOR.into(),
        object_id,
        type_,
        inputs: inputs
            .as_object()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .collect(),
        occurred_at: None,
        propose: false,
        expires_at: None,
        expected_version: None,
        target_version: None,
        principal: None,
        idempotency_key: None,
        context: None,
    };
    request(s, &r).unwrap().unwrap()
}

fn id_of(v: &Verdict) -> String {
    match v {
        Verdict::Satisfied { object_id, .. } => object_id.clone(),
        other => panic!("{other:?}"),
    }
}

/// A version of `shop` drafted, submitted and published.
fn published(s: &mut Store, text: &str) {
    let change = id_of(&ask(
        s,
        "draft",
        (DECLARATION_CHANGE, true),
        json!({"source": {"shop": text}, "source_ref": "test:shop"}),
    ));
    id_of(&ask(s, "submit", (&change, false), json!({})));
    let version = s
        .snapshot()
        .unwrap()
        .whole(&change)
        .unwrap()
        .unwrap()
        .version;
    let (verdict, report) = s.publish(OPERATOR, &change, version).unwrap().unwrap();
    assert!(
        matches!(verdict, Verdict::Satisfied { .. }),
        "{verdict:?} {report:#?}"
    );
}

/// What row 4 finds of an object, with every object's events.
fn row4(s: &Store, id: &str) -> Option<String> {
    let w = s.snapshot().unwrap();
    let mut events: BTreeMap<String, Vec<Event>> = BTreeMap::new();
    for e in w.log().unwrap() {
        events
            .entry(e.object_id.clone())
            .or_default()
            .push(e.clone());
    }
    let o = w.whole(id).unwrap().unwrap();
    let t = w.lib.type_(&o.type_).unwrap();
    stranded(&w, o, t, &events)
}

fn ported(key: &str, type_: &str, state: &str, attributes: Json) -> ImportedObject {
    ImportedObject {
        type_: type_.into(),
        legacy_key: key.into(),
        state: state.into(),
        attributes: attributes
            .as_object()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .collect(),
        ..ImportedObject::default()
    }
}

/// An order the legacy system closed with a line still open is ported as
/// the record has it, and cut over; row 4 passes it until a request writes
/// the line, and then fails it. An order closed by a request shuts its
/// lines, which row 4 passes.
#[test]
fn a_part_the_import_left_alive_passes_until_a_request_writes_it() {
    let lib = Library::load(&[("shop.yaml".into(), PORTED.into())]).unwrap();
    let mut s = Store::sandbox(lib, 1_767_225_600).unwrap();
    let batch = ImportBatch {
        objects: vec![
            ported("O-1", "Order", "DONE", json!({"code": "O1"})),
            ported("L-1", "Line", "OPEN", json!({"code": "L1", "order": "O-1"})),
        ],
        sequences: Vec::new(),
        legacy_kinds: BTreeMap::new(),
    };
    let r = import_batch(&mut s, OPERATOR, &batch, &[], false)
        .unwrap()
        .unwrap();
    assert!(r.refusal.is_none(), "{r:?}");
    published(&mut s, &owned());
    let w = s.snapshot().unwrap();
    let held = w.external_all().unwrap();
    let order = held[&("legacy".to_string(), "Order:O-1".to_string())].clone();
    let line = held[&("legacy".to_string(), "Line:L-1".to_string())].clone();
    drop(w);
    assert_eq!(row4(&s, &order), None);
    id_of(&ask(
        &mut s,
        "remark",
        (&line, false),
        json!({"note": "still open"}),
    ));
    let found = row4(&s, &order).expect("a request wrote the line");
    assert!(
        found.starts_with(&format!("{line} is in OPEN, under {order}")),
        "{found}"
    );
    // closed by a request, the order's cascade shuts its line
    let fresh = id_of(&ask(&mut s, "open", ("Order", true), json!({"code": "O2"})));
    id_of(&ask(
        &mut s,
        "add_line",
        (&fresh, false),
        json!({"line_code": "L2"}),
    ));
    id_of(&ask(&mut s, "close", (&fresh, false), json!({})));
    assert_eq!(row4(&s, &fresh), None);
}
