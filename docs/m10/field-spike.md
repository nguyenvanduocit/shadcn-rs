# FIELD-SPIKE

Datadog intake limits and the API pull (ADR-0051 §7 and §14 row 1; D291, D295, D297, D298, D299). Measured on
2026-12-09 against Datadog US1 with `tools/field_dd.py spike`. The test traffic was 33 logs from service
`gui-telemetry-check`, tagged `env:spike`, sent through the browser intake
(`browser-intake-datadoghq.com/api/v2/logs`) with the shared client token, the way gui-telemetry sends them. Each
probe was one log in its own request, so a refusal could be traced to it. The probes were read back through
`/api/v2/logs/events/search`.

## The pull: `tools/field_dd.py`

- `python3 tools/field_dd.py logs --query 'service:<app>' --from now-1h [--to now] [--max N] [--out NAME]`
  pulls logs and `rum --query … [--application ID]` pulls RUM events. Both write JSON lines, one API event per line,
  to `field-cache/<NAME>.jsonl`, which is gitignored. Pagination follows `meta.page.after` with 1,000 events per
  page and stops at a repeated cursor. A 429 waits for `x-ratelimit-reset` and a 5xx backs off, up to 5 retries.
- **Token.** The tool reads the first of `DATADOG_PAT`, `DATADOG_APP_KEY` and `DATADOG_API_KEY` it finds, looking in
  the environment first and then in the repo-root `.env`. A `ddpat_` token goes alone as `DD-APPLICATION-KEY`. A
  classic app key goes with `DD-API-KEY`. The value lives in a `Secret` whose repr, str and format print
  `<redacted>` and which cannot be pickled. It is read only when the request headers are built, and those headers are
  dropped after each call. It never goes in a URL. Every error message passes through `redact`, which removes each
  loaded secret and anything shaped like a Datadog credential, and network errors drop their exception chain. Every
  cached line also passes through `redact`, so a reply that echoes the token never reaches `field-cache/`; sha256
  values and UUIDs stay intact. A scan of `field-cache/` and the spike output found no token.
- **Client token in the intake URL, by design.** Only `spike` sends data in. It uses the gui-telemetry client
  token (`GUI_TELEMETRY_CLIENT_TOKEN`, else the shared one), which is public by design (D281). Like gui-telemetry,
  it puts that token in the intake URL as `dd-api-key`, and it is still redacted from output. "Never in a URL" applies
  to the API token.
- **RUM scope, enforced twice.** (1) The query is `@application.id:<id> AND (<query>)`, and a user query whose
  parentheses or quotes do not balance outside backslash escapes is refused, so `*) OR (*` cannot close the group.
  (2) The tool drops and counts every returned event whose `attributes.attributes.application.id` is not that id, and
  prints the count as a warning. The id is `GUI_TELEMETRY_RUM_APPLICATION`, else gui-telemetry's shared
  `f8804b77-…`. `--application` may only repeat it, and there is no option to pull without the filter. A live
  `@type:view` pull with the AND form returned only `f8804b77-…` views.
- `python3 tools/field_dd.py --self-test` runs offline and reads neither the environment nor `.env`. It checks
  redaction (repr, format, pickling, error text, cached lines, PAT and client-token shapes, while leaving sha256
  intact), the order of credential sources, pagination with cursors, `max_events`, a repeated cursor, a cursor cycle
  (A, B, A), waits after 429 and 5xx, the RUM query, the RUM event filter, the fixed application, and that cache paths
  cannot leave the cache.
- `tools/field.py pull` (FIELD-TOOL) imports `Client`, `pull` and `CACHE` from it.

## Measured

| question | result |
|---|---|
| String attribute kept whole | **Up to at least 1,040,000 characters** of incompressible base64 in a custom attribute, and 65,536 characters in `message`. Each value was checked by sha256. The steps tested were 1 K, 4 K, 16 K, 32 K, 48 K, 64 K, 128 K, 256 K, 512 K, 1,000,000 and 1,040,000, and every one came back whole. The intake does not cut an attribute at some shorter string length. |
| Over the log limit | A log of 1,048,280 JSON bytes or more is answered **202** and stored with attributes silently dropped. The 1 MB blob was lost, and so was the small `spike_run` join key. `service`, `message` and a few small attributes stayed. The cutoff falls between 1,040,280 and 1,048,280 bytes per log, so it is 1 MiB, less what the intake adds. Neither the sender nor the spool can see the loss. |
| Compressed request body | **Accepted.** `Content-Encoding: deflate` with the zlib format (what miniz_oxide's `compress_to_vec_zlib` writes), `deflate` with a raw stream, and `gzip` all answered 202, and each probe came back whole (sha256). For a log that holds a base64 deflated blob, deflating the body brings it to 0.755 of its size, because it wins back most of the base64 overhead. |
| Blob split across N logs | **Round-trips.** A 114 KB deflated blob sent as 5 × 32,768-character chunks, and a 304 KB blob sent as 3 × 196,608-character chunks, each in one deflated request, reassembled by `chunk_index` with a matching sha256. |
| Nesting | Up to 19 object levels below the log root come back as objects. Anything deeper comes back as a JSON **string**. |
| Attribute count, key length, arrays | 300 attributes in one log, a 200-character key and a 5,000-element array all came back whole. |
| Indexing delay (2xx to first seen in search, 2 s polls) | 10 to 22 s. Run 1: all 19 logs within 14.8 s. Run 2: min 11.0, median 20.1, max 21.3 s. Run 3: 10.0 to 12.7 s. |
| Search rate limits | Logs search: `logs_public_search_api`, **300 requests per 60 s**. RUM search: `rum_public_search_api`, **600 per 60 s**. No 429 was seen. A whole spike run used under 15 requests. |

## Numbers the ADR should use

- **Per-log ceiling.** Keep 48 KB (`window`, `frames`) and 32 KB (`incident`). The intake stores about 21 times that
  whole, so the ceiling is a volume choice and not an intake limit. Set the sender's hard stop at **1,000,000
  bytes per log**. Above about 1 MiB, attributes are dropped silently behind a 202, join keys included.
- **Blobs.** One base64 attribute per blob, with no chunking. Every blob left after D298/D299 (window profile,
  frames, the incident's 32 KB blob) fits in one attribute with more than 20 times to spare, so §7 and D295 need no
  chunk layout and no per-chunk sha256.
- **Body compression.** FIELD-SEND-A sends the logs request body with `Content-Encoding: deflate`, zlib format, via
  `miniz_oxide`, on top of deflating the blobs inside it. That cuts wire bytes by about 25% on blob-heavy logs. Not
  measured: whether Datadog meters D297's per-GB volume before or after decompression. Budget against the
  uncompressed JSON.
- **Batching.** Batch by bytes as well as by count: at most 5 MB of uncompressed JSON per request and at most 1,000
  logs. The current worker batches 200 logs. At the 48 KB ceiling that is 9.6 MB, which is over the request limit.
  This is filed for FIELD-SEND-A.
- **Shape.** Keep attributes at most 19 levels deep (flat ids, as §6 plans). Anything deeper reaches the
  investigator as a string.
- **Investigator.** Expect logs in search 10 to 25 s after the send. FIELD-ACCEPT's live run and `field.py pull`
  should wait at least 60 s before calling data missing. Pull with 1,000 events per page. At 300 requests per
  minute, about 300,000 log events per minute is the ceiling, far above any session.

## What ADR-0051 §7 must change

1. Replace "FIELD-SPIKE checks how long a string attribute is stored whole, and whether the browser intake accepts
   `Content-Encoding: deflate`, before FIELD-SEND-A fixes the blob layout" with the result: whole up to the 1 MiB
   log limit, and deflate (zlib) and gzip request bodies are accepted. Blobs go as one base64 attribute each, and the
   request body is deflated.
2. Add: the intake answers 202 to an oversized log and silently drops its attributes. The sender enforces the
   ceiling itself, never lets a log grow past 1,000,000 bytes, and counts what it cuts.
3. Add: requests are batched by bytes (≤ 5 MB uncompressed) as well as by count.
4. D295's "bundles as ≤ 192 KB chunks with sha256" is moot after D298. Its "chunk size fixed only after FIELD-SPIKE"
   is settled: there are no chunks. Should bundles ever return, 196,608-character chunks were shown to round-trip.

Not measured: the 18 h back-dating limit, the RUM intake's encodings, and how the bill is counted.
