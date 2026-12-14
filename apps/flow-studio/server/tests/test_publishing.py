"""The reference runner's publishing held to the core's (ADR-0166): a change
to the declaration taken through both backends at once, every answer compared
whole by the tee, a difference failing the test as a finding against one of
them, as the backend comparison does for the examples.

It builds the core's service with the pinned toolchain, and fails, not skips,
without it.
"""

import json
import pathlib
import tempfile
import urllib.error
import urllib.request

import pytest

from compare import Tee, raw
from replay import Failed
from flowstudio.catalogue import Catalogue
from flowstudio.core import Core
from test_backends_agree import started

EXAMPLES = pathlib.Path(__file__).resolve().parents[4] / \
    "docs/design/flow-format/examples"
OP = {"id": "operator"}
# a receipt as the wire carries a file, by its reference (ADR-0173 decision 11)
TAXI = {"hash": "sha256:" + "ab" * 32, "size": 48213,
        "media_type": "application/pdf"}


@pytest.fixture(scope="module")
def tee():
    core = Core()
    behind, core_url = started(core)
    runner, runner_url = started()
    tee = Tee(core_url, runner_url)
    tee.module = "publishing"
    yield tee
    for server in (behind, runner):
        server.shutdown()
        server.server_close()
    core.close()


def loaded(tee: Tee, module: str) -> None:
    bundle = Catalogue(pathlib.Path(tempfile.mkdtemp())).bundle(module)
    assert tee.post("/sandbox/load", {"files": bundle["files"]})["loaded"]
    tee.post("/sandbox/reset", {})


def change(tee: Tee, xn: str, oid: str | None = None, **inputs) -> dict:
    body = {"transition": xn, "actor": OP, "inputs": inputs}
    if oid is None:
        body["type"] = "DeclarationChange"
    else:
        body["object_id"] = oid
    return tee.post("/v1/request", body)


def test_a_change_is_drafted_revised_and_withdrawn_alike(tee):
    loaded(tee, "service.yaml")
    tee.found.clear()
    v2 = (EXAMPLES / "service-v2.yaml").read_text()
    drafted = change(tee, "draft", source={"service": v2},
                     source_ref="git:service@2")
    assert drafted["kind"] == "satisfied", drafted
    c = drafted["object_id"]
    tee.post("/v1/get", {"id": c})
    revised = change(tee, "revise", c, source={"service": v2},
                     source_ref="git:service@3",
                     evidence=[{"metric": "ServiceJob.time_working",
                                "keep": ["engineer"]}])
    assert revised["kind"] == "satisfied", revised
    tee.post("/v1/get", {"id": c})
    # what a draft takes, refused as a request would be
    refused = [
        change(tee, "draft", source={"service": v2}, source_ref=""),
        change(tee, "draft", source={"elsewhere": v2}, source_ref="r"),
        change(tee, "draft", source={"service": v2}, source_ref="r", why=1),
        change(tee, "draft", source={}, source_ref="r"),
        change(tee, "draft", source={"service": v2}, source_ref="r",
               evidence=[{"metric": ""}]),
        change(tee, "supersede", c),
        change(tee, "reopen", c),
        change(tee, "reject", c),
    ]
    assert [r["kind"] for r in refused] == [
        "invalid_input", "invalid_input", "invalid_input", "invalid_input",
        "invalid_input", "not_requestable", "unavailable", "unavailable"]
    assert change(tee, "withdraw", c)["kind"] == "satisfied"
    assert change(tee, "revise", c, source={"service": v2},
                  source_ref="r")["kind"] == "unavailable"
    tee.post("/v1/get", {"id": c})
    tee.post("/v1/history", {"id": c})
    tee.post("/v1/availability", {"actor": OP, "id": c})
    differences = [f"{p} {w}: {what}" for _m, p, w, what, _b in tee.found]
    assert differences == [], "\n".join(differences)


def second_version(module: str) -> dict:
    """A module's second version as a change's source, which is the whole
    version (ADR-0161): the modules it imports as they stand, and the module
    and its examples file at version 2, each file under the name it declares
    (ADR-0155 decision 6)."""
    from flowstudio.scripts import flowpublish

    stem = module.removesuffix(".yaml")
    bundle = Catalogue(pathlib.Path(tempfile.mkdtemp())).bundle(module)
    out = {}
    for f in bundle["files"]:
        if f["name"] != module:
            out[flowpublish.declared_name(f["text"])] = f["text"]
    for f in (EXAMPLES / f"{stem}-v2.yaml",
              EXAMPLES / f"{stem}-v2.examples.yaml"):
        if f.exists():
            text = f.read_text()
            out[flowpublish.declared_name(text)] = text
    return out


@pytest.mark.parametrize("module", ["service.yaml", "inventory.yaml"])
def test_a_second_versions_dry_run_reports_alike(tee, module):
    """After each example of a module, its second version drafted, submitted
    and dry run through both backends, its report compared: what each
    mapping rewrites, what it leaves fatal or to decide, the offers it
    changes and what it discharges (publish-and-import.md §1, §2)."""
    from replay import replay

    source = second_version(module)
    design = Catalogue(pathlib.Path(tempfile.mkdtemp()))
    reports = []

    def dry_run(wire, _types):
        drafted = change(wire, "draft", source=source,
                         source_ref=f"git:{module}@2")
        assert drafted["kind"] == "satisfied", drafted
        c = drafted["object_id"]
        wire.post("/v1/request", {"transition": "submit", "actor": OP,
                                  "object_id": c})
        reports.append(wire.post("/v1/publish", {"actor": OP, "change": c,
                                                 "dry_run": True}))
        wire.post("/v1/get", {"id": c})
        change(wire, "withdraw", c)

    tee.found.clear()
    tee.module = module
    replay(tee, module, bundle=design.bundle(module), after=dry_run)
    assert reports, "no example ran"
    differences = sorted({f"{p} {w}: {what}"
                          for _m, p, w, what, _b in tee.found})
    assert differences == [], "\n".join(differences)


FLEET_V1 = """module: fleet
categories: [live, closed]
enumerations:
  Grade: [A, B, OLD]
  OverrideReason: [LEGACY]
types:
  Robot:
    description: A robot of the fleet.
    tracking: record
    attributes:
      serial: { type: string }
      grade: { type: Grade, optional: true }
    states:
      READY: { category: live }
      HOLD: { category: live }
      RETIRED: { category: closed, final: true }
    conditions:
      graded: { description: The robot is graded., expression: grade is not null, remedy: self_serviceable }
    transitions:
      add: { kind: initial, to: READY, required_inputs: [serial], optional_inputs: [grade] }
      hold: { kind: external, from: [READY], to: HOLD, proposable: true }
      release: { kind: external, from: [HOLD], to: READY }
      retire: { kind: external, from: [READY], to: RETIRED, guards: { graded: audit } }
"""


def fleet_v2(map_hold: bool, backfill: bool, admit: bool,
             clear: bool = False) -> str:
    """The fleet's second version, as the core's tests write it: HOLD and
    Grade.OLD removed, a required `site`, an invariant the robots meet
    differently, `graded` enforced, and no `hold`; each part of the
    migration switched on or off, `clear` giving a robot graded B no grade
    once the removed grade is mapped to B (ADR-0268)."""
    migration = ("migration:\n  description: The fleet without holds.\n"
                 "  removed_members:\n    Grade: { OLD: B }\n")
    if map_hold:
        migration += "  removed_states:\n    Robot: { HOLD: READY }\n"
    if backfill:
        migration += "  backfill:\n    Robot: { site: '\"north\"' }\n"
    if clear:
        migration += "  clear:\n    Robot: { grade: 'grade == Grade.B' }\n"
    if admit:
        migration += ("  admit:\n    - { invariant: Robot.graded_when_ready, "
                      "reason: OverrideReason.LEGACY }\n")
    return """module: fleet
categories: [live, closed]
enumerations:
  Grade: [A, B]
  OverrideReason: [LEGACY]
types:
  Robot:
    description: A robot of the fleet.
    tracking: record
    attributes:
      serial: { type: string }
      grade: { type: Grade, optional: true }
      site: { type: string }
    states:
      READY: { category: live }
      RETIRED: { category: closed, final: true }
    invariants:
      graded_when_ready: { description: A ready robot is graded., expression: "state != Robot.READY or grade is not null" }
    conditions:
      graded: { description: The robot is graded., expression: grade is not null, remedy: self_serviceable }
    transitions:
      add: { kind: initial, to: READY, required_inputs: [serial, site], optional_inputs: [grade] }
      retire: { kind: external, from: [READY], to: RETIRED, guards: { graded: deny } }
""" + migration


@pytest.mark.parametrize("map_hold", [False, True])
@pytest.mark.parametrize("backfill", [False, True])
@pytest.mark.parametrize("admit", [False, True])
def test_a_fleets_dry_run_reports_alike(tee, map_hold, backfill, admit):
    """The fleet's robots, ready graded and not, held on a removed grade and
    retired, a pending proposal on a transition the version removes and
    another open change, dry run under each variant of the second version:
    every category the report names compared, removed states and members,
    required values, decisions and admissions, newly enforced clauses, lost
    transitions, invalidated proposals and superseded changes."""
    assert tee.post("/sandbox/load", {"files": [
        {"name": "fleet.yaml", "text": FLEET_V1}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()

    def add(serial: str, grade: str | None = None) -> str:
        inputs = {"serial": serial, **({"grade": grade} if grade else {})}
        v = tee.post("/v1/request", {"transition": "add", "actor": OP,
                                     "type": "Robot", "inputs": inputs})
        assert v["kind"] == "satisfied", v
        return v["object_id"]

    def take(xn: str, oid: str, **kw) -> dict:
        return tee.post("/v1/request", {"transition": xn, "actor": OP,
                                        "object_id": oid, **kw})

    graded, ungraded, held, retired = (add("R1", "A"), add("R2"),
                                       add("R3", "OLD"), add("R4", "B"))
    assert take("hold", held)["kind"] == "satisfied"
    assert take("retire", retired)["kind"] == "satisfied"
    assert take("hold", graded, propose=True)["kind"] == "satisfied"
    assert change(tee, "draft", source={"fleet": FLEET_V1},
                  source_ref="git:fleet@1b")["kind"] == "satisfied"
    drafted = change(tee, "draft",
                     source={"fleet": fleet_v2(map_hold, backfill, admit)},
                     source_ref="git:fleet@2")
    c = drafted["object_id"]
    report = tee.post("/v1/publish", {"actor": OP, "change": c,
                                      "dry_run": True})["report"]
    codes = {f["code"] for f in report["findings"]}
    assert "proposals_invalidated" in codes and "superseded" in codes, codes
    tee.post("/v1/request", {"transition": "submit", "actor": OP,
                             "object_id": c})
    tee.post("/v1/get", {"id": c})
    differences = sorted({f"{p} {w}: {what}"
                          for _m, p, w, what, _b in tee.found})
    assert differences == [], "\n".join(differences)


def fleet(tee) -> dict:
    """The fleet loaded at its first version: four robots, ready graded and
    not, held on a removed grade and retired, a pending proposal to hold the
    graded one, and another open change; their ids by name."""
    assert tee.post("/sandbox/load", {"files": [
        {"name": "fleet.yaml", "text": FLEET_V1}]})["loaded"]
    tee.post("/sandbox/reset", {})

    def add(serial: str, grade: str | None = None) -> str:
        inputs = {"serial": serial, **({"grade": grade} if grade else {})}
        return tee.post("/v1/request", {"transition": "add", "actor": OP,
                                        "type": "Robot",
                                        "inputs": inputs})["object_id"]

    ids = {"graded": add("R1", "A"), "ungraded": add("R2"),
           "held": add("R3", "OLD"), "retired": add("R4", "B")}
    tee.post("/v1/request", {"transition": "hold", "actor": OP,
                             "object_id": ids["held"]})
    tee.post("/v1/request", {"transition": "retire", "actor": OP,
                             "object_id": ids["retired"]})
    ids["proposal"] = tee.post("/v1/request", {
        "transition": "hold", "actor": OP, "object_id": ids["graded"],
        "propose": True})["object_id"]
    ids["other"] = change(tee, "draft", source={"fleet": FLEET_V1},
                          source_ref="git:fleet@1b")["object_id"]
    return ids


def read_back(tee, ids: dict) -> None:
    """Everything a person reads of the fleet after a publish, through both
    backends, so the tee compares it: an hour on, a robot added under
    whatever version is installed, the time each spent in each state, and
    every object, its history and its offer."""
    tee.post("/sandbox/clock", {"advance": "1 h"})
    added = tee.post("/v1/request", {"transition": "add", "actor": OP,
                                     "type": "Robot",
                                     "inputs": {"serial": "R9", "grade": "A",
                                                "site": "south"}})
    if added["kind"] == "satisfied":
        # written under the installed version, which its record names
        ids = {**ids, "added": added["object_id"]}
    tee.post("/v1/metric", {"actor": OP, "name": "Robot.time_in_state",
                            "keep": ["state"]})
    # the type as the version installed declares it
    tee.post("/v1/declaration", {"type": "Robot"})
    for oid in ids.values():
        tee.post("/v1/get", {"id": oid})
        tee.post("/v1/history", {"id": oid})
        tee.post("/v1/availability", {"actor": OP, "id": oid})


@pytest.mark.parametrize("map_hold,backfill,admit,clear",
                         [(True, True, True, False), (True, True, False, False),
                          (False, True, True, False), (True, True, True, True),
                          (True, True, False, True)])
def test_a_fleets_approval_installs_alike(tee, map_hold, backfill, admit,
                                          clear):
    """A second version approved, or refused, through both backends: a
    stale approval refused, then the approval, installing every migration,
    admission, interval, superseded change and invalidated proposal, a
    clear's among them, or refused as a decision unresolved; what the fleet
    holds after compared whole (publish-and-import.md §1 step 5)."""
    ids = fleet(tee)
    tee.found.clear()
    c = change(tee, "draft",
               source={"fleet": fleet_v2(map_hold, backfill, admit, clear)},
               source_ref="git:fleet@2")["object_id"]
    ids["change"] = c
    submitted = tee.post("/v1/request", {"transition": "submit", "actor": OP,
                                         "object_id": c})
    version = tee.post("/v1/get", {"id": c})["version"]
    stale = tee.post("/v1/publish", {"actor": OP, "change": c,
                                     "expected_version": version - 1})
    assert stale["verdict"]["kind"] in ("stale", "unavailable"), stale
    approved = tee.post("/v1/publish", {"actor": OP, "change": c,
                                        "expected_version": version})
    if submitted["kind"] == "satisfied" and admit:
        assert approved["verdict"]["kind"] == "satisfied", approved
        # a state the version no longer declares, held before it, follows
        # those it declares in a page's order (D536)
        page = tee.post("/v1/metric", {"actor": OP,
                                       "name": "Robot.time_in_state",
                                       "keep": ["state"]})
        assert [r["dimensions"]["state"] for r in page["rows"]] == [
            "READY", "RETIRED", "HOLD"], page["rows"]
        # the clear gives the robots graded B no grade, the held one's
        # removed grade mapped to B first, and keeps A (ADR-0268)
        grades = {n: tee.post("/v1/get", {"id": ids[n]})["attributes"].get(
            "grade") for n in ("graded", "held", "retired")}
        assert grades == ({"graded": "A", "held": None, "retired": None}
                          if clear else
                          {"graded": "A", "held": "B", "retired": "B"}), grades
    elif submitted["kind"] == "satisfied":
        assert approved["verdict"].get("clause") == "decision_unresolved", \
            approved
    read_back(tee, ids)
    differences = sorted({f"{p} {w}: {what}"
                          for _m, p, w, what, _b in tee.found})
    assert differences == [], "\n".join(differences)


def test_an_impact_the_approver_was_not_shown_refuses_the_approval(tee):
    """A robot added after the change was submitted, which its version would
    leave violating an invariant, is an impact the attached report did not
    name, so the approval is refused until a refresh shows it (ADR-0147)."""
    ids = fleet(tee)
    tee.found.clear()
    c = change(tee, "draft", source={"fleet": fleet_v2(True, True, True)},
               source_ref="git:fleet@2")["object_id"]
    assert tee.post("/v1/request", {"transition": "submit", "actor": OP,
                                    "object_id": c})["kind"] == "satisfied"
    tee.post("/v1/request", {"transition": "add", "actor": OP,
                             "type": "Robot", "inputs": {"serial": "R5"}})
    version = tee.post("/v1/get", {"id": c})["version"]
    refused = tee.post("/v1/publish", {"actor": OP, "change": c,
                                       "expected_version": version})
    assert refused["verdict"].get("clause") == "impact_unchanged", refused
    # a refresh shows it, and the approval of what it shows installs
    assert tee.post("/v1/request", {"transition": "refresh", "actor": OP,
                                    "object_id": c})["kind"] == "satisfied"
    version = tee.post("/v1/get", {"id": c})["version"]
    assert tee.post("/v1/publish", {"actor": OP, "change": c,
                                    "expected_version": version}
                    )["verdict"]["kind"] == "satisfied"
    ids["change"] = c
    read_back(tee, ids)
    differences = sorted({f"{p} {w}: {what}"
                          for _m, p, w, what, _b in tee.found})
    assert differences == [], "\n".join(differences)



# What R2's and R3's fleet does not reach, each case a version that names a
# category of the report no other case does; the modules are the core's
# tests' own (`publish.rs`), so the two backends meet what the core's tests
# hold it to.

SHOP_V1 = """module: shop
categories: [live, closed]
enumerations:
  Tier: [GOLD, SILVER]
  Size: [S, L]
types:
  Customer:
    description: A customer.
    tracking: record
    attributes:
      name: { type: string, optional: true, personal: true }
      nick: { type: string, optional: true }
      tier: { type: Tier, optional: true }
      size: { type: Size, optional: true }
    states:
      ACTIVE: { category: live }
      GONE: { category: closed, final: true }
    transitions:
      join: { kind: initial, to: ACTIVE, optional_inputs: [name, nick, tier, size] }
      leave: { kind: external, from: [ACTIVE], to: GONE }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
  Coupon:
    description: A coupon.
    tracking: record
    attributes:
      code: { type: string }
    states:
      ISSUED: { category: live }
      USED: { category: closed, final: true }
    transitions:
      issue: { kind: initial, to: ISSUED, required_inputs: [code] }
      redeem: { kind: external, from: [ISSUED], to: USED }
"""


def shop_v2(rename: bool = True, size: str = "string") -> str:
    """`tier` renamed, or dropped where `level` of its type is added, `size`
    an enumeration no more, `nick` personal and required by an invariant,
    `band` newly tracked, and `Coupon` retired on purpose, as a version
    dropping a type with live objects must say (ADR-0229). Retyped to an enumeration,
    `size` stays tracked, and a metric counts its intervals holding no
    value: the attribute of the new type opens its own at the publish, as a
    newly tracked member does (D528)."""
    metric = "" if size == "string" else (
        "    metrics:\n      unsized: { description: Spans of no size., "
        "source: intervals(size), item: i, filter: i.value is null, "
        "expression: count() }\n")
    return """module: shop
categories: [live, closed]
enumerations:
  Tier: [GOLD, SILVER]
  Band: [LOW, HIGH]
types:
  Customer:
    description: A customer.
    tracking: record
    attributes:
      name: { type: string, optional: true, personal: true }
      nick: { type: string, optional: true, personal: true }
      level: { type: Tier, optional: true }
      size: { type: """ + size + """, optional: true }
      band: { type: Band, optional: true }
    states:
      ACTIVE: { category: live }
      GONE: { category: closed, final: true }
    invariants:
      nicknamed: { description: A rule., expression: nick is not null }
    transitions:
      join: { kind: initial, to: ACTIVE, optional_inputs: [name, nick, level, size, band] }
      leave: { kind: external, from: [ACTIVE], to: GONE }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
""" + metric + """migration:
  description: What the new version does to the objects of the old.
  retired_types:
    Coupon: Coupons are no longer issued, and those held stay readable.
""" + ("  renamed_attributes:\n    Customer: { tier: level }\n" if rename
       else "")


LAB = """module: lab
categories: [live, closed]
enumerations:
  Grade: [A, B, OLD]
types:
  Sample:
    description: A sample.
    tracking: record
    attributes:
      label: { type: string }
    observations:
      checks:
        description: A check of a sample.
        kind: Check
        attributes:
          grade: { type: Grade }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    transitions:
      take: { kind: initial, to: OPEN, required_inputs: [label] }
      finish: { kind: external, from: [OPEN], to: DONE }
"""


def lab_v2(members: str, migration: str = "") -> str:
    """The lab with a kind's invariant, every check grading A."""
    return LAB.replace("Grade: [A, B, OLD]", members).replace(
        "          grade: { type: Grade }\n",
        "          grade: { type: Grade }\n        invariants:\n"
        "          graded_a: { description: A check grades A., "
        "expression: grade == Grade.A }\n") + migration


RACKS = """module: racks
categories: [live, closed]
types:
  Rack:
    description: A rack of bays.
    tracking: record
    attributes:
      label: { type: string }
      bays:
        reference: "Bay[]"
        aggregation: composite
        opposite: rack
        cascade:
          - { on: [close], transition: retire, limit: 10 }
    states:
      OPEN: { category: live }
      PARKED: { category: live }
      CLOSED: { category: closed, final: true }
    transitions:
      build: { kind: initial, to: OPEN, required_inputs: [label] }
      add_bay:
        kind: internal
        from: [OPEN]
        effect:
          - create: { type: Bay, transition: add, inputs: { rack: this } }
      park: { kind: external, from: [OPEN], to: PARKED }
      unpark: { kind: external, from: [PARKED], to: OPEN }
      close: { kind: external, from: [OPEN], to: CLOSED }
  Bay:
    description: A bay of a rack.
    tracking: record
    attributes:
      rack: { reference: Rack, opposite: bays }
    states:
      LIVE: { category: live }
      GONE: { category: closed, final: true }
    transitions:
      add: { kind: initial, to: LIVE, only_via: [Rack.add_bay], required_inputs: [rack] }
      retire: { kind: external, from: [LIVE], to: GONE }
"""

# the racks without PARKED, a parked rack mapped into CLOSED with its bays
# live (`publish-and-import.md` §2, a mapping into a final state)
RACKS_V2 = RACKS.replace("      PARKED: { category: live }\n", "").replace(
    "      park: { kind: external, from: [OPEN], to: PARKED }\n"
    "      unpark: { kind: external, from: [PARKED], to: OPEN }\n", "") + (
    "migration:\n  description: The racks without parking.\n"
    "  removed_states:\n    Rack: { PARKED: CLOSED }\n")


def fleet_examples(expect: str) -> str:
    """The fleet's examples file, retiring a graded robot."""
    return ("examples_for: fleet\nexamples:\n  a_graded_robot_is_retired:\n"
            "    description: A graded robot is retired.\n    steps:\n"
            "      - request: { type: Robot, transition: add, as: r, inputs: "
            "{ serial: R1, site: north, grade: Grade.A } }\n"
            "    request: { object: r, transition: retire }\n"
            f"    expect: {expect}\n")


def metered(text: str, guards: str = "graded: deny, settled: deny",
            settled: str = "metric(priced) < USD 3.00") -> str:
    """A version whose `retire` also guards on a metric, robots priced, which
    a dry run consults no more than an evaluator (`publish-and-import.md` §1
    step 3)."""
    return text.replace(
        "migration:\n",
        "    metrics:\n      priced: { description: Robots priced., "
        "source: objects, item: o, expression: count() * USD 1.00 }\n"
        "migration:\n", 1).replace(
        "remedy: self_serviceable }\n",
        "remedy: self_serviceable }\n      settled: { description: Few "
        f"robots priced., expression: \"{settled}\", "
        "remedy: dependent }\n", 1).replace(
        "guards: { graded: deny }", f"guards: {{ {guards} }}")


def load(tee, name: str, text: str) -> None:
    assert tee.post("/sandbox/load", {"files": [
        {"name": f"{name}.yaml", "text": text}]})["loaded"]
    tee.post("/sandbox/reset", {})


def made(tee, tn: str, xn: str, **inputs) -> str:
    v = tee.post("/v1/request", {"transition": xn, "actor": OP, "type": tn,
                                 "inputs": inputs})
    assert v["kind"] == "satisfied", v
    return v["object_id"]


def took(tee, oid: str, xn: str, **inputs) -> dict:
    v = tee.post("/v1/request", {"transition": xn, "actor": OP,
                                 "object_id": oid, "inputs": inputs})
    assert v["kind"] == "satisfied", v
    return v


def dry_run(tee, source: dict) -> tuple[str, set]:
    """A change drafted with the source and dry run; its id and the codes
    its report names."""
    c = change(tee, "draft", source=source,
               source_ref="git:case@2")["object_id"]
    report = tee.post("/v1/publish", {"actor": OP, "change": c,
                                      "dry_run": True})["report"]
    return c, {f["code"] for f in report["findings"]}


def approved(tee, c: str) -> dict:
    assert tee.post("/v1/request", {"transition": "submit", "actor": OP,
                                    "object_id": c})["kind"] == "satisfied"
    version = tee.post("/v1/get", {"id": c})["version"]
    v = tee.post("/v1/publish", {"actor": OP, "change": c,
                                 "expected_version": version})
    assert v["verdict"]["kind"] == "satisfied", v
    return v


def alike(tee) -> None:
    differences = sorted({f"{p} {w}: {what}"
                          for _m, p, w, what, _b in tee.found})
    assert differences == [], "\n".join(differences)


def fleet_case(tee, text: str, extra: dict | None = None) -> set:
    fleet(tee)
    tee.found.clear()
    return dry_run(tee, {"fleet": text, **(extra or {})})[1]


def shop_case(tee, text: str) -> set:
    load(tee, "shop", SHOP_V1)
    made(tee, "Customer", "join", nick="b", tier="SILVER", size="L")
    made(tee, "Coupon", "issue", code="C1")
    tee.found.clear()
    return dry_run(tee, {"shop": text})[1]


def racks_case(tee, text: str) -> set:
    load(tee, "racks", RACKS)
    parked = made(tee, "Rack", "build", label="K1")
    took(tee, parked, "add_bay")
    took(tee, parked, "park")
    made(tee, "Rack", "build", label="K2")
    tee.found.clear()
    return dry_run(tee, {"racks": text})[1]


def lab_case(tee, text: str) -> set:
    load(tee, "lab", LAB)
    sample = made(tee, "Sample", "take", label="S1")
    made(tee, "Check", "record", subject=sample, grade="OLD")
    tee.found.clear()
    return dry_run(tee, {"lab": text})[1]


# each case: how its store is made and the version dry run over it, and a
# code its report must name, so a case that stops reaching its category
# fails rather than passes alike
CASES = {
    "unreachable_state": (lambda tee: fleet_case(tee, fleet_v2(
        False, True, True).replace(
        "      RETIRED: { category: closed, final: true }\n",
        "      HOLD: { category: live }\n"
        "      RETIRED: { category: closed, final: true }\n").replace(
        "      retire:", "      release: { kind: external, from: [HOLD], "
        "to: READY }\n      retire:")), "unreachable_state:Robot.HOLD"),
    "unmapped_member": (lambda tee: fleet_case(tee, fleet_v2(
        True, True, True).replace(
        "  removed_members:\n    Grade: { OLD: B }\n", "")),
        "removed_member:Grade.OLD"),
    "example_passes": (lambda tee: fleet_case(
        tee, fleet_v2(True, True, True), {"fleet.examples": fleet_examples(
            "{ verdict: applied, state: RETIRED }")}), "superseded"),
    "example_fails": (lambda tee: fleet_case(
        tee, fleet_v2(True, True, True), {"fleet.examples": fleet_examples(
            "{ verdict: unsatisfied, clause: graded, "
            "remedy: self_serviceable }")}), "example_failed"),
    "metric_guard": (lambda tee: fleet_case(
        tee, metered(fleet_v2(True, True, True))), "lost:Robot.retire"),
    "metric_guard_first": (lambda tee: fleet_case(
        tee, metered(fleet_v2(True, True, True),
                     guards="settled: deny, graded: deny")),
        "lost:Robot.retire"),
    "metric_guard_audited": (lambda tee: fleet_case(
        tee, metered(fleet_v2(True, True, True),
                     guards="graded: deny, settled: audit")),
        "gained:Robot.retire"),
    # an example whose `publish` step names a file the change does not
    # carry, which neither backend can run (ADR-0232 decision 1)
    "example_not_run": (lambda tee: fleet_case(
        tee, fleet_v2(True, True, True),
        {"fleet.examples": fleet_examples(
            "{ verdict: applied, state: RETIRED }").replace(
            "    steps:\n",
            "    steps:\n      - publish: { source: [fleet-v0.yaml] }\n")}),
        "example_not_run"),
    "type_changed_and_dropped_type": (
        lambda tee: shop_case(tee, shop_v2()), "type_changed:Customer.size"),
    "possible_rename": (lambda tee: shop_case(tee, shop_v2(rename=False)),
                        "possible_rename:Customer.tier"),
    "stranded": (lambda tee: racks_case(tee, RACKS_V2), "stranded:Rack.bays"),
    "observation_member": (lambda tee: lab_case(tee, lab_v2(
        "Grade: [A, B]", "migration:\n  description: The lab without OLD.\n"
        "  removed_members:\n    Grade: { OLD: B }\n")),
        "removed_member:Grade.OLD"),
    "observation_invariant": (
        lambda tee: lab_case(tee, lab_v2("Grade: [A, B, OLD]")),
        "observation_invariant:Check.graded_a"),
}


@pytest.mark.parametrize("case", sorted(CASES))
def test_a_category_of_the_report_is_reported_alike(tee, case):
    """Each category of a dry run's report that the fleet's variants do not
    reach, reached by a version over a store made for it, through both
    backends: the report compared whole, and the category named."""
    made_and_run, code = CASES[case]
    codes = made_and_run(tee)
    alike(tee)
    assert code in codes, sorted(codes)


def test_a_discharge_is_installed_alike(tee):
    """A violation the second version admits, and a third version without
    the invariant, which discharges the admission: both approved through
    both backends and the fleet read back whole after each
    (`publish-and-import.md` §1 step 3, D531)."""
    ids = fleet(tee)
    tee.found.clear()
    v2 = fleet_v2(True, True, True)
    ids["second"] = c = change(tee, "draft", source={"fleet": v2},
                               source_ref="git:fleet@2")["object_id"]
    approved(tee, c)
    read_back(tee, ids)
    v3 = v2.split("migration:")[0].replace(
        "    invariants:\n      graded_when_ready: { description: A ready "
        "robot is graded., expression: \"state != Robot.READY or grade is "
        "not null\" }\n", "")
    assert "graded_when_ready" not in v3
    ids["third"], codes = dry_run(tee, {"fleet": v3})
    assert "discharged:Robot.graded_when_ready" in codes, sorted(codes)
    approved(tee, ids["third"])
    read_back(tee, ids)
    alike(tee)


def test_a_kinds_new_invariant_binds_later_recordings_alike(tee):
    """A kind's invariant the recorded checks violate, published, binds the
    recordings after it and leaves those before it as they are (ADR-0146,
    D532), through both backends."""
    load(tee, "lab", LAB)
    sample = made(tee, "Sample", "take", label="S1")
    check = made(tee, "Check", "record", subject=sample, grade="OLD")
    tee.found.clear()
    c, codes = dry_run(tee, {"lab": lab_v2("Grade: [A, B, OLD]")})
    assert "observation_invariant:Check.graded_a" in codes, sorted(codes)
    approved(tee, c)
    refused = tee.post("/v1/request", {"transition": "record", "actor": OP,
                                       "type": "Check", "inputs": {
                                           "subject": sample,
                                           "grade": "OLD"}})
    assert refused["kind"] == "invariant_violated", refused
    made(tee, "Check", "record", subject=sample, grade="A")
    for oid in (sample, check, c):
        tee.post("/v1/get", {"id": oid})
        tee.post("/v1/history", {"id": oid})
    alike(tee)


def test_a_version_redacting_retyping_and_dropping_installs_alike(tee):
    """The shop's second version approved over an erased customer, a kept
    one and a coupon: the rename carried, the retyped `size` set aside, the
    newly personal `nick` redacted on the erased customer and the invariant
    its absence breaks admitted, `band` newly tracked, and `Coupon` dropped,
    its object kept and readable; then the version's requests, through both
    backends (`publish-and-import.md` §1 step 5, ADR-0146)."""
    load(tee, "shop", SHOP_V1)
    erased = made(tee, "Customer", "join", name="N", nick="a", tier="GOLD",
                  size="S")
    kept = made(tee, "Customer", "join", nick="b", tier="SILVER", size="L")
    coupon = made(tee, "Coupon", "issue", code="C1")
    took(tee, erased, "forget", reason="asked")
    tee.found.clear()
    c, codes = dry_run(tee, {"shop": shop_v2(size="Band")})
    # the redaction's absence an erasure admits, as it does its own, so it is
    # no decision
    assert "type_changed:Customer.size" in codes and not any(
        k.startswith("invariant:") for k in codes), sorted(codes)
    approved(tee, c)
    tee.post("/sandbox/clock", {"advance": "1 h"})
    joined = made(tee, "Customer", "join", nick="c", level="GOLD",
                  size="HIGH", band="LOW")
    issued = tee.post("/v1/request", {"transition": "issue", "actor": OP,
                                      "type": "Coupon",
                                      "inputs": {"code": "C2"}})
    assert issued["kind"] != "satisfied", issued
    took(tee, kept, "leave")
    for oid in (erased, kept, coupon, joined, c):
        tee.post("/v1/get", {"id": oid})
        tee.post("/v1/history", {"id": oid})
        tee.post("/v1/availability", {"actor": OP, "id": oid})
    tee.post("/v1/metric", {"actor": OP, "name": "Customer.time_in_state",
                            "keep": ["state"]})
    tee.post("/v1/declaration", {"type": "Customer"})
    # the kept customer and the erased one hold `size` of the new type
    # absent from the publish on, an interval of their own, and the
    # intervals of the old type are set aside, read by nothing (D528)
    page = tee.post("/v1/metric", {"actor": OP, "name": "Customer.unsized",
                                   "keep": []})
    assert [r["value"] for r in page["rows"]] == [2], page
    # the redaction admitted the invariant its absence broke, an override
    # `override_counts` counts (declaration-syntax.md §6.9)
    page = tee.post("/v1/metric", {"actor": OP,
                                   "name": "Customer.override_counts",
                                   "keep": []})
    assert [r["value"] for r in page["rows"]] == [1], page
    alike(tee)


# An erasure after a publish reaches every value personal under the version
# that wrote it (ADR-0146 decision 2, `storage-schema.md` §9 steps 1 and 9),
# as the core's tests hold it (`publish.rs`).

FORGET = "      forget: { kind: erasure, inputs: { reason: { type: string } } }\n"
TIERS = ("    metrics:\n      tiers: { description: Spans by tier., source: "
         "intervals(tier), item: i, dimensions: { tier: i.value }, "
         "expression: count() }\n")


def personal_tier(text: str) -> str:
    """A shop whose `tier` is personal, which no metric reads
    (`declaration-syntax.md` §6.9, D730)."""
    return text.replace("tier: { type: Tier, optional: true }",
                        "tier: { type: Tier, optional: true, personal: true }")


def observed(tee) -> list:
    """The tier intervals as a version leaving `tier` unmarked reads them,
    counting them by value: unmarking changes no value, so it shows what an
    erasure or a publish's redaction left (`declaration-syntax.md` §6.9)."""
    published(tee, SHOP_V1.replace(FORGET, FORGET + TIERS, 1))
    return tiers(tee)


def published(tee, text: str, ref: str = "git:shop@2") -> None:
    c = change(tee, "draft", source={"shop": text},
               source_ref=ref)["object_id"]
    approved(tee, c)


def test_a_dropped_types_object_is_erased_alike(tee):
    """A type a version drops keeps its erasure, so the personal values its objects hold can still be erased, alike
    through both backends (the audit's personal data S14)."""
    redeem = "      redeem: { kind: external, from: [ISSUED], to: USED }\n"
    v1 = SHOP_V1.replace(
        "      code: { type: string }\n",
        "      code: { type: string }\n      holder: { type: string, optional: true, personal: true }\n").replace(
        "required_inputs: [code] }", "required_inputs: [code], optional_inputs: [holder] }").replace(
        redeem, redeem + "      forget: { kind: erasure, inputs: { reason: { type: string } } }\n")
    load(tee, "shop", v1)
    coupon = made(tee, "Coupon", "issue", code="C1", holder="zelda.secret@example.com")
    tee.found.clear()
    # a live coupon's type retired on purpose, as a version must say (ADR-0229 decision 1)
    published(tee, v1[:v1.index("  Coupon:")] + "migration:\n  description: Coupons are dropped.\n"
              "  retired_types:\n    Coupon: Coupons are no longer issued.\n")
    took(tee, coupon, "forget", reason="asked")
    read = tee.post("/v1/get", {"id": coupon})
    assert read["state"] == "ISSUED" and "zelda" not in json.dumps(read), read
    alike(tee)



def test_a_type_retired_once_is_not_removed_again_alike(tee):
    """A type a version retired holding a live object is removed already:
    the next version publishes saying nothing of it, and one naming it
    again names what the installed version holds retired, a notice, alike
    through both backends (ADR-0229 decision 1, ADR-0230 decision 2)."""
    load(tee, "shop", SHOP_V1)
    made(tee, "Coupon", "issue", code="C1")
    tee.found.clear()
    retire = ("migration:\n  description: Coupons are dropped.\n"
              "  retired_types:\n    Coupon: Coupons are no longer issued.\n")
    without = SHOP_V1[:SHOP_V1.index("  Coupon:")]
    published(tee, without + retire)
    published(tee, without.replace("description: A customer.",
                                   "description: A customer of the shop."),
              "git:shop@3")
    _c, codes = dry_run(tee, {"shop": without + retire})
    assert "moved_type:Coupon" not in codes, codes
    assert "migration_not_applicable:retired_types:Coupon" in codes, codes
    alike(tee)


KEPT_V1 = """module: kept
categories: [live, closed]
enumerations:
  Level: [NONE, READ]
types:
  Thing:
    description: A thing.
    tracking: record
    attributes:
      holder: { type: string, optional: true }
      level: { type: Level, optional: true }
      count: { type: int, optional: true }
    states:
      OLD: { category: live }
      DONE: { category: closed, final: true }
    transitions:
      make: { kind: initial, to: OLD, optional_inputs: [holder, level, count] }
      shut: { kind: external, from: [OLD], to: DONE }
  Coupon:
    description: A coupon.
    tracking: record
    attributes:
      code: { type: string }
    states:
      ISSUED: { category: live }
      USED: { category: closed, final: true }
    transitions:
      issue: { kind: initial, to: ISSUED, required_inputs: [code] }
      redeem: { kind: external, from: [ISSUED], to: USED }
"""


def kept_v2(description: str = "A thing.", fill: str = "count + 1") -> str:
    """The second version: `holder` renamed `person`, `OLD` gone into
    `OPEN`, `NONE` into `READ`, `Coupon` moved into `Voucher`, and `count`
    backfilled by `fill`, the thing described as given."""
    text = KEPT_V1
    for old, new in [("description: A thing.", f"description: {description}"),
                     ("holder: { type", "person: { type"),
                     ("[holder, level, count]", "[person, level, count]"),
                     ("Level: [NONE, READ]", "Level: [READ]"),
                     ("      OLD: { category: live }", "      OPEN: { category: live }"),
                     ("to: OLD,", "to: OPEN,"), ("from: [OLD]", "from: [OPEN]"),
                     ("  Coupon:\n    description: A coupon.",
                      "  Voucher:\n    description: A voucher.")]:
        assert text.count(old) == 1, old
        text = text.replace(old, new)
    return text + (
        "migration:\n  description: The second version.\n"
        "  renamed_attributes:\n    Thing: { holder: person }\n"
        "  removed_states:\n    Thing: { OLD: OPEN }\n"
        "  removed_members:\n    Level: { NONE: READ }\n"
        "  moved_types:\n    Coupon: [ { to: Voucher } ]\n"
        f"  backfill:\n    Thing: {{ count: '{fill}' }}\n")


NOT_APPLICABLE = {"migration_not_applicable:renamed_attributes:Thing.holder",
                  "migration_not_applicable:removed_states:Thing.OLD",
                  "migration_not_applicable:removed_members:Level.NONE",
                  "migration_not_applicable:moved_types:Coupon"}


SPANS_V1 = """module: spans
categories: [live, closed]
types:
  Span:
    description: A span of time.
    tracking: record
    attributes:
      label: { type: string }
    states:
      OPEN: { category: live }
      CLOSED: { category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [label] }
      close: { kind: external, from: [OPEN], to: CLOSED }
"""
SPANS_CANCELLED = (SPANS_V1.replace("CLOSED:", "CANCELLED:")
                   .replace("to: CLOSED", "to: CANCELLED"))
SPANS_V2 = SPANS_CANCELLED + (
    "migration:\n  description: CLOSED is CANCELLED.\n"
    "  removed_states:\n    Span: { CLOSED: CANCELLED }\n")
SPANS_V3 = SPANS_CANCELLED.replace("  Span:\n", "  Period:\n") + (
    "migration:\n  description: A span is a period.\n"
    "  moved_types:\n    Span: [ { to: Period, states: { CLOSED: CANCELLED } } ]\n")


@pytest.mark.parametrize("past", [False, True])
def test_a_moves_state_map_over_a_store_past_the_state_alike(tee, past):
    """One source moving a type and mapping a state carries a store that
    has the state, the closed span into CANCELLED, and one already past
    it, where the map names what the installed version lacks, a notice,
    alike through both backends (ADR-0252, issue #67)."""
    load(tee, "spans", SPANS_V1)
    span = made(tee, "Span", "open", label="a")
    took(tee, span, "close")
    tee.found.clear()
    if past:
        c, _codes = dry_run(tee, {"spans": SPANS_V2})
        approved(tee, c)
    c, codes = dry_run(tee, {"spans": SPANS_V3})
    assert ("migration_not_applicable:moved_types:Span.CLOSED" in codes) == past, codes
    approved(tee, c)
    held = tee.post("/v1/get", {"id": span})
    assert (held["type"], held["state"]) == ("Period", "CANCELLED"), held
    alike(tee)


SORTED_V1 = """module: spans
categories: [live, closed]
enumerations:
  Sort: [A, B]
types:
  Span:
    description: A span of time.
    tracking: record
    attributes:
      label: { type: string }
      sort: { type: Sort, optional: true }
    states:
      OPEN: { category: live }
      CLOSED: { category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [label], optional_inputs: [sort] }
      close: { kind: external, from: [OPEN], to: CLOSED }
"""
SORTED_KIND = (SORTED_V1.replace("      sort: {", "      kind: {")
               .replace("optional_inputs: [sort]", "optional_inputs: [kind]"))
SORTED_V2 = SORTED_KIND + (
    "migration:\n  description: A span's sort is its kind.\n"
    "  renamed_attributes:\n    Span: { sort: kind }\n")


def sorted_v3(given):
    """`Span` moved to `Period`, the move giving `kind` from `sort` where
    `given`."""
    gives = ", attributes: { kind: sort }" if given else ""
    return SORTED_KIND.replace("  Span:\n", "  Period:\n") + (
        "migration:\n  description: A span is a period.\n"
        f"  moved_types:\n    Span: [ {{ to: Period{gives} }} ]\n")


@pytest.mark.parametrize("given", [True, False])
@pytest.mark.parametrize("past", [False, True])
def test_a_moves_attribute_over_a_store_past_a_rename_alike(tee, given, past):
    """One source moving a type carries an attribute an earlier version
    renamed over a store at either version: a move giving it from the old
    name gives nothing over a store past the rename, a notice, the attribute
    carried by its name; a move giving nothing leaves the old attribute
    behind over the store before it, noticed as a drop in place is, alike
    through both backends (ADR-0256, issue #68)."""
    load(tee, "spans", SORTED_V1)
    span = made(tee, "Span", "open", label="a", sort="A")
    tee.found.clear()
    if past:
        c, _codes = dry_run(tee, {"spans": SORTED_V2})
        approved(tee, c)
    c, codes = dry_run(tee, {"spans": sorted_v3(given)})
    given_nothing = "migration_not_applicable:moved_types:Span.Period.kind"
    assert (given_nothing in codes) == (given and past), codes
    behind = not given and not past
    assert ("possible_rename:Span.sort" in codes) == behind, codes
    approved(tee, c)
    held = tee.post("/v1/get", {"id": span})
    assert held["type"] == "Period", held
    assert held["attributes"].get("kind") == (None if behind else "A"), held
    alike(tee)


MEMBERS_V1 = """module: members
categories: [live, closed]
types:
  Member:
    description: A person who signs in.
    tracking: record
    attributes:
      principal_id: { type: identity, actor_kind: human, unique: true }
    states:
      ACTIVE: { category: live }
      ARCHIVED: { category: closed, final: true }
    transitions:
      join: { kind: initial, to: ACTIVE, required_inputs: [principal_id] }
      archive: { kind: external, from: [ACTIVE], to: ARCHIVED }
  Note:
    description: A note a member writes.
    tracking: record
    attributes:
      text: { type: string }
    states:
      KEPT: { category: live }
      GONE: { category: closed, final: true }
    transitions:
      write: { kind: initial, to: KEPT, required_inputs: [text] }
      drop: { kind: external, from: [KEPT], to: GONE }
"""


def test_a_move_renames_an_actors_type_alike(tee):
    """A version renaming an actor's type by a move publishes, each actor
    keeping its id, its identity and its state, and acting after it as
    before, alike through both backends (ADR-0253, issue #66)."""
    load(tee, "members", MEMBERS_V1)
    u7 = made(tee, "Member", "join", principal_id="u7")
    u8 = made(tee, "Member", "join", principal_id="u8")
    took(tee, u8, "archive")
    write = {"transition": "write", "type": "Note", "inputs": {"text": "x"}}
    assert tee.post("/v1/request", {**write, "actor": {"id": "u7"}})["kind"] == "satisfied"
    tee.found.clear()
    c, codes = dry_run(tee, {"members": MEMBERS_V1.replace("  Member:\n", "  Account:\n") + (
        "migration:\n  description: A member is an account.\n"
        "  moved_types:\n    Member: [ { to: Account } ]\n")})
    assert not {code for code in codes if code.startswith("check:")}, codes
    approved(tee, c)
    for oid, state in [(u7, "ACTIVE"), (u8, "ARCHIVED")]:
        held = tee.post("/v1/get", {"id": oid})
        assert (held["type"], held["state"]) == ("Account", state), held
    assert tee.post("/v1/request", {**write, "actor": {"id": "u7"}})["kind"] == "satisfied"
    gone = tee.post("/v1/request", {**write, "actor": {"id": "u8"}})
    assert (gone["kind"], gone.get("clause")) == ("unsatisfied", "actor_active"), gone
    alike(tee)


@pytest.mark.parametrize("store", ["behind", "kept", "new", "retired"])
def test_one_source_serves_a_store_behind_kept_or_new_alike(tee, store):
    """One source carrying a rename, a removed state and member, a move and
    a backfill publishes over a store at the version before, which each
    entry acts on; over one that took it, where each names what the store
    no longer has, a notice, and the backfill runs no more, unchanged, but
    again once changed; over a store that never held what they name; and
    over one that retired the moved type, whose objects stay retired, alike
    through both backends (ADR-0230 decisions 1, 2 and 4)."""
    if store == "retired":
        load(tee, "kept", KEPT_V1)
        coupon = made(tee, "Coupon", "issue", code="C1")
        tee.found.clear()
        c, _codes = dry_run(tee, {"kept": kept_v2().replace(
            "  moved_types:\n    Coupon: [ { to: Voucher } ]\n",
            "  retired_types:\n    Coupon: Coupons are given up.\n")})
        approved(tee, c)
        c, codes = dry_run(tee, {"kept": kept_v2("A thing, kept.")})
        assert "migration_not_applicable:moved_types:Coupon" in codes, codes
        approved(tee, c)
        assert tee.post("/v1/get", {"id": coupon})["type"] == "Coupon"
        alike(tee)
        return
    if store == "new":
        load(tee, "callers", CALLERS)
        tee.found.clear()
        c, codes = dry_run(tee, {"kept": kept_v2()})
        assert NOT_APPLICABLE <= codes, codes
        approved(tee, c)
        alike(tee)
        return
    load(tee, "kept", KEPT_V1)
    thing = made(tee, "Thing", "make", holder="ana", level="NONE", count=10)
    made(tee, "Coupon", "issue", code="C1")
    tee.found.clear()
    c, codes = dry_run(tee, {"kept": kept_v2()})
    assert not NOT_APPLICABLE & codes, codes
    approved(tee, c)
    held = tee.post("/v1/get", {"id": thing})
    assert (held["state"], held["attributes"]["person"],
            held["attributes"]["count"]) == ("OPEN", "ana", 11), held
    if store == "kept":
        c, codes = dry_run(tee, {"kept": kept_v2("A thing, kept.")})
        assert NOT_APPLICABLE | {"migration_applied:backfill:Thing.count"} \
            <= codes, codes
        approved(tee, c)
        assert tee.post("/v1/get", {"id": thing})["attributes"]["count"] == 11
        c, codes = dry_run(tee, {"kept": kept_v2("A thing, changed.",
                                                 "count + 2")})
        assert "migration_applied:backfill:Thing.count" not in codes, codes
        approved(tee, c)
        assert tee.post("/v1/get", {"id": thing})["attributes"]["count"] == 13
    alike(tee)


HELD_V1 = """module: held
categories: [live, closed]
enumerations:
  Level: [STAFF, COLLABORATOR]
types:
  Thing:
    description: A thing.
    tracking: record
    attributes:
      level: { type: Level, optional: true }
      tags: { type: "string[]" }
      holder: { type: string, optional: true }
      alias: { type: string, optional: true }
      count: { type: int, optional: true }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    transitions:
      make: { kind: initial, to: OPEN, required_inputs: [tags], optional_inputs: [level, holder, count] }
      shut: { kind: external, from: [OPEN], to: DONE }
"""


def held_v2(description: str = "A thing.") -> str:
    """The second version: `holder` renamed `person`, `count` made text,
    `note` added, and a backfill of each, the thing described as given."""
    text = HELD_V1
    for old, new in [("description: A thing.", f"description: {description}"),
                     ("holder: { type", "person: { type"),
                     ("count: { type: int, optional: true }\n",
                      "count: { type: string, optional: true }\n"
                      "      note: { type: string, optional: true }\n"),
                     ("[level, holder, count]", "[level, person, count, note]")]:
        assert text.count(old) == 1, old
        text = text.replace(old, new)
    return text + (
        "migration:\n  description: The second version.\n"
        "  renamed_attributes:\n    Thing: { holder: person }\n"
        "  backfill:\n    Thing: { level: 'Level.STAFF', tags: '{\"x\"}', "
        "person: alias, count: '\"c\"', note: '\"n\"' }\n")


def test_a_backfill_rewriting_a_held_value_is_named_apart_alike(tee):
    """A backfill replacing a value an object holds, as the mappings before it
    left it, names the object under `backfill_rewrites` beside
    `mapping:backfill`, which names every object it writes: a held value, an
    empty set and a held one, and a value a rename carried, cleared. An
    attribute the version adds, or whose type it changes, is filled; published
    again, the backfill rewrites nothing, alike through both backends
    (ADR-0231)."""
    load(tee, "held", HELD_V1)
    a = made(tee, "Thing", "make", level="COLLABORATOR", tags=[],
             holder="ana", count=1)
    b = made(tee, "Thing", "make", level="STAFF", tags=["x"])
    c = made(tee, "Thing", "make", tags=["y"], count=2)
    tee.found.clear()
    ch = change(tee, "draft", source={"held": held_v2()},
                source_ref="git:case@2")["object_id"]
    report = tee.post("/v1/publish", {"actor": OP, "change": ch,
                                      "dry_run": True})["report"]
    for attr, written, rewritten in [
            ("level", [a, c], [a]), ("tags", [a, c], [a, c]),
            ("person", [a], [a]), ("count", [a, b, c], []),
            ("note", [a, b, c], [])]:
        affected = report["affected"]
        assert affected.get(f"mapping:backfill:Thing.{attr}") == written, attr
        assert affected.get(f"backfill_rewrites:Thing.{attr}", []) \
            == rewritten, (attr, report["findings"])
    approved(tee, ch)
    held = tee.post("/v1/get", {"id": a})["attributes"]
    assert (held["level"], held["tags"], held.get("person")) \
        == ("STAFF", ["x"], None), held
    ch, codes = dry_run(tee, {"held": held_v2("A thing, kept.")})
    assert not {code for code in codes
                if code.startswith("backfill_rewrites:")}, codes
    approved(tee, ch)
    alike(tee)


def test_a_backfill_replacing_a_value_a_move_carried_is_a_rewrite_alike(tee):
    """A value a move carried into its target is held there, so a backfill
    of the target replacing it is a rewrite, alike through both backends
    (ADR-0231 decision 1)."""
    load(tee, "kept", KEPT_V1)
    coupon = made(tee, "Coupon", "issue", code="C1")
    tee.found.clear()
    ch = change(tee, "draft",
                source={"kept": kept_v2() + "    Voucher: { code: '\"V1\"' }\n"},
                source_ref="git:case@2")["object_id"]
    report = tee.post("/v1/publish", {"actor": OP, "change": ch,
                                      "dry_run": True})["report"]
    for code in ("mapping:backfill:Voucher.code", "backfill_rewrites:Voucher.code"):
        assert report["affected"].get(code) == [coupon], (code, report["findings"])
    approved(tee, ch)
    assert tee.post("/v1/get", {"id": coupon})["attributes"]["code"] == "V1"
    alike(tee)


def test_a_change_carrying_the_version_before_runs_its_migration_alike(tee):
    """A change carrying the files its migration example starts from runs
    the example in its dry run, which migrates a job made under version 1
    and finds it at HQ; without the files the example is not run, and the
    version installed holds no carried file as a module, alike through both
    backends (ADR-0232)."""
    read = lambda n: (EXAMPLES / n).read_text()
    tee.post("/sandbox/load", {"files": [
        {"name": "people.yaml", "text": read("people.yaml")},
        {"name": "service.yaml", "text": read("service.yaml")}]})
    tee.post("/sandbox/reset", {})
    version = {"people": read("people.yaml"), "service": read("service-v2.yaml"),
               "service.examples": read("service-v2.examples.yaml")}
    carried = {"people.yaml": read("people.yaml"),
               "service.yaml": read("service.yaml")}
    tee.found.clear()
    c, codes = dry_run(tee, version)
    assert "example_not_run" in codes, codes
    c, codes = dry_run(tee, {**version, **carried})
    assert not {code for code in codes
                if code in ("example_failed", "example_not_run")}, codes
    approved(tee, c)
    # version 2 installed, and no carried file a module of it
    job = tee.post("/v1/declaration", {"type": "ServiceJob"})
    assert "site" in job["attributes"], job
    alike(tee)


def test_a_type_whose_ids_would_name_an_identity_is_refused_alike(tee):
    """A version adding a type whose ids would name an identity an actor holds, in any case, is refused, naming the
    actor by its object, alike through both backends; an identity of no type's shape is not (D669, ADR-0205
    decision 4)."""
    load(tee, "handed", HANDED)
    made(tee, "Person", "add", login="Widget-66")
    made(tee, "Person", "add", login="ann.secret@corp.example")
    tee.found.clear()
    gadget = HANDED + """  Widget:
    description: A widget.
    tracking: record
    states:
      ON: { category: live, description: Here. }
    transitions:
      make: { kind: initial, to: ON }
"""
    _, codes = dry_run(tee, {"handed": gadget})
    assert "identity_shadowed:Widget" in codes, sorted(codes)
    _, codes = dry_run(tee, {"handed": gadget.replace("Widget", "Gizmo")})
    assert not any(c.startswith("identity_shadowed") for c in codes), sorted(codes)
    alike(tee)


PHONES = """module: phones
categories: [live, closed]
types:
  Person:
    description: A person, and the phones they gave.
    tracking: record
    attributes:
      phones: { type: "string[]", optional: true, personal: true }
    states:
      ON: { category: live, description: Here. }
      OFF: { category: closed, final: true, description: Gone. }
    transitions:
      join: { kind: initial, to: ON }
      leave: { kind: external, from: ON, to: OFF }
      add_phones:
        kind: internal
        from: [ON]
        inputs: { numbers: { type: "string[]" } }
        effect:
          - foreach:
              item: n
              array: inputs.numbers
              limit: 5
              steps:
                - add: { location: phones, expr: n }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
"""


def test_a_loop_writes_no_erased_value_again_alike(tee):
    """A loop's step writing a personal attribute of an erased object is refused `not_erased`, as a plain step is,
    alike through both backends (the audit's write path R-02)."""
    load(tee, "phones", PHONES)
    ana = made(tee, "Person", "join")
    took(tee, ana, "add_phones", numbers=["555-0100"])
    took(tee, ana, "forget", reason="asked")
    tee.found.clear()
    v = tee.post("/v1/request", {"transition": "add_phones", "actor": OP, "object_id": ana,
                                 "inputs": {"numbers": ["555-0199"]}})
    assert (v["kind"], v.get("clause")) == ("unsatisfied", "not_erased"), v
    alike(tee)


def test_an_erasure_records_its_redaction_on_a_label_alike(tee):
    """An erasure removing a label's note records a `redact` event on the label, alike through both backends (the
    audit's write path A-01)."""
    load(tee, "shop", SHOP_V1)
    c = made(tee, "Customer", "join", name="N")
    tag = tee.post("/v1/request", {"transition": "record", "actor": OP, "type": "label",
                                   "inputs": {"subject": c, "name": "VIP", "note": "rang"}})
    assert tag["kind"] == "satisfied", tag
    tee.found.clear()
    took(tee, c, "forget", reason="asked")
    history = tee.post("/v1/history", {"id": tag["object_id"]})
    assert [e["transition"] for e in history["events"]][-1] == "redact", history
    alike(tee)


RAISED = """module: raised
categories: [live, closed]
types:
  Person:
    description: A person, signing in by email.
    tracking: record
    attributes:
      login: { type: identity, actor_kind: human, personal: true, optional: true }
    states:
      ON: { category: live, description: Here. }
      OFF: { category: closed, final: true, description: Gone. }
    transitions:
      join: { kind: initial, to: ON, required_inputs: [login] }
      leave: { kind: external, from: ON, to: OFF }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
  Ticket:
    description: A ticket.
    tracking: record
    attributes:
      title: { type: string }
    states:
      NEW: { category: live, description: New. }
      DONE: { category: closed, final: true, description: Done. }
    transitions:
      raise: { kind: initial, to: NEW, required_inputs: [title] }
      close: { kind: external, from: NEW, to: DONE }
    metrics:
      by_actor: { description: Tickets raised by each actor., source: transitions, item: t, dimensions: { actor: t.actor_id }, expression: count() }
"""


def test_a_metric_names_an_actor_by_its_object_alike(tee):
    """Where an actor type marks its identity personal, a metric's rows name each actor by its object, never its
    identity, alike through both backends (the audit's personal data R8, ADR-0205 decision 6)."""
    load(tee, "raised", RAISED)
    ana = made(tee, "Person", "join", login="ana@corp.example")
    tee.found.clear()
    v = tee.post("/v1/request", {"transition": "raise", "actor": {"id": "ana@corp.example"}, "type": "Ticket",
                                 "inputs": {"title": "Fix"}})
    assert v["kind"] == "satisfied", v
    page = tee.post("/v1/metric", {"actor": OP, "name": "Ticket.by_actor", "keep": ["actor"]})
    assert [r["dimensions"]["actor"] for r in page["rows"]] == [ana], page
    alike(tee)


def test_a_change_missing_an_input_is_told_it_is_missing_alike(tee):
    """A change drafted without its `source_ref` or its `source` is refused naming each `missing`, and one given a
    malformed one `malformed`, alike through both backends (the guides' audit G-44)."""
    load(tee, "shop", SHOP_V1)
    tee.found.clear()
    v = change(tee, "draft", source={"shop": SHOP_V1})
    assert (v["kind"], v["inputs"], v["reasons"]) == ("invalid_input", ["source_ref"], {"source_ref": "missing"}), v
    v = change(tee, "draft", source_ref="git:shop@2")
    assert (v["inputs"], v["reasons"]) == (["source"], {"source": "missing"}), v
    v = change(tee, "draft", source={"shop": SHOP_V1}, source_ref="")
    assert v["reasons"] == {"source_ref": "malformed"}, v
    alike(tee)


def test_a_sandbox_refuses_a_clock_moved_twice_and_an_unknown_answer_alike(tee):
    """A sandbox's clock moved by `advance` and `set` at once, and an evaluator stubbed with an answer other than
    the three, are refused `400` alike through both backends (the guides' audit G-46)."""
    load(tee, "shop", SHOP_V1)
    tee.found.clear()
    for path, body in [("/sandbox/clock", {"advance": "1 h", "set": "2030-01-01T00:00:00Z"}),
                       ("/sandbox/evaluators", {"answers": {"bank.known": "maybe"}})]:
        with pytest.raises(Failed, match="400"):
            tee.post(path, body)
    alike(tee)


def test_a_declaration_without_its_type_is_refused_alike(tee):
    """A declaration read naming no type is refused `400` alike through both backends (the guides' audit G-93)."""
    load(tee, "shop", SHOP_V1)
    tee.found.clear()
    with pytest.raises(Failed, match="400"):
        tee.post("/v1/declaration", {"actor": {"id": "operator"}})
    alike(tee)


CASCADE_SHOP = """module: shop
categories: [live, closed]
types:
  Bot:
    description: A bot.
    tracking: record
    attributes:
      key: { type: identity, actor_kind: agent, unique: true }
    states: { ACTIVE: { category: live }, RETIRED: { category: closed, final: true } }
    transitions:
      register: { kind: initial, to: ACTIVE, required_inputs: [key] }
      retire: { kind: external, from: [ACTIVE], to: RETIRED }
  Order:
    description: An order.
    tracking: record
    attributes:
      lines:
        reference: "Line[]"
        aggregation: composite
        opposite: order
        cascade:
          - { on: [close_all], transition: close, limit: 200 }
    states: { OPEN: { category: live }, DONE: { category: closed, final: true } }
    transitions:
      open: { kind: initial, to: OPEN }
      add_line: { kind: internal, from: [OPEN], effect: [ { create: { type: Line, transition: add, inputs: { order: this } } } ] }
      close_all: { kind: external, from: [OPEN], to: DONE }
  Line:
    description: A line of an order.
    tracking: record
    attributes:
      order: { reference: Order, opposite: lines }
    states: { OPEN: { category: live }, SHUT: { category: closed, final: true } }
    transitions:
      add: { kind: initial, to: OPEN, required_inputs: [order], only_via: [Order.add_line] }
      close: { kind: external, from: [OPEN], to: SHUT, taken_by: [human] }
"""


def test_a_taken_by_a_cascade_breaks_names_delegable_alike(tee):
    """A part's `taken_by` its whole's cascade breaks names `delegable`, as a call's does, alike through both backends
    (the audit's write path A-04)."""
    load(tee, "shop", CASCADE_SHOP)
    tee.found.clear()
    ask = lambda actor, body: tee.post("/v1/request", {"actor": {"id": actor}, **body})
    assert ask("operator", {"type": "Bot", "transition": "register", "inputs": {"key": "bot"}})["kind"] == "satisfied"
    order = ask("operator", {"type": "Order", "transition": "open"})["object_id"]
    assert ask("operator", {"object_id": order, "transition": "add_line"})["kind"] == "satisfied"
    v = ask("bot", {"object_id": order, "transition": "close_all"})
    assert (v["kind"], v["remedy"], v["failures"][0]["remedy"]) == (
        "invariant_violated", "delegable", "delegable"), v
    alike(tee)


MEMOS = """module: memos
categories: [live, closed]
types:
  User:
    description: A person.
    tracking: record
    attributes:
      login: { type: identity, actor_kind: human, unique: true }
    states:
      ACTIVE: { category: live }
      GONE: { category: closed, final: true }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [login] }
      leave: { kind: external, from: [ACTIVE], to: GONE }
  Memo:
    description: A memo.
    tracking: record
    attributes:
      title: { type: string }
    observations:
      signoffs:
        kind: Signoff
        description: Who signed the memo off.
        attributes:
          who: { type: identity }
    states:
      OPEN: { category: live }
      FILED: { category: closed, final: true }
    transitions:
      write: { kind: initial, to: OPEN, required_inputs: [title] }
      file: { kind: external, from: [OPEN], to: FILED }
    metrics:
      signoffs_by_who: { description: Sign-offs by who gave them., source: signoffs, item: s, dimensions: { who: s.who }, expression: count() }
"""


def test_an_identity_an_observation_holds_is_marked_alike(tee):
    """An identity copied into an observation is marked in `declaration`'s `person_dimensions` when a metric over the
    observations groups by it, alike through both backends (the audit's personal data R8)."""
    load(tee, "memos", MEMOS)
    tee.found.clear()
    d = tee.post("/v1/declaration", {"type": "Memo"})
    assert "Memo.signoffs_by_who.who" in d["person_dimensions"], d["person_dimensions"]
    alike(tee)


def test_a_retyped_attribute_names_each_object_holding_a_value_alike(tee):
    """A version changing an attribute's type names each object holding a value it sets aside, and records the
    setting aside on each as a migration naming the change, alike through both backends (the audit's write path
    A-06)."""
    load(tee, "shop", SHOP_V1)
    tee.found.clear()
    ana = made(tee, "Customer", "join", nick="a")
    bo = made(tee, "Customer", "join")
    c = change(tee, "draft", source={"shop": SHOP_V1.replace(
        "nick: { type: string, optional: true }", "nick: { type: int, optional: true }", 1)},
        source_ref="git:shop@2")["object_id"]
    tee.post("/v1/request", {"transition": "submit", "actor": OP, "object_id": c})
    report = tee.post("/v1/publish", {"actor": OP, "change": c, "dry_run": True})["report"]
    notice = next(f for f in report["findings"] if f["code"] == "type_changed:Customer.nick")
    assert notice["affected"] == 1, notice
    version = tee.post("/v1/get", {"id": c})["version"]
    approved = tee.post("/v1/publish", {"actor": OP, "change": c, "expected_version": version})
    assert approved["verdict"]["kind"] == "satisfied", approved
    events = tee.post("/v1/history", {"id": ana})["events"]
    assert events[-1]["transition"] == "migrate", events[-1]
    assert all(e["transition"] != "migrate" for e in tee.post("/v1/history", {"id": bo})["events"])
    alike(tee)


def test_an_only_via_transition_taken_by_a_transition_it_does_not_name_is_refused_alike(tee):
    """A creation into an `only_via` transition from a transition it does not name is refused at publish (check 13's
    converse); a call the checker cannot resolve, through a loop's item, is refused `not_requestable` at run time,
    alike through both backends (the audit's write path R-05); one it names is taken."""
    sneaky = CASCADE_SHOP.replace(
        "      close_all: { kind: external, from: [OPEN], to: DONE }\n",
        "      close_all: { kind: external, from: [OPEN], to: DONE }\n"
        "      sneak: { kind: internal, from: [OPEN], effect: [ { create: { type: Line, transition: add, "
        "inputs: { order: this } } } ] }\n", 1)
    assert sneaky != CASCADE_SHOP
    refused = tee.post("/sandbox/load", {"files": [{"name": "shop.yaml", "text": sneaky}]})
    assert not refused["loaded"] and [f["message"] for f in refused["findings"]] == [
        "Order.sneak reaches Line.add, whose only via names Order.add_line and not it"], refused
    calling = CASCADE_SHOP.replace(
        "      close_all: { kind: external, from: [OPEN], to: DONE }\n",
        "      close_all: { kind: external, from: [OPEN], to: DONE }\n"
        "      sneak: { kind: internal, from: [OPEN], effect: [ { foreach: { item: n, array: lines, limit: 10, "
        "steps: [ { call: { target: n, transition: close } } ] } } ] }\n", 1).replace(
        "      close: { kind: external, from: [OPEN], to: SHUT, taken_by: [human] }\n",
        "      close: { kind: external, from: [OPEN], to: SHUT, only_via: [Order.close_all] }\n", 1)
    assert calling.count("sneak:") == 1 and calling.count("only_via: [Order.close_all]") == 1
    load(tee, "shop", calling)
    tee.found.clear()
    order = made(tee, "Order", "open")
    assert tee.post("/v1/request", {"actor": OP, "object_id": order,
                                    "transition": "add_line"})["kind"] == "satisfied"
    v = tee.post("/v1/request", {"actor": OP, "object_id": order, "transition": "sneak"})
    assert (v["kind"], v["verdict"]["kind"], v["verdict"]["parents"]) == (
        "call_refused", "not_requestable", ["Order.close_all"]), v
    assert tee.post("/v1/request", {"actor": OP, "object_id": order,
                                    "transition": "close_all"})["kind"] == "satisfied"
    alike(tee)


def test_every_member_an_object_has_is_read_by_its_bare_name_alike(tee):
    """`recorded_from` and `declaration_version` are read by their bare names as `state` is (`flow-format.md` §5),
    alike through both backends (the values audit's G9); a guard reading them is evaluated, held both ways."""
    def guarded(expression):
        text = CASCADE_SHOP.replace(
            "      close_all: { kind: external, from: [OPEN], to: DONE }\n",
            "      close_all: { kind: external, from: [OPEN], to: DONE, guards: { recorded: deny } }\n", 1).replace(
            "    states: { OPEN: { category: live }, DONE: { category: closed, final: true } }\n",
            "    states: { OPEN: { category: live }, DONE: { category: closed, final: true } }\n"
            "    conditions:\n"
            f"      recorded: {{ description: Its record is whole., expression: '{expression}', "
            "remedy: self_serviceable }\n", 1)
        assert text.count("      recorded: {") == 1 and text.count("guards: { recorded: deny }") == 1
        return text
    for expression, kind in (("recorded_from == created_at and declaration_version == 1", "satisfied"),
                             ("declaration_version == 2", "unsatisfied")):
        load(tee, "shop", guarded(expression))
        tee.found.clear()
        order = made(tee, "Order", "open")
        v = tee.post("/v1/request", {"actor": OP, "object_id": order, "transition": "close_all"})
        assert v["kind"] == kind, (expression, v)
        alike(tee)


@pytest.mark.parametrize("expression, kind, unknown", [
    ("{1, 2} == {2, 1}", "satisfied", False),
    ("{1, 1} == {1} and {2} == {2.0}", "satisfied", False),
    ("1 in {1, code}", "satisfied", False),
    ("not (2 in {1, code})", "unsatisfied", True),
    ("{1, code} == {1, code}", "unsatisfied", True),
    ("not (2 in {1, 3})", "satisfied", False),
])
def test_a_collection_is_a_set_and_an_unknown_element_is_unknown_alike(tee, expression, kind, unknown):
    """A collection is a set: an element written twice is held once and two sets are equal in any order; `x in {a, b}`
    is `x == a or x == b`, so an unknown element leaves it unknown where no known one equals, and a literal holding an
    unknown element is unknown elsewhere (§8.2), alike through both backends (the values audit's A8)."""
    text = CASCADE_SHOP.replace(
        "      close_all: { kind: external, from: [OPEN], to: DONE }\n",
        "      close_all: { kind: external, from: [OPEN], to: DONE, guards: { held: deny } }\n", 1).replace(
        "    states: { OPEN: { category: live }, DONE: { category: closed, final: true } }\n",
        "    states: { OPEN: { category: live }, DONE: { category: closed, final: true } }\n"
        "    conditions:\n"
        f"      held: {{ description: The sets hold., expression: '{expression}', remedy: self_serviceable }}\n", 1).replace(
        "    attributes:\n      lines:\n", "    attributes:\n      code: { type: int, optional: true }\n      lines:\n", 1)
    assert text.count("      held: {") == 1 and text.count("guards: { held: deny }") == 1 and "code: { type: int" in text
    load(tee, "shop", text)
    tee.found.clear()
    order = made(tee, "Order", "open")
    v = tee.post("/v1/request", {"actor": OP, "object_id": order, "transition": "close_all"})
    assert (v["kind"], v.get("unknown", False)) == (kind, unknown), v
    alike(tee)


def test_a_principal_no_request_names_skips_its_write_alike(tee):
    """An outcome writing `actor.principal` where the request names no principal skips its write, as an unsupplied
    input's is skipped, alike through both backends (D687)."""
    text = CASCADE_SHOP.replace(
        "    attributes:\n      lines:\n", "    attributes:\n      for_whom: { type: string, optional: true }\n      lines:\n", 1).replace(
        "      close_all: { kind: external, from: [OPEN], to: DONE }\n",
        "      close_all: { kind: external, from: [OPEN], to: DONE }\n"
        "      sign: { kind: internal, from: [OPEN], effect: [ { assign: { location: for_whom, expr: actor.principal } } ] }\n", 1)
    assert text.count("for_whom") == 2 and text.count("      sign: {") == 1
    load(tee, "shop", text)
    tee.found.clear()
    order = made(tee, "Order", "open")
    v = tee.post("/v1/request", {"actor": OP, "object_id": order, "transition": "sign"})
    assert v["kind"] == "satisfied", v
    assert tee.post("/v1/get", {"id": order})["attributes"].get("for_whom") is None
    alike(tee)


def test_a_part_a_base_declares_goes_with_its_subtype_alike(tee):
    """`flow-format.md` §4.14's own sample runs: a ticket's notes, a part its abstract base declares, are filed by the
    cascade the ticket's `inherited_parts` gives, alike through both backends (the values audit's K-11)."""
    import re
    doc = (pathlib.Path(__file__).resolve().parents[4] / "docs" / "design" / "flow-format.md").read_text()
    sample = next(b for b in re.findall(r"```yaml\n(.*?)```", doc, re.S)
                  if "module: notes" in b and "inherited_parts" in b)
    load(tee, "notes", sample)
    tee.found.clear()
    ticket = made(tee, "Ticket", "raise")
    assert tee.post("/v1/request", {"actor": OP, "object_id": ticket, "transition": "annotate",
                                    "inputs": {"text": "check the brakes"}})["kind"] == "satisfied"
    notes = tee.post("/v1/get", {"id": ticket})["attributes"]["notes"]
    assert len(notes) == 1, notes
    assert tee.post("/v1/request", {"actor": OP, "object_id": ticket, "transition": "close"})["kind"] == "satisfied"
    assert tee.post("/v1/get", {"id": notes[0]})["state"] == "FILED"
    alike(tee)


SHIPPING = """module: shop
categories: [live, closed]
types:
  Order:
    description: An order.
    tracking: record
    attributes:
      lines: { reference: "Line[]", aggregation: composite, opposite: order, cascade: [ { on: [close], transition: drop, limit: 50 } ] }
    states: { OPEN: { category: live }, DONE: { category: closed, final: true } }
    transitions:
      open: { kind: initial, to: OPEN }
      add_line: { kind: internal, from: [OPEN], effect: [ { create: { type: Line, transition: add, inputs: { order: this } } } ] }
      add_and_ship: { kind: internal, from: [OPEN], effect: [ { create: { type: Line, transition: add, inputs: { order: this }, result: made } }, { call: { target: made, transition: ship } } ] }
      ship_all: { kind: internal, from: [OPEN], effect: [ { foreach: { item: l, array: lines, limit: 50, steps: [ { call: { target: l, transition: ship } } ] } } ] }
      close: { kind: external, from: [OPEN], to: DONE }
  Line:
    description: A line.
    tracking: record
    attributes:
      order: { reference: Order, opposite: lines }
      qty: { type: int, optional: true }
    states: { ACTIVE: { category: live }, SHIPPED: { category: live }, GONE: { category: closed, final: true } }
    conditions:
      counted: { description: A quantity is set., expression: qty is not null, remedy: self_serviceable }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [order], only_via: [Order.add_line, Order.add_and_ship] }
      ship: { kind: external, from: [ACTIVE], to: SHIPPED, guards: { counted: deny }, only_via: [Order.add_and_ship, Order.ship_all] }
      drop: { kind: external, from: [ACTIVE, SHIPPED], to: GONE, only_via: [Order.close] }
"""


def test_a_refused_call_names_no_object_its_request_was_creating_alike(tee):
    """A call refused on the object its own request created a step before names none, that object never being
    made and its id one a later object takes, as a refusal's other ids name none (D581's residue, reproduced on both
    backends); one refused on an object the store holds names it."""
    load(tee, "shop", SHIPPING)
    tee.found.clear()
    order = made(tee, "Order", "open")
    v = tee.post("/v1/request", {"actor": OP, "object_id": order, "transition": "add_and_ship"})
    assert (v["kind"], v["step"], v["object_id"]) == ("call_refused", "call made.ship", None), v
    assert tee.post("/v1/request", {"actor": OP, "object_id": order, "transition": "add_line"})["kind"] == "satisfied"
    line = tee.post("/v1/get", {"id": order})["attributes"]["lines"][0]
    v = tee.post("/v1/request", {"actor": OP, "object_id": order, "transition": "ship_all"})
    assert (v["kind"], v["object_id"]) == ("call_refused", line), v
    alike(tee)


def tiers(tee) -> list:
    page = tee.post("/v1/metric", {"actor": OP, "name": "Customer.tiers",
                                   "keep": ["tier"]})
    return [(r["dimensions"]["tier"], r["value"]) for r in page["rows"]]


@pytest.mark.parametrize("what", ["unmarked", "dropped", "retyped"])
def test_an_erasure_reaches_a_name_personal_when_written(tee, what):
    """A customer who joined while `name` was personal, erased after a
    version unmarks, drops or retypes it, keeps no name; one who joined
    after the unmarking keeps a name that was never personal."""
    text = {
        "unmarked": SHOP_V1.replace(
            "name: { type: string, optional: true, personal: true }",
            "name: { type: string, optional: true }"),
        "dropped": SHOP_V1.replace(
            "      name: { type: string, optional: true, personal: true }\n",
            "").replace("optional_inputs: [name, nick, tier, size]",
                        "optional_inputs: [nick, tier, size]"),
        "retyped": SHOP_V1.replace(
            "name: { type: string, optional: true, personal: true }",
            "name: { type: int, optional: true }"),
    }[what]
    load(tee, "shop", SHOP_V1)
    ana = made(tee, "Customer", "join", name="Ana", nick="a")
    tee.found.clear()
    published(tee, text)
    took(tee, ana, "forget", reason="asked")
    assert tee.post("/v1/get", {"id": ana})["attributes"].get("name") is None
    tee.post("/v1/history", {"id": ana})
    if what == "unmarked":
        bo = made(tee, "Customer", "join", name="Bo")
        took(tee, bo, "forget", reason="asked")
        assert tee.post("/v1/get", {"id": bo})["attributes"]["name"] == "Bo"
    alike(tee)


def test_an_erasure_clears_a_personal_tiers_intervals(tee):
    """An erasure, with no publish between, leaves an erased customer's
    intervals of a personal enumeration holding no value, the one before it
    included (`storage-schema.md` §9 step 9, D540), as a later version
    leaving `tier` unmarked reads them."""
    load(tee, "shop", personal_tier(SHOP_V1))
    ana = made(tee, "Customer", "join", tier="GOLD")
    tee.found.clear()
    took(tee, ana, "forget", reason="asked")
    assert observed(tee) == [(None, 2)]
    alike(tee)


def test_an_erasure_clears_intervals_by_the_version_that_wrote_them(tee):
    """After a version unmarks `tier`, an erasure clears the interval
    written while it was personal and keeps the one written after."""
    v1 = personal_tier(SHOP_V1)
    load(tee, "shop", v1)
    bo = made(tee, "Customer", "join", tier="GOLD")
    tee.found.clear()
    published(tee, v1.replace(
        "tier: { type: Tier, optional: true, personal: true }",
        "tier: { type: Tier, optional: true }").replace(
        "      leave: { kind: external, from: [ACTIVE], to: GONE }\n",
        "      leave: { kind: external, from: [ACTIVE], to: GONE }\n"
        "      retier: { kind: internal, from: [ACTIVE], "
        "required_inputs: [tier] }\n").replace(FORGET, FORGET + TIERS, 1))
    tee.post("/sandbox/clock", {"advance": "1 min"})
    took(tee, bo, "retier", tier="SILVER")
    took(tee, bo, "forget", reason="asked")
    assert tiers(tee) == [("SILVER", 1), (None, 1)]
    tee.post("/v1/get", {"id": bo})
    alike(tee)


def test_an_erasure_follows_a_personal_name_through_its_renames(tee):
    """`name` renamed `alias` by one version and unmarked by the next is
    still erased from a customer whose value was written before the
    rename."""
    load(tee, "shop", SHOP_V1)
    ana = made(tee, "Customer", "join", name="Ana")
    tee.found.clear()
    renamed = SHOP_V1.replace(
        "name: { type: string, optional: true, personal: true }",
        "alias: { type: string, optional: true, personal: true }").replace(
        "optional_inputs: [name, nick, tier, size]",
        "optional_inputs: [alias, nick, tier, size]")
    published(tee, renamed + "migration:\n  description: The name is an "
              "alias.\n  renamed_attributes:\n    Customer: { name: alias }\n")
    published(tee, renamed.replace(
        "alias: { type: string, optional: true, personal: true }",
        "alias: { type: string, optional: true }"), "git:shop@3")
    assert tee.post("/v1/get", {"id": ana})["attributes"]["alias"] == "Ana"
    took(tee, ana, "forget", reason="asked")
    assert tee.post("/v1/get", {"id": ana})["attributes"].get("alias") is None
    tee.post("/v1/history", {"id": ana})
    alike(tee)


ALIAS = "      alias: { type: string, optional: true, personal: true }\n"


def with_alias(text: str) -> str:
    return text.replace("      nick: { type: string, optional: true }\n",
                        "      nick: { type: string, optional: true }\n"
                        + ALIAS)


def without_alias(text: str, what: str) -> str:
    """`alias` unmarked, dropped, retyped, or renamed `handle` and unmarked
    at once."""
    return {"unmarked": text.replace(
                "alias: { type: string, optional: true, personal: true }",
                "alias: { type: string, optional: true }"),
            "dropped": text.replace(ALIAS, ""),
            "retyped": text.replace(
                "alias: { type: string, optional: true, personal: true }",
                "alias: { type: int, optional: true }"),
            "renamed": text.replace(
                "alias: { type: string, optional: true, personal: true }",
                "handle: { type: string, optional: true }")
            + "migration:\n  description: The alias is a handle.\n"
            "  renamed_attributes:\n    Customer: { alias: handle }\n"}[what]


@pytest.mark.parametrize("what", ["unmarked", "dropped", "retyped",
                                  "renamed"])
def test_an_erasure_reaches_a_value_a_migration_wrote_while_personal(
        tee, what):
    """`alias`, personal and backfilled by one version, then unmarked,
    dropped, retyped or renamed by the next, is cleared by an erasure, judged
    under the version the migration installed, though its event names the
    one before."""
    v2 = with_alias(SHOP_V1)
    load(tee, "shop", SHOP_V1)
    ana = made(tee, "Customer", "join", name="Ana")
    tee.found.clear()
    published(tee, v2 + "migration:\n  description: An alias for each "
              "customer.\n  backfill:\n    Customer: { alias: name }\n")
    published(tee, without_alias(v2, what), "git:shop@3")
    took(tee, ana, "forget", reason="asked")
    held = tee.post("/v1/get", {"id": ana})["attributes"]
    assert (held.get("alias"), held.get("handle")) == (None, None)
    tee.post("/v1/history", {"id": ana})
    alike(tee)


@pytest.mark.parametrize("what", ["unmarked", "dropped"])
def test_an_erasure_reaches_a_value_a_move_wrote_while_personal(tee, what):
    """`alias`, personal in the type a customer moves into and given by the
    move, then unmarked or dropped by the next version, is cleared by an
    erasure (ADR-0229 decision 3)."""
    client = with_alias(SHOP_V1).replace(
        "  Customer:\n    description: A customer.\n",
        "  Client:\n    description: A client.\n")
    load(tee, "shop", SHOP_V1)
    ana = made(tee, "Customer", "join", name="Ana")
    tee.found.clear()
    published(tee, client + "migration:\n  description: Customers are "
              "clients.\n  moved_types:\n    Customer: [ { to: Client, "
              "attributes: { alias: name } } ]\n")
    published(tee, without_alias(client, what), "git:shop@3")
    took(tee, ana, "forget", reason="asked")
    assert tee.post("/v1/get", {"id": ana})["attributes"].get("alias") is None
    tee.post("/v1/history", {"id": ana})
    alike(tee)



BADGES = """module: badges
categories: [live, closed]
types:
  Person:
    description: A person.
    tracking: record
    attributes:
      name: { type: string, optional: true, personal: true }
    states:
      ACTIVE: { category: live }
      GONE: { category: closed, final: true }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [name] }
      leave: { kind: external, from: [ACTIVE], to: GONE }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
      issue_badge:
        kind: internal
        from: [ACTIVE]
        effect:
          - create: { type: Badge, transition: issue, inputs: { holder_name: name, person: this } }
  Badge:
    description: A badge.
    tracking: record
    attributes:
      holder_name: { type: string, optional: true, personal: true }
      person: { reference: Person }
    states:
      ACTIVE: { category: live }
      VOID: { category: closed, final: true }
    transitions:
      issue:
        kind: initial
        to: ACTIVE
        required_inputs: [holder_name, person]
        effect:
          - create: { type: Card, transition: print, inputs: { text: inputs.holder_name, badge: this } }
      void: { kind: external, from: [ACTIVE], to: VOID }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
  Card:
    description: A printed card.
    tracking: record
    attributes:
      text: { type: string, optional: true, personal: true }
      badge: { reference: Badge }
    states:
      ACTIVE: { category: live }
      SHRED: { category: closed, final: true }
    transitions:
      print: { kind: initial, to: ACTIVE, required_inputs: [text, badge] }
      shred: { kind: external, from: [ACTIVE], to: SHRED }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
"""
CARD_STEP = ("        effect:\n          - create: { type: Card, transition: print, "
             "inputs: { text: inputs.holder_name, badge: this } }\n")


def badges_v2(what: str) -> str:
    """The badges' second version: the step passing a holder's name onto
    the card removed, the badge moved into a pass whose transition has
    another name, or the card's text renamed its label."""
    if what == "removed":
        return BADGES.replace(CARD_STEP, "")
    if what == "moved":
        text = BADGES
        for old, new in [
                ("  Badge:\n    description: A badge.\n",
                 "  Pass:\n    description: A pass.\n"),
                ("      issue:\n        kind: initial\n",
                 "      make:\n        kind: initial\n"),
                ("{ type: Badge, transition: issue,",
                 "{ type: Pass, transition: make,"),
                ("      badge: { reference: Badge }\n",
                 "      badge: { reference: Pass }\n")]:
            assert text.count(old) == 1, old
            text = text.replace(old, new)
        return text + ("migration:\n  description: Badges are passes.\n"
                       "  moved_types:\n    Badge: [ { to: Pass } ]\n")
    text = BADGES.replace("      text: { type: string", "      label: { type: string"
                          ).replace("inputs: { text: inputs.holder_name",
                                    "inputs: { label: inputs.holder_name"
                                    ).replace("[text, badge]", "[label, badge]")
    return text + ("migration:\n  description: A card's text is its label.\n"
                   "  renamed_attributes:\n    Card: { text: label }\n")


@pytest.mark.parametrize("what", ["removed", "moved", "renamed"])
def test_an_erasure_walks_each_step_as_its_version_declared_it_alike(
        tee, what):
    """An erasure's walk reads each event's step as the version it was
    written under declared it, of the type its object was then, so a step a
    later version removed, a transition a move left behind under another
    name, and an attribute renamed still lead it to the card the name
    reached, alike through both backends (storage-schema.md §9 step 12)."""
    load(tee, "badges", BADGES)
    dana = made(tee, "Person", "add", name="Dana Doe")
    reached = took(tee, dana, "issue_badge")["created"]
    assert len(reached) == 2, reached
    tee.found.clear()
    c = change(tee, "draft", source={"badges": badges_v2(what)},
               source_ref="git:badges@2")["object_id"]
    approved(tee, c)
    took(tee, dana, "forget", reason="asked")
    for oid in reached:
        held = tee.post("/v1/get", {"id": oid})
        assert "Dana" not in json.dumps(held), held
        tee.post("/v1/history", {"id": oid})
    alike(tee)


CALLERS = """module: callers
categories: [live, closed]
types:
  Person:
    description: A person.
    tracking: record
    attributes:
      name: { type: string, optional: true, personal: true }
      note: { type: string, optional: true }
    states:
      ACTIVE: { category: live }
      GONE: { category: closed, final: true }
    transitions:
      add: { kind: initial, to: ACTIVE, optional_inputs: [name] }
      rename: { kind: internal, from: [ACTIVE], required_inputs: [name] }
      annotate: { kind: internal, from: [ACTIVE], required_inputs: [note] }
      leave: { kind: external, from: [ACTIVE], to: GONE }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
  Desk:
    description: A desk.
    tracking: record
    attributes:
      person: { reference: Person }
    states:
      OPEN: { category: live }
      SHUT: { category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [person] }
      relabel_person:
        kind: internal
        from: [OPEN]
        inputs: { new_name: { type: string }, memo: { type: string } }
        effect:
          - call: { target: person, transition: rename, inputs: { name: inputs.new_name } }
      annotate_person:
        kind: internal
        from: [OPEN]
        inputs: { text: { type: string } }
        effect:
          - call: { target: person, transition: annotate, inputs: { note: inputs.text } }
      shut: { kind: external, from: [OPEN], to: SHUT }
  Office:
    description: An office.
    tracking: record
    attributes:
      desk: { reference: Desk }
    states:
      OPEN: { category: live }
      SHUT: { category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [desk] }
      rename_at_desk:
        kind: internal
        from: [OPEN]
        inputs: { who: { type: string }, why: { type: string } }
        effect:
          - call: { target: desk, transition: relabel_person, inputs: { new_name: inputs.who, memo: inputs.why } }
      shut: { kind: external, from: [OPEN], to: SHUT }
"""


def test_an_erasure_redacts_what_callers_passed_in_alike(tee):
    """An erasure walks up its events' causes: the name an office passed to
    a desk, and the desk on to the person erased, is redacted in each
    caller's event, which takes a `redact` event, and what each passed
    elsewhere stays; a desk that passed the person only what is not
    personal, and another person's callers, are left as they were, alike
    through both backends (storage-schema.md §9 step 3)."""
    load(tee, "callers", CALLERS)
    callers = {}
    for who in ("Dana", "Eve"):
        person = made(tee, "Person", "add", name=who)
        desk = made(tee, "Desk", "open", person=person)
        office = made(tee, "Office", "open", desk=desk)
        took(tee, office, "rename_at_desk", who=f"{who} Doe", why="moved desks")
        noting = made(tee, "Desk", "open", person=person)
        took(tee, noting, "annotate_person", text="prefers mornings")
        callers[who] = (person, desk, office, noting)
    dana, desk, office, _noting = callers["Dana"]
    tee.found.clear()
    took(tee, dana, "forget", reason="asked")
    for oid in (dana, desk, office):
        held = tee.post("/v1/history", {"id": oid})
        assert "Dana" not in json.dumps(held), held
    for oid in (desk, office):
        assert "moved desks" in json.dumps(tee.post("/v1/history",
                                                    {"id": oid}))
    redacts = {oid: [e["transition"] for e in tee.post(
        "/v1/history", {"id": oid})["events"]].count("redact")
        for oid in callers["Dana"][1:] + callers["Eve"]}
    assert redacts == {desk: 1, office: 1, callers["Dana"][3]: 0,
                       **{oid: 0 for oid in callers["Eve"]}}, redacts
    alike(tee)


@pytest.mark.parametrize("target", ["new", "kept"])
def test_a_moved_erased_object_has_what_its_target_newly_marks_redacted_alike(
        tee, target):
    """A customer erased before its type moves has what the target newly
    marks personal redacted, judged against the type it left: `nick`, not
    personal in `Customer`, personal in `Client`, a type new in the version
    or one it kept, alike through both backends (publish-and-import.md §1
    step 5, D527)."""
    customer = SHOP_V1[SHOP_V1.index("  Customer:\n"):SHOP_V1.index("  Coupon:\n")]
    client = customer.replace(
        "  Customer:\n    description: A customer.\n",
        "  Client:\n    description: A client.\n").replace(
        "nick: { type: string, optional: true }",
        "nick: { type: string, optional: true, personal: true }")
    v1 = SHOP_V1 if target == "new" else SHOP_V1.replace(
        "  Coupon:\n", client + "  Coupon:\n")
    load(tee, "shop", v1)
    ana = made(tee, "Customer", "join", name="Ana", nick="ana-nick")
    took(tee, ana, "forget", reason="asked")
    tee.found.clear()
    published(tee, SHOP_V1.replace(customer, client)
              + "migration:\n  description: Customers are clients.\n"
              "  moved_types:\n    Customer: [ { to: Client } ]\n")
    held = tee.post("/v1/get", {"id": ana})
    assert held["type"] == "Client" and "ana-nick" not in json.dumps(held), held
    history = tee.post("/v1/history", {"id": ana})
    assert [e["transition"] for e in history["events"]][-1] == "redact", history
    alike(tee)


TICKETS = """module: desk
categories: [live, closed]
types:
  Employee:
    description: An employee.
    tracking: record
    attributes:
      code: { type: string }
    states:
      ON: { category: live }
      OFF: { category: closed, final: true }
    transitions:
      hire: { kind: initial, to: ON, required_inputs: [code] }
      leave: { kind: external, from: [ON], to: OFF }
  Customer:
    description: A customer.
    tracking: record
    attributes:
      code: { type: string }
    states:
      ON: { category: live }
      OFF: { category: closed, final: true }
    transitions:
      join: { kind: initial, to: ON, required_inputs: [code] }
      leave: { kind: external, from: [ON], to: OFF }
  Ticket:
    description: A ticket.
    tracking: record
    attributes:
      customer: { reference: Customer }
      owner: { reference: Employee, optional: true }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [customer], optional_inputs: [owner] }
      close: { kind: external, from: [OPEN], to: DONE }
"""


@pytest.mark.parametrize("by", ["backfill", "move"])
def test_a_reference_a_mapping_writes_holds_its_type_alike(tee, by):
    """A ticket's customer given to `owner`, a reference to an employee, by
    a backfill or by a move's attributes, refuses the publish, alike
    through both backends (ADR-0229 decision 5)."""
    load(tee, "desk", TICKETS)
    made(tee, "Employee", "hire", code="e1")
    customer = made(tee, "Customer", "join", code="c1")
    made(tee, "Ticket", "open", customer=customer)
    tee.found.clear()
    head = TICKETS[:TICKETS.index("  Ticket:\n")]
    case = TICKETS[TICKETS.index("  Ticket:\n"):].replace(
        "  Ticket:\n    description: A ticket.\n",
        "  Case:\n    description: A case.\n")
    text = {"backfill": TICKETS + "migration:\n  description: Each ticket's "
            "owner is its customer.\n  backfill:\n    Ticket: { owner: "
            "customer }\n",
            "move": head + case + "migration:\n  description: Tickets are "
            "cases.\n  moved_types:\n    Ticket: [ { to: Case, attributes: "
            "{ owner: customer } } ]\n"}[by]
    _c, codes = dry_run(tee, {"desk": text})
    want = {"backfill": "mapping_reference:Ticket.owner",
            "move": "mapping_reference:Case.owner"}[by]
    assert want in codes, codes
    alike(tee)

LEDGER = """module: ledger
categories: [live, closed]
enumerations:
  Tier: [BRONZE, GOLD]
types:
  Account:
    description: An account.
    tracking: record
    attributes:
      code: { type: string }
      tier: { type: Tier, optional: true }
      limit: { type: "decimal(5,2)", optional: true }
      seats: { type: int, optional: true }
      note: { type: string, optional: true }
      amount: { type: money(USD), optional: true }
      grace: { type: duration, optional: true }
    states:
      OPEN: { category: live }
      SHUT: { category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [code] }
      shut: { kind: external, from: [OPEN], to: SHUT }
"""


@pytest.mark.parametrize("by", ["backfill", "move"])
@pytest.mark.parametrize("attr,value,holds", [
    ("tier", '"GOLD"', False), ("tier", "Tier.GOLD", True),
    ("limit", "12345.678", False), ("limit", "123.455", True),
    ("seats", "1.5", False), ("seats", "3.0", True),
    ("note", "7", False), ("note", '"seven"', True),
    ("amount", "12.345", False), ("amount", "EUR 12.34", False),
    ("amount", "USD 12.34", True), ("grace", "3", False),
    ("grace", "2 days", True)])
def test_a_mapping_writes_only_what_its_attribute_holds_alike(
        tee, by, attr, value, holds):
    """A backfill's or a move's given value is fitted to its attribute as a
    request's is: a member of its own enumeration, a decimal at its scale,
    rounded half to even, within its digits, an integer only where whole,
    text only to text, an amount only in its currency, a duration only to a
    duration; one it cannot hold refuses the publish, and one it
    holds is installed fitted, alike through both backends (ADR-0205
    decision 1, ADR-0229 decision 3)."""
    load(tee, "ledger", LEDGER)
    account = made(tee, "Account", "open", code="a1")
    tee.found.clear()
    if by == "backfill":
        text = (LEDGER + "migration:\n  description: Every account takes "
                f"it.\n  backfill:\n    Account: {{ {attr}: '{value}' }}\n")
        fatal = f"mapping:backfill:Account.{attr}"
    else:
        text = (LEDGER.replace("  Account:\n    description: An account.\n",
                               "  Client:\n    description: A client.\n")
                + "migration:\n  description: Accounts are clients.\n"
                "  moved_types:\n    Account: [ { to: Client, attributes: "
                f"{{ {attr}: '{value}' }} }} ]\n")
        fatal = f"mapping:moved_types:Account.Client.{attr}"
    c = change(tee, "draft", source={"ledger": text},
               source_ref="git:ledger@2")["object_id"]
    report = tee.post("/v1/publish", {"actor": OP, "change": c,
                                      "dry_run": True})["report"]
    fatals = {f["code"] for f in report["findings"]
              if f["severity"] == "fatal"}
    assert (fatal in fatals) != holds, (fatal, report["findings"])
    if holds:
        approved(tee, c)
        tee.post("/v1/get", {"id": account})
    alike(tee)

CLIENTS = """module: clients
categories: [live, closed]
types:
  Ledger:
    description: A ledger.
    tracking: record
    attributes:
      code: { type: string }
    states:
      OPEN: { category: live }
      SHUT: { category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [code] }
      shut: { kind: external, from: [OPEN], to: SHUT }
"""


@pytest.mark.parametrize("before", ["had", "new"])
def test_a_move_of_another_modules_type_is_checked_against_it_alike(
        tee, before):
    """A version moving `Customer`, which the installed `shop` declares,
    from `clients`, a module the version before had or one new in it, is
    checked against `shop`: `name`, personal in `Customer`, carried into
    `Client.name`, which is not, refuses the publish alike through both
    backends (ADR-0229 decisions 6 and 7)."""
    files = [{"name": "shop.yaml", "text": SHOP_V1}]
    if before == "had":
        files.append({"name": "clients.yaml", "text": CLIENTS})
    assert tee.post("/sandbox/load", {"files": files})["loaded"]
    tee.post("/sandbox/reset", {})
    made(tee, "Customer", "join", name="Ana")
    tee.found.clear()
    client = (CLIENTS + "  Client:\n    description: A client.\n"
              "    tracking: record\n    attributes:\n"
              "      name: { type: string, optional: true }\n"
              "    states:\n      ACTIVE: { category: live }\n"
              "      GONE: { category: closed, final: true }\n"
              "    transitions:\n"
              "      join: { kind: initial, to: ACTIVE, optional_inputs: "
              "[name] }\n"
              "      leave: { kind: external, from: [ACTIVE], to: GONE }\n"
              "migration:\n  description: Customers are clients.\n"
              "  moved_types:\n    Customer: [ { to: Client } ]\n")
    shop = SHOP_V1[:SHOP_V1.index("  Customer:")] \
        + SHOP_V1[SHOP_V1.index("  Coupon:"):]
    c = change(tee, "draft", source={"shop": shop, "clients": client},
               source_ref="git:case@2")["object_id"]
    report = tee.post("/v1/publish", {"actor": OP, "change": c,
                                      "dry_run": True})["report"]
    carried = [f["message"] for f in report["findings"]
               if f["code"] == "check:names" and f["severity"] == "fatal"]
    assert any("carries name, personal in Customer, into Client.name, which "
               "is not" in m for m in carried), report["findings"]
    alike(tee)


GREETED = """module: shop
categories: [live, closed]
types:
  Customer:
    description: A customer, and the cards greeting them.
    tracking: record
    attributes:
      name: { type: string, optional: true }
      cards: { reference: "Card[]", opposite: customer }
    states:
      ACTIVE: { category: live }
      GONE: { category: closed, final: true }
    transitions:
      join: { kind: initial, to: ACTIVE, optional_inputs: [name] }
      leave: { kind: external, from: [ACTIVE], to: GONE }
      greet: { kind: internal, from: [ACTIVE], required_inputs: [name], effect: [ { create: { type: Card, transition: make, inputs: { customer: this, text: inputs.name } } } ] }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
  Card:
    description: A card naming its customer.
    tracking: record
    attributes:
      customer: { reference: Customer, opposite: cards }
      text: { type: string, optional: true, personal: true }
    states:
      SENT: { category: live }
      READ: { category: closed, final: true }
    transitions:
      make: { kind: initial, to: SENT, required_inputs: [customer, text], only_via: [Customer.greet] }
      read: { kind: external, from: [SENT], to: READ }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
"""


def test_an_erasure_follows_a_value_renamed_into_a_personal_attribute(tee):
    """`name`, not personal when a greeting passed it into a card, and renamed
    `alias`, personal, by the next version: an erasure of the customer
    follows the greeting's input into the card, as it follows one never
    renamed (`storage-schema.md` §9 step 12)."""
    load(tee, "shop", GREETED)
    ana = made(tee, "Customer", "join")
    took(tee, ana, "greet", name="Ana")
    card = tee.post("/v1/get", {"id": ana})["attributes"]["cards"][0]
    tee.found.clear()
    published(tee, GREETED.replace(
        "name: { type: string, optional: true }",
        "alias: { type: string, optional: true, personal: true }").replace(
        "optional_inputs: [name]", "optional_inputs: [alias]").replace(
        "required_inputs: [name]", "required_inputs: [alias]").replace(
        "text: inputs.name", "text: inputs.alias")
        + "migration:\n  description: The name is an alias.\n"
        "  renamed_attributes:\n    Customer: { name: alias }\n")
    took(tee, ana, "forget", reason="asked")
    assert tee.post("/v1/get", {"id": card})["attributes"].get("text") is None
    tee.post("/v1/history", {"id": card})
    tee.post("/v1/history", {"id": ana})
    alike(tee)


def test_a_rename_beside_a_backfill_writes_no_value_alike(tee):
    """`name`, written while not personal and renamed `alias`, personal,
    beside a backfill of `nick`, is kept by an erasure once a later version
    unmarks it: the migration they share writes no value of it."""
    v1 = SHOP_V1.replace(
        "name: { type: string, optional: true, personal: true }",
        "name: { type: string, optional: true }")
    renamed = SHOP_V1.replace(
        "name: { type: string, optional: true, personal: true }",
        ALIAS.strip()).replace(
        "optional_inputs: [name, nick, tier, size]",
        "optional_inputs: [alias, nick, tier, size]")
    load(tee, "shop", v1)
    ana = made(tee, "Customer", "join", name="Ana")
    tee.found.clear()
    published(tee, renamed + "migration:\n  description: The name is an "
              "alias.\n  renamed_attributes:\n    Customer: { name: alias }\n"
              "  backfill:\n    Customer: { nick: '\"n\"' }\n")
    published(tee, without_alias(renamed, "unmarked"), "git:shop@3")
    took(tee, ana, "forget", reason="asked")
    assert tee.post("/v1/get", {"id": ana})["attributes"]["alias"] == "Ana"
    tee.post("/v1/history", {"id": ana})
    alike(tee)


ASSETS = """module: assets
categories: [live, closed]
types:
  Asset:
    description: An asset.
    abstract: true
    tracking: record
    attributes:
      tag: { type: string, optional: true }
""" + "".join(f"""  {t}:
    description: A {t.lower()}.
    extends: Asset
    states:
      {st}: {{ category: live }}
      GONE: {{ category: closed, final: true }}
    transitions:
      receive: {{ kind: initial, to: {st}, optional_inputs: [tag] }}
      dispose: {{ kind: external, from: [{st}], to: GONE }}
      forget: {{ kind: erasure, inputs: {{ reason: {{ type: string }} }} }}
""" for t, st in (("Laptop", "IN_USE"), ("Server", "RACKED")))


def relabelled(personal: bool = False) -> str:
    """`ASSETS` with the base's `tag` renamed `label` by a rename keyed by
    the base, `personal` marking the label."""
    return ASSETS.replace("      tag: { type: string, optional: true }", "      label: { type: string, optional: true"
                          + (", personal: true" if personal else "") + " }").replace("[tag]", "[label]") + (
        "migration:\n  description: A tag is a label.\n  renamed_attributes:\n    Asset: { tag: label }\n")


def test_a_rename_keyed_by_an_abstract_base_reaches_its_family_alike(tee):
    """`tag`, declared on the abstract `Asset`, renamed `label` by a rename
    keyed by the base: each kind's value is carried under the new name, and
    no kind's attribute is noticed as dropped, alike through both backends
    (`publish-and-import.md` §1 step 5, ADR-0147)."""
    load(tee, "assets", ASSETS)
    laptop = made(tee, "Laptop", "receive", tag="L-1")
    server = made(tee, "Server", "receive", tag="S-1")
    tee.found.clear()
    c, codes = dry_run(tee, {"assets": relabelled()})
    assert not any(code.startswith("possible_rename:") for code in codes), codes
    approved(tee, c)
    for oid, want in ((laptop, "L-1"), (server, "S-1")):
        attributes = tee.post("/v1/get", {"id": oid})["attributes"]
        assert (attributes.get("label"), attributes.get("tag")) == (want, None), attributes
    alike(tee)


@pytest.mark.parametrize("renames, want", [
    ("    Laptop: { tag: label }\n    Server: { tag: label }\n", []),
    ("    Laptop: { tag: label }\n", ["possible_rename:Server.tag"]),
    (None, ["possible_rename:Laptop.tag", "possible_rename:Server.tag"]),
])
def test_a_possible_rename_is_noticed_on_each_kind_and_not_on_its_abstract_base_alike(tee, renames, want):
    """`tag`, declared on the abstract `Asset`, dropped where `label` is
    added: a possible rename is noticed on each kind whose value no rename
    carries, never on the base, which holds no objects, as the checker
    notices it, alike through both backends."""
    load(tee, "assets", ASSETS)
    made(tee, "Laptop", "receive", tag="L-1")
    tee.found.clear()
    source = relabelled().split("migration:")[0]
    if renames is not None:
        source += "migration:\n  description: A tag is a label.\n  renamed_attributes:\n" + renames
    _c, codes = dry_run(tee, {"assets": source})
    assert sorted(c for c in codes if c.startswith("possible_rename:")) == want, codes
    alike(tee)


@pytest.mark.parametrize("keyed", ["by the type", "by its base"])
def test_a_value_renamed_into_a_newly_personal_attribute_is_redacted_alike(tee, keyed):
    """An object erased while an attribute was not personal, then a version
    renaming it into one it marks personal: the publish redacts the value it
    carried, as it redacts one never renamed, alike through both backends
    (`publish-and-import.md` §1 step 5, D527)."""
    if keyed == "by the type":
        load(tee, "shop", SHOP_V1.replace("name: { type: string, optional: true, personal: true }",
                                          "name: { type: string, optional: true }"))
        oid, new = made(tee, "Customer", "join", name="Ana"), "alias"
        later = {"shop": SHOP_V1.replace("name: { type: string, optional: true, personal: true }", ALIAS.strip())
                 .replace("optional_inputs: [name, nick, tier, size]", "optional_inputs: [alias, nick, tier, size]")
                 + "migration:\n  description: The name is an alias.\n  renamed_attributes:\n    Customer: { name: alias }\n"}
    else:
        load(tee, "assets", ASSETS)
        oid, new = made(tee, "Laptop", "receive", tag="L-1"), "label"
        later = {"assets": relabelled(personal=True)}
    took(tee, oid, "forget", reason="asked")
    tee.found.clear()
    c = change(tee, "draft", source=later, source_ref="git:case@2")["object_id"]
    approved(tee, c)
    assert tee.post("/v1/get", {"id": oid})["attributes"].get(new) is None
    history = tee.post("/v1/history", {"id": oid})
    assert history["events"][-1]["transition"] == "redact", history
    alike(tee)


@pytest.mark.parametrize("erased_first", [False, True])
def test_a_tier_newly_personal_is_cleared_erased_before_or_after(tee,
                                                                 erased_first):
    """A version marking `tier` personal: an erasure after it clears the
    interval written before it, personal now; and an erasure before it is
    completed by the publish's redaction, which clears the interval as the
    erasure would have (`publish-and-import.md` §1 step 5, D527)."""
    load(tee, "shop", SHOP_V1.replace(FORGET, FORGET + TIERS, 1))
    ana = made(tee, "Customer", "join", tier="GOLD")
    tee.found.clear()
    if erased_first:
        took(tee, ana, "forget", reason="asked")
    published(tee, personal_tier(SHOP_V1))
    if not erased_first:
        took(tee, ana, "forget", reason="asked")
    assert observed(tee) == [(None, 1 if erased_first else 2)]
    assert tee.post("/v1/get", {"id": ana})["attributes"].get("tier") is None
    tee.post("/v1/history", {"id": ana})
    alike(tee)



def test_a_declaration_names_its_version_and_where_it_came_from(tee):
    """`declaration` returns the version read, its source reference and
    digest, an earlier version's when named, and refuses a version the store
    never held (`library-api.md` §6, ADR-0135)."""
    ids = fleet(tee)
    tee.found.clear()
    first = tee.post("/v1/declaration", {"type": "Robot"})
    assert (first["version"], first["source_ref"]) == (1, "sandbox:load")
    assert first["source_digest"].startswith("sha256:")
    c = change(tee, "draft", source={"fleet": fleet_v2(True, True, True)},
               source_ref="git:fleet@2")["object_id"]
    approved(tee, c)
    second = tee.post("/v1/declaration", {"type": "Robot"})
    assert (second["version"], second["source_ref"]) == (2, "git:fleet@2")
    assert second["source_digest"] == tee.post(
        "/v1/get", {"id": c})["attributes"]["source_digest"]
    assert "site" in second["attributes"]
    earlier = tee.post("/v1/declaration", {"type": "Robot", "version": 1})
    assert earlier["version"] == 1 and "site" not in earlier["attributes"]
    assert earlier["source_digest"] == first["source_digest"]
    # refused alike: a version never held, version 0, which holds no type of
    # the fleet, and a version that is not a number
    for refused in ({"version": 9}, {"version": 0}, {"version": "one"}):
        with pytest.raises(Failed):
            tee.post("/v1/declaration", {"type": "Robot", **refused})
    del ids
    alike(tee)


def test_a_declaration_marks_each_dimension_naming_an_actor(tee):
    """Every metric dimension of a job whose value names an actor, the
    engineer, an object of `User`, which marks an actor identity: its own
    metrics' and the standard assignment metrics' over its assignee, and
    none of the rest (`library-api.md` §6, D451)."""
    loaded(tee, "service.yaml")
    tee.found.clear()
    job = tee.post("/v1/declaration", {"type": "ServiceJob"})
    assert job["person_dimensions"] == [
        "ServiceJob.cycle_time_by_assignee.engineer.assignee",
        "ServiceJob.inspection_pass_rate.engineer",
        "ServiceJob.open_work.engineer.assignee",
        "ServiceJob.time_in_state_by_holder.engineer.assignee",
        "ServiceJob.time_with_assignee.engineer.assignee",
        "ServiceJob.time_working.engineer",
    ]
    assert tee.post("/v1/declaration", {"type": "User"})[
        "person_dimensions"] == []
    alike(tee)


DESK = """module: desk
categories: [live, closed]
types:
  Agent:
    description: A person who works tickets.
    tracking: record
    attributes:
      login: { type: identity, actor_kind: human }
    states:
      ACTIVE: { category: live }
      LEFT: { category: closed, final: true }
    transitions:
      join: { kind: initial, to: ACTIVE, required_inputs: [login] }
      leave: { kind: external, from: [ACTIVE], to: LEFT }
  Queue:
    description: A queue tickets are raised in.
    tracking: record
    attributes:
      name: { type: string }
    states:
      OPEN: { category: live }
      SHUT: { category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [name] }
      shut: { kind: external, from: [OPEN], to: SHUT }
  Ticket:
    description: A ticket raised in a queue, owned by an agent.
    tracking: record
    attributes:
      queue: { reference: Queue }
      owner: { reference: Agent, optional: true, assignee: true }
    states:
      NEW: { category: live }
      DONE: { category: closed, final: true }
    transitions:
      raise: { kind: initial, to: NEW, required_inputs: [queue], optional_inputs: [owner] }
      resolve: { kind: external, from: [NEW], to: DONE }
    metrics:
      by_actor: { description: Requests by who made them., source: transitions, item: t, dimensions: { actor: t.actor_id }, expression: count() }
      by_queue: { description: Tickets by queue., source: objects, item: o, dimensions: { queue: o.queue }, expression: count() }
"""


def test_an_actors_id_is_marked_and_another_object_is_not(tee):
    """An actor's id, `t.actor_id`, names an actor, and a reference to an
    object of a type marking no actor identity, a queue, does not
    (`library-api.md` §6, D451)."""
    load(tee, "desk", DESK)
    tee.found.clear()
    assert tee.post("/v1/declaration", {"type": "Ticket"})[
        "person_dimensions"] == [
        "Ticket.by_actor.actor",
        "Ticket.cycle_time_by_assignee.owner.assignee",
        "Ticket.open_work.owner.assignee",
        "Ticket.time_in_state_by_holder.owner.assignee",
        "Ticket.time_with_assignee.owner.assignee",
    ]
    alike(tee)



def test_a_reports_marks_are_the_versions_declarations(tee):
    """A dry run names every declared type's dimensions that name an actor
    in the version under publish, and they are the marks `declaration`
    gives each type once that version is installed (`publish-and-import.md`
    §2, `library-api.md` §6, ADR-0114)."""
    loaded(tee, "service.yaml")
    tee.found.clear()
    v2 = (EXAMPLES / "service-v2.yaml").read_text()
    people = (EXAMPLES / "people.yaml").read_text()
    c = change(tee, "draft", source={"people": people, "service": v2},
               source_ref="git:service@2")["object_id"]
    report = tee.post("/v1/publish", {"actor": OP, "change": c,
                                      "dry_run": True})["report"]
    assert "person_dimensions" not in report["not_computed"]
    assert "ServiceJob.cycle_time_by_assignee.engineer.assignee" in \
        report["person_dimensions"]
    approved(tee, c)
    declared = sorted(d for tn in ("User", "Agent", "Service",
                                   "InspectionCheck", "ServiceJob")
                      for d in tee.post("/v1/declaration", {"type": tn})[
                          "person_dimensions"])
    assert report["person_dimensions"] == declared
    alike(tee)


# people.yaml's actor types and their transitions, the creation first, each
# taken by a person or a service (`taken_by: [human, service]`)
PEOPLE_TRANSITIONS = {"User": ["add", "rename", "leave"],
                      "Agent": ["issue", "revoke"],
                      "Service": ["register", "retire"]}


def test_a_report_states_each_invariants_form(tee):
    """A dry run names the form of each invariant a type of the version
    under publish declares, as the checks classify it, alike through both
    backends (`publish-and-import.md` §2, `declaration-syntax.md` §3.4,
    ADR-0055)."""
    loaded(tee, "service.yaml")
    tee.found.clear()
    v2 = (EXAMPLES / "service-v2.yaml").read_text()
    people = (EXAMPLES / "people.yaml").read_text()
    c = change(tee, "draft", source={"people": people, "service": v2},
               source_ref="git:service@2")["object_id"]
    report = tee.post("/v1/publish", {"actor": OP, "change": c,
                                      "dry_run": True})["report"]
    # people's actor types are taken by a person or a service, each of their
    # transitions generating an invariant of who took it (ADR-0176)
    taken = {f"{t}.{x}_taken_by": "local" for t, xs in PEOPLE_TRANSITIONS.items()
             for x in xs}
    assert report["invariant_forms"] == {
        "ServiceJob.photo_when_done": "local", **taken}
    alike(tee)


def test_a_proposal_of_what_is_not_proposable_is_refused_alike(tee):
    """Filing a proposal of a transition not marked proposable is refused
    not_proposable through both backends, its remedy to send it as a
    request instead (ADR-0173 decision 3, D553). A proposal of a
    transition the type does not have is unknown_transition."""
    loaded(tee, "service.yaml")
    tee.found.clear()
    ana = tee.post("/v1/request", {"transition": "add", "actor": OP,
                                   "type": "User",
                                   "inputs": {"login": "ana", "name": "Ana"}})
    job = tee.post("/v1/request", {"transition": "open",
                                   "actor": {"id": ana["object_id"]},
                                   "type": "ServiceJob",
                                   "inputs": {"engineer": ana["object_id"]}})
    v = tee.post("/v1/request", {"transition": "start",
                                 "actor": {"id": ana["object_id"]},
                                 "object_id": job["object_id"],
                                 "propose": True})
    assert (v["kind"], v["remedy"]) == ("not_proposable",
                                        "self_serviceable"), v
    unknown = tee.post("/v1/request", {"transition": "fly",
                                       "actor": {"id": ana["object_id"]},
                                       "object_id": job["object_id"],
                                       "propose": True})
    assert unknown["kind"] == "unknown_transition", unknown
    alike(tee)


def test_a_request_naming_no_type_is_answered_unknown_type_alike(tee):
    """A request naming no type of the installed version is answered unknown_type, as the reads are, its remedy to
    correct the request where a version is installed, through both backends alike (E3, ADR-0210 decision 6)."""
    loaded(tee, "service.yaml")
    tee.found.clear()
    v = tee.post("/v1/request", {"transition": "open", "actor": OP, "type": "Invoice"})
    assert (v["kind"], v.get("type"), v["remedy"]) == ("unknown_type", "Invoice", "self_serviceable"), v
    alike(tee)


def test_an_invalid_input_says_why_alike(tee):
    """A refused input says why, each from a closed set, through both
    backends alike (ADR-0173 decision 9): another JSON kind, a value not in
    its notation, an amount in another currency, more places than its
    scale, more digits than the store holds (D554), a reference naming
    nothing (D560), an input not taken, and inputs left out."""
    loaded(tee, "reimbursement.yaml")
    tee.found.clear()
    emp = tee.post("/v1/request", {"type": "Employee", "transition": "onboard",
                                   "actor": OP, "inputs": {"user_id": "alice"}})
    cat = tee.post("/v1/request", {"type": "ExpenseCategory",
                                   "transition": "define", "actor": OP,
                                   "inputs": {"name": "Travel",
                                              "policy_amount": "USD 500.00"}})
    claim = tee.post("/v1/request", {"type": "Claim", "transition": "draft",
                                     "actor": OP,
                                     "inputs": {"claimant": emp["object_id"],
                                                "title": "Taxis"}})
    line = {"amount": "USD 20.00", "category": cat["object_id"],
            "expense_date": "2025-12-30", "receipt": TAXI}

    def why(**change):
        given = {k: v for k, v in {**line, **change}.items() if v is not None}
        v = tee.post("/v1/request", {"object_id": claim["object_id"],
                                     "transition": "add_line", "actor": OP,
                                     "inputs": given})
        assert v["kind"] == "invalid_input", v
        return v["reasons"]

    assert why(amount=1500) == {"amount": "wrong_type"}
    assert why(amount="1500.00") == {"amount": "malformed"}
    assert why(amount="SGD 20.00") == {"amount": "wrong_currency"}
    assert why(amount="USD 1.234") == {"amount": "malformed"}
    # nothing around an amount, as a date is read (fourth production review)
    for spaced in ("USD  20.00", "USD 20.00 ", " USD 20.00"):
        assert why(amount=spaced) == {"amount": "malformed"}, spaced
    assert why(amount="USD 99999999999999999999.00") == {
        "amount": "out_of_range"}
    assert why(expense_date="2025-02-30") == {"expense_date": "malformed"}
    assert why(category="alice") == {"category": "no_such_object"}
    assert why(colour="red") == {"colour": "unknown_input"}
    assert why(amount=None, receipt=None) == {"amount": "missing",
                                              "receipt": "missing"}
    big = tee.post("/v1/request", {"type": "ExpenseCategory",
                                   "transition": "define", "actor": OP,
                                   "inputs": {"name": "x", "policy_amount":
                                              "USD 99999999999999999999.00"}})
    assert big["reasons"] == {"policy_amount": "out_of_range"}, big
    alike(tee)


def test_a_fault_names_a_key_and_an_absent_object_reads_null_alike(tee):
    """A key an operation does not take is a fault, as is an operation that
    does not exist, and a read of an object that does not exist answers
    null, through both backends alike (ADR-0173 decision 12, D555)."""
    loaded(tee, "reimbursement.yaml")
    tee.found.clear()
    for path, body, said in (
            ("/v1/get", {"id": "claim-1", "folow": True},
             "takes no key folow"),
            ("/v1/request", {"actor": OP, "type": "Claim",
                             "transition": "draft", "inputz": {}},
             "takes no key inputz"),
            ("/v1/nope", {}, "no operation /v1/nope"),
            # an argument left out is a fault, never an absent object (D570)
            ("/v1/get", {}, "get names an object's id"),
            ("/v1/history", {}, "history names an object's id")):
        with pytest.raises(Exception) as e:
            tee.post(path, body)
        assert said in str(e.value), e.value
    for path, body in (("/v1/get", {"id": "claim-999"}),
                       ("/v1/history", {"id": "claim-999"}),
                       ("/v1/availability", {"actor": OP, "id": "claim-999"})):
        assert tee.post(path, body) is None, path
    alike(tee)


def test_a_set_reference_is_read_by_its_members_alike(tee):
    """get answers a set reference by its members' ids, an end the other
    side stores as a reader reads it, and an empty list where there are
    none, never null, through both backends alike (flow-format.md §4.3,
    D552)."""
    loaded(tee, "reimbursement.yaml")
    tee.found.clear()
    emp = tee.post("/v1/request", {"type": "Employee", "transition": "onboard",
                                   "actor": OP, "inputs": {"user_id": "alice"}})
    cat = tee.post("/v1/request", {"type": "ExpenseCategory",
                                   "transition": "define", "actor": OP,
                                   "inputs": {"name": "Travel",
                                              "policy_amount": "USD 500.00"}})
    claim = tee.post("/v1/request", {"type": "Claim", "transition": "draft",
                                     "actor": OP,
                                     "inputs": {"claimant": emp["object_id"],
                                                "title": "Taxis"}})["object_id"]
    assert tee.post("/v1/get", {"id": claim})["attributes"]["lines"] == []
    tee.post("/v1/request", {"object_id": claim, "transition": "add_line",
                             "actor": OP,
                             "inputs": {"amount": "USD 20.00",
                                        "category": cat["object_id"],
                                        "expense_date": "2025-12-30",
                                        "receipt": TAXI}})
    lines = tee.post("/v1/get", {"id": claim})["attributes"]["lines"]
    assert len(lines) == 1 and lines[0].startswith("claimline-"), lines
    alike(tee)


def test_an_offer_says_it_depends_on_who_takes_it_alike(tee):
    """An offer of a transition that writes who takes it into what an
    invariant reads says so, since availability runs no effects and so no
    invariants, through both backends alike (ADR-0173 decision 1): a line's
    confirm_nature writes the actor's kind that confirmed_by_a_person reads,
    suggest_nature the kind its taken_by: [agent] records (ADR-0189), and
    amend the kind its type's taken_by: [human, service] records, since the
    sample closes a claim's and a line's transitions to the agent; an
    order's transitions, on a type naming no taken_by and writing nothing of
    the actor, depend on no one."""
    loaded(tee, "reimbursement.yaml")
    tee.found.clear()
    emp = tee.post("/v1/request", {"type": "Employee", "transition": "onboard",
                                   "actor": OP, "inputs": {"user_id": "alice"}})
    cat = tee.post("/v1/request", {"type": "ExpenseCategory",
                                   "transition": "define", "actor": OP,
                                   "inputs": {"name": "Travel",
                                              "policy_amount": "USD 500.00"}})
    claim = tee.post("/v1/request", {"type": "Claim", "transition": "draft",
                                     "actor": OP,
                                     "inputs": {"claimant": emp["object_id"],
                                                "title": "Taxis"}})["object_id"]
    added = tee.post("/v1/request", {"object_id": claim,
                                     "transition": "add_line", "actor": OP,
                                     "inputs": {"amount": "USD 20.00",
                                                "category": cat["object_id"],
                                                "expense_date": "2025-12-30",
                                                "receipt": TAXI}})
    line = tee.post("/v1/get", {"id": claim})["attributes"]["lines"][0]
    assert added["kind"] == "satisfied", added
    offers = {o["transition"]: o for o in tee.post(
        "/v1/availability", {"actor": OP, "id": line}) if not o["creates"]}
    assert offers["confirm_nature"]["actor_dependent"] is True
    assert offers["suggest_nature"]["actor_dependent"] is True
    assert offers["amend"]["actor_dependent"] is True
    alike(tee)
    load(tee, "shop", CASCADE_SHOP)
    order = made(tee, "Order", "open")
    offers = {o["transition"]: o for o in tee.post(
        "/v1/availability", {"actor": OP, "id": order}) if not o["creates"]}
    assert offers["add_line"]["actor_dependent"] is False
    alike(tee)


# a person decides a request, which the agent may only propose to approve
TAKEN = """module: taken
categories: [live, closed]

types:
  User:
    description: A person who may act.
    tracking: record
    attributes:
      login: { type: identity, actor_kind: human, unique: true }
    states:
      ACTIVE: { description: Working., category: live }
      LEFT:   { description: Gone., category: closed, final: true }
    transitions:
      add:   { kind: initial, to: ACTIVE, required_inputs: [login] }
      leave: { kind: external, from: ACTIVE, to: LEFT }

  Agent:
    description: An agent that drafts and proposes.
    tracking: record
    attributes:
      key: { type: identity, actor_kind: agent, unique: true }
    states:
      ACTIVE:  { description: Working., category: live }
      RETIRED: { description: Retired., category: closed, final: true }
    transitions:
      issue:  { kind: initial, to: ACTIVE, required_inputs: [key] }
      retire: { kind: external, from: ACTIVE, to: RETIRED }

  Request:
    description: A request a person decides.
    tracking: record
    attributes:
      title: { type: string }
    states:
      OPEN:     { description: Waiting., category: live }
      APPROVED: { description: Approved., category: closed, final: true }
      REJECTED: { description: Rejected., category: closed, final: true }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [title] }
      retitle: { kind: internal, from: OPEN, required_inputs: [title] }
      approve: { kind: external, from: OPEN, to: APPROVED, taken_by: [human], proposable: true }
      reject:  { kind: external, from: OPEN, to: REJECTED, taken_by: [human, service] }
"""


def test_an_offer_is_decided_for_who_asks_alike(tee):
    """An offer that may be refused for who takes it, takes no input and asks
    no evaluator is simulated for who asks, so the agent is offered no
    approval it would be refused, and a person is (ADR-0176 decision 2);
    one awaiting inputs is left to them, marked, through both backends."""
    tee.found.clear()
    assert tee.post("/sandbox/load",
                    {"files": [{"name": "taken.yaml", "text": TAKEN}]})["loaded"]
    ana = tee.post("/v1/request", {"type": "User", "transition": "add",
                                   "actor": OP, "inputs": {"login": "ana"}})
    scout = tee.post("/v1/request", {"type": "Agent", "transition": "issue",
                                     "actor": OP, "inputs": {"key": "scout"}})
    req = tee.post("/v1/request", {"type": "Request", "transition": "open",
                                   "actor": OP,
                                   "inputs": {"title": "Laptop"}})["object_id"]

    def offers(actor: str) -> dict:
        return {o["transition"]: o for o in tee.post(
            "/v1/availability", {"actor": {"id": actor}, "id": req})
            if not o["creates"]}

    agent, person = offers(scout["object_id"]), offers(ana["object_id"])
    alike(tee)
    for xn in ("approve", "reject"):
        assert agent[xn]["availability"] == "unavailable", agent[xn]
        assert agent[xn]["verdict"]["kind"] == "invariant_violated"
        assert agent[xn]["verdict"]["failures"][0]["invariant"] == f"{xn}_taken_by"
        assert agent[xn]["verdict"]["remedy"] == "delegable"
        assert person[xn]["availability"] == "available", person[xn]
        assert agent[xn]["actor_dependent"] and person[xn]["actor_dependent"]
    # the agent's request is refused for who takes it, and told whether the
    # transition takes a proposal, which approve does and reject does not
    # (D582)
    for xn, proposable in (("approve", True), ("reject", False)):
        v = tee.post("/v1/request", {"object_id": req, "transition": xn,
                                     "actor": {"id": scout["object_id"]}})
        assert (v["kind"], v["remedy"], v["proposable"]) == (
            "invariant_violated", "delegable", proposable), v
    # awaiting its title, a retitle is anyone's, and nothing was written
    assert agent["retitle"]["availability"] == "available_with_input"
    assert tee.post("/v1/get", {"id": req})["state"] == "OPEN"
    assert tee.post("/v1/history", {"id": req})["events"][-1]["transition"] == "open"
    alike(tee)
    # retired in the store, the agent is refused every offer and request,
    # as a person who left is (ADR-0182 decision 6)
    for gone, xn in ((scout, "retire"), (ana, "leave")):
        assert tee.post("/v1/request", {"object_id": gone["object_id"],
                                        "transition": xn, "actor": OP}
                        )["kind"] == "satisfied"
        offered = offers(gone["object_id"])
        assert {(o["verdict"] or {}).get("clause") for o in offered.values()} \
            == {"actor_active"}, offered
        v = tee.post("/v1/request", {"object_id": req, "transition": "retitle",
                                     "actor": {"id": gone["object_id"]},
                                     "inputs": {"title": "Desk"}})
        assert (v["kind"], v["clause"], v["remedy"]) == (
            "unsatisfied", "actor_active", "dependent"), v
    alike(tee)


# a refusal's clause, unknown or false, what it names and whether it takes a
# proposal (library-api.md §4)
TOLD = """module: told
categories: [live, closed]

types:
  Team:
    description: A team, its lead and its tasks.
    tracking: record
    attributes:
      name:  { type: string, unique: true }
      lead:  { reference: Person, optional: true }
      tasks: { reference: "Task[]", opposite: team }
    states:
      ACTIVE: { description: Working., category: live }
      GONE:   { description: Disbanded., category: closed, final: true }
    conditions:
      no_open_tasks:
        description: None of its tasks is open.
        expression: none(t in tasks where t.state == Task.OPEN)
        remedy: dependent
      led_by_a_senior:
        description: Its lead is senior.
        expression: lead.seniority >= 3
        remedy: dependent
    transitions:
      form:   { kind: initial, to: ACTIVE, required_inputs: [name], optional_inputs: [lead] }
      disband: { kind: external, from: ACTIVE, to: GONE, guards: { no_open_tasks: deny } }
      promote: { kind: internal, from: ACTIVE, guards: { led_by_a_senior: deny } }
      retire:
        kind: internal
        from: ACTIVE
        only_via: [Task.close_team]
        guards: { no_open_tasks: deny }

  Person:
    description: A person who may lead a team.
    tracking: record
    attributes:
      login:     { type: identity, actor_kind: human, unique: true }
      seniority: { type: int, optional: true }
    states:
      ACTIVE: { description: Working., category: live }
      LEFT:   { description: Gone., category: closed, final: true }
    transitions:
      join:  { kind: initial, to: ACTIVE, required_inputs: [login], optional_inputs: [seniority] }
      leave: { kind: external, from: ACTIVE, to: LEFT }

  Task:
    description: A task of a team.
    tracking: record
    attributes:
      title: { type: string }
      team:  { reference: Team, opposite: tasks }
    states:
      OPEN: { description: Open., category: live }
      DONE: { description: Done., category: closed, final: true }
    conditions:
      team_active:
        description: Its team is active.
        expression: team.state == Team.ACTIVE
        remedy: dependent
      team_led:
        description: Its team has a lead.
        expression: team.lead is not null
        remedy: dependent
      lead_senior:
        description: Its team's lead is senior.
        expression: team.lead.seniority >= 3
        remedy: dependent
    transitions:
      open:  { kind: initial, to: OPEN, required_inputs: [title, team] }
      finish:
        kind: external
        from: OPEN
        to: DONE
        proposable: true
        guards: { team_active: deny, team_led: warn }
      escalate: { kind: internal, from: OPEN, guards: { lead_senior: deny } }
      close_team:
        kind: internal
        from: OPEN
        effect:
          - call: { target: team, transition: retire, inputs: {} }
"""


def test_a_refusal_tells_what_it_names_alike(tee):
    """A refusal tells, beside its clause and remedy, whether the clause was
    unknown rather than false, the objects its remedy points at, and
    whether the transition would take a proposal; a flag names its objects;
    an invariant violation names the objects in conflict; and a refused
    call's verdict comes whole, through both backends alike (DESIGN.md
    §5.5, library-api.md §4)."""
    tee.found.clear()
    assert tee.post("/sandbox/load",
                    {"files": [{"name": "told.yaml", "text": TOLD}]})["loaded"]

    def made(tn: str, xn: str, **inputs) -> str:
        v = tee.post("/v1/request", {"type": tn, "transition": xn,
                                     "actor": OP, "inputs": inputs})
        assert v["kind"] == "satisfied", v
        return v["object_id"]

    def asked(oid: str, xn: str) -> dict:
        return tee.post("/v1/request", {"object_id": oid, "transition": xn,
                                        "actor": OP})

    made("Person", "join", login="ana", seniority=5)
    bo = made("Person", "join", login="bo")
    ops = made("Team", "form", name="ops", lead=bo)
    dev = made("Team", "form", name="dev")
    qa = made("Team", "form", name="qa")
    t1 = made("Task", "open", title="deploy", team=ops)
    t2 = made("Task", "open", title="review", team=dev)
    assert asked(qa, "disband")["kind"] == "satisfied"
    t3 = made("Task", "open", title="audit", team=qa)
    # a dependent guard names what it read through, false
    v = asked(t3, "finish")
    assert (v["kind"], v["clause"], v["remedy"]) == (
        "unsatisfied", "team_active", "dependent"), v
    assert (v["unknown"], v["objects"], v["proposable"]) == (
        False, [qa], True), v
    # an aggregate names the elements its where selects
    v = asked(ops, "disband")
    assert (v["clause"], v["objects"], v["proposable"]) == (
        "no_open_tasks", [t1], False), v
    # a clause reading an absent value is unknown, naming what it read
    v = asked(ops, "promote")
    assert (v["clause"], v["unknown"], v["objects"]) == (
        "led_by_a_senior", True, [bo]), v
    # a path names each object it passes through: the team and its lead
    v = asked(t1, "escalate")
    assert (v["clause"], v["unknown"], v["objects"]) == (
        "lead_senior", True, [bo, ops]), v
    # a flag names its objects, false
    v = asked(t2, "finish")
    assert v["kind"] == "satisfied", v
    assert v["flags"] == [{"clause": "team_led", "remedy": "dependent",
                           "unknown": False, "objects": [dev]}], v
    # an invariant violation names the objects in conflict, each failure's
    # but the object it fails on: the team holding the name; the team the
    # refused request was creating is named by no id, since it does not
    # exist and the next team takes its id (D581)
    v = tee.post("/v1/request", {"type": "Team", "transition": "form",
                                 "actor": OP, "inputs": {"name": "ops"}})
    assert v["kind"] == "invariant_violated", v
    assert [f["invariant"] for f in v["failures"]] == ["name_unique"] * 2, v
    assert [f["object_id"] for f in v["failures"]] == [ops, None], v
    assert v["objects"] == [ops] and v["proposable"] is False, v
    later = tee.post("/v1/request", {"type": "Team", "transition": "form",
                                     "actor": OP, "inputs": {"name": "qa2"}})
    assert later["kind"] == "satisfied", later
    # a refused call's verdict comes whole, taking no proposal
    v = asked(t1, "close_team")
    assert v["kind"] == "call_refused", v
    called = v["verdict"]
    assert (called["clause"], called["objects"], called["unknown"],
            called["proposable"]) == ("Team.no_open_tasks", [t1], False,
                                      False), v
    # an offer's refusal tells as much
    offers = {o["transition"]: o for o in tee.post(
        "/v1/availability", {"actor": OP, "id": ops}) if not o["creates"]}
    assert offers["disband"]["verdict"]["objects"] == [t1], offers["disband"]
    alike(tee)


def test_an_actor_is_named_by_identity_or_id_alike(tee):
    """A request names its actor by the object's id or by the actor
    identity it holds, the id resolved first, through both backends alike
    (ADR-0173 decision 13, D560)."""
    loaded(tee, "reimbursement.yaml")
    tee.found.clear()
    emp = tee.post("/v1/request", {"type": "Employee", "transition": "onboard",
                                   "actor": OP, "inputs": {"user_id": "alice@corp"}})
    for who in ("alice@corp", emp["object_id"]):
        v = tee.post("/v1/request", {"type": "Claim", "transition": "draft",
                                     "actor": {"id": who},
                                     "inputs": {"claimant": emp["object_id"],
                                                "title": "Taxis"}})
        assert v["kind"] == "satisfied", (who, v)
    nobody = tee.post("/v1/request", {"type": "Claim", "transition": "draft",
                                      "actor": {"id": "bob@corp"},
                                      "inputs": {"claimant": emp["object_id"],
                                                 "title": "Taxis"}})
    assert (nobody["kind"], nobody.get("clause")) == ("unsatisfied",
                                                      "actor_known"), nobody
    alike(tee)


def test_a_derived_amount_summed_over_nothing_is_its_currencys_zero(tee):
    """A claim with no lines has a total summed over nothing, which is the
    zero of the amount its lines would sum, at the currency's minor unit,
    alike through both backends (`declaration-syntax.md` §8.3)."""
    loaded(tee, "reimbursement.yaml")
    tee.found.clear()
    alice = tee.post("/v1/request", {
        "type": "Employee", "transition": "onboard", "actor": OP,
        "inputs": {"user_id": "alice"}})["object_id"]
    claim = tee.post("/v1/request", {
        "type": "Claim", "transition": "draft", "actor": OP,
        "inputs": {"claimant": alice, "title": "Taxis in May"}})["object_id"]
    got = tee.post("/v1/get", {"id": claim})
    assert got["attributes"]["total"] == "USD 0.00"
    alike(tee)


TALLY = """module: tally
categories: [live, closed]
types:
  Batch:
    description: A batch of weighed lots.
    tracking: record
    attributes:
      lots: { reference: "Lot[]", opposite: batch, aggregation: composite, survives: true }
    states:
      OPEN: { category: live }
      DONE: { category: closed, final: true }
    derived_attributes:
      weight: { description: The lots' weight together., expression: "sum(l in lots: l.kg)" }
    transitions:
      open:   { kind: initial, to: OPEN }
      add:    { kind: internal, from: [OPEN], inputs: { kg: { type: "decimal(8,2)" } }, effect: [ { create: { type: Lot, transition: weigh, inputs: { batch: this, kg: inputs.kg } } } ] }
      finish: { kind: external, from: [OPEN], to: DONE }
  Lot:
    description: A lot of a batch, weighed.
    tracking: record
    attributes:
      batch: { reference: Batch, opposite: lots }
      kg:    { type: "decimal(8,2)" }
    states:
      IN:  { category: live }
      OUT: { category: closed, final: true }
    transitions:
      weigh: { kind: initial, to: IN, required_inputs: [batch, kg], only_via: [Batch.add] }
      drop:  { kind: external, from: [IN], to: OUT }
"""


def test_a_derived_decimal_summed_over_nothing_is_zero_at_its_scale(tee):
    """A batch with no lots weighs a sum over nothing, which is the decimal
    zero at the scale its lots' weights have, alike through both backends
    (`declaration-syntax.md` §8.3)."""
    load(tee, "tally", TALLY)
    tee.found.clear()
    batch = made(tee, "Batch", "open")
    got = tee.post("/v1/get", {"id": batch})
    assert got["attributes"]["weight"] == "0.00"
    alike(tee)


def test_a_report_names_the_transitions_that_could_violate_each_invariant(tee):
    """A dry run names, for each invariant a type of the version under
    publish declares, the transitions that could violate it, alike through
    both backends (`DESIGN.md` §5.6, `publish-and-import.md` §2): a job's
    photo rule is reached by its creation and by the transitions moving
    its state, and not by a reassignment, which writes neither."""
    loaded(tee, "service.yaml")
    tee.found.clear()
    v2 = (EXAMPLES / "service-v2.yaml").read_text()
    people = (EXAMPLES / "people.yaml").read_text()
    c = change(tee, "draft", source={"people": people, "service": v2},
               source_ref="git:service@2")["object_id"]
    report = tee.post("/v1/publish", {"actor": OP, "change": c,
                                      "dry_run": True})["report"]
    # each of people's generated invariants of who took a transition, which
    # the transition and the creation, writing the record of who, reach
    # (ADR-0176)
    taken = {f"{t}.{x}_taken_by": sorted({f"{t}.{x}", f"{t}.{xs[0]}"})
             for t, xs in PEOPLE_TRANSITIONS.items() for x in xs}
    assert report["could_violate"] == {"ServiceJob.photo_when_done": [
        "ServiceJob.finish", "ServiceJob.open", "ServiceJob.start"], **taken}
    alike(tee)


def test_a_file_is_its_reference_alike(tee):
    """A file travels as its reference, `{hash, size, media_type}`, which
    `get` reads back as it was given; a name, a key it lacks or one it does
    not take, a hash not SHA-256's and a media type with no subtype are each
    refused, alike through both backends (ADR-0173 decision 11, D559)."""
    loaded(tee, "approvals.yaml")
    tee.found.clear()
    claim = tee.post("/v1/request", {"type": "ExpenseClaim",
                                     "transition": "file_claim", "actor": OP,
                                     "inputs": {"amount": "SGD 42.50"}})
    receipt = {"hash": "sha256:" + "ab" * 32, "size": 48213,
               "media_type": "application/pdf"}
    v = tee.post("/v1/request", {"object_id": claim["object_id"],
                                 "transition": "attach_receipt", "actor": OP,
                                 "inputs": {"receipt": receipt}})
    assert v["kind"] == "satisfied", v
    got = tee.post("/v1/get", {"id": claim["object_id"]})
    assert got["attributes"]["receipt"] == receipt
    for wrong, why in (("taxi.pdf", "wrong_type"),
                       ({"hash": receipt["hash"], "size": 1}, "malformed"),
                       (dict(receipt, name="taxi.pdf"), "malformed"),
                       (dict(receipt, hash="md5:abc"), "malformed"),
                       (dict(receipt, size=-1), "malformed"),
                       (dict(receipt, media_type="pdf"), "malformed")):
        v = tee.post("/v1/request", {"object_id": claim["object_id"],
                                     "transition": "attach_receipt",
                                     "actor": OP,
                                     "inputs": {"receipt": wrong}})
        assert (v["kind"], v.get("reasons")) == (
            "invalid_input", {"receipt": why}), (wrong, v)
    alike(tee)


def test_a_metric_by_a_recorded_identity_names_a_person_alike(tee):
    """A metric whose dimension reads the identity an approval recorded
    from `actor.id` names a person, and `declaration` marks it, alike
    through both backends (D565); the guide recommends recording who acted
    that way."""
    from flowstudio.scripts import flows
    assert tee.post("/sandbox/load", {"files": [
        {"name": "approve.yaml", "text": flows.IDENTITY_FLOW}]})["loaded"]
    tee.found.clear()
    d = tee.post("/v1/declaration", {"type": "Request"})
    assert d["person_dimensions"] == ["Request.approvals_by_approver.approver"]
    alike(tee)


def test_a_metric_filter_reads_its_rows_through_the_item_alike(tee):
    """A metric read's filter reads its rows through the metric's item; one
    starting from a name the rows do not bind is refused malformed_filter,
    as is one that does not parse, through both backends alike (D569)."""
    loaded(tee, "reimbursement.yaml")
    tee.found.clear()
    tee.post("/v1/request", {"type": "Employee", "transition": "onboard",
                             "actor": OP, "inputs": {"user_id": "alice"}})
    read = lambda f: tee.post("/v1/metric", {  # noqa: E731
        "actor": OP, "name": "Employee.time_in_state", "filter": f})
    for wrong in ("state == Employee.ACTIVE", "nonsense == 3",
                  "i.state =="):
        assert read(wrong)["refused"] == "malformed_filter", wrong
    assert read("i.state == Employee.ACTIVE")["refused"] is None
    alike(tee)


def test_a_proposals_inputs_are_answered_as_json_alike(tee):
    """A built-in attribute holding JSON is answered as JSON, never as the
    text it is kept as: a proposal's inputs, as a request's are written
    (ADR-0182 decision 9), through both backends."""
    tee.found.clear()
    assert tee.post("/sandbox/load",
                    {"files": [{"name": "taken.yaml", "text": TAKEN}]})["loaded"]
    scout = tee.post("/v1/request", {"type": "Agent", "transition": "issue",
                                     "actor": OP, "inputs": {"key": "scout"}})
    req = tee.post("/v1/request", {"type": "Request", "transition": "open",
                                   "actor": OP,
                                   "inputs": {"title": "Laptop"}})["object_id"]
    filed = tee.post("/v1/request", {"object_id": req, "transition": "approve",
                                     "actor": {"id": scout["object_id"]},
                                     "propose": True})
    assert filed["kind"] == "satisfied", filed
    proposal = tee.post("/v1/get", {"id": filed["object_id"]})
    assert proposal["type"] == "Proposal", proposal
    assert proposal["attributes"]["inputs"] == {}, proposal["attributes"]
    alike(tee)



BOUNDED = """module: tally
categories: [live, closed]
types:
  Tally:
    description: A count.
    tracking: record
    attributes:
      n: { type: int }
    states:
      OPEN: { category: live, description: Open. }
      DONE: { category: closed, final: true, description: Done. }
    conditions:
      small: { description: Small., expression: n * 2 < 100, remedy: unreachable_from_here }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [n] }
      add:
        kind: internal
        from: OPEN
        inputs: { by: { type: int } }
        effect:
          - assign: { location: n, expr: n + inputs.by }
      halve:
        kind: internal
        from: OPEN
        inputs: { by: { type: int } }
        effect:
          - assign: { location: n, expr: n / inputs.by }
      negate:
        kind: internal
        from: OPEN
        effect:
          - assign: { location: n, expr: -n }
      check: { kind: internal, from: OPEN, guards: { small: deny } }
      close: { kind: external, from: OPEN, to: DONE }
"""


LEASES = """module: leases
categories: [live, closed]
types:
  Lease:
    description: A lease that runs to a day and an instant.
    tracking: record
    attributes:
      ends_at: { type: timestamp }
      ends_on: { type: date }
    states:
      ON: { category: live, description: Running. }
      ENDED: { category: closed, final: true, description: Ended. }
    conditions:
      room: { description: A month is left in the calendar., expression: ends_on + 30 days > ends_on, remedy: unreachable_from_here }
    transitions:
      start: { kind: initial, to: ON, required_inputs: [ends_at, ends_on] }
      renew: { kind: internal, from: ON, guards: { room: deny } }
      end: { kind: external, from: ON, to: ENDED }
      extend_at:
        kind: internal
        from: ON
        effect:
          - assign: { location: ends_at, expr: ends_at + 30 days }
      extend_on:
        kind: internal
        from: ON
        effect:
          - assign: { location: ends_on, expr: ends_on + 30 days }
"""


def test_a_time_moved_past_the_calendar_is_refused_alike(tee):
    """An effect moving a time or a date past year 9999, as one from the
    legacy "no end" 9999-12-31 does, refuses its request value_in_range,
    naming its object, alike through both backends, since a year past 9999
    written would leave its object and its type unreadable (fifth production
    review BRICK, ADR-0190)."""
    assert tee.post("/sandbox/load", {"files": [
        {"name": "leases.yaml", "text": LEASES}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()

    def start(at: str, on: str) -> str:
        v = tee.post("/v1/request", {"transition": "start", "actor": OP, "type": "Lease",
                                     "inputs": {"ends_at": at, "ends_on": on}})
        assert v["kind"] == "satisfied", v
        return v["object_id"]

    usual = start("2026-12-31T00:00:00Z", "2026-12-31")
    endless = start("9999-12-31T00:00:00Z", "9999-12-31")
    for xn in ("extend_at", "extend_on"):
        v = tee.post("/v1/request", {"transition": xn, "actor": OP, "object_id": endless})
        assert (v["kind"], v.get("clause"), v.get("objects")) == (
            "unsatisfied", "value_in_range", [endless]), v
        v = tee.post("/v1/request", {"transition": xn, "actor": OP, "object_id": usual})
        assert v["kind"] == "satisfied", v
    # a guard over a date moved past it refuses value_in_range, never unknown
    # (ADR-0205 decision 2)
    v = tee.post("/v1/request", {"transition": "renew", "actor": OP, "object_id": endless})
    assert (v["kind"], v.get("clause"), v.get("objects")) == ("unsatisfied", "value_in_range", [endless]), v
    assert tee.post("/v1/request", {"transition": "renew", "actor": OP, "object_id": usual})["kind"] == "satisfied"
    # what was refused left the object readable, as it was
    assert tee.post("/v1/get", {"id": endless})["attributes"]["ends_on"] == "9999-12-31"
    alike(tee)


def test_an_effects_arithmetic_past_its_bound_is_refused_alike(tee):
    """An effect whose integer arithmetic passes 64 bits, or divides by
    zero, refuses its request as the generated clause value_in_range, naming
    its object, alike through both backends; a guard over the same
    arithmetic refuses so too (production review F5, ADR-0185, ADR-0205
    decision 2)."""
    loaded = tee.post("/sandbox/load", {"files": [
        {"name": "tally.yaml", "text": BOUNDED}]})
    assert loaded["loaded"], loaded
    tee.post("/sandbox/reset", {})
    tee.found.clear()
    opened = tee.post("/v1/request", {"transition": "open", "actor": OP, "type": "Tally",
                                      "inputs": {"n": 9223372036854775000}})
    assert opened["kind"] == "satisfied", opened
    t = opened["object_id"]

    least = tee.post("/v1/request", {"transition": "open", "actor": OP, "type": "Tally",
                                     "inputs": {"n": "-9223372036854775808"}})
    assert least["kind"] == "satisfied", least

    def take(xn: str, oid: str = t, **inputs) -> dict:
        return tee.post("/v1/request", {"transition": xn, "actor": OP, "object_id": oid, "inputs": inputs})

    for xn, oid, inputs in (("add", t, {"by": 10000}), ("halve", t, {"by": 0}),
                            ("negate", least["object_id"], {})):
        v = take(xn, oid, **inputs)
        assert (v["kind"], v.get("clause"), v.get("remedy"), v.get("objects")) == (
            "unsatisfied", "value_in_range", "unreachable_from_here", [oid]), v
    # a guard over it refuses value_in_range too, never unknown (ADR-0205
    # decision 2)
    guarded = take("check")
    assert (guarded["kind"], guarded.get("clause"), guarded.get("objects")) == (
        "unsatisfied", "value_in_range", [t]), guarded
    assert take("add", by=7)["kind"] == "satisfied"
    alike(tee)


DATED = """module: dated
categories: [live, closed]
types:
  Visit:
    description: A visit.
    tracking: record
    attributes:
      on: { type: date }
      at: { type: timestamp }
    states:
      DUE: { category: live, description: Due. }
      DONE: { category: closed, final: true, description: Done. }
    transitions:
      book: { kind: initial, to: DUE, required_inputs: [on, at] }
      close: { kind: external, from: DUE, to: DONE }
"""


def test_a_date_and_a_timestamp_are_read_exactly_alike(tee):
    """A date and a timestamp an input gives are read as RFC 3339 writes
    them, each field its digits exactly, the year 0001 to 9999, at UTC,
    alike through both backends (second production review, minor)."""
    loaded = tee.post("/sandbox/load", {"files": [
        {"name": "dated.yaml", "text": DATED}]})
    assert loaded["loaded"], loaded
    tee.post("/sandbox/reset", {})
    tee.found.clear()

    def book(on: str, at: str) -> dict:
        return tee.post("/v1/request", {"transition": "book", "actor": OP, "type": "Visit",
                                        "inputs": {"on": on, "at": at}})

    good_at = "2026-10-04T09:30:00Z"
    for on in ("0001-01-01", "9999-12-31", "2024-02-29"):
        assert book(on, good_at)["kind"] == "satisfied", on
    for at in ("2026-10-04T09:30Z", "2026-10-04T09:30:00+00:00"):
        assert book("2026-10-04", at)["kind"] == "satisfied", at
    for on in ("0000-01-01", "10000-01-01", "2026-2-3", " 2026-10-01", "+2026-10-01"):
        v = book(on, good_at)
        assert (v["kind"], v.get("inputs")) == ("invalid_input", ["on"]), (on, v)
    for at in ("2026-10-04T9:30:00Z", "2026-10-04T09:30:00+08:00", "2026-10-04T09:30:00+0000",
               "10000-01-01T00:00:00Z", "2026-2-4T09:30:00Z"):
        v = book("2026-10-04", at)
        assert (v["kind"], v.get("inputs")) == ("invalid_input", ["at"]), (at, v)
    alike(tee)


ROSTER = """module: roster
publishing: { taken_by: [human] }
categories: [live, closed]
types:
  User:
    description: A person who works the roster.
    tracking: record
    attributes:
      login: { type: identity, actor_kind: human, unique: true }
    states:
      ACTIVE: { category: live, description: Active. }
      GONE: { category: closed, final: true, description: Gone. }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [login] }
      leave: { kind: external, from: ACTIVE, to: GONE }
  Bot:
    description: An agent of the roster.
    tracking: record
    attributes:
      handle: { type: identity, actor_kind: agent, unique: true }
    states:
      ACTIVE: { category: live, description: Active. }
      GONE: { category: closed, final: true, description: Gone. }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [handle] }
      retire: { kind: external, from: ACTIVE, to: GONE }
"""


def test_a_version_is_approved_only_by_the_declared_kinds_alike(tee):
    """A version the installed one says only a person approves is refused
    to an agent as publish_taken_by, delegable, naming the change, and
    approved by a person, alike through both backends (third production
    review AGENT-APPROVE, ADR-0187 decision 1)."""
    loaded = tee.post("/sandbox/load", {"files": [
        {"name": "roster.yaml", "text": ROSTER}]})
    assert loaded["loaded"], loaded
    tee.post("/sandbox/reset", {})
    tee.found.clear()
    for tn, key, name in (("User", "login", "ana"), ("Bot", "handle", "bot")):
        v = tee.post("/v1/request", {"transition": "add", "actor": OP, "type": tn,
                                     "inputs": {key: name}})
        assert v["kind"] == "satisfied", v
    roomier = ROSTER.replace("      login: { type: identity, actor_kind: human, unique: true }\n",
                             "      login: { type: identity, actor_kind: human, unique: true }\n"
                             "      team: { type: string, optional: true }\n", 1)
    c = change(tee, "draft", source={"roster": roomier}, source_ref="git:roster@2")["object_id"]
    assert tee.post("/v1/request", {"transition": "submit", "actor": OP,
                                    "object_id": c})["kind"] == "satisfied"
    version = tee.post("/v1/get", {"id": c})["version"]
    refused = tee.post("/v1/publish", {"actor": {"id": "bot"}, "change": c,
                                       "expected_version": version})
    v = refused["verdict"]
    assert (v["kind"], v.get("remedy"), v.get("objects")) == ("invariant_violated", "delegable", [c]), refused
    assert [f["invariant"] for f in v["failures"]] == ["publish_taken_by"], refused
    # the version approved declares service, read only once it is installed
    services = roomier.replace("publishing: { taken_by: [human] }", "publishing: { taken_by: [service] }", 1)
    c = change(tee, "draft", source={"roster": services}, source_ref="git:roster@3")["object_id"]
    assert tee.post("/v1/request", {"transition": "submit", "actor": OP,
                                    "object_id": c})["kind"] == "satisfied"
    version = tee.post("/v1/get", {"id": c})["version"]
    approved = tee.post("/v1/publish", {"actor": {"id": "ana"}, "change": c,
                                        "expected_version": version})
    assert approved["verdict"]["kind"] == "satisfied", approved
    # under it a person is refused, and the store's operator approves
    c = change(tee, "draft", source={"roster": roomier}, source_ref="git:roster@4")["object_id"]
    assert tee.post("/v1/request", {"transition": "submit", "actor": OP,
                                    "object_id": c})["kind"] == "satisfied"
    version = tee.post("/v1/get", {"id": c})["version"]
    refused = tee.post("/v1/publish", {"actor": {"id": "ana"}, "change": c,
                                       "expected_version": version})
    assert refused["verdict"]["kind"] == "invariant_violated", refused
    approved = tee.post("/v1/publish", {"actor": OP, "change": c, "expected_version": version})
    assert approved["verdict"]["kind"] == "satisfied", approved
    alike(tee)


def test_with_no_publishing_rule_an_agent_does_not_approve_alike(tee):
    """A version that declares an agent kind of actor and no
    publishing.taken_by refuses the agent's approval of the next version as
    publish_taken_by, delegable, and takes a person's, alike through both
    backends (eighth production review, ADR-0195 decision 4)."""
    unruled = ROSTER.replace("publishing: { taken_by: [human] }\n", "", 1)
    loaded = tee.post("/sandbox/load", {"files": [{"name": "roster.yaml", "text": unruled}]})
    assert loaded["loaded"], loaded
    tee.post("/sandbox/reset", {})
    tee.found.clear()
    for tn, key, name in (("User", "login", "ana"), ("Bot", "handle", "bot")):
        v = tee.post("/v1/request", {"transition": "add", "actor": OP, "type": tn,
                                     "inputs": {key: name}})
        assert v["kind"] == "satisfied", v
    roomier = unruled.replace("      login: { type: identity, actor_kind: human, unique: true }\n",
                              "      login: { type: identity, actor_kind: human, unique: true }\n"
                              "      team: { type: string, optional: true }\n", 1)
    # the agent drafts and submits it, and its approval is refused
    c = tee.post("/v1/request", {"transition": "draft", "actor": {"id": "bot"}, "type": "DeclarationChange",
                                 "inputs": {"source": {"roster": roomier}, "source_ref": "git:roster@2"}})["object_id"]
    assert tee.post("/v1/request", {"transition": "submit", "actor": {"id": "bot"},
                                    "object_id": c})["kind"] == "satisfied"
    version = tee.post("/v1/get", {"id": c})["version"]
    refused = tee.post("/v1/publish", {"actor": {"id": "bot"}, "change": c,
                                       "expected_version": version})
    v = refused["verdict"]
    assert (v["kind"], v.get("remedy"), v.get("objects")) == ("invariant_violated", "delegable", [c]), refused
    assert [f["invariant"] for f in v["failures"]] == ["publish_taken_by"], refused
    # a person approves it
    approved = tee.post("/v1/publish", {"actor": {"id": "ana"}, "change": c,
                                        "expected_version": version})
    assert approved["verdict"]["kind"] == "satisfied", approved
    alike(tee)


def test_an_agent_moves_on_only_its_own_change_alike(tee):
    """Where the version declares no publishing, an agent's reject, withdraw, reopen and refresh of a person's
    change are refused publish_taken_by, delegable, as its approval is, and its own change it moves on; a request
    of a change's publish is not_requestable, naming publish; alike through both backends (ninth production review
    N-1, N-2, ADR-0196 decisions 5 and 7)."""
    unruled = ROSTER.replace("publishing: { taken_by: [human] }\n", "", 1)
    assert tee.post("/sandbox/load", {"files": [{"name": "roster.yaml", "text": unruled}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()
    for tn, key, name in (("User", "login", "ana"), ("Bot", "handle", "bot")):
        assert tee.post("/v1/request", {"transition": "add", "actor": OP, "type": tn,
                                        "inputs": {key: name}})["kind"] == "satisfied"
    roomier = unruled.replace("      login: { type: identity, actor_kind: human, unique: true }\n",
                              "      login: { type: identity, actor_kind: human, unique: true }\n"
                              "      team: { type: string, optional: true }\n", 1)
    def drafted(actor):
        c = tee.post("/v1/request", {"transition": "draft", "actor": actor, "type": "DeclarationChange",
                                     "inputs": {"source": {"roster": roomier}, "source_ref": "git:roster@2"}})
        assert c["kind"] == "satisfied", c
        v = tee.post("/v1/request", {"transition": "submit", "actor": actor, "object_id": c["object_id"]})
        assert v["kind"] == "satisfied", v
        return c["object_id"]
    bot, ana = {"id": "bot"}, {"id": "ana"}
    theirs = drafted(ana)
    for xn in ("reject", "withdraw", "refresh", "reopen"):
        v = tee.post("/v1/request", {"transition": xn, "actor": bot, "object_id": theirs})
        assert (v["kind"], [f["invariant"] for f in v.get("failures", [])]) == \
            ("invariant_violated", ["publish_taken_by"]), (xn, v)
    # nor submit a person's draft (tenth production review)
    draft = tee.post("/v1/request", {"transition": "draft", "actor": ana, "type": "DeclarationChange",
                                     "inputs": {"source": {"roster": roomier}, "source_ref": "git:roster@3"}})
    v = tee.post("/v1/request", {"transition": "submit", "actor": bot, "object_id": draft["object_id"]})
    assert (v["kind"], [f["invariant"] for f in v.get("failures", [])]) == \
        ("invariant_violated", ["publish_taken_by"]), v
    # a person moves it on, and the request of its approval names its operation
    v = tee.post("/v1/request", {"transition": "publish", "actor": ana, "object_id": theirs})
    assert (v["kind"], v.get("parents")) == ("not_requestable", ["publish"]), v
    assert tee.post("/v1/request", {"transition": "reopen", "actor": ana,
                                    "object_id": theirs})["kind"] == "satisfied"
    # the agent's own change it moves on
    mine = drafted(bot)
    assert tee.post("/v1/request", {"transition": "withdraw", "actor": bot,
                                    "object_id": mine})["kind"] == "satisfied"
    alike(tee)


PAY = """module: pay
categories: [live, closed]
types:
  Payment:
    description: A payment to send.
    tracking: record
    attributes:
      amount: { type: int }
    states:
      DRAFT: { category: live, description: Drafted. }
      SENT: { category: closed, final: true, description: Sent. }
    transitions:
      make: { kind: initial, to: DRAFT, required_inputs: [amount] }
      grow: { kind: internal, from: [DRAFT], required_inputs: [amount] }
      send: { kind: external, from: [DRAFT], to: SENT, proposable: true }
"""


def test_an_approval_naming_what_its_approver_read_is_held_to_it_alike(tee):
    """An approval naming target_version, the version of the proposed object its approver read, is refused stale
    where the object moved since, and approved where it did not, alike through both backends; one naming none runs
    on the object as it stands, as the design says; target_version elsewhere is a 400 (tenth production review,
    ADR-0197)."""
    assert tee.post("/sandbox/load", {"files": [{"name": "pay.yaml", "text": PAY}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()
    made = tee.post("/v1/request", {"transition": "make", "actor": OP, "type": "Payment", "inputs": {"amount": 5}})
    pay = made["object_id"]
    proposal = tee.post("/v1/request", {"transition": "send", "actor": OP, "object_id": pay, "propose": True})
    assert proposal["kind"] == "satisfied", proposal
    read = tee.post("/v1/get", {"id": pay})["version"]
    # the object grown after the proposal was filed and its approver read it
    assert tee.post("/v1/request", {"transition": "grow", "actor": OP, "object_id": pay,
                                    "inputs": {"amount": 5000000}})["kind"] == "satisfied"
    v = tee.post("/v1/request", {"transition": "approve", "actor": OP, "object_id": proposal["object_id"],
                                 "target_version": read})
    assert (v["kind"], v.get("expected"), v.get("actual")) == ("stale", read, read + 1), v
    # read again, it is approved
    v = tee.post("/v1/request", {"transition": "approve", "actor": OP, "object_id": proposal["object_id"],
                                 "target_version": read + 1})
    assert v["kind"] == "satisfied", v
    for body in ({"transition": "grow", "actor": OP, "object_id": pay, "target_version": 1, "inputs": {"amount": 1}},
                 {"transition": "send", "actor": OP, "object_id": pay, "propose": True, "target_version": 1}):
        with pytest.raises(Failed, match="400"):
            tee.post("/v1/request", body)
    alike(tee)


def test_a_decimal_written_past_its_digits_is_refused_alike(tee):
    """An effect writing a decimal past its 18 digits refuses its request value_in_range, alike through both
    backends (eleventh production review)."""
    flow = PAY.replace("      amount: { type: int }\n", "      amount: { type: int }\n      ratio: { type: \"decimal(18,2)\", optional: true }\n", 1) \
        .replace("      send: { kind: external, from: [DRAFT], to: SENT, proposable: true }\n",
                 "      send: { kind: external, from: [DRAFT], to: SENT, proposable: true }\n"
                 "      rate: { kind: internal, from: [DRAFT], required_inputs: [ratio] }\n"
                 "      square: { kind: internal, from: [DRAFT], effect: [ { assign: { location: ratio, expr: \"ratio * ratio\" } } ] }\n", 1)
    assert tee.post("/sandbox/load", {"files": [{"name": "pay.yaml", "text": flow}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()
    pay = tee.post("/v1/request", {"transition": "make", "actor": OP, "type": "Payment", "inputs": {"amount": 5}})["object_id"]
    assert tee.post("/v1/request", {"transition": "rate", "actor": OP, "object_id": pay,
                                    "inputs": {"ratio": "9999999999.99"}})["kind"] == "satisfied"
    v = tee.post("/v1/request", {"transition": "square", "actor": OP, "object_id": pay})
    assert (v["kind"], v.get("clause")) == ("unsatisfied", "value_in_range"), v
    alike(tee)


TWO = """module: two
categories: [live, closed]
types:
  Customer:
    description: A customer.
    tracking: record
    states:
      ON: { category: live, description: On. }
      OFF: { category: closed, final: true, description: Off. }
    transitions:
      make: { kind: initial, to: ON }
      revoke: { kind: external, from: [ON], to: OFF }
  Pass:
    description: A pass.
    tracking: record
    states:
      ON: { category: live, description: On. }
      OFF: { category: closed, final: true, description: Off. }
    transitions:
      make: { kind: initial, to: ON }
      revoke: { kind: external, from: [ON], to: OFF }
"""


def test_an_object_named_beside_another_type_is_not_found_alike(tee):
    """An object named beside a type is found only as one of that type's family, alike through both backends, so a
    tool bound to a type takes no other type's object of the id it is given (D644)."""
    assert tee.post("/sandbox/load", {"files": [{"name": "two.yaml", "text": TWO}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()
    tee.post("/v1/request", {"transition": "make", "actor": OP, "type": "Customer"})
    pass_ = tee.post("/v1/request", {"transition": "make", "actor": OP, "type": "Pass"})["object_id"]
    v = tee.post("/v1/request", {"transition": "revoke", "actor": OP, "object_id": pass_, "type": "Customer"})
    assert v["kind"] == "not_found", v
    v = tee.post("/v1/request", {"transition": "revoke", "actor": OP, "object_id": pass_, "type": "Pass"})
    assert v["kind"] == "satisfied", v
    alike(tee)


COUNTER = """module: counter
categories: [live, closed]
types:
  Counter:
    description: A counter.
    tracking: record
    attributes:
      count: { type: int, optional: true }
    states:
      ON: { category: live, description: On. }
      OFF: { category: closed, final: true, description: Off. }
    transitions:
      make: { kind: initial, to: ON }
      bump:
        kind: internal
        from: [ON]
        inputs: { by: { type: int } }
        effect:
          - assign: { location: count, expr: count + inputs.by }
      stop: { kind: external, from: [ON], to: OFF }
"""


def test_an_assignment_of_an_absent_sum_is_refused_alike(tee):
    """An assignment whose arithmetic reads an absent optional attribute refuses the request value_in_range, alike
    through both backends (fourteenth production review N5)."""
    assert tee.post("/sandbox/load", {"files": [{"name": "counter.yaml", "text": COUNTER}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()
    made = tee.post("/v1/request", {"transition": "make", "actor": OP, "type": "Counter"})["object_id"]
    v = tee.post("/v1/request", {"transition": "bump", "actor": OP, "object_id": made, "inputs": {"by": 1}})
    assert (v["kind"], v.get("clause")) == ("unsatisfied", "value_in_range"), v
    alike(tee)


MOVER = """module: mover
categories: [live, closed]
types:
  Unit:
    description: A unit that may be pegged.
    tracking: record
    attributes:
      peg: { type: string, optional: true }
      held: { type: string, optional: true }
      count: { type: int, optional: true }
      total: { type: int, default: 0 }
    states:
      ON: { category: live, description: On. }
      OFF: { category: closed, final: true, description: Off. }
    transitions:
      make: { kind: initial, to: ON, optional_inputs: [peg, held] }
      move:
        kind: internal
        from: [ON]
        effect:
          - assign: { location: held, expr: peg }
      tally:
        kind: internal
        from: [ON]
        effect:
          - assign: { location: total, expr: count }
      stop: { kind: external, from: [ON], to: OFF }
"""


def test_a_plain_read_of_an_absent_value_clears_alike(tee):
    """A plain read of an absent value clears an optional attribute, as `clear` does; one present moves, and an absent
    value copied to a required attribute still refuses, alike through both backends (ADR-0209 decision 5)."""
    assert tee.post("/sandbox/load", {"files": [{"name": "mover.yaml", "text": MOVER}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()
    bare = tee.post("/v1/request", {"transition": "make", "actor": OP, "type": "Unit",
                                    "inputs": {"held": "x"}})["object_id"]
    v = tee.post("/v1/request", {"transition": "move", "actor": OP, "object_id": bare})
    assert v["kind"] == "satisfied", v
    assert tee.post("/v1/get", {"id": bare})["attributes"]["held"] is None
    pegged = tee.post("/v1/request", {"transition": "make", "actor": OP, "type": "Unit",
                                      "inputs": {"peg": "p"}})["object_id"]
    tee.post("/v1/request", {"transition": "move", "actor": OP, "object_id": pegged})
    assert tee.post("/v1/get", {"id": pegged})["attributes"]["held"] == "p"
    v = tee.post("/v1/request", {"transition": "tally", "actor": OP, "object_id": bare})
    assert (v["kind"], v.get("clause")) == ("unsatisfied", "value_in_range"), v
    alike(tee)


DUE = """module: due
categories: [live, closed]
types:
  Task:
    description: A task due on a day.
    tracking: record
    attributes:
      due: { type: date }
    states:
      ON: { category: live, description: Open. }
      OFF: { category: closed, final: true, description: Done. }
    transitions:
      make: { kind: initial, to: ON, required_inputs: [due] }
      defer:
        kind: internal
        from: [ON]
        inputs: { by: { type: duration } }
        effect:
          - assign: { location: due, expr: due + inputs.by }
      finish: { kind: external, from: [ON], to: OFF }
"""


def test_a_date_moved_by_part_of_a_day_is_refused_alike(tee):
    """A date moved by part of a day has no value, so its assignment refuses the request value_in_range, alike through
    both backends; whole days move it (fifteenth production review)."""
    assert tee.post("/sandbox/load", {"files": [{"name": "due.yaml", "text": DUE}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()
    task = tee.post("/v1/request", {"transition": "make", "actor": OP, "type": "Task",
                                    "inputs": {"due": "2027-01-04"}})["object_id"]
    v = tee.post("/v1/request", {"transition": "defer", "actor": OP, "object_id": task, "inputs": {"by": "12 h"}})
    assert (v["kind"], v.get("clause")) == ("unsatisfied", "value_in_range"), v
    v = tee.post("/v1/request", {"transition": "defer", "actor": OP, "object_id": task, "inputs": {"by": "2 days"}})
    assert v["kind"] == "satisfied", v
    alike(tee)


SIGNED = """module: signed
categories: [live, closed]
types:
  Person:
    description: A person, signing in by email.
    tracking: record
    attributes:
      login: { type: identity, actor_kind: human, unique: true, personal: true, optional: true }
    states:
      ON: { category: live, description: Here. }
      OFF: { category: closed, final: true, description: Gone. }
    transitions:
      add: { kind: initial, to: ON, required_inputs: [login] }
      leave: { kind: external, from: ON, to: OFF }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
  Note:
    description: A note, signed by who wrote it.
    tracking: record
    attributes:
      author: { type: identity, optional: true }
      kept_by: { type: identity, optional: true }
    states:
      OPEN: { category: live, description: Open. }
      DONE: { category: closed, final: true, description: Done. }
    transitions:
      write:
        kind: initial
        to: OPEN
        effect:
          - assign: { location: author, expr: actor.id }
      keep:
        kind: internal
        from: [OPEN]
        effect:
          - assign: { location: kept_by, expr: author }
      close: { kind: external, from: OPEN, to: DONE }
"""


def test_an_erased_actors_identity_leaves_what_an_effect_wrote_alike(tee):
    """An erasure of an actor whose identity is personal rewrites it to the actor's object id in an attribute an
    effect set to actor.id, alike through both backends (fifteenth production review, ADR-0202 decision 1), and
    in one another actor copied it into (sixteenth, ADR-0203 decision 1)."""
    assert tee.post("/sandbox/load", {"files": [{"name": "signed.yaml", "text": SIGNED}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()
    email = "ann.secret@corp.example"
    ann = tee.post("/v1/request", {"transition": "add", "actor": OP, "type": "Person",
                                   "inputs": {"login": email}})["object_id"]
    note = tee.post("/v1/request", {"transition": "write", "actor": {"id": email}, "type": "Note"})["object_id"]
    assert tee.post("/v1/get", {"id": note})["attributes"]["author"] == email
    assert tee.post("/v1/request", {"transition": "keep", "actor": OP, "object_id": note})["kind"] == "satisfied"
    v = tee.post("/v1/request", {"transition": "forget", "actor": OP, "object_id": ann, "inputs": {"reason": "asked"}})
    assert v["kind"] == "satisfied", v
    held = tee.post("/v1/get", {"id": note})["attributes"]
    assert (held["author"], held["kept_by"]) == (ann, ann), held
    alike(tee)


HANDED = """module: handed
categories: [live, closed]
types:
  Person:
    description: A person, signing in by email.
    tracking: record
    attributes:
      login: { type: identity, actor_kind: human, unique: true, personal: true, optional: true }
    states:
      ON: { category: live, description: Here. }
      OFF: { category: closed, final: true, description: Gone. }
    transitions:
      add: { kind: initial, to: ON, required_inputs: [login] }
      leave: { kind: external, from: ON, to: OFF }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
  Memo:
    description: A memo, handed to someone.
    tracking: record
    attributes:
      owner: { type: identity, optional: true }
      watchers: { type: "identity[]", optional: true }
    states:
      OPEN: { category: live, description: Open. }
      DONE: { category: closed, final: true, description: Done. }
    transitions:
      write: { kind: initial, to: OPEN }
      close: { kind: external, from: OPEN, to: DONE }
      hand:
        kind: internal
        from: [OPEN]
        inputs: { to: { type: identity } }
        effect:
          - assign: { location: owner, expr: inputs.to }
          - add: { location: watchers, expr: inputs.to }
"""


def test_an_erased_identity_sent_in_another_case_leaves_alike(tee):
    """An erasure replaces an erased identity sent in another case of its letters, in an attribute, a set and the
    event's input, as identities compare, alike through both backends (the audit's personal data S17, ADR-0205
    decision 6)."""
    assert tee.post("/sandbox/load", {"files": [{"name": "handed.yaml", "text": HANDED}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()
    ann = tee.post("/v1/request", {"transition": "add", "actor": OP, "type": "Person",
                                   "inputs": {"login": "ann.secret@corp.example"}})["object_id"]
    memo = tee.post("/v1/request", {"transition": "write", "actor": OP, "type": "Memo"})["object_id"]
    v = tee.post("/v1/request", {"transition": "hand", "actor": OP, "object_id": memo,
                                 "inputs": {"to": "Ann.Secret@CORP.example"}})
    assert v["kind"] == "satisfied", v
    v = tee.post("/v1/request", {"transition": "forget", "actor": OP, "object_id": ann, "inputs": {"reason": "asked"}})
    assert v["kind"] == "satisfied", v
    held = tee.post("/v1/get", {"id": memo})["attributes"]
    assert (held["owner"], held["watchers"]) == (ann, [ann]), held
    history = tee.post("/v1/history", {"id": memo})
    assert "ann.secret" not in json.dumps(history).lower(), history
    alike(tee)


MEMO = """module: memo
categories: [live, closed]
types:
  Payment:
    description: A payment to send.
    tracking: record
    attributes:
      amount: { type: int }
    states:
      DRAFT: { category: live, description: Drafted. }
      SENT: { category: closed, final: true, description: Sent. }
    transitions:
      make: { kind: initial, to: DRAFT, required_inputs: [amount] }
      note: { kind: internal, from: [DRAFT], proposable: true, inputs: { memo: { type: string, personal: true } } }
      send: { kind: external, from: [DRAFT], to: SENT, proposable: true, inputs: { memo: { type: string, personal: true } } }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
"""


def test_an_erasure_redacts_every_proposal_on_its_object_alike(tee):
    """An erasure invalidates a pending proposal on its object and empties its inputs, and redacts the personal inputs
    of one already decided, alike through both backends (D643)."""
    assert tee.post("/sandbox/load", {"files": [{"name": "memo.yaml", "text": MEMO}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()
    pay = tee.post("/v1/request", {"transition": "make", "actor": OP, "type": "Payment", "inputs": {"amount": 5}})["object_id"]
    decided = tee.post("/v1/request", {"transition": "note", "actor": OP, "object_id": pay, "propose": True,
                                       "inputs": {"memo": "zelda.secret@example.com"}})["object_id"]
    assert tee.post("/v1/request", {"transition": "approve", "actor": OP, "object_id": decided})["kind"] == "satisfied"
    pending = tee.post("/v1/request", {"transition": "send", "actor": OP, "object_id": pay, "propose": True,
                                       "inputs": {"memo": "zelda.other@example.com"}})["object_id"]
    v = tee.post("/v1/request", {"transition": "forget", "actor": OP, "object_id": pay, "inputs": {"reason": "asked"}})
    assert v["kind"] == "satisfied", v
    for p in (decided, pending):
        read = tee.post("/v1/get", {"id": p})
        assert "zelda" not in json.dumps(read), read
        history = tee.post("/v1/history", {"id": p})
        assert "zelda" not in json.dumps(history), history
    alike(tee)


CHAIN = """module: chain
categories: [live, closed]
types:
  Card:
    description: A card.
    tracking: record
    attributes:
      title: { type: string }
    states:
      LIVE: { category: live, description: Live. }
      MERGED: { category: closed, final: true, superseding: true, description: Merged into another. }
    transitions:
      open: { kind: initial, to: LIVE, required_inputs: [title] }
      merge:
        kind: external
        from: LIVE
        to: MERGED
        inputs:
          successor: { reference: Card }
        effect:
          - supersede: inputs.successor
"""


def test_a_superseded_object_is_followed_alike(tee):
    """`get` and `history` with `follow`, which wire.md and library-api.md
    promise: get answers where the supersession chain ends, history the
    whole group's events in position order, alike through both backends;
    follow of another type is a 400 (third production review, minor)."""
    loaded = tee.post("/sandbox/load", {"files": [{"name": "chain.yaml", "text": CHAIN}]})
    assert loaded["loaded"], loaded
    tee.post("/sandbox/reset", {})
    tee.found.clear()

    def opened(title: str) -> str:
        v = tee.post("/v1/request", {"transition": "open", "actor": OP, "type": "Card",
                                     "inputs": {"title": title}})
        assert v["kind"] == "satisfied", v
        return v["object_id"]

    a, b, c = opened("a"), opened("b"), opened("c")
    for old, new in ((a, b), (b, c)):
        v = tee.post("/v1/request", {"transition": "merge", "actor": OP, "object_id": old,
                                     "inputs": {"successor": new}})
        assert v["kind"] == "satisfied", v
    assert tee.post("/v1/get", {"id": a})["id"] == a
    assert tee.post("/v1/get", {"id": a, "follow": True})["id"] == c
    assert tee.post("/v1/get", {"id": c, "follow": True})["id"] == c
    own = tee.post("/v1/history", {"id": b})["events"]
    group = tee.post("/v1/history", {"id": b, "follow": True})["events"]
    assert {e["object_id"] for e in own} == {b}, own
    assert [e["object_id"] for e in group] == [a, b, c, a, b], group
    assert [e["position"] for e in group] == sorted(e["position"] for e in group)
    with pytest.raises(Failed, match="follow takes true or false"):
        tee.post("/v1/get", {"id": a, "follow": "yes"})
    alike(tee)


PRECISE = """module: precise
categories: [live, closed]
types:
  Gauge:
    description: A gauge.
    tracking: record
    attributes:
      level: { type: "decimal(4,2)" }
    states:
      ON: { category: live, description: On. }
      OFF: { category: closed, final: true, description: Off. }
    transitions:
      fit: { kind: initial, to: ON, required_inputs: [level] }
      double:
        kind: internal
        from: ON
        effect:
          - assign: { location: level, expr: level * 2 }
      off: { kind: external, from: ON, to: OFF }
"""


def test_a_decimal_holds_its_precisions_digits_alike(tee):
    """A decimal(p,s) holds p digits, as declaration-syntax.md §3.1 says:
    an input past them is refused out_of_range and an effect writing past
    them refused value_in_range, alike through both backends (third
    production review, minor)."""
    loaded = tee.post("/sandbox/load", {"files": [{"name": "precise.yaml", "text": PRECISE}]})
    assert loaded["loaded"], loaded
    tee.post("/sandbox/reset", {})
    tee.found.clear()

    def fit(level: str) -> dict:
        return tee.post("/v1/request", {"transition": "fit", "actor": OP, "type": "Gauge",
                                        "inputs": {"level": level}})

    past = fit("100.00")
    assert (past["kind"], past.get("inputs")) == ("invalid_input", ["level"]), past
    small, large = fit("49.99")["object_id"], fit("50.00")["object_id"]
    v = tee.post("/v1/request", {"transition": "double", "actor": OP, "object_id": small})
    assert v["kind"] == "satisfied", v
    v = tee.post("/v1/request", {"transition": "double", "actor": OP, "object_id": large})
    assert (v["kind"], v.get("clause"), v.get("objects")) == ("unsatisfied", "value_in_range", [large]), v
    alike(tee)


TEXTUAL = """module: textual
categories: [live, closed]
types:
  Memo:
    description: A memo.
    tracking: record
    attributes:
      note: { type: string }
    states:
      OPEN: { category: live, description: Open. }
      FILED: { category: closed, final: true, description: Filed. }
    transitions:
      write: { kind: initial, to: OPEN, required_inputs: [note] }
      file: { kind: external, from: OPEN, to: FILED }
"""


def test_a_string_holds_at_most_64_kib_alike(tee):
    """A string value holds at most 64 KiB in UTF-8: past it an input is
    refused out_of_range, alike through both backends, counted in bytes,
    not characters (ADR-0188 decision 1)."""
    loaded = tee.post("/sandbox/load", {"files": [{"name": "textual.yaml", "text": TEXTUAL}]})
    assert loaded["loaded"], loaded
    tee.post("/sandbox/reset", {})
    tee.found.clear()

    def write(note: str) -> dict:
        return tee.post("/v1/request", {"transition": "write", "actor": OP, "type": "Memo",
                                        "inputs": {"note": note}})

    assert write("n" * 65536)["kind"] == "satisfied"
    assert write("é" * 32768)["kind"] == "satisfied"
    for note in ("n" * 65537, "é" * 32769):
        v = write(note)
        assert (v["kind"], v.get("inputs")) == ("invalid_input", ["note"]), v["kind"]
    alike(tee)


def test_a_key_and_a_position_are_each_taken_once_alike(tee):
    """A body naming a key twice, a second actor among them, is 400 in both
    backends; and events naming a position twice is 400 (fifth production
    review, ADR-0190 decisions 6 and 8)."""
    loaded(tee, "reimbursement.yaml")
    twice = (b'{"type": "Employee", "transition": "onboard", "actor": {"id": "operator"},'
             b' "actor": {"id": "someone"}, "inputs": {"user_id": "zed"}}')
    for base in (tee.core, tee.runner):
        req = urllib.request.Request(base + "/v1/request", data=twice, method="POST",
                                     headers={"Content-Type": "application/json"})
        try:
            with urllib.request.urlopen(req) as resp:
                status = resp.status
        except urllib.error.HTTPError as e:
            status = e.code
        assert status == 400, base
        assert raw(base, "POST", "/v1/events", {"actor": OP, "positions": [1, 1]})[0] == 400, base
        assert raw(base, "POST", "/v1/events", {"actor": OP, "positions": [1, 2]})[0] == 200, base


HELD = """module: held
categories: [live, closed]
types:
  Staff:
    description: A person who may act.
    tracking: record
    attributes:
      login: { type: identity, actor_kind: human, unique: true }
    states:
      ACTIVE: { description: Working., category: live }
      LEFT: { description: Gone., category: closed, final: true }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [login] }
      leave: { kind: external, from: ACTIVE, to: LEFT }
  Bot:
    description: An agent.
    tracking: record
    attributes:
      key: { type: identity, actor_kind: agent, unique: true }
    states:
      ON: { description: On., category: live }
      OFF: { description: Off., category: closed, final: true }
    transitions:
      issue: { kind: initial, to: ON, required_inputs: [key] }
      retire: { kind: external, from: ON, to: OFF }
  Bill:
    description: A bill a person corrects.
    tracking: record
    taken_by: [human, service]
    attributes:
      amount: { type: int }
    states:
      OPEN: { description: Open., category: live }
      PAID: { description: Paid., category: closed, final: true }
    transitions:
      record: { kind: initial, to: OPEN, required_inputs: [amount] }
      fix: { kind: internal, from: OPEN, corrects: [amount], required_inputs: [amount], inputs: { reason: { type: string } } }
      pay: { kind: external, from: OPEN, to: PAID }
"""


def test_a_correction_held_to_people_refuses_an_agent_alike(tee):
    """A type's taken_by holds its correction to the kinds it names: an agent
    is refused, a person takes it, alike through both backends (fifth
    production review NEW-CORRECTION, ADR-0190 decision 5)."""
    assert tee.post("/sandbox/load", {"files": [{"name": "held.yaml", "text": HELD}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()
    for t, x, inputs in (("Staff", "add", {"login": "ana"}), ("Bot", "issue", {"key": "scout"})):
        assert tee.post("/v1/request", {"type": t, "transition": x, "actor": OP, "inputs": inputs})["kind"] == "satisfied"
    bill = tee.post("/v1/request", {"type": "Bill", "transition": "record", "actor": {"id": "ana"},
                                    "inputs": {"amount": 5}})["object_id"]
    fix = {"object_id": bill, "transition": "fix", "inputs": {"amount": 7, "reason": "typo"}}
    v = tee.post("/v1/request", {**fix, "actor": {"id": "scout"}})
    assert (v["kind"], [f["invariant"] for f in v.get("failures", [])]) == (
        "invariant_violated", ["fix_taken_by"]), v
    assert tee.post("/v1/request", {**fix, "actor": {"id": "ana"}})["kind"] == "satisfied"
    alike(tee)


def test_an_identity_names_one_actor_alike(tee):
    """An identity another actor holds, of any type whose objects are
    actors, is refused identity_taken, and one holding a zero-width or
    bidirectional character is malformed, alike through both backends
    (fifth production review IDENTITY, ADR-0190 decision 4)."""
    assert tee.post("/sandbox/load", {"files": [{"name": "held.yaml", "text": HELD}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()
    made = tee.post("/v1/request", {"type": "Staff", "transition": "add", "actor": OP, "inputs": {"login": "ana"}})
    assert made["kind"] == "satisfied", made
    # both now share it: the person who held it, and the agent asking for it
    v = tee.post("/v1/request", {"type": "Bot", "transition": "issue", "actor": OP, "inputs": {"key": "ana"}})
    assert (v["kind"], [(f["type"], f["invariant"]) for f in v.get("failures", [])]) == (
        "invariant_violated", [("Staff", "identity_taken"), ("Bot", "identity_taken")]), v
    v = tee.post("/v1/request", {"type": "Bot", "transition": "issue", "actor": OP, "inputs": {"key": "an\u200ba"}})
    assert (v["kind"], v.get("reasons")) == ("invalid_input", {"key": "malformed"}), v
    assert tee.post("/v1/request", {"type": "Bot", "transition": "issue", "actor": OP,
                                    "inputs": {"key": "scout"}})["kind"] == "satisfied"
    alike(tee)


TILLS = """module: tills
categories: [live, closed]
types:
  Till:
    description: A till that keeps a float and a day it is due back.
    tracking: record
    attributes:
      float: { type: money(USD) }
      opened_at: { type: timestamp }
      days: { type: int }
    states:
      OPEN: { category: live, description: Open. }
      CLOSED: { category: closed, final: true, description: Closed. }
    derived_attributes:
      due_back:
        description: When the till is due back.
        expression: opened_at + days * 1 day
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [float, opened_at, days] }
      grow:
        kind: internal
        from: OPEN
        effect:
          - assign: { location: float, expr: float * 2 }
      close: { kind: external, from: OPEN, to: CLOSED }
"""


def test_what_a_read_answers_a_request_can_send_alike(tee):
    """Money an effect writes past what an input holds is refused
    value_in_range, a derived time past the calendar refuses the read
    value_in_range (ADR-0205 decision 2), and a metric's window is positive,
    alike through both backends (fifth production review, ADR-0191 decision
    3)."""
    assert tee.post("/sandbox/load", {"files": [{"name": "tills.yaml", "text": TILLS}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()

    def till(amount: str, days: int) -> str:
        v = tee.post("/v1/request", {"transition": "open", "actor": OP, "type": "Till",
                                     "inputs": {"float": amount, "opened_at": "2026-10-13T00:00:00Z", "days": days}})
        assert v["kind"] == "satisfied", v
        return v["object_id"]

    # 16 digits before the point, an input's most; doubled, 17, which 64
    # bits hold, so the arithmetic has its value and the write is refused
    big = till("USD 9000000000000000.00", 30)
    v = tee.post("/v1/request", {"transition": "grow", "actor": OP, "object_id": big})
    assert (v["kind"], v.get("clause"), v.get("objects")) == ("unsatisfied", "value_in_range", [big]), v
    small = till("USD 4000000000000000.00", 30)
    assert tee.post("/v1/request", {"transition": "grow", "actor": OP, "object_id": small})["kind"] == "satisfied"
    assert tee.post("/v1/get", {"id": small})["attributes"]["float"] == "USD 8000000000000000.00"
    # a time within the calendar, derived, is answered
    assert tee.post("/v1/get", {"id": big})["attributes"]["due_back"] == "2026-11-12T00:00:00Z"
    far = till("USD 1.00", 1_000_000_000)
    # one past it refuses the read, naming the object and no value (ADR-0205
    # decision 2)
    got = tee.post("/v1/get", {"id": far})
    assert (got.get("refused"), got.get("object_id")) == ("value_in_range", far), got
    # a window back from now is positive: a positive one is read, and refused
    # as a value where the metric counts what is open now (ADR-0303)
    assert tee.post("/v1/metric", {"actor": OP, "name": "Till.refusals", "over": "5 days"})["refused"] is None
    assert tee.post("/v1/metric", {"actor": OP, "name": "Till.work_in_progress",
                                   "over": "5 days"})["refused"] == "no_window"
    alike(tee)
    for base in (tee.core, tee.runner):
        for over in ("-5 days", "0 s"):
            status, body = raw(base, "POST", "/v1/metric", {"actor": OP, "name": "Till.refusals", "over": over})
            assert (status, "positive" in str(body)) == (400, True), (base, body)


DECIDED = HELD.replace("""      pay: { kind: external, from: OPEN, to: PAID }
""", """      pay: { kind: external, from: OPEN, to: PAID, proposable: true }
  Memo:
    description: A memo anyone may post.
    tracking: record
    states:
      DRAFT: { description: Drafted., category: live }
      POSTED: { description: Posted., category: closed, final: true }
    transitions:
      write: { kind: initial, to: DRAFT }
      post: { kind: external, from: DRAFT, to: POSTED, proposable: true }
""")


def test_a_proposal_is_decided_by_those_who_may_take_it_alike(tee):
    """A proposal of a transition held to people and services is rejected by
    them alone, and withdrawn by them or its proposer, an agent refused as its
    approval would be, invariant_violated pay_taken_by, delegable, alike
    through both backends; a transition held to no kind is decided by anyone
    (fifth production review, ADR-0191 decision 1)."""
    assert tee.post("/sandbox/load", {"files": [{"name": "held.yaml", "text": DECIDED}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()
    staff = tee.post("/v1/request", {"type": "Staff", "transition": "add", "actor": OP,
                                     "inputs": {"login": "ana"}})["object_id"]
    assert tee.post("/v1/request", {"type": "Bot", "transition": "issue", "actor": OP,
                                    "inputs": {"key": "scout"}})["kind"] == "satisfied"
    ana, scout = {"id": "ana"}, {"id": "scout"}

    def proposed(actor: dict, type_: str, made: str, xn: str) -> str:
        o = tee.post("/v1/request", {"type": type_, "transition": made, "actor": OP,
                                     **({"inputs": {"amount": 5}} if type_ == "Bill" else {})})["object_id"]
        v = tee.post("/v1/request", {"object_id": o, "transition": xn, "actor": actor, "propose": True})
        assert v["kind"] == "satisfied", v
        return v["object_id"]

    def decide(proposal: str, verb: str, actor: dict) -> dict:
        return tee.post("/v1/request", {"object_id": proposal, "transition": verb, "actor": actor})

    held = proposed(ana, "Bill", "record", "pay")
    for verb in ("reject", "withdraw"):
        v = decide(held, verb, scout)
        assert (v["kind"], [(f["type"], f["invariant"], f["remedy"]) for f in v.get("failures", [])]) == (
            "invariant_violated", [("Bill", "pay_taken_by", "delegable")]), v
    # an approval is refused by its execution as it was, which the proposal
    # keeps as its last verdict (DESIGN.md §9)
    v = decide(held, "approve", scout)
    assert (v["kind"], v.get("failures", [{}])[0].get("invariant")) == ("invariant_violated", "pay_taken_by"), v
    last = tee.post("/v1/get", {"id": held})["attributes"]["last_verdict"]
    assert (last["verdict"], last["clause"]) == ("invariant_violated", "pay_taken_by"), last
    assert decide(held, "reject", ana)["kind"] == "satisfied"
    # an agent takes back what it drafted
    drafted = proposed(scout, "Bill", "record", "pay")
    assert decide(drafted, "withdraw", scout)["kind"] == "satisfied"
    # a proposer named by its object's id is recorded by its identity, as
    # every event names its actor (D611)
    by_id = proposed({"id": staff}, "Bill", "record", "pay")
    assert tee.post("/v1/get", {"id": by_id})["attributes"]["proposer"] == "ana"
    assert decide(by_id, "withdraw", ana)["kind"] == "satisfied"
    # a transition held to no kind is decided by anyone
    open_ = proposed(ana, "Memo", "write", "post")
    assert decide(open_, "reject", scout)["kind"] == "satisfied"
    alike(tee)


TICKS = """module: ticks
categories: [live, closed]
types:
  Ticker:
    description: A ticker that ticks.
    tracking: record
    states:
      ON: { category: live, description: Ticking. }
      OFF: { category: closed, final: true, description: Stopped. }
    transitions:
      start: { kind: initial, to: ON }
      tick: { kind: internal, from: ON }
      stop: { kind: external, from: ON, to: OFF }
"""


def test_a_history_is_read_page_by_page_alike(tee):
    """An object's history answers at most a page of its events, 100 unless
    asked, with the cursor of the next, null on the last, alike through both
    backends (sixth production review HISTORY, ADR-0192 decision 5)."""
    assert tee.post("/sandbox/load", {"files": [{"name": "ticks.yaml", "text": TICKS}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()
    t = tee.post("/v1/request", {"transition": "start", "actor": OP, "type": "Ticker"})["object_id"]
    for _ in range(250):
        assert tee.post("/v1/request", {"transition": "tick", "actor": OP, "object_id": t})["kind"] == "satisfied"
    pages, cursor = [], None
    while True:
        page = tee.post("/v1/history", {"actor": OP, "id": t, **({"cursor": cursor} if cursor else {})})
        pages.append(len(page["events"]))
        cursor = page["cursor"]
        if cursor is None:
            break
    assert pages == [100, 100, 51], pages
    assert len(tee.post("/v1/history", {"actor": OP, "id": t, "limit": 1000})["events"]) == 251
    alike(tee)
    for base in (tee.core, tee.runner):
        for wrong in ({"limit": 1001}, {"limit": 0}, {"cursor": "-1"}, {"cursor": "x"}):
            status, body = raw(base, "POST", "/v1/history", {"actor": OP, "id": t, **wrong})
            assert status == 400, (base, wrong, body)


FORGOTTEN = """module: forgotten
categories: [live, closed]
types:
  Person:
    description: A person, signing in by email.
    tracking: record
    attributes:
      login: { type: identity, actor_kind: human, unique: true, personal: true, optional: true }
    states:
      ON: { category: live, description: Here. }
      OFF: { category: closed, final: true, description: Gone. }
    transitions:
      add: { kind: initial, to: ON, required_inputs: [login] }
      leave: { kind: external, from: ON, to: OFF }
      forget: { kind: erasure, inputs: { reason: { type: string } } }
  Note:
    description: A note.
    tracking: record
    states:
      OPEN: { category: live, description: Open. }
      DONE: { category: closed, final: true, description: Done. }
    transitions:
      write: { kind: initial, to: OPEN }
      close: { kind: external, from: OPEN, to: DONE, proposable: true }
"""


def test_an_erased_actor_is_named_by_its_object_alike(tee):
    """An erased person's identity, an email marked personal, leaves every
    event they made and the proposal they filed, which name their object's id
    instead, alike through both backends (sixth production review
    ERASED-IDENTITY, ADR-0192 decision 4)."""
    assert tee.post("/sandbox/load", {"files": [{"name": "forgotten.yaml", "text": FORGOTTEN}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()
    email = "ann.secret@corp.example"
    ann = tee.post("/v1/request", {"transition": "add", "actor": OP, "type": "Person",
                                   "inputs": {"login": email}})["object_id"]
    note = tee.post("/v1/request", {"transition": "write", "actor": {"id": email}, "type": "Note"})["object_id"]
    filed = tee.post("/v1/request", {"transition": "close", "actor": {"id": email}, "object_id": note,
                                     "propose": True})
    assert filed["kind"] == "satisfied", filed
    proposal = filed["object_id"]
    # before the erasure a proposal's own event names its actor by identity,
    # as every event does, in both backends (D613)
    before = tee.post("/v1/history", {"actor": OP, "id": proposal})["events"]
    assert [e["actor_id"] for e in before] == [email], before
    erased = tee.post("/v1/request", {"transition": "forget", "actor": OP, "object_id": ann,
                                      "inputs": {"reason": "asked"}})
    assert erased["kind"] == "satisfied", erased
    for oid in (note, proposal):
        events = tee.post("/v1/history", {"actor": OP, "id": oid})["events"]
        assert email not in str(events), events
        assert ann in [e["actor_id"] for e in events], events
    assert tee.post("/v1/get", {"id": proposal})["attributes"]["proposer"] == ann
    alike(tee)


def test_an_identity_shows_what_it_is_alike(tee):
    """An identity is not empty, holds no whitespace at its ends nor any but a
    space within, no character that shows nothing, and is not shaped as an
    object's id, else `malformed`; and one differing from another actor's by
    case alone is `identity_taken`, alike through both backends (sixth
    production review IDENTITY, ADR-0192 decision 6)."""
    assert tee.post("/sandbox/load", {"files": [{"name": "held.yaml", "text": HELD}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()

    def issue(key: str) -> dict:
        return tee.post("/v1/request", {"type": "Bot", "transition": "issue", "actor": OP, "inputs": {"key": key}})

    for key in ("", " scout", "scout ", "sc\u00a0out", "sc\u034fout", "sc\ufe0fout", "sc\u3164out",
                "sc\U000e0041out", "sc\u2028out", "sc\ufff9out", "sc\U0001d173out", "staff-7", "bill-2",
                # in any case of its letters (fifteenth production review)
                "Staff-7", "BILL-2",
                # a blank pattern, a vowel that shows nothing, private use and noncharacters (ADR-0194 decision 6)
                "sc\u2800out", "sc\u17b4out", "sc\ue000out", "sc\U000f0000out", "sc\ufdd0out", "sc\U0010fffeout"):
        v = issue(key)
        assert (v["kind"], v.get("reasons")) == ("invalid_input", {"key": "malformed"}), (repr(key), v)
    assert issue("Scout One")["kind"] == "satisfied"
    assert issue("bills-2")["kind"] == "satisfied"
    assert tee.post("/v1/request", {"type": "Staff", "transition": "add", "actor": OP,
                                    "inputs": {"login": "Ana"}})["kind"] == "satisfied"
    v = issue("ana")
    assert (v["kind"], [(f["type"], f["invariant"]) for f in v.get("failures", [])]) == (
        "invariant_violated", [("Staff", "identity_taken"), ("Bot", "identity_taken")]), v
    alike(tee)


CRM = """module: crm
categories: [live, closed]
types:
  Person:
    description: A person.
    tracking: record
    attributes:
      name: { type: string }
    states:
      ACTIVE: { category: live, description: Here. }
      GONE: { category: closed, final: true, description: Gone. }
    conditions:
      unreferenced:
        description: Nothing refers to the person.
        expression: count(r in referrers) == 0
        remedy: dependent
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [name] }
      remove: { kind: external, from: ACTIVE, to: GONE, guards: { unreferenced: deny } }
  Team:
    description: A team a person leads.
    tracking: record
    attributes:
      lead: { reference: Person }
    states:
      OPEN: { category: live, description: Working. }
      DISBANDED: { category: closed, final: true, description: Ended. }
    transitions:
      form: { kind: initial, to: OPEN, required_inputs: [lead] }
      disband: { kind: external, from: OPEN, to: DISBANDED }
  Order:
    description: An order a person places.
    tracking: record
    attributes:
      buyer: { reference: Person }
    states:
      OPEN: { category: live, description: Placed. }
      CLOSED: { category: closed, final: true, description: Done. }
    transitions:
      place: { kind: initial, to: OPEN, required_inputs: [buyer] }
      close: { kind: external, from: OPEN, to: CLOSED }
"""


def test_referrers_through_two_references_alike(tee):
    """`referrers` finds what refers to an object through each reference that
    may name it, and nothing else, alike through both backends, the core
    reading each by its index (seventh production review REFERRERS, ADR-0194
    decision 3)."""
    assert tee.post("/sandbox/load", {"files": [{"name": "crm.yaml", "text": CRM}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()

    def made(tn: str, xn: str, inputs: dict) -> str:
        v = tee.post("/v1/request", {"type": tn, "transition": xn, "actor": OP, "inputs": inputs})
        assert v["kind"] == "satisfied", v
        return v["object_id"]

    people = [made("Person", "add", {"name": f"P{i}"}) for i in range(4)]
    order = made("Order", "place", {"buyer": people[0]})
    team = made("Team", "form", {"lead": people[1]})
    for p in people:
        tee.post("/v1/request", {"object_id": p, "transition": "remove", "actor": OP})
    for p, holder in ((people[0], order), (people[1], team)):
        v = tee.post("/v1/request", {"object_id": p, "transition": "remove", "actor": OP})
        assert (v["kind"], v.get("clause"), v.get("objects")) == ("unsatisfied", "unreferenced", [holder]), v
    alike(tee)


def test_a_migration_may_admit_identity_taken_alike(tee):
    """A version's migration may admit an actor type's `identity_taken`, as a
    store an earlier release left with identities equal but for case needs,
    both checkers taking it (eighth production review CASE-PAIR, ADR-0195
    decision 2)."""
    assert tee.post("/sandbox/load", {"files": [{"name": "held.yaml", "text": HELD}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()
    nxt = (HELD.replace("categories: [live, closed]\n", "categories: [live, closed]\nenumerations:\n  Why: [LEGACY]\n", 1)
           + "migration:\n  description: Identities equal but for case admitted.\n  admit:\n"
           + "    - { invariant: Staff.identity_taken, reason: Why.LEGACY }\n")
    drafted = tee.post("/v1/request", {"actor": OP, "type": "DeclarationChange", "transition": "draft",
                                       "inputs": {"source": {"held": nxt}, "source_ref": "test:admit"}})
    submitted = tee.post("/v1/request", {"actor": OP, "object_id": drafted["object_id"], "transition": "submit"})
    assert submitted["kind"] == "satisfied", submitted
    published = tee.post("/v1/publish", {"actor": OP, "change": drafted["object_id"],
                                         "expected_version": submitted["version"]})
    assert published["verdict"]["kind"] == "satisfied", published
    alike(tee)


def test_a_dimension_kept_twice_is_refused_alike(tee):
    """A metric read keeping one dimension twice is a 400 from both backends
    (seventh production review, ADR-0194 decision 6)."""
    assert tee.post("/sandbox/load", {"files": [{"name": "held.yaml", "text": HELD}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()
    with pytest.raises(Failed):
        tee.post("/v1/metric", {"actor": OP, "name": "Bill.time_in_state", "keep": ["state", "state"]})
    alike(tee)


def test_an_actor_of_another_shape_is_refused_alike(tee):
    """A read's actor that is not an object of an id and a principal is a 400
    from both backends, on every read that takes one (eighth production
    review, ADR-0195 decision 7)."""
    assert tee.post("/sandbox/load", {"files": [{"name": "held.yaml", "text": HELD}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()
    reads = [("/v1/get", {"id": "x"}), ("/v1/lookup", {"source": "s", "value": "v"}),
             ("/v1/declaration", {"type": "Bill"}), ("/v1/tools", {"actor_kind": "agent"}), ("/v1/history", {"id": "x"})]
    for path, body in reads:
        for actor in ([1], "operator", 7, {"id": 7}, {"id": "operator", "role": "x"}):
            with pytest.raises(Failed, match="400"):
                tee.post(path, {**body, "actor": actor})
        # an actor of the shape, or none, is read
        tee.post(path, {**body, "actor": OP})
        tee.post(path, body)
    alike(tee)


def test_an_actor_named_in_another_case_is_that_actor_alike(tee):
    """An actor named by its identity in another case of its ASCII letters is
    that actor, recorded under the identity it holds, as uniqueness compares
    them, and one differing beyond ASCII case is no actor, alike through both
    backends (seventh production review, ADR-0194 decision 5)."""
    assert tee.post("/sandbox/load", {"files": [{"name": "held.yaml", "text": HELD}]})["loaded"]
    tee.post("/sandbox/reset", {})
    tee.found.clear()
    assert tee.post("/v1/request", {"type": "Staff", "transition": "add", "actor": OP,
                                    "inputs": {"login": "Ana.Lee"}})["kind"] == "satisfied"
    v = tee.post("/v1/request", {"type": "Bill", "transition": "record", "actor": {"id": "ANA.LEE"},
                                 "inputs": {"amount": 5}})
    assert v["kind"] == "satisfied", v
    h = tee.post("/v1/history", {"id": v["object_id"]})
    assert [(e["actor_id"], e["actor_kind"]) for e in h["events"]] == [("Ana.Lee", "human")], h
    v = tee.post("/v1/request", {"type": "Bill", "transition": "record", "actor": {"id": "ANA.L\u00c9E"},
                                 "inputs": {"amount": 5}})
    assert (v["kind"], v.get("clause")) == ("unsatisfied", "actor_known"), v
    # a letter outside ASCII compares as written: two actors, not one taken
    assert tee.post("/v1/request", {"type": "Staff", "transition": "add", "actor": OP,
                                    "inputs": {"login": "\u00c9mile"}})["kind"] == "satisfied"
    v = tee.post("/v1/request", {"type": "Bot", "transition": "issue", "actor": OP, "inputs": {"key": "\u00e9mile"}})
    assert v["kind"] == "satisfied", v
    alike(tee)


# a module whose genre another module's book references, and the version
# moving the genre to a category, the book's module referencing it there
# (issue #60)
GENRE_CATALOG = """module: catalog
categories: [live]
types:
  Genre:
    description: A genre.
    tracking: record
    attributes:
      name: { type: string }
    states:
      LISTED: { description: Listed., category: live }
      DROPPED: { description: Dropped., category: closed, final: true }
    transitions:
      add: { kind: initial, to: LISTED, required_inputs: [name], description: Adds a genre. }
      drop: { kind: external, from: LISTED, to: DROPPED, description: Drops it. }
"""
GENRE_SHELF = """module: shelf
imports: { catalog: [Genre] }
categories: [live]
types:
  Book:
    description: A book.
    tracking: record
    attributes:
      title: { type: string }
      genre: { reference: Genre }
    states:
      ON_SHELF: { description: On the shelf., category: live }
      GONE: { description: Given away., category: closed, final: true }
    transitions:
      add: { kind: initial, to: ON_SHELF, required_inputs: [title, genre], description: Adds a book. }
      give: { kind: external, from: ON_SHELF, to: GONE, description: Gives it away. }
"""


def test_a_reference_to_a_type_another_module_moves_follows_it(tee):
    """A reference in one module to a type another module of the version
    moves is no change of type: the dry run gives no `check:migration`
    notice for it through either backend, and the approval carries its value
    to the moved object, alike (issue #60, `flow-format.md` §4.16)."""
    assert tee.post("/sandbox/load", {"files": [
        {"name": "catalog.yaml", "text": GENRE_CATALOG},
        {"name": "shelf.yaml", "text": GENRE_SHELF}]})["loaded"]
    tee.post("/sandbox/reset", {})
    genre = made(tee, "Genre", "add", name="Fiction")
    book = made(tee, "Book", "add", title="Dune", genre=genre)
    tee.found.clear()
    catalog, shelf = GENRE_CATALOG, GENRE_SHELF
    for old, new in [("  Genre:\n    description: A genre.\n",
                      "  Category:\n    description: A category.\n")]:
        assert catalog.count(old) == 1, old
        catalog = catalog.replace(old, new)
    catalog += ("migration:\n  description: A genre is a category.\n"
                "  moved_types:\n    Genre:\n      - to: Category\n")
    for old, new in [("[Genre]", "[Category]"),
                     ("genre: { reference: Genre }", "genre: { reference: Category }")]:
        assert shelf.count(old) == 1, old
        shelf = shelf.replace(old, new)
    c, codes = dry_run(tee, {"catalog": catalog, "shelf": shelf})
    assert "check:migration" not in codes, codes
    assert "mapping:moved_types:Genre.Category" in codes, codes
    approved(tee, c)
    assert tee.post("/v1/get", {"id": book})["attributes"]["genre"] == genre
    assert tee.post("/v1/get", {"id": genre})["type"] == "Category"
    alike(tee)


TICKET = """  Ticket:
    description: A ticket.
    tracking: record
    attributes:
      title: { type: string }
      priority: { type: Priority }
    states:
      OPEN: { description: Open., category: live }
      SHUT: { description: Shut., category: closed, final: true }
    transitions:
      raise: { kind: initial, to: OPEN, required_inputs: [title, priority], description: Raises a ticket. }
      shut: { kind: external, from: OPEN, to: SHUT, description: Shuts it. }
"""
NOTE = """  Note:
    description: A note.
    tracking: record
    attributes:
      text: { type: string }
    states:
      KEPT: { description: Kept., category: live }
      BINNED: { description: Binned., category: closed, final: true }
    transitions:
      write: { kind: initial, to: KEPT, required_inputs: [text], description: Writes a note. }
      bin: { kind: external, from: KEPT, to: BINNED, description: Bins it. }
"""
PRIORITY = "enumerations:\n  Priority: [LOW, HIGH]\n"


def test_a_type_moved_to_another_module_under_its_name_is_the_same_type(tee):
    """A type and its enumeration that another module of the version
    declares under their own names moved there, which is no move: the dry
    run gives no `check:migration` notice that the type is gone, and the
    approval keeps its objects, which take its transitions. A state it drops
    as it moves is refused, as one dropped in place is, though no object is
    in it (ADR-0229 decision 7, issue #114). Both backends alike."""
    head = "categories: [live, closed]\n"
    assert tee.post("/sandbox/load", {"files": [
        {"name": "intake.yaml",
         "text": "module: intake\n" + head + PRIORITY + "types:\n" + TICKET + NOTE}]})["loaded"]
    tee.post("/sandbox/reset", {})
    ticket = made(tee, "Ticket", "raise", title="Leak", priority="HIGH")
    tee.found.clear()
    intake = "module: intake\n" + head + "types:\n" + NOTE
    triage = "module: triage\n" + head + PRIORITY + "types:\n" + TICKET
    dropped = triage
    for old, new in [("      SHUT: { description: Shut.,", "      CLOSED: { description: Closed.,"),
                     ("to: SHUT,", "to: CLOSED,")]:
        assert dropped.count(old) == 1, old
        dropped = dropped.replace(old, new)
    _c, codes = dry_run(tee, {"intake": intake, "triage": dropped})
    assert "check:names" in codes, codes
    c, codes = dry_run(tee, {"intake": intake, "triage": triage})
    assert "check:migration" not in codes, codes
    approved(tee, c)
    took(tee, ticket, "shut")
    alike(tee)


def test_a_type_moved_to_another_module_under_a_new_name_is_not_gone(tee):
    """A type another module moves under a new name, the move declared in
    that module's migration, the one place that names the target: the dry
    run gives no `check:migration` notice that the type is gone from the
    module it left, and the approval moves its objects, which keep their ids
    and take the target's transitions (ADR-0229, issue #117). Both backends
    alike."""
    head = "categories: [live, closed]\n"
    assert tee.post("/sandbox/load", {"files": [
        {"name": "intake.yaml",
         "text": "module: intake\n" + head + PRIORITY + "types:\n" + TICKET + NOTE}]})["loaded"]
    tee.post("/sandbox/reset", {})
    ticket = made(tee, "Ticket", "raise", title="Leak", priority="HIGH")
    tee.found.clear()
    intake = "module: intake\n" + head + "types:\n" + NOTE
    case = TICKET.replace("  Ticket:\n    description: A ticket.\n", "  Case:\n    description: A case.\n")
    assert case != TICKET
    triage = ("module: triage\n" + head + PRIORITY + "types:\n" + case
              + "migration:\n  description: A ticket is a case.\n  moved_types:\n    Ticket: [ { to: Case } ]\n")
    c, codes = dry_run(tee, {"intake": intake, "triage": triage})
    assert "check:migration" not in codes, codes
    approved(tee, c)
    assert tee.post("/v1/get", {"id": ticket})["type"] == "Case"
    took(tee, ticket, "shut")
    alike(tee)


FORMAT_SHELF = """module: shelf
categories: [live]
enumerations:
  Format: [HARDCOVER, PAPERBACK]
types:
  Book:
    description: A book.
    tracking: record
    attributes:
      title: { type: string }
      format: { type: Format }
      formats: { type: "Format[]", optional: true }
    states:
      ON_SHELF: { description: On the shelf., category: live }
      GONE: { description: Given away., category: closed, final: true }
    transitions:
      add: { kind: initial, to: ON_SHELF, required_inputs: [title, format], optional_inputs: [formats], description: Adds a book. }
      give: { kind: external, from: ON_SHELF, to: GONE, description: Gives it away. }
"""


def test_a_version_renaming_an_enumeration_keeps_its_values_alike(tee):
    """A version renaming an enumeration, and dropping a member it maps under
    the new name, carries every value typed by it through either backend
    alike: a book holding the dropped member takes the mapped one, and a book
    holding neither keeps its value with no migration of its own (issue #58,
    ADR-0247 decision 1)."""
    assert tee.post("/sandbox/load", {"files": [{"name": "shelf.yaml", "text": FORMAT_SHELF}]})["loaded"]
    tee.post("/sandbox/reset", {})
    dune = made(tee, "Book", "add", title="Dune", format="HARDCOVER", formats=["HARDCOVER", "PAPERBACK"])
    emma = made(tee, "Book", "add", title="Emma", format="PAPERBACK")
    kim = made(tee, "Book", "add", title="Kim", format="HARDCOVER")
    kim_history = tee.post("/v1/history", {"id": kim})["events"]
    tee.found.clear()
    shelf = FORMAT_SHELF
    for old, new in [("  Format: [HARDCOVER, PAPERBACK]\n", "  Binding: [HARDCOVER]\n"),
                     ("      format: { type: Format }\n", "      format: { type: Binding }\n"),
                     ('"Format[]"', '"Binding[]"')]:
        assert shelf.count(old) == 1, old
        shelf = shelf.replace(old, new)
    shelf += ("migration:\n  description: A format is a binding, and a paperback hard bound.\n"
              "  renamed_enumerations:\n    Format: Binding\n"
              "  removed_members:\n    Binding: { PAPERBACK: HARDCOVER }\n")
    c, codes = dry_run(tee, {"shelf": shelf})
    assert not [x for x in codes if x.startswith(("check:migration", "type_changed:", "required_absent:"))], codes
    assert "mapping:removed_members:Binding.PAPERBACK" in codes, codes
    approved(tee, c)
    assert tee.post("/v1/get", {"id": dune})["attributes"]["formats"] == ["HARDCOVER"]
    assert tee.post("/v1/get", {"id": emma})["attributes"]["format"] == "HARDCOVER"
    assert tee.post("/v1/get", {"id": kim})["attributes"]["format"] == "HARDCOVER"
    assert tee.post("/v1/history", {"id": kim})["events"] == kim_history
    made(tee, "Book", "add", title="Odes", format="HARDCOVER")
    alike(tee)


def test_a_reference_renamed_as_its_referents_type_moves_alike(tee):
    """A reference renamed in the version that moves its referent's type is
    carried through either backend alike (issue #58, ADR-0247 decision 2)."""
    assert tee.post("/sandbox/load", {"files": [
        {"name": "catalog.yaml", "text": GENRE_CATALOG},
        {"name": "shelf.yaml", "text": GENRE_SHELF}]})["loaded"]
    tee.post("/sandbox/reset", {})
    genre = made(tee, "Genre", "add", name="Fiction")
    book = made(tee, "Book", "add", title="Dune", genre=genre)
    tee.found.clear()
    catalog = GENRE_CATALOG.replace("  Genre:\n    description: A genre.\n",
                                    "  Category:\n    description: A category.\n")
    catalog += ("migration:\n  description: A genre is a category.\n"
                "  moved_types:\n    Genre:\n      - to: Category\n")
    shelf = GENRE_SHELF
    for old, new in [("[Genre]", "[Category]"),
                     ("      genre: { reference: Genre }\n", "      category: { reference: Category }\n"),
                     ("required_inputs: [title, genre]", "required_inputs: [title, category]")]:
        assert shelf.count(old) == 1, old
        shelf = shelf.replace(old, new)
    shelf += ("migration:\n  description: A book's genre is its category.\n"
              "  renamed_attributes:\n    Book: { genre: category }\n")
    c, codes = dry_run(tee, {"catalog": catalog, "shelf": shelf})
    assert "check:names" not in codes and "check:migration" not in codes, codes
    approved(tee, c)
    got = tee.post("/v1/get", {"id": book})["attributes"]
    assert got.get("category") == genre and "genre" not in got, got
    assert tee.post("/v1/get", {"id": genre})["type"] == "Category"
    alike(tee)


def test_a_moved_objects_reads_name_the_type_it_was_of_alike(tee):
    """After a version merges `Genre` into a `Category` the version before
    declared too, `get`, `history` and `events` answer beside each
    `declaration_version` the type the object was of under it, `Genre`, so
    the pair names the declaration its values were written under, through
    either backend alike, a version moving nothing after it (issue #61,
    ADR-0244)."""
    category = GENRE_CATALOG.split("types:\n", 1)[1].replace(
        "  Genre:\n    description: A genre.\n",
        "  Category:\n    description: A category.\n").replace(
        "Adds a genre.", "Adds a category.")
    assert "Category" in category
    assert tee.post("/sandbox/load", {"files": [
        {"name": "catalog.yaml", "text": GENRE_CATALOG + category}]})["loaded"]
    tee.post("/sandbox/reset", {})
    genre = made(tee, "Genre", "add", name="Fiction")
    tee.found.clear()
    merged = GENRE_CATALOG.split("  Genre:\n", 1)[0] + category + (
        "migration:\n  description: A genre is a category.\n"
        "  moved_types:\n    Genre:\n      - to: Category\n")
    later = GENRE_CATALOG.split("  Genre:\n", 1)[0] + category.replace(
        "    description: A category.\n",
        "    description: A category of books.\n")
    for version, text in [(2, merged), (3, later)]:
        c, codes = dry_run(tee, {"catalog": text})
        approved(tee, c)
        got = tee.post("/v1/get", {"id": genre})
        assert (got["type"], got["declaration_type"],
                got["declaration_version"]) == ("Category", "Genre", 1), got
        declared = tee.post("/v1/declaration", {
            "type": got["declaration_type"],
            "version": got["declaration_version"]})
        assert declared["description"] == "A genre.", declared
        history = tee.post("/v1/history", {"id": genre})["events"]
        assert [(e["declaration_type"], e["declaration_version"])
                for e in history] == [("Genre", 1), ("Genre", 1)], history
        events = tee.post("/v1/events", {
            "positions": [e["position"] for e in history]})["events"]
        assert [e["declaration_type"] for e in events] == ["Genre", "Genre"]
        alike(tee)
    poetry = made(tee, "Category", "add", name="Poetry")
    got = tee.post("/v1/get", {"id": poetry})
    assert (got["declaration_type"], got["declaration_version"]) == (
        "Category", 3), got
    alike(tee)


# a card whose title is a column and whose tags are a stored set, and an order
# whose lines are the derived end of a composite pair, each transition of a
# line writing on the order; each one's sign-off fresh while nothing its
# guard reads changed since (issue #59)
CARD_TAGS = """module: cards
categories: [live]
types:
  Card:
    description: A card, signed off before it is closed.
    tracking: record
    attributes:
      title: { type: string }
      tags: { type: "string[]", optional: true }
      signed_at: { type: event, optional: true }
    states:
      OPEN: { description: Open., category: live }
      DONE: { description: Done., category: closed, final: true }
    conditions:
      fresh:
        description: It is signed off, and neither its title nor its tags changed since.
        expression: signed_at is not null and not changed_since([title, tags], signed_at)
        remedy: delegable
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [title], description: Opens a card. }
      retitle: { kind: internal, from: OPEN, required_inputs: [title], description: Retitles it. }
      tag: { kind: internal, from: OPEN, required_inputs: [tags], description: Sets its tags. }
      sign:
        kind: internal
        from: OPEN
        description: Signs the card off as it stands.
        effect:
          - assign: { location: signed_at, expr: this_event }
      close:
        kind: external
        from: OPEN
        to: DONE
        description: Closes a signed-off card.
        guards:
          fresh: deny
"""
ORDER_LINES = """module: orders
categories: [live]
types:
  Order:
    description: An order, signed off before it is closed.
    tracking: record
    attributes:
      price: { type: int }
      signed_at: { type: event, optional: true }
      lines:
        reference: "Line[]"
        aggregation: composite
        opposite: order
        description: Its lines.
        survives: [close]
    states:
      OPEN: { description: Open., category: live }
      DONE: { description: Done., category: closed, final: true }
    conditions:
      fresh:
        description: It is signed off, and neither its price nor its lines changed since.
        expression: signed_at is not null and not changed_since([price, lines], signed_at)
        remedy: delegable
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [price], description: Opens an order. }
      add_line:
        kind: internal
        from: OPEN
        description: Adds a line.
        inputs:
          text: { type: string, description: The line's text. }
        effect:
          - create: { type: Line, transition: add, inputs: { order: this, text: inputs.text } }
      sign:
        kind: internal
        from: OPEN
        description: Signs the order off as it stands.
        effect:
          - assign: { location: signed_at, expr: this_event }
      close:
        kind: external
        from: OPEN
        to: DONE
        description: Closes a signed-off order.
        guards:
          fresh: deny
  Line:
    description: A line of an order.
    tracking: record
    attributes:
      order: { reference: Order, opposite: lines }
      text: { type: string }
    states:
      LIVE: { description: Live., category: live }
      GONE: { description: Gone., category: closed, final: true }
    transitions:
      add: { kind: initial, to: LIVE, only_via: [Order.add_line], required_inputs: [order, text], description: Adds a line. }
      edit: { kind: internal, from: LIVE, required_inputs: [text], description: Edits the line. }
      drop: { kind: external, from: LIVE, to: GONE, description: Drops the line. }
"""
TITLE_RENAMED = [("      title: { type: string }\n", "      heading: { type: string }\n"),
                 ("changed_since([title,", "changed_since([heading,"),
                 ("required_inputs: [title], description: Opens",
                  "required_inputs: [heading], description: Opens"),
                 ("required_inputs: [title], description: Retitles",
                  "required_inputs: [heading], description: Retitles")]
TAGS_RENAMED = [('      tags: { type: "string[]", optional: true }\n',
                 '      keywords: { type: "string[]", optional: true }\n'),
                (" tags], signed_at)", " keywords], signed_at)"),
                ("required_inputs: [tags]", "required_inputs: [keywords]")]
LINES_RENAMED = [('      lines:\n        reference: "Line[]"\n',
                  '      items:\n        reference: "Line[]"\n'),
                 (" lines], signed_at)", " items], signed_at)"),
                 ("      order: { reference: Order, opposite: lines }\n",
                  "      order: { reference: Order, opposite: items }\n")]
PRICE_RENAMED = [("      price: { type: int }\n", "      amount: { type: int }\n"),
                 ("changed_since([price,", "changed_since([amount,"),
                 ("required_inputs: [price]", "required_inputs: [amount]")]
# each kind of rename: its module, its text, its type, the renames and the
# text each changes, and the name its new invariant reads, kept and renamed
RENAMED_KINDS = {
    "a column": ("cards", CARD_TAGS, "Card", {"title": "heading"},
                 TITLE_RENAMED, ("title", "heading")),
    "a stored set": ("cards", CARD_TAGS, "Card", {"tags": "keywords"},
                     TAGS_RENAMED, ("tags", "keywords")),
    "a derived end": ("orders", ORDER_LINES, "Order", {"lines": "items"},
                      LINES_RENAMED, ("lines", "items")),
    "a derived end beside a column": (
        "orders", ORDER_LINES, "Order", {"lines": "items", "price": "amount"},
        LINES_RENAMED + PRICE_RENAMED, ("lines", "items")),
}


def signed_then_changed(tee, kind: str) -> str:
    """The kind's module loaded, and its object signed off and then changed
    in what the kind renames: an order whose line is edited, a card retitled
    or a card tagged."""
    module, text = RENAMED_KINDS[kind][:2]
    load(tee, module, text)
    if module == "orders":
        order = made(tee, "Order", "open", price=10)
        line = took(tee, order, "add_line", text="a")["created"][0]
        took(tee, order, "sign")
        took(tee, line, "edit", text="b")
        return order
    card = made(tee, "Card", "open", title="Plan")
    took(tee, card, "sign")
    if kind == "a column":
        took(tee, card, "retitle", title="Plan B")
    else:
        took(tee, card, "tag", tags=["urgent"])
    return card


def renaming(kind: str, rename: bool = True, invariant: bool = False) -> dict:
    """The kind's next version as a change's source: what it renames
    renamed, or its names kept, and, where `invariant` says, a new invariant
    reading `changed_since` of the renamed name."""
    module, text, tn, renames, swaps, (kept, new) = RENAMED_KINDS[kind]
    if rename:
        for old, to in swaps:
            assert text.count(old) == 1, old
            text = text.replace(old, to)
    if invariant:
        read = new if rename else kept
        at = "    conditions:\n"
        assert text.count(at) == 1
        text = text.replace(at, (
            "    invariants:\n      unchanged_since_signed:\n"
            "        description: Nothing it reads changed after its sign-off.\n"
            f"        expression: signed_at is null or not changed_since([{read}], signed_at)\n"
        ) + at)
    if rename:
        pairs = ", ".join(f"{a}: {b}" for a, b in renames.items())
        text += ("migration:\n  description: Its attributes renamed.\n"
                 f"  renamed_attributes:\n    {tn}: {{ {pairs} }}\n")
    return {module: text}


@pytest.mark.parametrize("kind", sorted(RENAMED_KINDS))
def test_a_renamed_attributes_write_index_is_carried_alike(tee, kind):
    """A rename of a column, a stored set or a composite derived end, the
    last alone and beside a renamed column, carries the attribute's write
    index through both backends alike, in the dry run's simulation as in the
    approval: the object changed after its sign-off keeps its `close`
    refused, and the dry run reports nothing gained or lost
    (`storage-schema.md` §10, issue #59)."""
    oid = signed_then_changed(tee, kind)
    tee.found.clear()

    def close() -> dict:
        # refused, so it changes no object
        return tee.post("/v1/request", {"actor": OP, "object_id": oid,
                                        "transition": "close", "inputs": {}})
    before = close()
    assert (before["kind"], before["clause"]) == ("unsatisfied", "fresh"), before
    c, codes = dry_run(tee, renaming(kind))
    moved = sorted(code for code in codes
                   if code.startswith(("gained:", "lost:")))
    assert moved == [], moved
    approved(tee, c)
    after = close()
    assert (after["kind"], after.get("clause")) == ("unsatisfied", "fresh"), after
    alike(tee)


@pytest.mark.parametrize("rename", [False, True])
@pytest.mark.parametrize("kind", ["a column", "a stored set", "a derived end"])
def test_a_new_invariant_over_a_renamed_attribute_reads_its_writes_alike(
        tee, kind, rename):
    """A version adding an invariant that reads `changed_since` of a renamed
    attribute is judged on the writes the rename carries, through both
    backends alike: the object changed after its sign-off is a decision, as
    it is where the version keeps the name, and the approval is refused, so
    the publish installs no violation nobody admitted (ADR-0146)."""
    oid = signed_then_changed(tee, kind)
    tn = RENAMED_KINDS[kind][2]
    tee.found.clear()
    c, _codes = dry_run(tee, renaming(kind, rename, invariant=True))
    report = tee.post("/v1/publish", {"actor": OP, "change": c,
                                      "dry_run": True})["report"]
    assert not report["accepted"], report
    code = f"invariant:{tn}.unchanged_since_signed"
    assert report["affected"].get(code) == [oid], report["findings"]
    assert tee.post("/v1/request", {"transition": "submit", "actor": OP,
                                    "object_id": c})["kind"] == "satisfied"
    version = tee.post("/v1/get", {"id": c})["version"]
    v = tee.post("/v1/publish", {"actor": OP, "change": c,
                                 "expected_version": version})
    assert (v["verdict"]["kind"], v["verdict"].get("clause")) == (
        "unsatisfied", "decision_unresolved"), v
    alike(tee)


NOTES = """module: hr
categories: [live, closed]
types:
  Note:
    description: A note.
    tracking: record
    states:
      KEPT: { description: Kept., category: closed, final: true }
    transitions:
      keep: { kind: initial, to: KEPT }
"""


def jobs(before: str) -> str:
    """`NOTES` with an owned job whose history before a freeze is open."""
    return NOTES + (
        "  Job:\n    description: A job.\n"
        f"    history: {{ before: {before} }}\n    tracking: record\n"
        "    attributes:\n      title: { type: string }\n"
        "    states:\n      OPEN: { description: Open., category: live }\n"
        "      DONE: { description: Done., category: closed, final: true }\n"
        "    transitions:\n"
        "      open: { kind: initial, to: OPEN, required_inputs: [title] }\n"
        "      finish: { kind: external, from: [OPEN], to: DONE }\n")


def test_a_history_opens_once_on_a_freeze_already_past_alike(tee):
    """A type's history opens once, on a freeze already past, alike through
    both backends (ADR-0272 decision 5): a freeze after the publish is
    refused; one past opens; and a type removed, its history so closed,
    cannot open it again when a later version declares it anew."""
    load(tee, "hr", NOTES)
    tee.post("/sandbox/clock", {"set": "2026-10-02T00:00:00Z"})
    tee.found.clear()

    def fatal(text: str, ref: str) -> list:
        c = change(tee, "draft", source={"hr": text}, source_ref=ref)
        report = tee.post("/v1/publish", {"actor": OP, "change": c["object_id"],
                                          "dry_run": True})["report"]
        return [f["code"] for f in report["findings"]
                if f["severity"] == "fatal"]

    assert fatal(jobs("2026-10-03T00:00:00Z"), "git:hr@2") == [
        "history_after_publish:Job"]
    for ref, text in (("git:hr@3", jobs("2026-10-01T00:00:00Z")),
                      ("git:hr@4", NOTES)):
        c = change(tee, "draft", source={"hr": text}, source_ref=ref)
        approved(tee, c["object_id"])
    assert fatal(jobs("2026-10-01T00:00:00Z"), "git:hr@5") == [
        "history_closed:Job"]
    alike(tee)


TEAMS = NOTES + """  Team:
    description: A team, kept by the legacy system.
    mirror: true
    tracking: record
    attributes:
      code: { type: string, external: hr }
    states:
      ACTIVE: { description: Active., category: live }
"""


def test_a_retired_type_takes_no_import_alike(tee):
    """A mirror a version retires takes no import, alike through both
    backends: nothing creates or changes a retired type's objects
    (`storage-schema.md` §10)."""
    load(tee, "hr", TEAMS)
    tee.found.clear()

    def team(key: str) -> dict:
        return tee.post("/v1/import_batch", {"actor": OP, "batch": {"objects": [
            {"type": "Team", "legacy_key": key, "state": "ACTIVE",
             "attributes": {"code": key}}]}})

    assert team("T-1")["written"] == 1
    c = change(tee, "draft", source={"hr": NOTES + "migration:\n  description: "
                                     "Teams are no longer kept.\n  retired_types:\n"
                                     "    Team: Teams are no longer kept.\n"},
               source_ref="git:hr@2")
    approved(tee, c["object_id"])
    refused = team("T-2")
    assert refused["written"] == 0 and refused["refused_types"] == ["Team"], refused
    assert "Team is retired" in refused["refusal"]["reason"], refused
    alike(tee)


BINDINGS = """module: catalog
categories: [live, closed]
enumerations:
  Format: [HARDCOVER, PAPERBACK]
  Binding: [SEWN, GLUED]
types:
  Genre:
    description: A genre.
    tracking: record
    attributes:
      name: { type: string }
      format: { type: Format, optional: true }
    states:
      LISTED: { description: Listed., category: live }
      DROPPED: { description: Dropped., category: closed, final: true }
    transitions:
      add: { kind: initial, to: LISTED, required_inputs: [name], optional_inputs: [format], description: Adds a genre. }
      drop: { kind: external, from: LISTED, to: DROPPED, description: Drops it. }
  Category:
    description: A category.
    tracking: record
    attributes:
      name: { type: string }
      binding: { type: Binding, optional: true }
    states:
      LISTED: { description: Listed., category: live }
      DROPPED: { description: Dropped., category: closed, final: true }
    transitions:
      add: { kind: initial, to: LISTED, required_inputs: [name], optional_inputs: [binding], description: Adds a category. }
      drop: { kind: external, from: LISTED, to: DROPPED, description: Drops it. }
"""


def test_a_move_giving_what_its_target_cannot_hold_is_worded_alike(tee):
    """A move giving an attribute a member of another enumeration refuses the
    publish, its message naming the value's kind and the declared type as the
    flow format writes them, through both backends alike."""
    assert tee.post("/sandbox/load", {"files": [{"name": "catalog.yaml", "text": BINDINGS}]})["loaded"]
    tee.post("/sandbox/reset", {})
    made(tee, "Genre", "add", name="Fiction", format="Format.PAPERBACK")
    tee.found.clear()
    v2 = BINDINGS.replace(
        "  Genre:\n    description: A genre.\n    tracking: record\n    attributes:\n      name: { type: string }\n      format: { type: Format, optional: true }\n    states:\n      LISTED: { description: Listed., category: live }\n      DROPPED: { description: Dropped., category: closed, final: true }\n    transitions:\n      add: { kind: initial, to: LISTED, required_inputs: [name], optional_inputs: [format], description: Adds a genre. }\n      drop: { kind: external, from: LISTED, to: DROPPED, description: Drops it. }\n", "")
    v2 += ("migration:\n  description: A genre is a category.\n"
           "  moved_types:\n    Genre:\n      - to: Category\n        attributes: { binding: format }\n")
    c = change(tee, "draft", source={"catalog": v2}, source_ref="git:case@2")["object_id"]
    # the tee answers as the core does and compares no message, so the runner's report is read from its own server
    body = {"actor": OP, "change": c, "dry_run": True}
    want = [("mapping:moved_types:Genre.Category.binding", "the move of Genre to Category gives binding what it "
             "cannot hold: a member of an enumeration where Binding is held")]
    for report in (tee.post("/v1/publish", body)["report"], raw(tee.runner, "POST", "/v1/publish", body)[1]["report"]):
        assert [(f["code"], f["message"]) for f in report["findings"] if f["severity"] == "fatal"] == want, report
    alike(tee)


RENAMED_MEMOS = """module: memos
categories: [live, closed]
types:
  Memo:
    description: A memo.
    tracking: record
    attributes:
      name: { type: string, optional: true }
    states:
      OPEN: { description: Open., category: live }
      FILED: { description: Filed., category: closed, final: true }
    transitions:
      write: { kind: initial, to: OPEN, optional_inputs: [name], description: Writes a memo. }
      file: { kind: external, from: OPEN, to: FILED, description: Files it. }
"""


def test_a_rename_of_what_the_installed_version_lacks_carries_nothing_alike(tee):
    """A version renaming an attribute an earlier version removed renames
    nothing: the dry run notices the entry, and the approval leaves the new
    attribute absent and the removed value unwritten, through both backends
    alike (F2)."""
    assert tee.post("/sandbox/load", {"files": [{"name": "memos.yaml", "text": RENAMED_MEMOS}]})["loaded"]
    tee.post("/sandbox/reset", {})
    memo = made(tee, "Memo", "write", name="x")
    tee.found.clear()
    v2 = RENAMED_MEMOS.replace("      name: { type: string, optional: true }\n", "      title: { type: string, optional: true }\n"
                       ).replace("optional_inputs: [name]", "optional_inputs: [title]")
    approved(tee, change(tee, "draft", source={"memos": v2}, source_ref="git:memos@2")["object_id"])
    v3 = v2.replace("      title: { type: string, optional: true }\n",
                    "      title: { type: string, optional: true }\n      alias: { type: string, optional: true }\n")
    v3 += "migration:\n  description: The name is an alias.\n  renamed_attributes:\n    Memo: { name: alias }\n"
    c, codes = dry_run(tee, {"memos": v3})
    assert "migration_not_applicable:renamed_attributes:Memo.name" in codes, codes
    approved(tee, c)
    assert tee.post("/v1/get", {"id": memo})["attributes"].get("alias") is None
    alike(tee)


def test_an_admit_no_violation_needs_is_a_notice_alike(tee):
    """An `admit` no object's violation needs is a notice, but one the
    installed version's migration holds unchanged, on both runners
    (publish-and-import.md §2, ADR-0299, D739): a fleet whose one robot is
    graded, published with an admit of `graded_when_ready`, and published
    again unchanged."""
    load(tee, "fleet", FLEET_V1)
    made(tee, "Robot", "add", serial="R1", grade="A")
    tee.found.clear()
    text = fleet_v2(True, True, True)
    c, codes = dry_run(tee, {"fleet": text})
    assert "admit_unused:Robot.graded_when_ready" in codes, codes
    approved(tee, c)
    _c, codes = dry_run(tee, {"fleet": text})
    assert "admit_unused:Robot.graded_when_ready" not in codes, codes
    alike(tee)


def test_a_standing_admission_covers_only_the_invariant_it_admitted_alike(tee):
    """A standing admission covers its invariant while the version leaves it
    unchanged, compared parsed; changed, it is discharged and the violation
    is a decision again, on both runners (publish-and-import.md §1,
    ADR-0299, D740)."""
    load(tee, "fleet", FLEET_V1)
    made(tee, "Robot", "add", serial="R2")
    tee.found.clear()
    approved(tee, dry_run(tee, {"fleet": fleet_v2(True, True, True)})[0])
    was = '"state != Robot.READY or grade is not null"'
    spaced = fleet_v2(True, True, False).replace(
        was, '"state  !=  Robot.READY or grade is not null"')
    _c, codes = dry_run(tee, {"fleet": spaced})
    assert "invariant:Robot.graded_when_ready" not in codes, codes
    changed = fleet_v2(True, True, False).replace(
        was, '"state != Robot.READY or (grade is not null and serial is not null)"')
    _c, codes = dry_run(tee, {"fleet": changed})
    assert {"invariant:Robot.graded_when_ready",
            "discharged:Robot.graded_when_ready"} <= codes, codes
    alike(tee)


# contacts in a group, which notes the name one tells it, and an item of the
# group's, each type with a rule
GROUPED = """module: crm
categories: [live, closed]
enumerations:
  Name: [ANA]
types:
  Contact:
    description: A contact.
    tracking: record
    attributes:
      name: { type: Name, optional: true, personal: true, indexed: true }
      nick: { type: string, optional: true, personal: true }
      group: { reference: Group, optional: true, opposite: members }
    states:
      ACTIVE: { category: live, description: Active. }
      GONE: { category: closed, final: true, description: Gone. }
    derived_attributes:
      known: { expression: name is not null, description: Whether it is named. }
      told: { expression: known, description: Whether it is known. }
    invariants:
      rule: { description: A rule., expression: 'CONTACT' }
    transitions:
      add: { kind: initial, to: ACTIVE, optional_inputs: [name, nick, group], description: Adds one. }
      tell: { kind: internal, from: [ACTIVE], description: Tells its group its name., effect: [ { call: { target: group, transition: note, inputs: { who: name } } } ] }
      leave: { kind: external, from: [ACTIVE], to: GONE, description: Leaves. }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets them. }
  Group:
    description: A group.
    tracking: record
    attributes:
      label: { type: string }
      owner: { reference: Contact, optional: true }
      members: { reference: 'Contact[]', opposite: group }
      last: { type: Name, optional: true, personal: true }
    states:
      ACTIVE: { category: live, description: Active. }
      IDLE: { category: live, REQUIRED description: Idle. }
      GONE: { category: closed, final: true, description: Gone. }
    invariants:
      rule: { description: A rule., expression: 'GROUP' }
    conditions:
      noted: { description: It was told a name., expression: last is not null, remedy: self_serviceable }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [label], description: Adds one. }
      note: { kind: internal, from: [ACTIVE], inputs: { who: { type: Name } }, only_via: [Contact.tell], description: Notes a name., effect: [ { assign: { location: last, expr: inputs.who } } ] }
      own: { kind: internal, from: [ACTIVE], required_inputs: [owner], description: Gives it an owner. }
      relabel: { kind: internal, from: [ACTIVE, IDLE], required_inputs: [label], description: Labels it again. }
      rest: { kind: external, from: [ACTIVE], to: IDLE, guards: { noted: deny }, description: Rests. }
      leave: { kind: external, from: [IDLE], to: GONE, description: Leaves. }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets it. }
  Item:
    description: An item.
    tracking: record
    attributes:
      group: { reference: Group }
    states:
      ACTIVE: { category: live, description: Active. }
      GONE: { category: closed, final: true, description: Gone. }
    invariants:
      rule: { description: A rule., expression: 'ITEM' }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [group], description: Adds one. }
      leave: { kind: external, from: [ACTIVE], to: GONE, description: Leaves. }
"""

# each rule that breaks where a contact's name is erased: the placeholder of
# `GROUPED` it takes, and the rule
RULES = {
    "its own": (
        "CONTACT", "name is not null"),
    "its own, by this": (
        "CONTACT", "this.name is not null"),
    "a derived attribute": (
        "CONTACT", "known"),
    "a derived attribute of one": (
        "CONTACT", "told"),
    "a reference": (
        "GROUP", "owner is null or owner.name is not null"),
    "a reference's derived attribute": (
        "GROUP", "owner is null or owner.told"),
    "each member": (
        "GROUP", "all(c in members: c.name is not null)"),
    "a count of members": (
        "GROUP",
        "count(c in members) == count(c in members where c.name "
        "is not null)"),
    "another contact's": (
        "CONTACT",
        "none(c in Contact where c.group == group and (c.name is "
        "null) != (name is null))"),
    "two references": (
        "ITEM",
        "group.owner is null or group.owner.name is not null"),
    "a reference's members": (
        "ITEM", "all(c in group.members: c.name is not null)"),
    "a copy": (
        "GROUP", "state != IDLE or last is not null"),
    "a copy's interval": (
        "GROUP",
        "state != IDLE or any(i in this.intervals(last) where "
        "i.value is not null)"),
    "its own interval": (
        "CONTACT",
        "any(i in this.intervals(name) where i.value is not null)"),
    "a reference's copy": (
        "ITEM",
        "group.state != Group.IDLE or group.last is not null"),
    "a state's requirement": (
        "REQUIRED ", "required_attributes: [last], "),
}


def _ruled(case: str, also: str = "") -> str:
    """`GROUPED` with one rule in its place, or that rule with more, and the
    rest holding."""
    at, rule = RULES[case]
    if also:
        rule = rule.replace("[last]", "[label, last]") if at == "REQUIRED " \
            else f"({rule}) and {also}"
    text = GROUPED.replace(at, rule)
    for other in ("CONTACT", "GROUP", "ITEM"):
        if other != at:
            text = text.replace(other, "1 == 1")
    return text.replace("REQUIRED ", "")


@pytest.mark.parametrize("publishes", [False, True])
@pytest.mark.parametrize("case", RULES)
def test_an_erasure_admits_each_rule_it_breaks_alike(tee, case, publishes):
    """An erasure, or the publish that completes one, admits each rule it
    breaks on the object it fails on, however the rule reads what was
    erased, on both runners (DESIGN.md §8), as the next version, which
    changes the rule, notes the admission discharged."""
    text = _ruled(case)
    mark = "name: { type: Name, optional: true, personal: true, "
    unmarked = text.replace(mark, "name: { type: Name, optional: true, ")
    assert unmarked != text
    load(tee, "crm", unmarked if publishes else text)

    def took(oid: str, xn: str, **inputs) -> None:
        v = tee.post("/v1/request", {"transition": xn, "actor": OP,
                                     "object_id": oid, "inputs": inputs})
        assert v["kind"] == "satisfied", v

    group = made(tee, "Group", "add", label="x")
    ana, bo = (made(tee, "Contact", "add", name="ANA", nick="a", group=group)
               for _ in range(2))
    item = made(tee, "Item", "add", group=group)
    took(group, "own", owner=ana)
    took(ana, "tell")
    took(group, "rest")
    took(bo, "leave")
    tee.found.clear()
    took(ana, "forget", reason="asked")
    if publishes:
        approved(tee, dry_run(tee, {"crm": text})[0])
    for oid in (ana, bo, group, item):
        tee.post("/v1/history", {"actor": OP, "id": oid})
    took(group, "relabel", label="y")
    _c, codes = dry_run(tee, {"crm": _ruled(case, "2 == 2")})
    assert any(c.startswith("discharged:") for c in codes), codes
    alike(tee)



# each rule of a group whose contact's erasure relabels it "gone", and whether
# the erasure is taken, admitting it: only where the rule holds with what the
# erasure redacted put back
EFFECTS = {
    "reading none of it": ('label != "gone"', False),
    "reading it too": (
        'label != "gone" and (owner is null or owner.name is null or '
        'owner.name is not null)', False),
    "broken by both": ('label != "gone" or owner.name is not null', True),
}


@pytest.mark.parametrize("case", EFFECTS)
def test_an_erasure_admits_no_rule_its_own_effect_breaks_alike(tee, case):
    """An erasure admits a rule only where what it redacted breaks it: one
    its own effect breaks, reading what it erased or not, refuses the
    erasure, on both runners (DESIGN.md §8, F2)."""
    rule, admits = EFFECTS[case]
    text = GROUPED.replace("GROUP", rule).replace("CONTACT", "1 == 1").replace(
        "ITEM", "1 == 1").replace("REQUIRED ", "").replace(
        "forget: { kind: erasure, inputs: { reason: { type: string } }, "
        "description: Forgets them. }",
        "forget: { kind: erasure, inputs: { reason: { type: string } }, "
        "description: Forgets them., effect: [ { call: { target: group, "
        "transition: relabel, inputs: { label: '\"gone\"' } } } ] }")
    load(tee, "crm", text)
    group = made(tee, "Group", "add", label="x")
    ana = made(tee, "Contact", "add", name="ANA", nick="a", group=group)
    took(tee, group, "own", owner=ana)
    v = tee.post("/v1/request", {"transition": "forget", "actor": OP,
                                 "object_id": ana,
                                 "inputs": {"reason": "asked"}})
    assert v["kind"] == ("satisfied" if admits else "invariant_violated"), v
    for oid in (ana, group):
        tee.post("/v1/history", {"actor": OP, "id": oid})
    alike(tee)


# each rule of a group, and the effect of its contact's erasure, by which the
# erasure is refused, or taken and the rule admitted: an effect writing again
# what the erasure took, or taking another element out of a set it thinned,
# breaks the rule whatever the erasure took
MARKED = {
    "a copy written again": (
        "last is null or last != Name.BO",
        "call: { target: group, transition: mark, inputs: { who: Name.BO } }",
        False),
    "another element taken out": (
        "state != IDLE or any(n in names where n == Name.BO)",
        "call: { target: group, transition: unstamp }", False),
    "its element taken out": (
        "state != IDLE or any(n in names where n == Name.ANA)",
        "call: { target: group, transition: stamp }", True),
}


@pytest.mark.parametrize("case", MARKED)
def test_an_erasure_puts_back_only_what_it_took_alike(tee, case):
    """An erasure admits a rule where what it took, put back where nothing
    wrote it since, makes the rule hold, every other write standing, on
    both runners (DESIGN.md §8, F2)."""
    rule, effect, admits = MARKED[case]
    note = "effect: [ { assign: { location: last, expr: inputs.who } } ] }"
    last = "last: { type: Name, optional: true, personal: true }"
    forget = "description: Forgets them. }"
    text = GROUPED.replace("GROUP", rule).replace("CONTACT", "1 == 1").replace(
        "ITEM", "1 == 1").replace("REQUIRED ", "")
    for was, now in (
            ("Name: [ANA]", "Name: [ANA, BO]"),
            (forget, forget[:-2] + f", effect: [ {{ {effect} }} ] }}"),
            (note, note[:-4] + ", { add: { location: names, expr: inputs.who }"
             " } ] }"),
            (last, last + "\n      names: { type: 'Name[]', personal: true }"),
            ("      relabel: {",
             "      mark: { kind: internal, from: [ACTIVE, IDLE], inputs: {"
             " who: { type: Name } }, description: Marks a name., effect: [ {"
             " assign: { location: last, expr: inputs.who } } ] }\n"
             "      stamp: { kind: internal, from: [ACTIVE, IDLE], description:"
             " Stamps the second name., effect: [ { add: { location: names,"
             " expr: Name.BO } } ] }\n"
             "      unstamp: { kind: internal, from: [ACTIVE, IDLE],"
             " description: Unstamps it., effect: [ { remove: { location:"
             " names, expr: Name.BO } } ] }\n      relabel: {")):
        assert text.count(was) == 1, was
        text = text.replace(was, now)
    load(tee, "crm", text)
    group = made(tee, "Group", "add", label="x")
    ana = made(tee, "Contact", "add", name="ANA", group=group)
    took(tee, group, "stamp")
    took(tee, ana, "tell")
    took(tee, group, "rest")
    v = tee.post("/v1/request", {"transition": "forget", "actor": OP,
                                 "object_id": ana,
                                 "inputs": {"reason": "asked"}})
    assert v["kind"] == ("satisfied" if admits else "invariant_violated"), v
    for oid in (ana, group):
        tee.post("/v1/history", {"actor": OP, "id": oid})
    alike(tee)

# a person, each of whose attributes a version drops and a later one adds, a
# rule of the person's, and another type
LAPSED = """module: crm
categories: [live, closed]
enumerations: { Tier: [GOLD, SILVER] }
types:
  Person:
    description: A person.
    tracking: record
    attributes:
      name: { type: string }
      nick: { type: string, optional: true }
      tier: { type: Tier, optional: true }
      tags: { type: "string[]", optional: true }
    states:
      ON: { category: live, description: On. }
      OFF: { category: closed, final: true, description: Off. }
    invariants:
      rule: { description: A rule., expression: 'RULE' }
    transitions:
      join: { kind: initial, to: ON, required_inputs: [name], optional_inputs: [nick, tier, tags], description: Joins. }
      leave: { kind: external, from: [ON], to: OFF, description: Leaves. }
    metrics:
      tiers: { description: Spans by tier., source: intervals(tier), item: i, dimensions: { held: i.value }, expression: count() }
  Note:
    description: A note.
    tracking: record
    attributes:
      text: { type: string }
    states:
      ON: { category: live, description: On. }
      OFF: { category: closed, final: true, description: Off. }
    transitions:
      write: { kind: initial, to: ON, required_inputs: [text], description: Writes one. }
      shelve: { kind: external, from: [ON], to: OFF, description: Shelves it. }
"""


def _edited(text: str, *edits: tuple[str, str], migration: str = "") -> str:
    for old, new in edits:
        assert text.count(old) == 1, old
        text = text.replace(old, new)
    return text + (f"migration:\n  description: A change.\n{migration}"
                   if migration else "")


def _lapsed(*edits: tuple[str, str], rule: str = "1 == 1",
            migration: str = "") -> str:
    return _edited(LAPSED.replace("RULE", rule), *edits, migration=migration)


NICK = ("      nick: { type: string, optional: true }\n", "")
TIER = ("      tier: { type: Tier, optional: true }\n", "")
TAGS = ("      tags: { type: \"string[]\", optional: true }\n", "")
NO_NICK = _lapsed(NICK, ("[nick, tier, tags]", "[tier, tags]"))
NO_TIER = _edited(
    _lapsed(TIER, ("[nick, tier, tags]", "[nick, tags]")).split(
        "    metrics:")[0] + LAPSED[LAPSED.index("  Note:"):])
NO_TAGS = _lapsed(TAGS, ("[nick, tier, tags]", "[nick, tier]"))
NO_NOTE = _edited(LAPSED[:LAPSED.index("  Note:")].replace("RULE", "1 == 1"),
                  migration="  retired_types: { Note: Notes are no longer "
                            "kept. }\n")


def _typed(attribute: tuple[str, str], type_: str) -> tuple[str, str]:
    name = attribute[0].split(":")[0]
    return attribute[0], f"{name}: {{ type: {type_}, optional: true }}\n"


# each case: the versions published, and a code the last one's report names,
# or none
AGAIN = {
    "a string": ([NO_NICK, _lapsed()], None),
    "a rule it keeps": ([NO_NICK, _lapsed(rule="nick is null")], None),
    "a rule it breaks": ([NO_NICK, _lapsed(rule="nick is not null")],
                         "invariant:Person.rule"),
    "unique": ([NO_NICK, _lapsed(_typed(NICK, "string, unique: true"))], None),
    "as an integer": ([NO_NICK, _lapsed(_typed(NICK, "int"))], None),
    "renamed into it": ([NO_NICK, _edited(
        NO_NICK, ("      name: { type: string }\n      tier",
                  "      nick: { type: string }\n      tier"),
        ("required_inputs: [name], o", "required_inputs: [nick], o"),
        migration="  renamed_attributes:\n    Person: { name: nick }\n")], None),
    "tracked": ([NO_TIER, _lapsed()], None),
    "tracked, backfilled": ([NO_TIER, _lapsed(
        migration="  backfill:\n    Person: { tier: Tier.SILVER }\n")],
        "mapping:backfill:Person.tier"),
    "a set": ([NO_TAGS, _lapsed(rule='not ("a" in tags)')], None),
    "a set of integers": ([NO_TAGS, _lapsed(_typed(TAGS, '"int[]"'))], None),
    "one in a set's place": ([NO_TAGS, _lapsed(_typed(TAGS, "string"))], None),
    "twice": ([NO_NICK, _lapsed(), NO_NICK, _lapsed()], None),
    "a type": ([NO_NOTE, _lapsed()], "gained:Note.shelve"),
    "a type, with more": ([NO_NOTE, _lapsed(
        ("      text: { type: string }\n", "      text: { type: string }\n"
         "      more: { type: int, optional: true }\n"))],
        "gained:Note.shelve"),
}


@pytest.mark.parametrize("case", AGAIN)
def test_what_a_version_adds_again_starts_absent_alike(tee, case):
    """An attribute a version adds under a name an earlier one dropped
    starts absent, its objects' values of it and their intervals kept for
    history alone, and its rules are judged so, on both runners
    (storage-schema.md §10, F2)."""
    published, code = AGAIN[case]
    load(tee, "crm", _lapsed())
    ids = [made(tee, "Person", "join", name="x", nick="n", tier="GOLD",
                tags=["a", "b"]),
           made(tee, "Person", "join", name="y", nick="n"),
           made(tee, "Note", "write", text="t")]
    for text in published:
        tee.post("/sandbox/clock", {"advance": "1 min"})
        c, codes = dry_run(tee, {"crm": text})
        if code != "invariant:Person.rule" or text != published[-1]:
            approved(tee, c)
    if code:
        assert code in codes, codes
    for oid in ids:
        tee.post("/v1/get", {"id": oid})
        tee.post("/v1/history", {"actor": OP, "id": oid})
    if "tiers:" in published[-1]:
        tee.post("/v1/metric", {"actor": OP, "name": "Person.tiers",
                                "keep": ["held"]})
    alike(tee)


# a desk with a tier, the post a version moves it to, which has none, and the
# post as a later version gives it one
DESKS = """module: crm
categories: [live, closed]
enumerations: { Tier: [GOLD, SILVER] }
types:
  Desk:
    description: A desk.
    tracking: record
    attributes:
      name: { type: string }
      tier: { type: Tier, optional: true }
    states:
      ON: { category: live, description: On. }
      OFF: { category: closed, final: true, description: Off. }
    transitions:
      make: { kind: initial, to: ON, required_inputs: [name], optional_inputs: [tier], description: Makes one. }
      shut: { kind: external, from: [ON], to: OFF, description: Shuts it. }
      grade: { kind: internal, from: [ON], required_inputs: [tier], description: Grades it. }
    metrics:
      tiers: { description: Spans by tier., source: intervals(tier), item: i, dimensions: { held: i.value }, expression: count() }
"""
POSTS = DESKS.replace("Desk", "Post")
BARE = _edited(
    POSTS.split("    metrics:")[0],
    ("      tier: { type: Tier, optional: true }\n", ""),
    (", optional_inputs: [tier]", ""),
    ("      grade: { kind: internal, from: [ON], required_inputs: [tier], "
     "description: Grades it. }\n", ""),
    migration="  moved_types:\n    Desk: [ { to: Post } ]\n")


# each case: what the version adding it again gives each post, and the tiers
# its posts' intervals hold after it, the first desk's GOLD and the second's
# none among them
REGRADES = {
    "none": ("", {"GOLD": 1, None: 3}),
    "one": ("  backfill:\n    Post: { tier: Tier.SILVER }\n",
            {"GOLD": 1, None: 1, "SILVER": 2}),
    "one, on some": (
        "  backfill:\n    Post: { tier: 'if name == \"x\" then Tier.GOLD else"
        " tier' }\n", {"GOLD": 2, None: 2}),
}


@pytest.mark.parametrize("case", REGRADES)
def test_a_member_tracked_again_opens_its_interval_alike(tee, case):
    """A member a version stops tracking and a later one tracks again has
    its current interval opened at that publish, for every object, as one
    newly tracked does, on both runners (DESIGN.md §7)."""
    migration, after = REGRADES[case]
    load(tee, "crm", DESKS)
    ids = [made(tee, "Desk", "make", name="x", tier="GOLD"),
           made(tee, "Desk", "make", name="y")]
    for text in (BARE, _edited(POSTS, migration=migration)):
        tee.post("/sandbox/clock", {"advance": "1 min"})
        approved(tee, dry_run(tee, {"crm": text})[0])
    tee.post("/sandbox/clock", {"advance": "1 min"})
    page = tee.post("/v1/metric", {"actor": OP, "name": "Post.tiers",
                                   "keep": ["held"]})
    assert {row["dimensions"]["held"]: row["value"]
            for row in page["rows"]} == after
    for oid in ids:
        took(tee, oid, "grade", tier="SILVER")
        tee.post("/v1/history", {"actor": OP, "id": oid})
    tee.post("/v1/metric", {"actor": OP, "name": "Post.tiers",
                            "keep": ["held"]})
    alike(tee)


# things in stock, what a version adds to it, and a rule
STOCKED = """module: shop
categories: [live, closed]
types:
  Stock:
    description: A stock of things.
    tracking: quantity
    attributes:
      name: { type: string }
      on_hand: { type: counter }
      ADDED
    states:
      ON: { category: live, description: On. }
      OFF: { category: closed, final: true, description: Off. }
    invariants:
      rule: { description: A rule., expression: 'RULE' }
    transitions:
      open: { kind: initial, to: ON, required_inputs: [name], description: Opens one. }
      put: { kind: internal, from: [ON], inputs: { n: { type: int } }, description: Puts some., effect: [ { assign: { location: on_hand, expr: on_hand + inputs.n } } ] }
      close: { kind: external, from: [ON], to: OFF, description: Closes it. }
"""
COUNTED = "held: { type: counter }"
MARKS = 'marks: { type: "string[]", optional: true }'
# each case: what the version adds, the rule, whether the stock breaks it, and
# the migration's entries
STOCKS = {
    "a counter over zero": (COUNTED, "held > 0", True, ""),
    "a counter of zero": (COUNTED, "held == 0", False, ""),
    "a counter held": (COUNTED, "held is not null", False, ""),
    "a counter in a number's place": (
        "held: { type: counter }", "held > 0", True, "number"),
    "any of a set": (MARKS, 'any(m in marks where m == "a")', True, ""),
    "in a set": (MARKS, '"a" in marks', True, ""),
    "a set held": (MARKS, "marks is not null", False, ""),
    "beside a backfill": (
        f"{COUNTED}\n      {MARKS}\n      nick: {{ type: string, optional: true }}",
        "1 == 1", False, "  backfill:\n    Stock: { nick: name }\n"),
    "backfilled": (
        f"{COUNTED}\n      {MARKS}", "held == 3", False,
        "  backfill:\n    Stock: { held: '3', marks: '{\"a\"}' }\n"),
    "moved": (f"{COUNTED}\n      {MARKS}", "held == 0", False,
              "  moved_types:\n    Stock: [ { to: Bin } ]\n"),
}


@pytest.mark.parametrize("case", STOCKS)
def test_a_set_or_a_counter_a_version_adds_is_empty_or_zero_alike(tee, case):
    """A version that adds a set or a counter finds it empty, or zero, of
    every object, as it stands once installed, and judges its rules so, on
    both runners (flow-format.md §4.3, F2)."""
    added, rule, broken, migration = STOCKS[case]
    first = STOCKED.replace("RULE", "1 == 1").replace(
        "ADDED", "held: { type: int, optional: true }"
        if migration == "number" else "").replace("      \n", "")
    text = STOCKED.replace("RULE", rule).replace("ADDED", added)
    if migration.startswith(" "):
        text += f"migration:\n  description: A change.\n{migration}"
    if "Bin" in text:
        text = text.replace("  Stock:\n    desc", "  Bin:\n    desc")
    load(tee, "shop", first)
    oid = made(tee, "Stock", "open", name="nails")
    tee.post("/v1/request", {"transition": "put", "actor": OP,
                             "object_id": oid, "inputs": {"n": 2}})
    c, codes = dry_run(tee, {"shop": text})
    named = {x for x in codes if x.startswith(("invariant:", "backfill_"))}
    assert named == ({"invariant:Stock.rule"} if broken else set()), codes
    if not broken:
        approved(tee, c)
    tee.post("/v1/get", {"id": oid})
    tee.post("/v1/history", {"actor": OP, "id": oid})
    alike(tee)


def test_an_imported_set_or_counter_is_empty_or_zero_alike(tee):
    """An object an import makes holds a set it gives none of empty, and a
    counter zero, on both runners (flow-format.md §4.3)."""
    text = STOCKED.replace("RULE", "on_hand == 0").replace("ADDED", MARKS)
    text = text[:text.index("    transitions:")].replace(
        "    tracking", "    mirror: true\n    tracking").replace(
        "name: { type: string }", "name: { type: string, external: hr }")
    load(tee, "shop", text)
    page = tee.post("/v1/import_batch", {"actor": OP, "batch": {"objects": [
        {"type": "Stock", "legacy_key": "S-1", "state": "ON",
         "attributes": {"name": "nails"}}]}})
    assert page["written"] == 1, page
    held = tee.post("/v1/get", {"id": "stock-1"})["attributes"]
    assert (held["on_hand"], held["marks"]) == (0, []), held
    alike(tee)


# a customer's update, proposable, sets its contact's email, personal there
REACH = """module: crm
categories: [live, closed]
types:
  Contact:
    description: A contact.
    tracking: record
    attributes:
      email: { type: string, optional: true, personal: true }
    states:
      ACTIVE: { category: live, description: Active. }
      GONE: { category: closed, final: true, description: Gone. }
    transitions:
      add: { kind: initial, to: ACTIVE, description: Adds one. }
      leave: { kind: external, from: [ACTIVE], to: GONE, description: Leaves. }
      set_email: { kind: internal, from: [ACTIVE], required_inputs: [email], only_via: [Customer.update], description: Sets the email. }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets them. }
  Customer:
    description: A customer.
    tracking: record
    attributes:
      contact: { reference: Contact }
      referrer: { reference: Contact, optional: true }
    states:
      OPEN: { category: live, description: Open. }
      CLOSED: { category: closed, final: true, description: Closed. }
    transitions:
      open: { kind: initial, to: OPEN, required_inputs: [contact], optional_inputs: [referrer], description: Opens one. }
      close: { kind: external, from: [OPEN], to: CLOSED, description: Closes it. }
      refer: { kind: internal, from: [OPEN], optional_inputs: [referrer], description: Records who referred it. }
      update: { kind: internal, from: [OPEN], proposable: true, inputs: { address: { type: string }, memo: { type: string } }, description: Updates the contact's email., effect: [ { call: { target: contact, transition: set_email, inputs: { email: inputs.address } } } ] }
"""


def _reach(*edits: tuple[str, str], migration: str = "") -> str:
    text = REACH
    for old, new in edits:
        assert text.count(old) == 1, old
        text = text.replace(old, new)
    return text + (f"migration:\n  description: The customers change.\n"
                   f"{migration}" if migration else "")


_PERSON = (("      contact: { reference: Contact }",
            "      person: { reference: Contact }"),
           ("required_inputs: [contact]", "required_inputs: [person]"),
           ("target: contact,", "target: person,"))
_RENAMED = _reach(*_PERSON, migration="  renamed_attributes:\n"
                                      "    Customer: { contact: person }\n")
_CALL = (", effect: [ { call: { target: contact, transition: set_email, "
         "inputs: { email: inputs.address } } } ]")
_BARE = (("      contact: { reference: Contact }\n", ""),
         ("required_inputs: [contact], ", ""), (_CALL, ""),
         (", only_via: [Customer.update]", ""))
_MAILED = (("email: { type: string, optional: true, personal: true }",
            "mail: { type: string, optional: true }"),
           ("required_inputs: [email]", "required_inputs: [mail]"),
           ("inputs: { email: inputs.address }",
            "inputs: { mail: inputs.address }"))
# the call in a loop over the contacts that join it, and what its pair or its
# set dropped leaves
_LOOPED = _reach(
    ("effect: [ { call: { target: contact, transition: set_email, inputs: "
     "{ email: inputs.address } } } ]",
     "effect: [ { foreach: { item: c, array: contacts, limit: 5, steps: [ "
     "{ call: { target: c, transition: set_email, inputs: "
     "{ email: inputs.address } } } ] } } ]"),
    ("      referrer: {", "      contacts: { reference: \"Contact[]\", "
     "opposite: held_by }\n      referrer: {"),
    ("      email: {", "      held_by: { reference: Customer, "
     "opposite: contacts, optional: true }\n      mate: { reference: Contact,"
     " optional: true }\n      email: {"),
    ("      leave: {", "      join: { kind: internal, from: [ACTIVE], "
     "optional_inputs: [held_by, mate], description: Joins a customer. }\n"
     "      leave: {"))
_UNCALLED = ((_CALL, ""), (", only_via: [Customer.update]", ""))
_MATE = ("      email: {", "      mate: { reference: Contact, optional: true }"
         "\n      email: {")
_JOIN = ("      leave: {", "      join: { kind: internal, from: [ACTIVE], "
         "optional_inputs: [mate], description: Joins a customer. }\n"
         "      leave: {")
_UNPAIRED = _reach(*_UNCALLED, _MATE, _JOIN)
_UNSET = _reach(
    *_UNCALLED, _MATE, ("      mate: {", "      held_by: { reference: "
                        "Customer, optional: true }\n      mate: {"),
    (_JOIN[0], _JOIN[1].replace("[mate]", "[held_by, mate]")))
# each case: the version filed under or before, those published after it, when
# the proposals are filed, and whether they are decided before
REACHES = {
    "nothing published": (REACH, [], False, False),
    "renamed, filed before": (REACH, [_RENAMED], False, False),
    "renamed, filed after": (REACH, [_RENAMED], True, False),
    "renamed, decided before": (REACH, [_RENAMED], False, True),
    "the freed name given anew": (REACH, [_RENAMED, _reach(
        *_PERSON, ("      referrer: {", "      contact: { reference: Contact,"
                   " optional: true }\n      referrer: {"),
        ("from: [OPEN], optional_inputs: [referrer]",
         "from: [OPEN], optional_inputs: [referrer, contact]"))],
        False, False),
    "an input dropped": (REACH, [_reach(
        ("address: { type: string }, memo: { type: string }",
         "address: { type: string }"))], False, True),
    "the reference dropped": (REACH, [_reach(*_BARE)], False, False),
    "renamed, then dropped": (REACH, [_RENAMED, _reach(*_BARE)], False,
                              False),
    "the reference retyped": (REACH, [_reach(
        *_BARE, ("      referrer: {", "      contact: { type: string, "
                 "optional: true }\n      referrer: {"),
        ("optional_inputs: [referrer], description: Opens",
         "optional_inputs: [contact, referrer], description: Opens"))],
        False, False),
    "moved": (REACH, [REACH.replace("  Customer:\n", "  Client:\n").replace(
        "Customer.update", "Client.update") + "migration:\n"
        "  description: A customer is a client.\n  moved_types:\n"
        "    Customer: [ { to: Client } ]\n"], False, True),
    "retargeted, filed after": (_reach(("target: contact,",
                                        "target: referrer,")), [REACH],
                                True, False),
    "retargeted, decided before": (REACH, [_reach(
        ("target: contact,", "target: referrer,"))], False, True),
    "the email renamed": (_reach(*_MAILED), [REACH + (
        "migration:\n  description: The mail is an email.\n"
        "  renamed_attributes:\n    Contact: { mail: email }\n")], False,
        True),
    "the email renamed, its holder moved before": (_reach(*_MAILED), [
        _reach(*_MAILED).replace("Contact", "Person") + (
            "migration:\n  description: A contact is a person.\n"
            "  moved_types:\n    Contact: [ { to: Person } ]\n"),
        REACH.replace("Contact", "Person") + (
            "migration:\n  description: The mail is an email.\n"
            "  renamed_attributes:\n    Person: { mail: email }\n")],
        False, True),
    "the email renamed by its holder's move": (_reach(*_MAILED), [
        REACH.replace("Contact", "Person") + (
            "migration:\n  description: A contact is a person.\n"
            "  moved_types:\n    Contact: [ { to: Person, attributes: "
            "{ email: mail } } ]\n")], False, True),
    "a loop": (_LOOPED, [], False, False),
    "a loop, its pair dropped": (_LOOPED, [_UNPAIRED], False, False),
    "a loop, its pair dropped, decided": (_LOOPED, [_UNPAIRED], False, True),
    "a loop, its set dropped": (_LOOPED, [_UNSET], False, False),
    "a loop's mates, unreadable since": (_LOOPED.replace(
        "target: c,", "target: c.mate,"), [_UNPAIRED], False, False),
    "a loop unreadable since, its items alone": (_LOOPED.replace(
        "array: contacts,",
        'array: "if true then contacts else contacts",'), [_LOOPED.replace(
            ", effect: [ { foreach: { item: c, array: contacts, limit: 5, "
            "steps: [ { call: { target: c, transition: set_email, inputs: "
            "{ email: inputs.address } } } ] } } ]", "").replace(
                ", only_via: [Customer.update]", "")], False, False),
    "a loop over mates, unreadable since": (_LOOPED.replace(
        "array: contacts,", "array: contacts.mate,"), [_UNPAIRED], False,
        False),
}


@pytest.mark.parametrize("case", REACHES)
def test_an_erasure_takes_only_the_erased_persons_values_alike(tee, case):
    """An erasure takes the erased person's value out of a proposal on
    another object and leaves another person's, whatever a version since
    renamed, dropped, retyped or moved, on both runners (DESIGN.md §8,
    ADR-0300, D746): Ana's customer and Bo's, each referred by the other,
    hold alike proposals, and Ana is erased."""
    first, published, after, decided = REACHES[case]
    load(tee, "crm", first)
    ana, bo = made(tee, "Contact", "add"), made(tee, "Contact", "add")
    # no path tells the two apart where it cannot be read, only what each names
    of = [made(tee, "Customer", "open",
               contact=made(tee, "Contact", "add") if "alone" in case else c,
               **({} if "unreadable" in case else {"referrer": r}))
          for c, r in ((ana, bo), (bo, ana))]

    def took(oid: str, xn: str, **kw) -> dict:
        v = tee.post("/v1/request", {"transition": xn, "actor": OP,
                                     "object_id": oid, **kw})
        assert v["kind"] == "satisfied", v
        return v

    def file() -> list[str]:
        return [took(on, "update", propose=True, inputs={
            "address": f"{who}@x.org", "memo": "rang"})["object_id"]
            for on, who in zip(of, ("ana", "bo"))]

    if "loop" in case:
        for c, on in zip((ana, bo), of):
            joined, mate = c, {}
            if "mates" in case:
                joined, mate = made(tee, "Contact", "add"), {"mate": c}
            took(joined, "join", inputs={"held_by": on, **mate})
    tee.found.clear()
    filed = [] if after else file()
    for p in filed if decided else ():
        took(p, "reject", inputs={})
    for text in published:
        approved(tee, dry_run(tee, {"crm": text})[0])
    if case == "the freed name given anew":
        for on, other in zip(of, (bo, ana)):
            took(on, "refer", inputs={"contact": other})
    filed = filed or file()
    took(ana, "forget", inputs={"reason": "asked"})

    def held(p: str) -> tuple[str, dict]:
        got = tee.post("/v1/get", {"id": p})
        inputs = got["attributes"]["inputs"]
        return got["state"], (json.loads(inputs) if isinstance(inputs, str)
                              else inputs)

    pending = ("REJECTED", "REJECTED") if decided else ("INVALIDATED",
                                                        "PENDING")
    assert held(filed[0]) == (pending[0], {"memo": "rang"})
    assert held(filed[1]) == (pending[1], {"address": "bo@x.org",
                                           "memo": "rang"})
    alike(tee)


MEMBER = """module: club
categories: [live, closed]
types:
  Member:
    description: A member.
    tracking: record
    attributes:
      nick: { type: string, optional: true }
      name: { type: string, optional: true, personal: true }
    states:
      IN: { category: live, description: In. }
      OUT: { category: closed, final: true, description: Out. }
    transitions:
      join: { kind: initial, to: IN, optional_inputs: [nick, name], description: Joins. }
      leave: { kind: external, from: [IN], to: OUT, description: Leaves. }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets them. }
"""


@pytest.mark.parametrize("to", ["nick", "alias"])
def test_a_publish_moving_an_erased_object_redacts_what_its_target_marks_alike(
        tee, to):
    """A member erased while the nick was not personal, then moved into a
    type that marks it so, under its name or another the move gives it: both
    runners redact it, and leave another member's
    (publish-and-import.md §1, ADR-0146 decision 2, D747)."""
    load(tee, "club", MEMBER)
    ana, bo = (made(tee, "Member", "join", nick=f"{n}-nick", name=n)
               for n in ("ana", "bo"))
    v = tee.post("/v1/request", {"transition": "forget", "actor": OP,
                                 "object_id": ana,
                                 "inputs": {"reason": "asked"}})
    assert v["kind"] == "satisfied", v
    tee.found.clear()
    given = f", attributes: {{ {to}: nick }}" if to != "nick" else ""
    moved = MEMBER.replace("  Member:\n", "  Guest:\n").replace(
        "nick: { type: string, optional: true }",
        f"{to}: {{ type: string, optional: true, personal: true }}").replace(
            "optional_inputs: [nick, name]", f"optional_inputs: [{to}, name]")
    approved(tee, dry_run(tee, {"club": moved + (
        "migration:\n  description: A member is a guest.\n  moved_types:\n"
        f"    Member: [ {{ to: Guest{given} }} ]\n")})[0])
    held = [tee.post("/v1/get", {"id": oid}) for oid in (ana, bo)]
    assert [h["type"] for h in held] == ["Guest", "Guest"]
    assert [h["attributes"].get(to) for h in held] == [None, "bo-nick"]
    alike(tee)


CALLS = """module: crm
categories: [live, closed]
types:
  Contact:
    description: A contact.
    tracking: record
    attributes:
      email: { type: string, optional: true, personal: true }
      name: { type: string, optional: true, personal: true }
      channel: { reference: Channel }
    states:
      ACTIVE: { category: live, description: Active. }
      GONE: { category: closed, final: true, description: Gone. }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [channel], optional_inputs: [email], description: Adds one. }
      leave: { kind: external, from: [ACTIVE], to: GONE, description: Leaves. }
      ping: { kind: internal, from: [ACTIVE], description: Logs its address., effect: [ { call: { target: channel, transition: log, inputs: { address: email } } } ] }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets them. }
  Channel:
    description: A channel.
    tracking: record
    attributes:
      label: { type: string }
      last: { type: string, optional: true, personal: true }
    states:
      LIVE: { category: live, description: Live. }
      SHUT: { category: closed, final: true, description: Shut. }
    transitions:
      make: { kind: initial, to: LIVE, required_inputs: [label], description: Makes one. }
      shut: { kind: external, from: [LIVE], to: SHUT, description: Shuts it. }
      log: { kind: internal, from: [LIVE], inputs: { address: { type: string } }, only_via: [Contact.ping], description: Logs an address., effect: [ { assign: { location: last, expr: inputs.address } } ] }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets it. }
"""
# what the copy's holder, or the person, became since, and the copy's name
COPIES = {
    "nothing": ([], "last"),
    "its holder moved": ([CALLS.replace("Channel", "Line").replace(
        "      last: {", "      latest: {").replace(
            "location: last,", "location: latest,") + (
        "migration:\n  description: A channel is a line.\n  moved_types:\n"
        "    Channel: [ { to: Line, attributes: { latest: last } } ]\n")],
        "latest"),
    "its holder moved, then renamed": ([
        CALLS.replace("Channel", "Line").replace(
            "      last: {", "      late: {").replace(
                "location: last,", "location: late,") + (
            "migration:\n  description: A channel is a line.\n"
            "  moved_types:\n    Channel: [ { to: Line, attributes: "
            "{ late: last } } ]\n"),
        CALLS.replace("Channel", "Line").replace(
            "      last: {", "      latest: {").replace(
                "location: last,", "location: latest,") + (
            "migration:\n  description: Late is latest.\n"
            "  renamed_attributes:\n    Line: { late: latest }\n")],
        "latest"),
    "the person moved": ([CALLS.replace("Contact", "Person").replace(
        "      email: {", "      address: {").replace(
            "[email]", "[address]").replace(
                "address: email }", "address: address }") + (
        "migration:\n  description: A contact is a person.\n  moved_types:\n"
        "    Contact: [ { to: Person, attributes: { address: email } } ]\n")],
        "last"),
    "the person moved, then unmarked": ([
        CALLS.replace("Contact", "Person") + (
            "migration:\n  description: A contact is a person.\n"
            "  moved_types:\n    Contact: [ { to: Person } ]\n"),
        CALLS.replace("Contact", "Person").replace(
            "email: { type: string, optional: true, personal: true }",
            "email: { type: string, optional: true }")], "last"),
}


@pytest.mark.parametrize("before", [False, True])
@pytest.mark.parametrize("case", COPIES)
def test_an_erasure_takes_a_copy_a_moved_object_holds_alike(tee, case,
                                                            before):
    """An erasure clears the copy of the person's value another object
    holds, whichever of the two a version since moved or renamed, and leaves
    another person's, on both runners (storage-schema.md §9, D749, D750). So
    does a publish marking the value personal of one erased before
    (publish-and-import.md §1, D741, D751)."""
    published, name = COPIES[case]
    load(tee, "crm", CALLS.replace(
        "email: { type: string, optional: true, personal: true }",
        "email: { type: string, optional: true }") if before else CALLS)
    published = published or ([CALLS] if before else [])

    def took(oid: str, xn: str, **inputs) -> None:
        v = tee.post("/v1/request", {"transition": xn, "actor": OP,
                                     "object_id": oid, "inputs": inputs})
        assert v["kind"] == "satisfied", v

    pairs = []
    for who in ("ana", "bo"):
        channel = made(tee, "Channel", "make", label="mail")
        contact = made(tee, "Contact", "add", channel=channel,
                       email=f"{who}@x.org")
        took(contact, "ping")
        pairs.append((contact, channel))
    tee.found.clear()
    if before:
        took(pairs[0][0], "forget", reason="asked")
    for text in published:
        approved(tee, dry_run(tee, {"crm": text})[0])
    if not before:
        took(pairs[0][0], "forget", reason="asked")
    held = [tee.post("/v1/get", {"id": c})["attributes"].get(name)
            for _, c in pairs]
    assert held == [None, "bo@x.org"]
    alike(tee)


def _set_of_copies(text: str) -> str:
    """`CALLS` whose channel keeps every address logged, in a set."""
    for old, new in (
            ("      last: { type: string, optional: true, personal: true }\n",
             "      heard: { type: 'string[]', personal: true }\n"
             "      others: { type: 'string[]', optional: true, "
             "personal: true }\n"),
            ("{ assign: { location: last, expr: inputs.address } }",
             "{ add: { location: heard, expr: inputs.address } }"),
            ("      forget: { kind: erasure, inputs: { reason: "
             "{ type: string } }, description: Forgets it. }\n",
             "      hear: { kind: internal, from: [LIVE], inputs: { who: "
             "{ type: string } }, description: Hears one., effect: [ { add: "
             "{ location: heard, expr: inputs.who } } ] }\n"
             "      unhear: { kind: internal, from: [LIVE], inputs: { who: "
             "{ type: string } }, description: Drops one., effect: "
             "[ { remove: { location: heard, expr: inputs.who } } ] }\n"
             "      hear_all: { kind: internal, from: [LIVE], inputs: { all: "
             "{ type: 'string[]' } }, description: Hears each., effect: "
             "[ { assign: { location: heard, expr: inputs.all } } ] }\n"
             "      hear_some: { kind: internal, from: [LIVE], "
             "optional_inputs: [others], inputs: { who: { type: string } }, "
             "description: Hears some., effect: [ { assign: { location: "
             "heard, expr: inputs.others } }, { add: { location: heard, "
             "expr: inputs.who } } ] }\n"
             "      hear_each: { kind: internal, from: [LIVE], inputs: "
             "{ all: { type: 'string[]' } }, only_via: [Contact.tell], "
             "description: Hears each., effect: [ { foreach: { item: one, "
             "array: inputs.all, limit: 5, steps: [ { add: { location: "
             "heard, expr: one } } ] } } ] }\n"
             "      forget: { kind: erasure, inputs: { reason: "
             "{ type: string } }, description: Forgets it. }\n"),
            ("      name: { type: string, optional: true, personal: true }\n",
             "      phones: { type: 'string[]', personal: true }\n"),
            ("      ping: {",
             "      call_on: { kind: internal, from: [ACTIVE], inputs: "
             "{ numbers: { type: 'string[]' } }, description: Takes them., "
             "effect: [ { foreach: { item: n, array: inputs.numbers, "
             "limit: 5, steps: [ { add: { location: phones, expr: n } } ] } "
             "} ] }\n"
             "      tell: { kind: internal, from: [ACTIVE], description: "
             "Tells them., effect: [ { call: { target: channel, transition: "
             "hear_each, inputs: { all: phones } } } ] }\n"
             "      ping: {")):
        assert text.count(old) == 1, old
        text = text.replace(old, new)
    return text


HEARD = _set_of_copies(CALLS)
ANA, BO, CY = ("ana@x.org", "bo@x.org", "cy@x.org")
# what the channel hears first, and since, what is published, and what its set,
# by its name then, holds once the first person is erased
SETS = {
    "nothing": ([], [], [], "heard", [BO]),
    "heard before": ([("hear", ANA)], [], [], "heard", [ANA, BO]),
    "taken out and heard again": (
        [], [("unhear", ANA), ("hear", ANA)], [], "heard", [BO, ANA]),
    "another heard since": ([], [("hear", CY)], [], "heard", [BO, CY]),
    "given whole since": ([], [("hear_all", [CY, ANA])], [], "heard",
                          [CY, ANA]),
    "given whole since by an input left out": (
        [], [("hear_some", CY)], [], "heard", [BO, CY]),
    "renamed": ([], [("hear", CY)], [HEARD.replace("heard", "known") + (
        "migration:\n  description: A change.\n  renamed_attributes:\n"
        "    Channel: { heard: known }\n")], "known", [BO, CY]),
    "moved": ([], [("hear", CY)], [HEARD.replace("Channel", "Line").replace(
        "heard", "known") + (
            "migration:\n  description: A change.\n  moved_types:\n"
            "    Channel: [ { to: Line, attributes: { known: heard } } ]\n")],
        "known", [BO, CY]),
}


@pytest.mark.parametrize("before", [False, True])
@pytest.mark.parametrize("case", SETS)
def test_an_erasure_takes_its_own_elements_out_of_a_set_alike(tee, case,
                                                              before):
    """An erasure takes out of another object's set what the person's value
    gave it, and leaves what another's did, or another write gave it since,
    on both runners, as does a publish marking the value personal of one
    erased before (storage-schema.md §9 step 12)."""
    first, since, published, name, left = SETS[case]
    unmarked = HEARD.replace(
        "email: { type: string, optional: true, personal: true }",
        "email: { type: string, optional: true }")
    load(tee, "crm", unmarked if before else HEARD)
    published = published or ([HEARD] if before else [])

    def took(oid: str, xn: str, **inputs) -> None:
        v = tee.post("/v1/request", {"transition": xn, "actor": OP,
                                     "object_id": oid, "inputs": inputs})
        assert v["kind"] == "satisfied", v

    def hears(steps: list) -> None:
        for xn, v in steps:
            took(channel, xn, **{"all" if xn == "hear_all" else "who": v})

    channel = made(tee, "Channel", "make", label="mail")
    hears(first)
    people = []
    for address in (ANA, BO):
        people.append(made(tee, "Contact", "add", channel=channel,
                           email=address))
        took(people[-1], "ping")
    tee.found.clear()
    if before:
        hears(since)
        took(people[0], "forget", reason="asked")
    for text in published:
        approved(tee, dry_run(tee, {"crm": text})[0])
    if not before:
        hears(since)
        took(people[0], "forget", reason="asked")
    held = tee.post("/v1/get", {"id": channel})["attributes"]
    assert held[name] == left
    alike(tee)
    # and the other, whichever was erased first
    took(people[1], "forget", reason="asked")
    held = tee.post("/v1/get", {"id": channel})["attributes"]
    assert held[name] == [v for v in left if v != BO]
    alike(tee)


def test_an_erasure_takes_what_a_loop_gave_a_set_alike(tee):
    """A list a loop adds to a personal set is personal as one assigned
    whole is, and an erasure takes what it gave another object's, on both
    runners."""
    load(tee, "crm", HEARD)
    channel = made(tee, "Channel", "make", label="mail")

    def took(oid: str, xn: str, **inputs) -> None:
        v = tee.post("/v1/request", {"transition": xn, "actor": OP,
                                     "object_id": oid, "inputs": inputs})
        assert v["kind"] == "satisfied", v

    people = []
    for who in ("ana", "bo"):
        people.append(made(tee, "Contact", "add", channel=channel))
        took(people[-1], "call_on", numbers=[f"{who} one", f"{who} two"])
        took(people[-1], "tell")
    tee.found.clear()
    took(people[0], "forget", reason="asked")
    held = tee.post("/v1/get", {"id": channel})["attributes"]
    assert held["heard"] == ["bo one", "bo two"]
    # a refused request names a personal input as withheld, the list too
    v = tee.post("/v1/request", {"transition": "call_on", "actor": OP,
                                 "object_id": people[0],
                                 "inputs": {"numbers": ["ana one"]}})
    assert v["kind"] == "unsatisfied", v
    alike(tee)


TIERED = """module: crm
categories: [live, closed]
enumerations: { Tier: [GOLD, SILVER] }
types:
  Contact:
    description: A contact.
    tracking: record
    attributes:
      desk: { reference: Desk }
      likes: { type: Tier, optional: true, personal: true }
    states:
      ACTIVE: { category: live, description: Active. }
      GONE: { category: closed, final: true, description: Gone. }
    transitions:
      add: { kind: initial, to: ACTIVE, required_inputs: [desk], optional_inputs: [likes], description: Adds one. }
      leave: { kind: external, from: [ACTIVE], to: GONE, description: Leaves. }
      rate: { kind: internal, from: [ACTIVE], description: Passes it on., effect: [ { call: { target: desk, transition: note, inputs: { seen: likes } } } ] }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets them. }
  Desk:
    description: A desk.
    tracking: record
    attributes:
      tier: { type: Tier, optional: true, personal: true }
      spare: { type: Tier, optional: true, personal: true }
    states:
      LIVE: { category: live, description: Live. }
      SHUT: { category: closed, final: true, description: Shut. }
    transitions:
      make: { kind: initial, to: LIVE, optional_inputs: [spare], description: Makes one. }
      shut: { kind: external, from: [LIVE], to: SHUT, description: Shuts it. }
      note: { kind: internal, from: [LIVE], inputs: { seen: { type: Tier, optional: true } }, only_via: [Contact.rate], description: Notes it., effect: [ { assign: { location: tier, expr: inputs.seen } } ] }
      mend: { kind: internal, from: [LIVE], corrects: [tier], required_inputs: [tier], inputs: { reason: { type: string, personal: true } }, description: Mends a tier noted wrongly. }
      forget: { kind: erasure, inputs: { reason: { type: string } }, description: Forgets it. }
"""


def _seen(desk: str) -> str:
    """`TIERED` with its marks removed, its desk named as a version moved it,
    and a count of its intervals by each tier they held, which no metric
    reads of a personal one."""
    return TIERED.replace(
        "{ type: Tier, optional: true, personal: true }",
        "{ type: Tier, optional: true }").replace("Desk", desk) + (
            "    metrics:\n" + "".join(
                f"      {d}s: {{ description: Spans by {d}., source: "
                f"intervals({d}), item: i, dimensions: {{ held: i.value }}, "
                "expression: count() }\n" for d in ("tier", "spare")))


# the version moving the desk since the rating, or none, the desk's type then,
# and what was done to its tier first
SEEN = {
    "nothing": ([], "Desk", ""),
    "noted over": ([], "Desk", "rate"),
    "mended": ([], "Desk", "mend"),
    "moved": ([TIERED.replace("Desk", "Post") + (
        "migration:\n  description: A change.\n  moved_types:\n"
        "    Desk: [ { to: Post } ]\n")], "Post", ""),
    "noted over, then swapped": ([TIERED.replace("Desk", "Post") + (
        "migration:\n  description: A change.\n  moved_types:\n"
        "    Desk: [ { to: Post, attributes: { tier: spare, spare: tier } } ]"
        "\n")], "Post", "rate"),
    "swapped": ([TIERED.replace("Desk", "Post") + (
        "migration:\n  description: A change.\n  moved_types:\n"
        "    Desk: [ { to: Post, attributes: { tier: spare, spare: tier } } ]"
        "\n")], "Post", ""),
    "copied": ([TIERED.replace("Desk", "Post") + (
        "migration:\n  description: A change.\n  moved_types:\n"
        "    Desk: [ { to: Post, attributes: { spare: tier } } ]\n")],
        "Post", ""),
}


@pytest.mark.parametrize("case", SEEN)
def test_an_erasure_takes_a_tier_a_desk_once_held_alike(tee, case):
    """An erasure clears the tier another object holds of the person's, by
    whichever name a move gave it, and the intervals that held it, noted
    over since or not, on both runners (storage-schema.md §9 steps 9 and
    12)."""
    published, desk_type, since = SEEN[case]
    load(tee, "crm", TIERED)

    def took(oid: str, xn: str, **inputs) -> None:
        v = tee.post("/v1/request", {"transition": xn, "actor": OP,
                                     "object_id": oid, "inputs": inputs})
        assert v["kind"] == "satisfied", v

    desk = made(tee, "Desk", "make", spare="SILVER")
    ana, bo = (made(tee, "Contact", "add", desk=desk, likes=likes)
               for likes in ("GOLD", "SILVER"))
    took(ana, "rate")
    if since:
        tee.post("/sandbox/clock", {"advance": "1 min"})
    if since == "rate":
        took(bo, "rate")
    if since == "mend":
        took(desk, "mend", tier="SILVER", reason="wrong")
    tee.found.clear()
    tee.post("/sandbox/clock", {"advance": "1 min"})
    for text in published:
        approved(tee, dry_run(tee, {"crm": text})[0])
    took(ana, "forget", reason="asked")
    held = tee.post("/v1/get", {"id": desk})["attributes"]
    assert "GOLD" not in held.values(), held
    approved(tee, dry_run(tee, {"crm": _seen(desk_type)})[0])
    for d in ("tier", "spare"):
        page = tee.post("/v1/metric", {
            "actor": OP, "name": f"{desk_type}.{d}s", "keep": ["held"]})
        seen = {r["dimensions"]["held"] for r in page["rows"]}
        assert "GOLD" not in seen, page
    alike(tee)
