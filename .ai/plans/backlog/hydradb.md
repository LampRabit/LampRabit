# HydraDB as a service

Asked by the user on 2026-11-28: "We need to explore and add the HydraDB in the LampRabit, add this into our list." State: **on hold: the user is talking with the HydraDB team about support and will give the go-ahead** (2026-11-28: "wait for my green flag on this"). Don't start it before then.

## What it is (checked 2026-11-28, README on main and the GitHub releases)

- [HydraDB](https://github.com/hydra-db/hydradb): a graph database written in Rust that stores its data in S3-compatible object storage (SlateDB), aimed at memory and context for AI agents. OpenCypher queries, Neo4j-compatible Bolt 5.x, a JSON/NDJSON HTTP query API (`/v1/graphs/{graph}/query`), an MCP server since v0.4.0.
- Licence: Elastic License 2.0 (source-available, not OSI). Fine to download and run locally; check it before redistributing builds.
- Latest: v0.5.0 (2026-11-20); v0.4.0 2026-11-14, v0.3.0 2026-10-25, v0.2.0 2026-09-30. Young and fast-moving.
- Not to be confused with **Hydra**, the columnar PostgreSQL warehouse (Citus columnar). If the user meant that one, it's a Postgres extension and belongs with "PostgreSQL extensions per database" instead.

## Fit with LampRabit (from the code)

| Need | HydraDB | In LampRabit |
|---|---|---|
| Download | Docker image `ghcr.io/hydra-db/hydradb` (linux amd64/arm64); releases have 2 assets, names not checked; **no Windows build mentioned** | YAML manifest (`src-tauri/services/*.yaml`); without upstream binaries it would need LampRabit's own CI build (`build/linux/`, `binaries.yml`) like Redis/Memcached, and Windows would be `unavailable:` |
| Build from source | Rust 1.99+, C/C++ toolchain, libcypher-parser, SuiteSparse GraphBLAS (Ubuntu/WSL and macOS only) | Possible in `binaries.yml` for Linux/macOS; heavy |
| Run | `graph-node`, configured by environment variables (`CLOUD_PROVIDER=local`, `LOCAL_PATH`, `GRAPH_NAMESPACE`, `GRAPH_ID`, `GRAPH_ALLOW_PLAINTEXT=true`, `GRAPH_DATA_CACHE_DIR`…) | `run:` with `env:` in the manifest; `{{data}}` for `LOCAL_PATH` |
| Storage | S3 is the source of truth; a `local` provider is used in the dev recipes (not stated as supported beyond that) | Local folder first; or point it at LampRabit's RustFS/MinIO (`requires:`), if its S3 backend takes a custom endpoint (not documented) |
| Ports | Bolt 7687, HTTPS 8443, admin 9090 | **7687 is Neo4j's** (`neo4j.bolt`): give HydraDB its own default (e.g. 7688) |
| Health | `GET /healthz` (HTTP), `GET /readyz` and `/metrics` (admin 9090) | `health: { http: … }` on `/readyz` |
| Clients | Neo4j drivers (`neo4j://127.0.0.1:<port>`), HTTP with a bearer token | `connection:` like Neo4j's; KarotX has no graph support |

## Plan (when picked up)

1. Check the release assets: if Linux/macOS binaries exist, a manifest with `source: github` and `unavailable:` on Windows; otherwise a LampRabit build in `binaries.yml`.
2. Confirm the `local` storage provider works for a single node, so no S3 is needed to start.
3. Manifest `hydradb.yaml` in category `databases`: own Bolt/HTTP/admin ports, `GRAPH_ALLOW_PLAINTEXT=true`, data in `{{data}}`, health on `/readyz`, `connection:` with the Bolt URL, `binding:` role `graph` (phase 29) shared with Neo4j.
4. Smoke test: add to `HEAVY` in `.github/workflows/smoke.yml`.

## Open questions for the user

- HydraDB the graph database (assumed), or Hydra the columnar PostgreSQL?
- Is Linux/macOS only acceptable (no Windows build exists)?
- Should it use RustFS/MinIO as its object store, or a local folder?
