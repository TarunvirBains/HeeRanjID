# HeerRanjId

> Named after Heer and Ranjha, the central figures of a classic South Asian folk tale.

**HeeRanjID lets you start a project on a single Postgres node with a simple 8-byte integer PK, then migrate to distributed writers later without rewriting a single ID or a single line of application code.**

The core type, `HeerId`, is designed specifically for this: it's an 8-byte time-ordered integer whose bit layout *already* carries a `node_id` field even when you only have one writer. Going from one node to many later is a config change (allocate more `node_id` values in `heer_nodes`, bind each new writer's session) — no schema change, no ID-format change, no downtime, no application migration. Existing IDs stay valid forever.

`RanjId` is the natural extension when `HeerId`'s fields stop being enough (more than 511 nodes, more than 8,191 IDs per node per millisecond, or sub-millisecond timestamp precision). Same design philosophy, bigger fields, UUIDv8-compatible 16-byte storage. The `HeerId → RanjId` path is lossless and the reverse is well-defined, so you can grow through both tiers without a forklift migration.

For tables whose natural read pattern is "newest first" (audit logs, activity feeds, event streams), HeeRanjID also ships `HeerIdDesc` and `RanjIdDesc` — reverse-chronologically-sorted siblings whose raw-bit ordering matches a `DESC` scan, so `ORDER BY id` on a descending column is served directly by the PK index with no secondary index and no reverse scan. Conversion between asc and desc is a lossless XOR against a flip mask that preserves the node field (and, for RanjId, UUIDv8 version/variant). See [`docs/migrations/asc-to-desc.md`](./docs/migrations/asc-to-desc.md) for the playbook that converts an existing column under live writes.

The repository centers on a Rust implementation, with PostgreSQL helpers and language bindings for Python, Django, TypeScript, .NET, and C FFI consumers — so the IDs behave identically in every service that shares the database.

## When to use HeeRanjID (and when not to)

Three common alternatives cover most projects: **database sequences** (BIGSERIAL / IDENTITY), **UUIDv7**, and **HeeRanjID**. Each wins on different axes:

| Need / property | BIGSERIAL | UUIDv7 | HeeRanjID |
|---|---|---|---|
| Setup cost | None — built into Postgres | None — built into PG 18+ / every driver | Seed `heer_nodes`, bind session node_id |
| Storage | 8 bytes | 16 bytes | 8 bytes (`HeerId`) or 16 bytes (`RanjId`) |
| Multi-writer / distributed generation | Needs coordination (shared sequence, range-leasing) | Yes, every client generates independently | Yes, via coordinated `node_id` allocation |
| Client-side generation (no DB round-trip) | No — each `INSERT` must call the sequence | Yes | Yes |
| Time-ordered | Yes (insertion-ordered, but not wall-clock) | Yes (wall-clock ms) | Yes (wall-clock ms / sub-ms) |
| Reverse-chronological `ORDER BY id` without a secondary index | No — needs `DESC` index or reverse scan | No — same | **Yes, via `HeerIdDesc` / `RanjIdDesc`** |
| Enumeration-resistant | No (trivially predictable) | Partial (random low bits) | No (embeds timing) |
| Cross-DB portability of existing IDs | No — sequence state is database-local | Yes | Yes |
| Clock-rollback protection | N/A (monotonic by construction) | Implementation-defined | Yes — `heer_node_state` tracks last-issued per node |
| Upgrade path (8 → 16 bytes without rewrite) | No | N/A (already 16) | Yes — `HeerId ↔ RanjId` via `From` / `TryFrom` |
| Cross-language bit-for-bit parity | Yes (it's just an int) | Mostly (tie-breaking varies by driver) | Yes — Rust + Python/Django + TS + .NET + C FFI |

**Strengths of each option:**

- **BIGSERIAL** — zero ceremony on day one. But: no client-side generation, no multi-writer path, and migrating to a distributed setup later means rewriting both IDs and every system that stores them. A lock-in decision dressed as simplicity.
- **UUIDv7** — RFC-standard, well-supported, works the same way on one node or a hundred. 16 bytes forever, random sub-ms tie-breaking, reverse scan or secondary index for newest-first reads.
- **HeeRanjID** — designed specifically for the single-node greenfield case with a **painless upgrade path to distributed later**. `HeerId` on one node behaves like a sequence — 8 bytes, time-ordered, server-side generated — but the format already carries a node field. Adding writers later means allocating more `node_id` values in the `heer_nodes` table and binding each service's session; existing IDs stay valid, no schema change, no ID-format change, no downtime. Plus: newest-first `ORDER BY id` from the PK index via `HeerIdDesc`, a further lossless upgrade path from `HeerId` to `RanjId` when 8 bytes stops being enough, and identical ID semantics across Rust / Python-Django / TypeScript / .NET / C FFI.

In short: **BIGSERIAL paints you into a corner, UUIDv7 charges you 16 bytes forever for options you may never exercise, HeeRanjID lets you start simple and grow without rewrites.**

**Genuine reasons to pick something else:**

- **Non-Postgres / non-MSSQL stack** — the database-side generators and migration tooling are half the value. Postgres and MSSQL are both supported as of v0.3.1 (flip functions, desc generators, bulk backfill, autofill triggers all reach feature parity across vendors); other engines are not on the roadmap.
- **You can't coordinate node_id allocation at provisioning time** — fully ephemeral / autoscaled workers with no stable identity don't fit the `heer_nodes` model. (A single node_id for a single-writer deployment is the easy case; this caveat only bites at the scale-out edge.)

> **Note on URL-opaque IDs.** If your external API needs opaque, enumeration-resistant identifiers, you don't have to give up time-ordered internal IDs. Keep `HeerId` / `RanjId` as your canonical primary key and wrap it with a deterministic reversible encoding at the edge. Stripe's `cus_XXXXX` pattern and Firebase's document IDs are both built this way — canonical time-ordered PK internally, deterministic reversible encoding externally.
>
> The mature version of this pattern splits the work by threat model, with two different algorithms in the default menu:
>
> | | **Sqids — default (≈95% case)** | **FPE / FF3-1 — opt-in (≈5% case)** |
> |---|---|---|
> | Output | Compact token (`veh_7kJ9mQ3xN2p`) | Same length as input |
> | Deterministic | Yes | Yes |
> | Crypto-grade | **No — obfuscation** | **Yes — NIST SP 800-38G** |
> | Speed | ~500 ns / op | ~2–5 μs / op |
> | Use case | Hide creation order, defeat casual enumeration, routing hints | High-value IDs where an attacker collecting many ciphertexts must still learn nothing (payments, regulated identifiers) |
>
> The 95/5 split is the honest shape: most apps need obfuscation, not encryption. Sqids is cheap and readable. FPE is the standards-grade escape hatch when opacity is a compliance-grade requirement rather than a UX nicety — accepting the tradeoffs (slower, FF3-1 has known cryptanalytic results against small domains, NIST SP 800-38G is under active revision).
>
> **Don't reach for AES-GCM at this layer.** Its fresh-IV-per-message design makes ciphertexts non-deterministic, which breaks stable routing keys — the same `HeerId` would produce different display tokens every call. AES-GCM is the right primitive for at-rest column encryption (PII, secrets); deterministic encodings are the right primitive for display IDs.
>
> You get the internal sort / index / generation properties of HeeRanjID and externally-opaque identifiers at the same time. HeeRanjID itself doesn't ship this encoding layer — it's a presentation-layer concern that belongs in whatever framework or service composes HeeRanjID into your app. See [sqids-rust](https://crates.io/crates/sqids) for the default case; FPE is typically implemented via the `fpe` crate or a hand-wired AES-CBC-MAC construction.

### Caveats worth reading before you adopt

- `HeerId → RanjId` is always lossless. `RanjId → HeerId` preserves `timestamp_ms` and `node_id` but **reassigns `sequence`** within each `(timestamp_ms, node_id)` group (`HeerId`'s 13 sequence bits can't hold `RanjId`'s 16). Single-value `TryFrom<RanjId> for HeerId` always returns `sequence = 0` — see the rustdoc on that impl.
- `HeerIdDesc`'s raw-bit ordering matches reverse-chronological only when all values share the same direction. String boundaries (JSON APIs, untyped columns) can silently reinterpret direction; the type system prevents this inside Rust.
- The asc↔desc migration is a multi-hour operation on large tables — worth it if you're going to run it once, probably not worth it to experiment.

## Repository Layout

- [`heeranjid/`](./heeranjid): core Rust types and conversions
- [`heeranjid-sqlx/`](./heeranjid-sqlx): PostgreSQL and SQLx integration
- [`heeranjid-ffi/`](./heeranjid-ffi): C FFI shared library
- [`bindings/python/`](./bindings/python): Python bindings
- [`bindings/python/django/`](./bindings/python/django): Django fields and managers
- [`bindings/typescript/`](./bindings/typescript): Node / TypeScript bindings
- [`bindings/dotnet/`](./bindings/dotnet): .NET bindings
- [`docs/`](./docs): format, design, and publishing documentation
- [`sql/`](./sql): SQL assets used by the database-backed integrations

For a detailed comparison against Snowflake, UUIDv7, ULID, auto-increment
`BIGSERIAL`/`IDENTITY`, and random UUIDv4, see [docs/comparisons.md](./docs/comparisons.md).

## Crates

| Crate | Purpose |
|---|---|
| `heeranjid` | Core ID types, generators, and Postgres + MSSQL schema helpers |
| `heeranjid-sqlx` | SQLx schema installer and server-side Postgres ID-generation helpers |
| `heeranjid-ffi` | C FFI bindings (used by .NET and other C-FFI consumers) |

## Clone And Build

This repository uses git submodules for SQL assets and helper scripts. Clone it
with submodules, or initialize them after cloning:

```bash
git clone --recurse-submodules https://github.com/TarunvirBains/HeeRanjID.git
```

or:

```bash
git submodule update --init --recursive
```

Without the `sql/` submodule, the SQLx crate and Python wheel build will fail.

## Current Status

- Core Rust crate: ready for normal development use
- SQLx/PostgreSQL integration: builds and tests locally from a complete checkout
- Python wheel: builds locally with `maturin`
- TypeScript native module: builds locally
- FFI shared library: builds locally

Package-publishing polish is still in progress, mainly around package-specific
READMEs and release documentation.

## Examples

### Generating a `HeerId`
```rust
use heeranjid::HeerId;

// Generate an ID for node 7, sequence 42
let heer = HeerId::new(1_700_000_000_000, 7, 42)?;
assert_eq!(heer.node_id(), 7);
# Ok::<(), heeranjid::Error>(())
```

### Generating a `RanjId`
```rust
use heeranjid::{RanjId, RanjPrecision};

// Generate a UUIDv8-compatible ID with microsecond precision
let ranj = RanjId::new(1_700_000_000_000, RanjPrecision::Microseconds, 7, 42)?;
assert_eq!(ranj.node_id(), 7);
# Ok::<(), heeranjid::Error>(())
```

### Storing `HeerId` as a Postgres `bigint` via SQLx
If you enable the `sqlx` and `postgres` features, `HeerId` transparently binds to `bigint` columns.

```rust,ignore
use heeranjid::HeerId;
use sqlx::postgres::PgPool;

#[derive(sqlx::FromRow)]
struct User {
    id: HeerId, // Maps directly to a Postgres `bigint` primary key
    name: String,
}

// ...
let id = HeerId::new(timestamp, node_id, sequence)?;
sqlx::query!("INSERT INTO users (id, name) VALUES ($1, $2)", id as _, "Alice")
    .execute(&pool)
    .await?;
```

For MSSQL, or for Django ORM-based projects (Postgres or MSSQL), use the
`heeranjid-django` bindings package — see `bindings/python/django/README.md`
for vendor-specific field types and migrations.

## Minimal Python Example

```python
from heeranjid import HeerId, RanjId

hid = HeerId(42)
rid = RanjId.from_str("00000000-0000-8000-8007-a120006400c8")
```

## Documentation

Start here:

- [`docs/overview.md`](./docs/overview.md)
- [`docs/id-formats/heerid.md`](./docs/id-formats/heerid.md)
- [`docs/id-formats/ranjid.md`](./docs/id-formats/ranjid.md)
- [`docs/id-formats/conversion.md`](./docs/id-formats/conversion.md)
- [`docs/generation/database-generation.md`](./docs/generation/database-generation.md)
- [`docs/PUBLISHING.md`](./docs/PUBLISHING.md)

## License

Dual-licensed under
[MIT](./LICENSE-MIT)
or
[Apache-2.0](./LICENSE-APACHE).

## Release Notes

### v0.6.0

**Read [Misdated RanjIds before 0.6.0](./docs/migrations/misdated-ranjids.md)
before you upgrade an existing PostgreSQL database.**

- Fixed: the PostgreSQL generators could issue a RanjId with a wrong timestamp
  shortly before the timestamp reached a multiple of 2^41 or 2^29 ticks. The
  division rounded, and the ID was then dated up to 25 days (in microseconds) too
  late, or, rarely, too early. This affects large `ranj_epoch_offset` values,
  femtoseconds from about 83 hours after the epoch, picoseconds from about 9.5
  years, and single requests for several hundred thousand IDs or more in these
  precisions or nanoseconds. Microsecond precision without an offset is not
  affected, nor are HeerIds, SQL Server, and IDs built with `RanjId::new`. The SQL
  Server procedures have an exact form of the calculation now too, with the same
  results.
- Added: the guide explains how to upgrade an affected database. This matters
  because the corrected generators can issue some of the wrong IDs a second time.
  `sql/postgres/upgrades/fix_misdated_ranjids.sql` corrects them in the clear
  cases, and stops in all others.
- Breaking: the functions that install these generators now ask you to confirm
  that you checked the earlier RanjIds, in Rust, Python, TypeScript and .NET. The
  Django migrations and the `psql` script `install.sql` ask if they find old
  generators. The guide lists the old and the new calls. For a new database, pass
  the value and go on.
- Breaking: `heeranjid-django` needs Django 5.0. It never worked with 4.2, although
  it said so.
- Changed: `ranj_id_decode` in the C API, and `RanjId.TimestampMicros` in .NET,
  return the largest 64-bit value for a timestamp that does not fit. They cut off
  the upper bits before.
- Fixed: `InstallHeeRanjId` in .NET installs `heer_configure` before it calls it,
  and works on SQL Server. The package includes the SQL files. `RanjId.Timestamp`
  is exact to the microsecond.
- Fixed: `install()` of the Prisma extension sends one statement for each call on
  PostgreSQL.
- Fixed: running the SQL Server seed script again no longer resets the epoch and
  the precision.

### v0.5.0

- Crate metadata refresh for crates.io: clearer description naming Postgres + MSSQL,
  SQLx, Django, and cross-language ORM support; updated keywords and categories
  for better discoverability.
- Crate-level rustdoc preamble now names MSSQL alongside Postgres and restores
  intra-doc links for `HeerId` and `RanjId`.
- README adds a Crates summary, links to `docs/comparisons.md`, and points Django /
  MSSQL users to the `heeranjid-django` package.
- New `docs/comparisons.md` walks HeeRanjID against Snowflake, UUIDv7, ULID,
  auto-increment `BIGSERIAL`/`IDENTITY`, and random UUIDv4, with MSSQL coverage.
- Fixed a stale doc claim in `heeranjid::mssql_schema` that referenced a
  non-existent `mssql_schema` feature flag (the module is always compiled).

No code, wire-format, or schema changes.

### v0.4.0

- `HeerId` and `HeerIdDesc` now serialize through human-readable serde formats
  such as JSON as their `Display` decimal strings. Deserialization remains
  compatible with both JSON strings and JSON integers.
- Non-human-readable serde formats such as postcard now use the inner primitive
  wire shape directly (`i64` for Heer IDs, `Uuid` for Ranj IDs) and revalidate
  through the public constructors on decode.
- `RanjId` and `RanjIdDesc` keep their JSON UUID-string shape; JSON integer
  input is rejected.

The main remaining release tasks are:

- improving package pages on PyPI
- tightening public-facing docs and examples

That work is tracked directly in this repository rather than a separate release
branch.
