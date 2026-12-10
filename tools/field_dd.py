#!/usr/bin/env python3
"""Pull field data from Datadog (ADR-0051 s7, s8; FIELD-SPIKE).

Stdlib only. Reads logs (`/api/v2/logs/events/search`) and RUM events (`/api/v2/rum/events/search`) from Datadog US1
with cursor pagination and writes them as JSON lines under `field-cache/` at the repo root (gitignored).

Credentials: the first of DATADOG_PAT, DATADOG_APP_KEY, DATADOG_API_KEY found in the environment, then in the
repo-root `.env`. A personal access token (`ddpat_...`) is sent alone as `DD-APPLICATION-KEY`; a classic
application key is sent with the API key from DATADOG_API_KEY. That token is held in a `Secret` that never prints:
it is not logged, not put in a URL and not put in an exception message (every error text goes through `redact`),
and every cached line goes through `redact` too, so a reply that echoes it never reaches `field-cache/`.

The `spike` command alone sends data in, through the browser intake, with the gui-telemetry **client token**
(GUI_TELEMETRY_CLIENT_TOKEN, else the shared one). That token is public by design (D281) and goes in the intake URL
as `dd-api-key`, the way gui-telemetry sends it; it is still redacted from output. "Never in a URL" is about the
API token above.

RUM pulls read only the gui-telemetry RUM application (GUI_TELEMETRY_RUM_APPLICATION, else gui-telemetry's shared
one; `--application` may only name that id), enforced twice: the query is `@application.id:<id> AND (<query>)` with
the user query required to balance its parentheses and quotes, and every returned event of another application is
dropped and counted. The Datadog org holds other products' RUM data that must not be pulled.

    python3 tools/field_dd.py logs  --query 'service:diskcleaner' --from now-1h [--to now] [--max N] [--out NAME]
    python3 tools/field_dd.py rum   --query '@type:action' --from now-1d [--application ID]
    python3 tools/field_dd.py spike [--lengths 1024,65536] [--chunk 32768]   # FIELD-SPIKE (docs/m10/field-spike.md)
    python3 tools/field_dd.py --self-test            # offline: redaction, pagination, retries

`tools/field.py pull` imports `Client`, `pull` and `CACHE` from here.
"""

from __future__ import annotations

import argparse
import base64
import gzip
import io
import hashlib
import json
import os
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid
import zlib
from collections.abc import Callable, Iterator
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CACHE = ROOT / "field-cache"
API = "https://api.datadoghq.com"
INTAKE = "https://browser-intake-datadoghq.com/api/v2"
TOKEN_KEYS = ("DATADOG_PAT", "DATADOG_APP_KEY", "DATADOG_API_KEY")
RUM_APPLICATION_KEY = "GUI_TELEMETRY_RUM_APPLICATION"
CLIENT_TOKEN_KEY = "GUI_TELEMETRY_CLIENT_TOKEN"
# The shared client token from crates/gui-telemetry/src/lib.rs (SHARED_CLIENT_TOKEN). It can only send data in and
# is public by design (D281); it is still kept out of output.
SHARED_CLIENT_TOKEN = "pub2cf2040362992964cc7b2e2efc783384"
PAGE_LIMIT = 1000  # Datadog's maximum page size for both search APIs.
RETRIES = 5

# Shapes of Datadog credentials, redacted from any text even when they are not the loaded secret.
_SECRET_SHAPES = re.compile(r"ddpat_[A-Za-z0-9_\-]+|ddapp_[A-Za-z0-9_\-]+|\bpub[0-9a-f]{32}\b|\b[0-9a-f]{40}\b|\b[0-9a-f]{32}\b")
_LOADED: list[str] = []


class Secret:
    """A credential that does not print. Read the value only through `reveal`, at the point a header is built."""

    __slots__ = ("_value",)

    def __init__(self, value: str):
        self._value = value
        if value and value not in _LOADED:
            _LOADED.append(value)

    def reveal(self) -> str:
        return self._value

    @property
    def kind(self) -> str:
        if self._value.startswith("ddpat_"):
            return "personal access token"
        if self._value.startswith("pub"):
            return "client token"
        return "key"

    def __repr__(self) -> str:
        return f"Secret(<redacted {self.kind}>)"

    __str__ = __repr__

    def __format__(self, spec: str) -> str:
        return repr(self)

    def __reduce__(self):  # no pickling a secret to disk
        raise TypeError("a Secret cannot be pickled")


def redact(text: object) -> str:
    """`text` with every loaded secret and anything shaped like a Datadog credential replaced."""
    out = str(text)
    for value in sorted(_LOADED, key=len, reverse=True):
        out = out.replace(value, "<redacted>")
    return _SECRET_SHAPES.sub("<redacted>", out)


class DatadogError(Exception):
    """An API failure. Its message is redacted when it is made."""

    def __init__(self, status: int, text: str):
        self.status = status
        super().__init__(redact(f"Datadog answered {status}: {text[:400]}" if status else text[:400]))


def read_env(path: Path = ROOT / ".env") -> dict[str, str]:
    """`KEY=value` lines of a dotenv file; comments and blank lines skipped, surrounding quotes removed."""
    values: dict[str, str] = {}
    try:
        lines = path.read_text().splitlines()
    except FileNotFoundError:
        return values
    for line in lines:
        line = line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        key, _, value = line.partition("=")
        key = key.strip().removeprefix("export ").strip()
        value = value.strip()
        if len(value) >= 2 and value[0] == value[-1] and value[0] in "'\"":
            value = value[1:-1]
        values[key] = value
    return values


def setting(key: str, env: dict[str, str] | None = None, dotenv: dict[str, str] | None = None) -> str | None:
    env = os.environ if env is None else env
    dotenv = read_env() if dotenv is None else dotenv
    return env.get(key) or dotenv.get(key) or None


def credentials(env: dict[str, str] | None = None, dotenv: dict[str, str] | None = None) -> dict[str, Secret]:
    """The request headers' secrets: `DD-APPLICATION-KEY` always, `DD-API-KEY` only for a classic app key."""
    for key in TOKEN_KEYS:
        value = setting(key, env, dotenv)
        if not value:
            continue
        app = Secret(value)
        if value.startswith("ddpat_"):
            return {"DD-APPLICATION-KEY": app}
        api = setting("DATADOG_API_KEY", env, dotenv)
        if key != "DATADOG_API_KEY" and api and not api.startswith("ddpat_"):
            return {"DD-APPLICATION-KEY": app, "DD-API-KEY": Secret(api)}
        return {"DD-APPLICATION-KEY": app}
    raise DatadogError(0, f"no Datadog token: set one of {', '.join(TOKEN_KEYS)} in the environment or .env")


# A transport takes (method, url, headers, body) and returns (status, lower-cased headers, body bytes).
Transport = Callable[[str, str, dict[str, str], bytes | None], tuple[int, dict[str, str], bytes]]


def urllib_transport(method: str, url: str, headers: dict[str, str], body: bytes | None) -> tuple[int, dict[str, str], bytes]:
    request = urllib.request.Request(url, data=body, method=method, headers=headers)
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return response.status, {k.lower(): v for k, v in response.headers.items()}, response.read()
    except urllib.error.HTTPError as error:
        status, answer = error.code, {k.lower(): v for k, v in (error.headers or {}).items()}
        try:
            data = error.read()
        except OSError:
            data = b""
        return status, answer, data
    except (urllib.error.URLError, OSError) as error:
        # The reason never carries headers; redact all the same, and drop the chain that holds the request.
        raise DatadogError(0, f"network: {getattr(error, 'reason', error)}") from None


class RateLog:
    """The rate-limit headers the search API answered with, and the 429s."""

    def __init__(self):
        self.seen: dict[str, dict[str, str]] = {}
        self.throttled = 0

    def note(self, path: str, headers: dict[str, str]):
        limits = {k.removeprefix("x-ratelimit-"): v for k, v in headers.items() if k.startswith("x-ratelimit-")}
        if limits:
            self.seen[path] = limits


class Client:
    def __init__(self, secrets: dict[str, Secret], transport: Transport = urllib_transport,
                 sleep: Callable[[float], None] = time.sleep, api: str = API,
                 env: dict[str, str] | None = None, dotenv: dict[str, str] | None = None):
        self._secrets = secrets
        self.transport = transport
        self.sleep = sleep
        self.api = api
        self.rates = RateLog()
        self.application = gui_telemetry_application(env, dotenv)
        self.dropped_rum = 0

    @classmethod
    def from_env(cls, **kwargs) -> Client:
        return cls(credentials(), **kwargs)

    def __repr__(self) -> str:
        return f"Client({self.api}, {sorted(self._secrets)} redacted)"

    def post(self, path: str, body: dict) -> dict:
        """POST JSON to the API, waiting out 429s (by `x-ratelimit-reset`) up to RETRIES times."""
        data = json.dumps(body).encode()
        for attempt in range(RETRIES + 1):
            headers = {"Content-Type": "application/json", "Accept": "application/json"}
            headers.update({name: secret.reveal() for name, secret in self._secrets.items()})
            status, answer, payload = self.transport("POST", self.api + path, headers, data)
            del headers
            self.rates.note(path, answer)
            if status == 429 and attempt < RETRIES:
                self.rates.throttled += 1
                try:
                    wait = float(answer.get("x-ratelimit-reset", "2"))
                except ValueError:
                    wait = 2.0
                self.sleep(min(max(wait, 1.0), 60.0))
                continue
            if 500 <= status < 600 and attempt < RETRIES:
                self.sleep(2.0 * (attempt + 1))
                continue
            if status // 100 != 2:
                raise DatadogError(status, payload.decode("utf-8", "replace"))
            return json.loads(payload or b"{}")
        raise DatadogError(429, "rate limited")  # pragma: no cover (the loop returns or raises)

    def search(self, path: str, query: str, start: str, end: str, max_events: int | None = None,
               sort: str = "timestamp") -> Iterator[dict]:
        """Every event matching `query` in [start, end], oldest first, following `meta.page.after`. A cursor seen
        before in this pull ends it, so a cycle (A, B, A) cannot repeat a page or loop."""
        cursor = None
        seen: set[str] = set()
        sent = 0
        while True:
            limit = PAGE_LIMIT if max_events is None else min(PAGE_LIMIT, max_events - sent)
            if limit <= 0:
                return
            page: dict = {"limit": limit}
            if cursor:
                page["cursor"] = cursor
            body = {"filter": {"query": query, "from": start, "to": end}, "page": page, "sort": sort}
            if path == LOGS:
                body["filter"]["indexes"] = ["*"]
            answer = self.post(path, body)
            data = answer.get("data") or []
            for event in data:
                yield event
                sent += 1
                if max_events is not None and sent >= max_events:
                    return
            next_cursor = ((answer.get("meta") or {}).get("page") or {}).get("after")
            if not data or not next_cursor or next_cursor in seen:
                return
            seen.add(next_cursor)
            cursor = next_cursor

    def logs(self, query: str, start: str, end: str = "now", max_events: int | None = None) -> Iterator[dict]:
        return self.search(LOGS, query, start, end, max_events)

    def rum(self, query: str, start: str, end: str = "now", application: str | None = None,
            max_events: int | None = None) -> Iterator[dict]:
        """RUM events of the gui-telemetry application only, enforced twice: the query carries the filter as its own
        AND term, and every returned event of another application is dropped and counted in `dropped_rum`."""
        scoped = rum_query(query, application, env={RUM_APPLICATION_KEY: self.application}, dotenv={})
        return self._own_rum(self.search(RUM, scoped, start, end, max_events))

    def _own_rum(self, events: Iterator[dict]) -> Iterator[dict]:
        for event in events:
            if event_application(event) == self.application:
                yield event
            else:
                self.dropped_rum += 1


LOGS = "/api/v2/logs/events/search"
RUM = "/api/v2/rum/events/search"
# gui-telemetry's shared RUM application (crates/gui-telemetry/src/lib.rs SHARED_RUM_APPLICATION, D281).
SHARED_RUM_APPLICATION = "f8804b77-c0df-4d7f-bd0a-81556b2be68e"
_APPLICATION_ID = re.compile(r"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$")


def gui_telemetry_application(env: dict[str, str] | None = None, dotenv: dict[str, str] | None = None) -> str:
    """The one RUM application a pull may read: GUI_TELEMETRY_RUM_APPLICATION, else gui-telemetry's shared one."""
    application = setting(RUM_APPLICATION_KEY, env, dotenv) or SHARED_RUM_APPLICATION
    if not application:
        raise DatadogError(0, f"no gui-telemetry RUM application configured ({RUM_APPLICATION_KEY})")
    if not _APPLICATION_ID.fullmatch(application):
        raise DatadogError(0, f"{RUM_APPLICATION_KEY} is not a RUM application id")
    return application


def event_application(event: dict) -> str | None:
    """`attributes.attributes.application.id` of a RUM event, or None."""
    inner = (event.get("attributes") or {}) if isinstance(event, dict) else {}
    inner = inner.get("attributes") if isinstance(inner, dict) else None
    application = inner.get("application") if isinstance(inner, dict) else None
    found = application.get("id") if isinstance(application, dict) else None
    return found if isinstance(found, str) else None


def check_group(query: str) -> None:
    """Raise unless `query`'s parentheses balance outside quotes and backslash escapes: a user query is wrapped in
    one group, and an unbalanced one (`*) OR (*`) would close that group and escape the application filter."""
    depth, quoted, escaped = 0, False, False
    for ch in query:
        if escaped:
            escaped = False
        elif ch == "\\":
            escaped = True
        elif ch == '"':
            quoted = not quoted
        elif quoted:
            continue
        elif ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
            if depth < 0:
                break
    if depth or quoted or escaped:
        raise DatadogError(0, "the RUM query has unbalanced parentheses or quotes")


def rum_query(query: str, application: str | None = None, *, env: dict[str, str] | None = None,
              dotenv: dict[str, str] | None = None) -> str:
    """`query` restricted to one RUM application: the filter is a separate AND term and the user query one balanced
    group. There is no way to pull without the filter."""
    configured = gui_telemetry_application(env, dotenv)
    if application is not None and application != configured:
        raise DatadogError(0, f"RUM pulls only read the gui-telemetry application ({RUM_APPLICATION_KEY})")
    application = configured
    query = query.strip()
    if not query or query == "*":
        return f"@application.id:{application}"
    check_group(query)
    return f"@application.id:{application} AND ({query})"


def cache_path(name: str) -> Path:
    """A file under field-cache/; `name` cannot leave it."""
    safe = re.sub(r"[^A-Za-z0-9._-]", "_", name).lstrip(".") or "pull"
    if not safe.endswith(".jsonl"):
        safe += ".jsonl"
    return CACHE / safe


def pull(client: Client, kind: str, query: str, start: str, end: str = "now", out: str | None = None,
         application: str | None = None, max_events: int | None = None) -> tuple[Path, int]:
    """Write the matching events as JSON lines to field-cache/<out>; returns the path and the event count."""
    if kind == "logs":
        events = client.logs(query, start, end, max_events)
    elif kind == "rum":
        events = client.rum(query, start, end, application, max_events)
    else:
        raise ValueError(f"unknown kind {kind!r}")
    path = cache_path(out or f"{kind}-{time.strftime('%Y%m%dT%H%M%S')}")
    CACHE.mkdir(exist_ok=True)
    with path.open("w") as file:
        count = write_events(events, file)
    if client.dropped_rum:
        print(f"warning: dropped {client.dropped_rum} RUM events of other applications", file=sys.stderr)
    return path, count


def write_events(events, file) -> int:
    """Write each event as one redacted JSON line (a credential echoed in a reply never reaches the cache)."""
    count = 0
    for event in events:
        file.write(redact(json.dumps(event, separators=(",", ":"))) + "\n")
        count += 1
    return count


# ---------------------------------------------------------------------------------------------------------------
# FIELD-SPIKE measurements: send small test logs through the browser intake with the shared client token, then pull
# them back. Service `gui-telemetry-check`, tag `env:spike`, one `spike_run` id per run.


def _intake_post(logs: list[dict], encoding: str | None = None, client_token: Secret | None = None) -> tuple[int, str]:
    token = client_token or Secret(setting(CLIENT_TOKEN_KEY) or SHARED_CLIENT_TOKEN)
    body = json.dumps(logs).encode()
    headers = {"Content-Type": "application/json", "DD-EVP-ORIGIN": "gui", "DD-REQUEST-ID": str(uuid.uuid4())}
    if encoding == "deflate":  # HTTP "deflate" is the zlib format (RFC 9110 8.4.1.2); miniz_oxide writes it too.
        body, headers["Content-Encoding"] = zlib.compress(body, 6), "deflate"
    elif encoding == "deflate-raw":
        compressor = zlib.compressobj(6, zlib.DEFLATED, -15)
        body, headers["Content-Encoding"] = compressor.compress(body) + compressor.flush(), "deflate"
    elif encoding == "gzip":
        body, headers["Content-Encoding"] = gzip.compress(body, 6), "gzip"
    query = urllib.parse.urlencode({"dd-api-key": token.reveal(), "ddsource": "gui"})
    status, _, payload = urllib_transport("POST", f"{INTAKE}/logs?{query}", headers, body)
    return status, redact(payload.decode("utf-8", "replace")[:200])


def _probe(run: str, label: str, **fields) -> dict:
    log = {"ddsource": "gui", "service": "gui-telemetry-check", "ddtags": "env:spike", "spike_run": run,
           "spike": label, "message": f"field spike {label}"}
    log.update(fields)
    return log


def _noise(size: int, seed: str) -> str:
    """`size` characters of incompressible base64, reproducible from `seed`."""
    out, counter = bytearray(), 0
    while len(out) * 4 < size * 3 + 4:
        out += hashlib.sha256(f"{seed}:{counter}".encode()).digest()
        counter += 1
    return base64.b64encode(bytes(out)).decode()[:size]


def _wait_for(client: Client, query: str, sent: dict[str, float], timeout: float) -> tuple[list[dict], dict[str, float]]:
    """Poll the logs search (every 2 s) until every label in `sent` is found or `timeout` passes since the last send.
    Returns the events and, per label, the seconds from its 2xx to the poll that first saw it."""
    found: list[dict] = []
    seen: dict[str, float] = {}
    last = max(sent.values())
    while time.time() - last < timeout:
        found = list(client.logs(query, "now-1h", "now"))
        now = time.time()
        for event in found:
            label = ((event.get("attributes") or {}).get("attributes") or {}).get("spike")
            if label in sent and label not in seen:
                seen[label] = round(now - sent[label], 1)
        if len(seen) == len(sent):
            break
        time.sleep(2)
    return found, seen


SPIKE_LENGTHS = (1024, 4096, 16384, 32768, 49152, 65536, 131072, 262144, 524288, 1_000_000)
ENCODINGS = ("deflate", "deflate-raw", "gzip")
BASE85_ALPHABET = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz!#$%&()*+-;<=>?@^_`{|}~"


def spike_base85(client: Client, timeout: float) -> dict:
    """Send and read back one synthetic D328 probe."""
    run = uuid.uuid4().hex
    service, label = "field-obs-check", "base85"
    size = 1_000_000
    value = (BASE85_ALPHABET * (size // len(BASE85_ALPHABET) + 1))[:size]
    expected = hashlib.sha256(value.encode("ascii")).hexdigest()
    log = _probe(run, label, service=service, blob=value, blob_sha=expected)
    status, _ = _intake_post([log], "deflate")
    report = {"run": run, "intake_status": status, "sent_chars": size, "sent_sha256": expected,
              "stored_chars": None, "stored_sha256": None, "round_trip": False}
    if status // 100 != 2:
        return report
    found, _ = _wait_for(client, f"service:{service} @spike_run:{run} @spike:{label}",
                         {label: time.time()}, timeout)
    for event in found:
        custom = (event.get("attributes") or {}).get("attributes") or {}
        if custom.get("spike_run") != run or custom.get("spike") != label:
            continue
        stored = custom.get("blob")
        if isinstance(stored, str):
            actual = hashlib.sha256(stored.encode()).hexdigest()
            report.update(stored_chars=len(stored), stored_sha256=actual, round_trip=actual == expected)
        break
    return report


def spike(client: Client, lengths: tuple[int, ...] = SPIKE_LENGTHS, message: int = 65536,
          encodings: tuple[str, ...] = ENCODINGS, chunk: int = 32768, blob_bytes: int = 250_000,
          timeout: float = 300) -> dict:
    """Send the probes, pull them back, and report what the intake kept. Each probe is one log in its own request
    (a refusal is then attributable), except the chunks, which go as one deflated batch."""
    run = uuid.uuid4().hex[:12]
    report: dict = {"run": run}
    sent: dict[str, float] = {}
    answers: dict[str, list] = {}

    def send(label: str, logs: list[dict], encoding: str | None = None):
        status, text = _intake_post(logs, encoding)
        answers[label] = [status, len(json.dumps(logs)), text]
        if status // 100 == 2:
            sent[label] = time.time()

    def sha(text: str) -> str:
        return hashlib.sha256(text.encode()).hexdigest()

    # 1. Attribute length kept whole: one log per length, the value as `blob` and its sha256 as `blob_sha`.
    for n in lengths:
        value = _noise(n, f"{run}:{n}")
        send(f"len{n}", [_probe(run, f"len{n}", blob=value, blob_len=n, blob_sha=sha(value))])
    # The `message` attribute may be treated apart from custom attributes.
    if message:
        value = _noise(message, f"{run}:message")
        send(f"msg{message}", [_probe(run, f"msg{message}", blob_len=message, blob_sha=sha(value)) | {"message": value}])

    # 2. Compressed request bodies.
    for encoding in encodings:
        value = _noise(8192, f"{run}:{encoding}")
        send(f"enc-{encoding}", [_probe(run, f"enc-{encoding}", blob=value, blob_len=8192, blob_sha=sha(value))], encoding)

    # 3. A base64 blob split across N logs (one deflated request), reassembled from the search API.
    digest = None
    if chunk:
        half = blob_bytes // 2  # half incompressible, half zeros, then deflated: like a profile blob
        blob = zlib.compress(_noise(half, f"{run}:blob").encode() + b"\0" * half)
        encoded = base64.b64encode(blob).decode()
        parts = [encoded[i:i + chunk] for i in range(0, len(encoded), chunk)]
        digest = hashlib.sha256(blob).hexdigest()
        batch = [_probe(run, f"chunk{i}", chunk_index=i, chunk_count=len(parts), chunk_sha=digest, chunk=p)
                 for i, p in enumerate(parts)]
        status, text = _intake_post(batch, "deflate")
        answers["chunks"] = [status, len(json.dumps(batch)), text]
        if status // 100 == 2:
            now = time.time()
            sent.update({f"chunk{i}": now for i in range(len(parts))})
        report["chunks_sent"] = {"parts": len(parts), "chunk_chars": chunk, "blob_bytes": len(blob)}
    report["intake"] = answers  # label -> [status, request JSON bytes before compression, answer]

    found, seen = _wait_for(client, f"service:gui-telemetry-check @spike_run:{run}", sent, timeout)
    report["found"] = f"{len(seen)} of {len(sent)} accepted"
    report["missing"] = sorted(set(sent) - set(seen))
    delays = sorted(seen.values())
    if delays:
        report["indexing_delay_s"] = {"min": delays[0], "median": delays[len(delays) // 2], "max": delays[-1]}

    kept = {}
    for event in found:
        attributes = event.get("attributes") or {}
        custom = attributes.get("attributes") or {}
        label = custom.get("spike", "")
        if not label.startswith(("len", "msg", "enc-")):
            continue
        value = attributes.get("message", "") if label.startswith("msg") else custom.get("blob", "")
        if not isinstance(value, str):
            value = json.dumps(value)
        kept[label] = {"sent": custom.get("blob_len"), "stored": len(value), "whole": sha(value) == custom.get("blob_sha")}
    report["kept"] = kept

    if digest:
        chunks = sorted((((e.get("attributes") or {}).get("attributes") or {}) for e in found), key=lambda a: a.get("chunk_index", -1))
        chunks = [c for c in chunks if str(c.get("spike", "")).startswith("chunk")]
        try:
            same = hashlib.sha256(base64.b64decode("".join(c.get("chunk", "") for c in chunks))).hexdigest() == digest
        except (ValueError, TypeError):
            same = False
        report["chunks_back"] = {"parts": len(chunks), "round_trip": same}
    report["rates"] = client.rates.seen
    report["throttled"] = client.rates.throttled
    return report


# ---------------------------------------------------------------------------------------------------------------
# Self-test: offline, no network.


def self_test() -> int:
    failures: list[str] = []
    hermetic = {"env": {}, "dotenv": {}}  # no process environment or .env in the checks

    def check(name: str, ok: bool):
        if not ok:
            failures.append(name)

    pat = "ddpat_" + "Ab3-xY_" * 8
    secret = Secret(pat)
    check("repr hides the token", pat not in repr(secret) and pat not in str(secret) and pat not in f"{secret}")
    check("format spec hides the token", pat not in f"{secret!s:>80}" and pat not in "%s %r" % (secret, secret))
    check("redact removes a loaded secret", redact(f"x {pat} y") == "x <redacted> y")
    check("redact removes PAT shapes", "ddpat_" not in redact("token ddpat_Q9z-other_secret"))
    check("redact removes client tokens", "pub" + "0" * 32 not in redact("k=pub" + "0" * 32))
    check("redact keeps a sha256", redact("a" * 64) == "a" * 64)
    try:
        import pickle
        pickle.dumps(secret)
        check("secret refuses pickling", False)
    except TypeError:
        pass
    error = DatadogError(403, f'{{"errors":["bad key {pat}"]}}')
    check("errors are redacted", pat not in str(error) and pat not in repr(error))

    # Credentials: order, PAT alone, classic pair.
    creds = credentials(env={}, dotenv={"DATADOG_API_KEY": pat})
    check("PAT goes alone as the app key", list(creds) == ["DD-APPLICATION-KEY"] and creds["DD-APPLICATION-KEY"].reveal() == pat)
    creds = credentials(env={"DATADOG_PAT": pat}, dotenv={"DATADOG_API_KEY": "1" * 32})
    check("DATADOG_PAT wins", list(creds) == ["DD-APPLICATION-KEY"] and creds["DD-APPLICATION-KEY"].reveal() == pat)
    creds = credentials(env={}, dotenv={"DATADOG_APP_KEY": "2" * 40, "DATADOG_API_KEY": "1" * 32})
    check("classic app key travels with the API key", sorted(creds) == ["DD-API-KEY", "DD-APPLICATION-KEY"])
    try:
        credentials(env={}, dotenv={})
        check("missing token fails", False)
    except DatadogError as missing:
        check("missing token names the keys", "DATADOG_PAT" in str(missing))

    # Pagination over a fake transport: three pages, a 429 in the middle, a 503, then the end.
    calls: list[dict] = []
    seen_headers: list[dict[str, str]] = []
    sleeps: list[float] = []
    pages = {None: (["a", "b"], "c1"), "c1": (["c", "d"], "c2"), "c2": (["e"], None)}
    script = iter([429, 200, 503, 200, 200])

    def fake(method, url, headers, body):
        seen_headers.append(headers)
        request = json.loads(body)
        calls.append(request)
        status = next(script)
        if status != 200:
            return status, {"x-ratelimit-reset": "3", "x-ratelimit-limit": "300"}, b'{"errors":["slow down"]}'
        cursor = request["page"].get("cursor")
        data, after = pages[cursor]
        meta = {"page": {"after": after}} if after else {}
        rate = {"x-ratelimit-limit": "300", "x-ratelimit-remaining": "299", "x-ratelimit-period": "60"}
        return 200, rate, json.dumps({"data": [{"id": d} for d in data], "meta": meta}).encode()

    client = Client({"DD-APPLICATION-KEY": Secret(pat)}, transport=fake, sleep=sleeps.append, **hermetic)
    ids = [e["id"] for e in client.logs("service:x", "now-1h")]
    check("pagination follows cursors to the end", ids == ["a", "b", "c", "d", "e"])
    check("cursor is sent on later pages", [c["page"].get("cursor") for c in calls] == [None, None, "c1", "c1", "c2"])
    check("429 waits the reset and 5xx backs off", sleeps == [3.0, 2.0] and client.rates.throttled == 1)
    check("rate headers are kept", client.rates.seen.get(LOGS, {}).get("limit") == "300")
    check("token only in headers", all(pat not in json.dumps(c) for c in calls)
          and all(h.get("DD-APPLICATION-KEY") == pat for h in seen_headers))
    check("logs search asks every index", calls[0]["filter"].get("indexes") == ["*"])
    check("client repr hides the token", pat not in repr(client))

    # max_events stops mid-page and shrinks the page size.
    script = iter([200] * 5)
    calls.clear()
    ids = [e["id"] for e in client.logs("q", "now-1h", max_events=3)]
    check("max_events caps the pull", ids == ["a", "b", "c"] and calls[0]["page"]["limit"] == 3
          and calls[1]["page"]["limit"] == 1)

    # A repeated cursor ends the pull instead of looping.
    def stuck(method, url, headers, body):
        return 200, {}, json.dumps({"data": [{"id": "z"}], "meta": {"page": {"after": "same"}}}).encode()

    looped = list(Client({}, transport=stuck, sleep=sleeps.append, **hermetic).logs("q", "now-1h"))
    check("a repeated cursor stops", len(looped) == 2)

    # A cursor cycle A -> B -> A ends before the page at A is asked for a second time.
    cycle = {None: ("p0", "A"), "A": ("pA", "B"), "B": ("pB", "A")}
    asked: list[str | None] = []

    def cyclic(method, url, headers, body):
        cursor = json.loads(body)["page"].get("cursor")
        asked.append(cursor)
        if len(asked) > 10:
            return 200, {}, b'{"data": []}'  # the broken variant ends here instead of hanging the self-test
        item, after = cycle[cursor]
        return 200, {}, json.dumps({"data": [{"id": item}], "meta": {"page": {"after": after}}}).encode()

    ids = [e["id"] for e in Client({}, transport=cyclic, sleep=sleeps.append, **hermetic).logs("q", "now-1h")]
    check("cursor cycle stops before a seen cursor", ids == ["p0", "pA", "pB"] and asked == [None, "A", "B"])

    # An API error is raised redacted, with the token echoed in its body.
    def echo(method, url, headers, body):
        return 403, {}, json.dumps({"errors": [f"Forbidden for {headers['DD-APPLICATION-KEY']}"]}).encode()

    try:
        list(Client({"DD-APPLICATION-KEY": Secret(pat)}, transport=echo, sleep=sleeps.append, **hermetic).logs("q", "now-1h"))
        check("403 raises", False)
    except DatadogError as forbidden:
        check("403 is redacted", pat not in str(forbidden) and forbidden.status == 403)

    # A credential echoed in a 200 reply never reaches the cache; sha256 and UUID ids stay.
    digest = "ab" * 32
    def echo_ok(method, url, headers, body):
        event = {"id": "e1", "attributes": {"message": headers["DD-APPLICATION-KEY"], "sha": digest,
                                            "session": "f8804b77-c0df-4d7f-bd0a-81556b2be68e"}}
        return 200, {}, json.dumps({"data": [event]}).encode()

    sink = io.StringIO()
    wrote = write_events(Client({"DD-APPLICATION-KEY": Secret(pat)}, transport=echo_ok, sleep=sleeps.append,
                                **hermetic).logs("q", "now-1h"), sink)
    cached = sink.getvalue()
    check("cached lines are redacted", wrote == 1 and pat not in cached and cached.count("<redacted>") == 1
          and digest in cached and "f8804b77-c0df-4d7f-bd0a-81556b2be68e" in cached)

    # RUM is always filtered to one application.
    app = "f8804b77-c0df-4d7f-bd0a-81556b2be68e"
    other = "35a5d8aa-0000-4000-8000-000000000000"
    check("rum query is filtered", rum_query("@type:action", app, **hermetic) == f"@application.id:{app} AND (@type:action)")
    check("rum wildcard keeps the filter", rum_query("*", **hermetic) == f"@application.id:{app}")
    check("rum balanced groups and quoted parens pass",
          rum_query('(@type:action OR @type:view) @view.name:"a (b"', app, **hermetic).startswith(f"@application.id:{app} AND (")
          and rum_query(r"@view.name:a\(b", app, **hermetic).endswith(r"a\(b)"))
    for escape in ("*) OR (*", "*) OR @application.id:*", ") (", "(*", '"*) OR (*', "a\\"):
        try:
            rum_query(escape, app, **hermetic)
            check(f"rum query cannot escape its group: {escape}", False)
        except DatadogError:
            pass
    try:
        rum_query("x", other, **hermetic)
        check("rum rejects a different application id", False)
    except DatadogError:
        pass

    # Only the gui-telemetry application may be asked for.
    rum_client = Client({}, transport=stuck, sleep=sleeps.append, env={RUM_APPLICATION_KEY: app}, dotenv={})
    check("rum application defaults to GUI_TELEMETRY_RUM_APPLICATION", rum_client.application == app
          and Client({}, **hermetic).application == SHARED_RUM_APPLICATION)
    try:
        list(rum_client.rum("*", "now-1h", application=other))
        check("rum application is fixed", False)
    except DatadogError:
        pass

    # Every returned RUM event of another application is dropped and counted, whatever the query matched.
    def leaky(method, url, headers, body):
        events = [{"id": "x", "attributes": {"attributes": {"application": {"id": other}}}},
                  {"id": "y", "attributes": {"attributes": {}}}]
        return 200, {}, json.dumps({"data": events}).encode()

    sink = io.StringIO()
    leak_client = Client({}, transport=leaky, sleep=sleeps.append, env={RUM_APPLICATION_KEY: app}, dotenv={})
    wrote = write_events(leak_client.rum("*", "now-1h"), sink)
    check("rum events of another application are dropped", wrote == 0 and sink.getvalue() == ""
          and leak_client.dropped_rum == 2)

    def own(method, url, headers, body):
        return 200, {}, json.dumps({"data": [{"id": "z", "attributes": {"attributes": {"application": {"id": app}}}}]}).encode()

    own_client = Client({}, transport=own, sleep=sleeps.append, env={RUM_APPLICATION_KEY: app}, dotenv={})
    check("rum events of the application are kept", [e["id"] for e in own_client.rum("*", "now-1h")] == ["z"]
          and own_client.dropped_rum == 0)
    check("cache path stays in field-cache", cache_path("../../etc/x").parent == CACHE)

    for name in failures:
        print(f"FAIL {name}")
    print(f"self-test: {'ok' if not failures else f'{len(failures)} failed'}")
    return 1 if failures else 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--self-test", action="store_true", help="offline checks of redaction and pagination")
    sub = parser.add_subparsers(dest="command")
    for kind in ("logs", "rum"):
        p = sub.add_parser(kind, help=f"pull {kind} into field-cache/")
        p.add_argument("--query", default="*")
        p.add_argument("--from", dest="start", default="now-1h", help="Datadog time: now-15m, ISO 8601 or epoch ms")
        p.add_argument("--to", dest="end", default="now")
        p.add_argument("--max", type=int, default=None, help="stop after this many events")
        p.add_argument("--out", default=None, help="file name under field-cache/")
        if kind == "rum":
            p.add_argument("--application", default=None, help=f"must equal {RUM_APPLICATION_KEY}; no other application is read")
    s = sub.add_parser("spike", help="FIELD-SPIKE: send test logs through the browser intake and pull them back")
    s.add_argument("--base85", action="store_true", help="run only the synthetic D328 base85 round trip")
    s.add_argument("--lengths", default=",".join(map(str, SPIKE_LENGTHS)), help="attribute lengths to probe, comma list")
    s.add_argument("--message", type=int, default=65536, help="length of the message probe; 0 skips it")
    s.add_argument("--encodings", default=",".join(ENCODINGS), help="request encodings to probe; empty skips them")
    s.add_argument("--chunk", type=int, default=32768, help="chunk length for the split-blob probe; 0 skips it")
    s.add_argument("--blob-bytes", type=int, default=250_000, help="blob size before deflate for the split probe")
    s.add_argument("--timeout", type=float, default=300, help="seconds to wait for indexing after the last send")
    args = parser.parse_args(argv)
    if args.self_test:
        return self_test()
    try:
        client = Client.from_env()
        if args.command in ("logs", "rum"):
            path, count = pull(client, args.command, args.query, args.start, args.end, args.out,
                               getattr(args, "application", None), args.max)
            print(f"{count} {args.command} events -> {path.relative_to(ROOT)}")
            if client.rates.seen:
                print("rate limits:", json.dumps(client.rates.seen))
            return 0
        if args.command == "spike":
            if args.base85:
                report = spike_base85(client, args.timeout)
                print(json.dumps(report, indent=1))
                return 0 if report["round_trip"] else 1
            lengths = tuple(int(n) for n in args.lengths.split(",") if n.strip())
            encodings = tuple(e for e in args.encodings.split(",") if e.strip())
            if any(e not in ENCODINGS for e in encodings):
                parser.error(f"--encodings takes {', '.join(ENCODINGS)}")
            report = spike(client, lengths, args.message, encodings, args.chunk, args.blob_bytes, args.timeout)
            print(redact(json.dumps(report, indent=1)))
            return 0
    except DatadogError as error:
        print(f"error: {error}", file=sys.stderr)
        return 2
    parser.print_help()
    return 1


if __name__ == "__main__":
    sys.exit(main())
