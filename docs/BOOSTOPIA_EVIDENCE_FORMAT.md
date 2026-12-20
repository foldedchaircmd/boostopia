# Boostopia Session Evidence Format

**Format ID:** `org.boostopia.session-evidence`  
**Schema version:** `2`  
**Encoding:** UTF-8 JSON  
**Availability:** local export only; Boostopia does not upload evidence.

## Purpose

A session evidence document records the conditions under which a game session was captured, its run fingerprint, sampled measurements, calculated summary values, diagnostic findings, and nearby Windows event references. It is intended for local review and future interoperability with analysis tools.

The CSV session file remains the compact time-series format. The JSON document is the portable, self-describing companion.

## Top-level structure

- `format`: must equal `org.boostopia.session-evidence`.
- `schema_version`: integer version of this JSON document.
- `producer`: application name and version.
- `session`: session identity, Unix start/end timestamps, game metadata (including executable basename, optional file size and modification time), run fingerprint, hardware facts and configured per-game/global preference switches (not proof that a Windows operation was applied).
- `capture`: source sample schema version, number of samples, summary statistics, and ordered samples.
- `findings`: explainable diagnostic output; interpretations are not causal proof.
- `related_events`: concise references to Windows events correlated by time with a marked incident.

## Machine-readable schema

The canonical JSON Schema 2020-12 contract is [schemas/session-evidence-v2.schema.json](../schemas/session-evidence-v2.schema.json). It defines the required v2 fields, nullable measurements, units/ranges and configured-profile semantics. Unknown additional properties are permitted so readers can tolerate compatible extensions. Producers must still increment schema_version when required structure or field meaning changes.

## Run fingerprint

Schema 2 uses `fnv1a-128-v1`, a deterministic FNV-1a 128-bit hash over length-delimited, normalized fields. GPU names are sorted before hashing so DXGI enumeration order does not change the result.

The fingerprint includes the game name, executable basename (not its full path), launcher/source tag, executable file size and last-modified Unix timestamp (when Windows exposes them), OS, CPU, logical processor count, installed RAM, GPU and driver descriptions, display mode, active power plan at capture start, game volume and saved Boostopia configuration flags at capture start.

**The fingerprint is a grouping identifier, not a cryptographic signature, authenticity claim, or tamper-proof checksum.** It excludes full install paths, session start/end timestamps and user/account names, but includes executable size and modification time as low-cost build hints. Because the fingerprint is deliberately unsalted and non-cryptographic, it must not be treated as a privacy hash or integrity check. These hints are not a content hash: replacing a binary while preserving both values may not change the fingerprint. A stronger content hash may be considered later if its cost and file-access behavior are acceptable. The JSON export does not include the full executable path; it exports only the executable basename. The local CSV may retain its existing session path.

Two sessions with the same fingerprint were captured under the same recorded conditions, not necessarily the same game content, server state, save file, route, background workload or temperature. Comparisons must still check sample coverage and capture quality.

## Missing values and units

Unavailable sensor readings are JSON `null`, never zero. A real measured zero remains zero. Non-finite floating-point values are also serialized as `null` because JSON does not support NaN or infinity. Units are in field names:

- Percentages are in percent, from 0 to 100.
- Memory quantities are MB in the sample stream and bytes in the hardware facts.
- Disk latency is milliseconds.
- Page reads are events per second.
- Process I/O is KB per second.
- Sample timestamps are milliseconds elapsed from the session start.
- Session timestamps are Unix seconds.

The session sample schema version is independent from this JSON format version. Schema 2 JSON currently embeds Boostopia sample schema 2. Schema 1 used the ambiguous `profile` object; schema 2 renames it to `configured_profile` and names each boolean with an `_enabled` suffix. Readers must not interpret these flags as confirmation of successful Windows changes.

## Compatibility rules

1. Readers must reject unknown `format` IDs.
2. Readers should tolerate unknown object properties so later versions can add fields.
3. Readers must treat unknown schema versions as unsupported unless they explicitly implement that version.
4. Missing, null, or non-finite readings must not be interpreted as zero.
5. Findings and correlated events are explanatory observations, not proof of root cause.
6. Imported evidence must never trigger Windows changes or execute actions.

## Privacy

- JSON exports omit full executable paths and account names.
- Evidence files are written locally alongside recorded sessions or marked incidents.
- Boostopia does not transmit evidence to a server.
- Users should still review event summaries and game names before sharing an exported file.

## Current file layout

When session recording is enabled, Boostopia writes a `.csv` time series and a sibling `.json` evidence document in the local sessions folder. A manually marked Black Box incident writes its existing `.csv` and `.txt` files plus a sibling `.json` evidence document.

Future format additions should be backward-compatible where possible and increment `schema_version` when the meaning or required structure changes. A schema-1 reader can be supported separately, but schema-1 profile flags must be interpreted as configured preferences, not verified applied state.
