#!/usr/bin/env python3
"""Gate P: ADR-0204 §1's load profile against a store, held to PRD C5 and the audit's thresholds.

The audit of 2026-10-14 defined the gate and did not keep its scripts (`docs/design/audit/cost.md` §3, "Gate P"). This
is that gate: the service started on a copy of a store `build-store.py` made, a PostgreSQL store on itself, its run's
writes kept, so each run that must start alike is given a store built for it, and the profile's steady load played on
it for `--seconds`, at `--scale` 1 or 2, the month-end peak being twice the steady load:

- sixteen people's sessions at once, each a mix of one-object reads, worklists and writes, the writes of every
  session together held to 50 a second;
- four of them reading reports: per-person and standard metrics, opted into reading by a person as the team's
  application opts in for a manager (ADR-0206);
- two agents sweeping through their reads;

each at the profile's pace (ADR-0210 decision 1): a session pausing about 1 s between requests, a report reader or an
agent about 10 s between reads and before its first, so that they start spaced (ADR-0234). `--stress` plays them back
to back, as the audit's gate first did, and reports what it measures without failing: back to back, a read's latency
is the readers' count over the free cores times its cost, a measure of the machine's saturation more than of a read.

It fails, exiting 1, where any of these holds, as the audit set them:

- a write's p95 is past 100 ms, or a one-object read's;
- a metric's p95 is past 1 s;
- any answer is a 5xx, a 503 among them;
- the service's resident memory passes `--memory-max`, `operate.md`'s MemoryMax for the store.

A run that other work shared is not decided either way, exiting 3, and is run again (ADR-0235). Each second it samples
the threads busy over the machine, from `/proc/stat`, and each process's: the service's, its store's server's
(processes named `postgres`, for a PostgreSQL store) and its own. Other work is the machine's less those, and it shares
the run where it passes 0.5 threads in any 10 s. A run is not decided where `/proc` cannot be read.

Measurement conditions, said with the result: the machine, its load at the start and its threads busy over the run,
the store, the duration. Other work moves the result both ways: in the runs measured it slowed the reports, and the
runs it kept busy passed writes that idle runs failed. A release's gate measures a PostgreSQL store on the database
`scripts/setup/postgres-gate-db` starts, reached at the address it prints, never through a published port. The
profile's other parts, retries after timeouts, a restart, a publish, an erasure batch, a backup and a prune, belong to
the soak (ADR-0204 §7) and are not played here.

Usage:

    load.py <objectflow-service> <store.sqlite | postgresql> [--seconds 150] [--scale 1] [--memory-max 8G]
            [--sessions N] [--reporters N] [--agents N] [--writes N] [--think 1] [--report-think 10] [--stress]
"""
import argparse
import json
import os
import pathlib
import random
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request

OPERATOR = {"id": "operator"}
WRITES_A_SECOND = 50
# threads other work may use in any 10 s of a run that is still decided: the gate's machine at rest reached about 0.2
# (ADR-0235)
OTHER_MAX = 0.5
REPORTS = [
    ("Claim.claimant_amount_claimed", ["claimant"]),
    ("Claim.claimant_over_policy_lines", ["claimant"]),
    ("Claim.submission_to_payment", []),
    ("ClaimLine.amount_claimed_by_category", ["expense_category"]),
    ("Claim.time_in_state", ["state"]),
    ("Claim.throughput", []),
]


def size(text):
    m = re.fullmatch(r"(\d+)([KMG]?)", text)
    if not m:
        raise SystemExit(f"--memory-max {text}: a number of bytes, or one followed by K, M or G")
    return int(m.group(1)) * {"": 1, "K": 1 << 10, "M": 1 << 20, "G": 1 << 30}[m.group(2)]


class Wire:
    def __init__(self, url):
        self.url = url

    def post(self, path, body, timeout=60):
        """The answer's status, its body, and how long it took in seconds."""
        req = urllib.request.Request(self.url + path, json.dumps(body).encode(), {"content-type": "application/json"})
        began = time.monotonic()
        try:
            with urllib.request.urlopen(req, timeout=timeout) as r:
                status, out = r.status, r.read()
        except urllib.error.HTTPError as e:
            status, out = e.code, e.read()
        except (urllib.error.URLError, TimeoutError, ConnectionError) as e:
            return 599, {"fault": str(e)}, time.monotonic() - began
        took = time.monotonic() - began
        try:
            return status, json.loads(out), took
        except ValueError:
            return status, {"fault": out[:200].decode(errors="replace")}, took


def given_back(url):
    """How many times the service has given back the memory it freed, as its `/metrics` counts them (ADR-0187
    decision 2), or None where it does not say."""
    try:
        with urllib.request.urlopen(url + "/metrics", timeout=10) as r:
            m = re.search(rb"^objectflow_memory_given_back_total (\d+)$", r.read(), re.M)
    except (urllib.error.URLError, TimeoutError, ConnectionError):
        return None
    return int(m.group(1)) if m else None


class Record:
    """Each answer's class, status and duration, and each fault's count and the first reason given for it."""

    def __init__(self):
        self.lock = threading.Lock()
        self.times = {}
        self.faults = {}
        self.reasons = {}

    def add(self, kind, status, took, body):
        with self.lock:
            self.times.setdefault(kind, []).append(took)
            # a read refused in a 200 is a fault of the profile, never a fast answer
            refused = body.get("refused") if isinstance(body, dict) else None
            if status >= 500 or refused:
                code = (body.get("code", "") if isinstance(body, dict) else "") or f"refused {refused}"
                self.faults.setdefault(f"{kind} {status} {code}", 0)
                self.faults[f"{kind} {status} {code}"] += 1
                reason = (body.get("fault") or body.get("reason") or "") if isinstance(body, dict) else ""
                self.reasons.setdefault(f"{kind} {status} {code}", str(reason)[:300])


def p(values, q):
    if not values:
        return 0.0
    s = sorted(values)
    return s[min(len(s) - 1, int(q * len(s)))]


class Bucket:
    """Writes a second, shared by every session."""

    def __init__(self, rate):
        self.rate, self.tokens, self.at, self.lock = rate, rate, time.monotonic(), threading.Lock()

    def take(self):
        with self.lock:
            now = time.monotonic()
            self.tokens = min(self.rate, self.tokens + (now - self.at) * self.rate)
            self.at = now
            if self.tokens >= 1:
                self.tokens -= 1
                return True
            return False


def pages(wire, body):
    """Every item of a query, page by page."""
    items, cursor = [], None
    while True:
        status, page, _ = wire.post("/v1/query", {**body, **({"cursor": cursor} if cursor else {})})
        if status != 200:
            raise SystemExit(f"the store's directory was not read: {status} {json.dumps(page)[:300]}")
        items.extend(page["items"])
        cursor = page.get("cursor")
        if not cursor:
            return items


def postgres(store):
    """Whether a store names a PostgreSQL database, a `postgresql://` URL or a connection string, which the service
    is given as it is, its password in OBJECTFLOW_STORE_PASSWORD (ADR-0213), where any other text is a file."""
    return store.startswith(("postgresql://", "postgres://")) or any(k in store for k in ("host=", "dbname="))


def cpu_ticks():
    """The machine's busy clock ticks over every core (user, nice, system, irq, softirq and steal), and each process's
    name and user and system ticks by its pid and its start, so that a pid used again is another process."""
    with open("/proc/stat") as f:
        cpu = f.readline().split()
    machine = sum(int(cpu[i]) for i in (1, 2, 3, 6, 7, 8))
    procs = {}
    for d in os.listdir("/proc"):
        if not d.isdigit():
            continue
        try:
            with open(f"/proc/{d}/stat") as f:
                stat = f.read()
        except OSError:
            continue
        rest = stat[stat.rindex(")") + 2:].split()
        procs[(int(d), rest[19])] = (stat[stat.index("(") + 1:stat.rindex(")")], int(rest[11]) + int(rest[12]))
    return machine, procs


class Machine:
    """Each second from `start` to `stop`, the threads busy over the machine, the run's own by part (the service's,
    its store's server's, processes named `postgres`, for a PostgreSQL store, and this script's), and each other
    process's by name (ADR-0235). Gate P, Gate I and `throughput.py` sample with it."""

    def __init__(self, service_pid, on_postgres):
        self.service, self.on_postgres = service_pid, on_postgres
        self.tick, self.samples, self.done = None, [], threading.Event()
        self.thread = threading.Thread(target=self.sample, daemon=True)

    def start(self):
        self.thread.start()

    def stop(self):
        self.done.set()
        self.thread.join()

    def sample(self):
        try:
            self.tick = os.sysconf("SC_CLK_TCK")
            last, at = cpu_ticks(), time.monotonic()
        except (OSError, AttributeError, ValueError):
            return
        stopped = False
        while not stopped:
            # a last sample at the stop, so that a run shorter than a second is sampled too
            stopped = self.done.wait(1.0)
            now, t = cpu_ticks(), time.monotonic()
            ours, others = {"service": 0, "store": 0, "load": 0}, {}
            for key, (name, used) in now[1].items():
                # a process first seen since the last sample started since, so all its ticks are this sample's
                d = used - (last[1][key][1] if key in last[1] else 0)
                if d <= 0:
                    continue
                part = ("service" if key[0] == self.service else "load" if key[0] == os.getpid()
                        else "store" if self.on_postgres and name == "postgres" else None)
                if part:
                    ours[part] += d
                else:
                    others[name] = others.get(name, 0) + d
            # its seconds, the machine's busy ticks, the run's own by part, and each other process's by name
            self.samples.append((t - at, now[0] - last[0], ours, others))
            last, at = now, t

    def report(self, script):
        """Prints the threads busy by part and other work's busiest 10 s, and returns why the run is not decided,
        other work having shared it or the machine not having been sampled, or None."""
        if not self.samples:
            print("threads busy over the run: not sampled, /proc not read")
            return "the machine's threads were not sampled"

        def threads(ticks, samples):
            # ticks over the samples' seconds, so that the last, shorter sample weighs as long as it lasted
            return ticks / self.tick / sum(s[0] for s in samples)

        # other work is the machine's ticks less the run's own, so a process that starts and ends between two
        # samples, as a build's compiler does, is counted though never named
        other = [busy - sum(ours.values()) for _, busy, ours, _ in self.samples]
        part = {k: threads(sum(s[2][k] for s in self.samples), self.samples) for k in ("service", "store", "load")}
        busy = threads(sum(s[1] for s in self.samples), self.samples)
        print(f"threads busy over the run, of {os.cpu_count()}: {busy:.2f}, the service {part['service']:.2f}, the "
              f"store's server {part['store']:.2f}, {script} {part['load']:.2f}, other work "
              f"{threads(sum(other), self.samples):.2f}")
        # its busiest 10 s, sliding by the second, or the whole run where it is shorter: a burst that short can set a
        # report's p95 in Gate P, its second-slowest answer, or a read's median of five in Gate I
        w = min(10, len(other))
        i = max(range(len(other) - w + 1), key=lambda j: threads(sum(other[j:j + w]), self.samples[j:j + w]))
        window = self.samples[i:i + w]
        busiest = threads(sum(other[i:i + w]), window)
        names = {}
        for _, _, _, by in window:
            for name, d in by.items():
                names[name] = names.get(name, 0) + d
        top = sorted(((threads(d, window), k) for k, d in names.items()), reverse=True)[:3]
        length = sum(s[0] for s in window)
        print(f"other work's busiest {length:.1f} s, from {sum(s[0] for s in self.samples[:i]):.1f} s: "
              f"{busiest:.2f} threads" + "".join(f", {k} {v:.2f}" for v, k in top if v >= 0.05))
        if busiest > OTHER_MAX:
            return f"other work used {busiest:.2f} threads over {length:.1f} s of the run, past {OTHER_MAX}"
        return None


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("service")
    ap.add_argument("store")
    ap.add_argument("--seconds", type=int, default=150)
    ap.add_argument("--scale", type=int, default=1, choices=[1, 2])
    ap.add_argument("--memory-max", default="8G")
    ap.add_argument("--seed", type=int, default=11)
    # each part of the profile set apart, to tell what a result comes from: `--reporters 0 --agents 0` plays the
    # sessions and their writes alone
    ap.add_argument("--sessions", type=int, help="people's sessions, 16 at scale 1")
    ap.add_argument("--reporters", type=int, help="report readers, 4 at scale 1")
    ap.add_argument("--agents", type=int, help="agents, 2 at scale 1")
    # the writes offered, past the profile's peak, to find the highest rate the writer answers within PRD C5's 100 ms
    # at p95 (`docs/research/write-throughput.md` §7 item 4)
    ap.add_argument("--writes", type=int, help="writes offered a second, every session's together, 50 at scale 1")
    # the profile's pace (ADR-0210 decision 1, the audit's variant in `audit/cost.md`): a session pauses about 1 s, a
    # report reader or an agent about 10 s; `--stress` plays them back to back, reported beside the gate and never
    # failing it
    ap.add_argument("--think", type=float, default=1.0, help="seconds a session waits between requests")
    ap.add_argument("--report-think", type=float, default=10.0,
                    help="seconds a report reader or an agent waits between reads")
    ap.add_argument("--stress", action="store_true",
                    help="every reader back to back, its result reported and not the gate's")
    a = ap.parse_args()
    if a.stress:
        a.think = a.report_think = 0.0
    sessions = 16 * a.scale if a.sessions is None else a.sessions
    reporters = 4 * a.scale if a.reporters is None else a.reporters
    agents = 2 * a.scale if a.agents is None else a.agents
    writes = WRITES_A_SECOND * a.scale if a.writes is None else a.writes
    memory_max = size(a.memory_max)
    work = pathlib.Path(tempfile.mkdtemp(prefix="objectflow-profile-"))
    # a file's copy, so each run starts from the store it was given; a PostgreSQL database is used as it is,
    # its run's writes kept, so a run that must start from the same state is given a store built for it
    on_postgres = postgres(a.store)
    if on_postgres:
        copy = a.store
    else:
        copy = work / "store.sqlite"
        shutil.copy(a.store, copy)
        os.chmod(copy, 0o600)
    proc = subprocess.Popen([a.service, "--store", str(copy), "--port", "0", "--attempt-retention", "90 days"],
                            stderr=subprocess.PIPE, text=True)
    said = []
    try:
        while not (m := re.search(r"listening on (http://127\.0\.0\.1:\d+)", said[-1] if said else "")):
            line = proc.stderr.readline()
            if not line:
                raise SystemExit("the service stopped before it listened:\n" + "".join(said))
            said.append(line)
        threading.Thread(target=lambda: [None for _ in proc.stderr], daemon=True).start()
        wire = Wire(m.group(1))
        staff = [(o["id"], o["fields"]["user_id"])
                 for o in pages(wire, {"actor": OPERATOR, "type": "Employee", "fields": ["user_id"],
                                       "limit": 1000, "reads_personal": True})]
        claims = [(o["id"], o["fields"]["claimant"])
                  for o in pages(wire, {"actor": OPERATOR, "type": "Claim", "fields": ["claimant"], "limit": 1000})]
        categories = [o["id"] for o in pages(wire, {"actor": OPERATOR, "type": "ExpenseCategory", "limit": 1000})]
        identity = dict(staff)
        record, bucket = Record(), Bucket(writes)
        stop = time.monotonic() + a.seconds
        peak = [0]

        def session(k):
            rng = random.Random(a.seed * 100 + k)
            while time.monotonic() < stop:
                claim, claimant = rng.choice(claims)
                me = {"id": identity.get(claimant, "operator")}
                if bucket.take():
                    status, out, took = wire.post("/v1/request", {
                        "actor": me, "type": "Claim", "transition": "draft",
                        "inputs": {"claimant": claimant, "title": "Profile"}})
                    record.add("write", status, took, out)
                    continue
                roll = rng.random()
                if roll < 0.6:
                    status, out, took = wire.post("/v1/get", {"actor": me, "id": claim})
                    record.add("one-object", status, took, out)
                elif roll < 0.8:
                    # an offer decided by a personal member, read as the team's application opts in for a
                    # person's own claim (ADR-0206)
                    status, out, took = wire.post("/v1/availability", {"actor": me, "id": claim,
                                                                        "reads_personal": True})
                    record.add("one-object", status, took, out)
                else:
                    status, out, took = wire.post("/v1/query", {
                        "actor": me, "type": "Claim", "filter": "state == Claim.SUBMITTED", "limit": 50})
                    record.add("worklist", status, took, out)
                if a.think:
                    time.sleep(rng.expovariate(1 / a.think))

        def reports(k, actor, kind):
            rng = random.Random(a.seed * 1000 + k)
            # a pause before the first read as before every later one, so the readers start spaced as their pace
            # keeps them; every reader at once, as after a restart, is the soak's (ADR-0234)
            if a.report_think:
                time.sleep(rng.expovariate(1 / a.report_think))
            while time.monotonic() < stop:
                name, keep = rng.choice(REPORTS)
                status, out, took = wire.post("/v1/metric", {"actor": actor, "name": name, "keep": keep,
                                                             "reads_personal": True})
                record.add(f"metric {name}", status, took, out)
                if kind == "agent":
                    status, out, took = wire.post("/v1/query", {
                        "actor": actor, "type": "ClaimLine", "filter": "state == ClaimLine.LISTED", "limit": 20})
                    record.add("agent query", status, took, out)
                if a.report_think:
                    time.sleep(rng.expovariate(1 / a.report_think))

        def rss():
            while time.monotonic() < stop:
                try:
                    status = pathlib.Path(f"/proc/{proc.pid}/status").read_text()
                    kb = int(re.search(r"VmRSS:\s+(\d+) kB", status).group(1))
                    peak[0] = max(peak[0], kb * 1024)
                except (OSError, AttributeError):
                    pass
                time.sleep(0.5)

        threads = [threading.Thread(target=session, args=(k,)) for k in range(sessions)]
        threads += [threading.Thread(target=reports, args=(k, OPERATOR, "person")) for k in range(reporters)]
        threads += [threading.Thread(target=reports, args=(100 + k, {"id": "assistant"}, "agent"))
                    for k in range(agents)]
        threads.append(threading.Thread(target=rss))
        machine = Machine(proc.pid, on_postgres)
        load = os.getloadavg()
        before = given_back(wire.url)
        machine.start()
        for t in threads:
            t.start()
        for t in threads:
            t.join()
        machine.stop()
        after = given_back(wire.url)
        failed = []
        print(f"Gate P: {pathlib.Path(a.store).name}, {len(claims)} claims, {len(staff)} employees, scale {a.scale}, "
              f"{a.seconds} s, {sessions} sessions, {reporters} report readers, {agents} agents, pauses "
              f"{a.think} s and {a.report_think} s; load average at the start {load[0]:.1f}, {os.cpu_count()} threads")
        # over the run's own seconds, not until its threads end, which waits out each session's last pause; the
        # bucket starts full, so a second's writes more are offered than the rate times the seconds
        print(f"writes offered {writes} a second, answered {len(record.times.get('write', [])) / a.seconds:.1f} a "
              f"second over {a.seconds} s")
        print("| class | answers | p50 ms | p95 ms | max ms |")
        print("|---|---|---|---|---|")
        for kind in sorted(record.times):
            t = record.times[kind]
            print(f"| {kind} | {len(t)} | {p(t, 0.5) * 1e3:.1f} | {p(t, 0.95) * 1e3:.1f} | {max(t) * 1e3:.1f} |")
            bound = 1.0 if kind.startswith("metric") else 0.1 if kind in ("write", "one-object") else None
            if bound is not None and p(t, 0.95) > bound:
                failed.append(f"{kind}'s p95 is {p(t, 0.95) * 1e3:.0f} ms, past {bound * 1e3:.0f} ms")
        for fault, n in sorted(record.faults.items()):
            failed.append(f"{n} answered {fault}" + (f", the first said: {record.reasons[fault]}"
                                                     if record.reasons.get(fault) else ""))
        print(f"peak resident memory: {peak[0] / (1 << 20):.0f} MiB, against {memory_max / (1 << 20):.0f} MiB")
        if peak[0] > memory_max:
            failed.append(f"resident memory reached {peak[0] / (1 << 20):.0f} MiB")
        # how often what the service freed was given back while the load ran, reported and not bounded: a request's
        # time decides it (ADR-0187 decision 2), which the machine's speed moves
        print("memory given back while the load ran: " + (f"{after - before} times" if None not in (before, after)
                                                          else "not reported by the service"))
        undecided = machine.report("load.py")
        for f in failed:
            print(f"{'MISSED' if a.stress or undecided else 'FAILED'}: {f}")
        if undecided:
            print(f"UNDECIDED: {undecided}, so the run is not Gate P's result")
        if a.stress:
            print("stress run, back to back: reported beside Gate P, which it does not decide")
            return 0
        if undecided:
            print("Gate P: not decided, run it again")
            return 3
        print("Gate P: " + ("failed" if failed else "passed"))
        return 1 if failed else 0
    finally:
        proc.terminate()
        proc.wait()
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
