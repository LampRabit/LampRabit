# Current status

Last updated 2026-11-28. Keep this short: where things stand and what comes next. History goes in [history.md](history.md).

## Released

- **0.6.0** is the current stable release, marked Latest on GitHub on 2026-11-14 (tag `v0.6.0` on `main`, PR #23). macOS is supported from this version.
- Remaining macOS checks by hand: Redis, Memcached, MySQL, folder names with spaces, CA removal, no leftover processes after quitting.

## In progress: phase 27, pluggable services (branch `dev-1.0`)

Plan: [../plans/active/phase-27-pluggable-services.md](../plans/active/phase-27-pluggable-services.md). Decisions: [../context/decisions/services-manifests.md](../context/decisions/services-manifests.md).

| Step | State |
|---|---|
| A. Engine and 24 manifests | done, committed in `f18e816` |
| B1. Downloads from YAML (17 of 24 services) | done, committed in `f18e816` |
| B2. `settings:` options in the Services page | done, committed in `f18e816` |
| B3. Services without an enum variant (`ServiceKind::Plugin`, `Ports.extra`) | done, commit `981d67d` |
| C. Local services from a file, `lamprabit service check/try` | done, commit `e2700d6` |
| D. Registry repo, signed index, marketplace | **later** (the user, 2026-11-21) |
| KarotX bundled as LampRabit's own database client (`connects`) | done 2026-11-21; services file (every local database) 2026-11-22; repo and v0.1.0 release public, installs checked 2026-11-22 |
| E1–E6: every service (and KarotX) defined only by YAML; only the site engine (`engine:`) stays Rust | done, commits `469dca5`, `6d37942`, `d272dba`, `508bdb0` |
| E7a keywords/docs/config files, E7b backup hooks (+ smoke round trip, MySQL restore fix) | done, `1325049`, `0785179` |
| E7c `kind: cli`/`tool`, `commands` (shims), `source.prefix`, `{{root}}`; Bun, Deno, uv, mongosh, Adminer moved to YAML | done 2026-11-26 |
| E7d Composer, Java, Go, Maven, Gradle, Erlang, cloudflared, Compass, Mongotools, phpMyAdmin, phpRedisAdmin, phpPgAdmin in YAML (the user, 2026-11-26: "continue making the dependencies yamls and make them dynamic too") | done 2026-11-27; Java now offers LTS lines only |
| E7e Git (MinGit, `.windows.1` tags) and Python (`json` over its GitHub release, `version_match`) in YAML | done 2026-11-27 |
| E7f SQLite (page `text: true` with SHA3), conda and Rust (installers through `install:` with `env`, `expect`, `remove`; `|backslash` filter) in YAML | done 2026-11-28; real installs checked by the smoke test on Windows |
| E7 rest: PHP moves to YAML **after the 0.7.0 release**; ngrok **stays in Rust** (one unversioned URL, no checksum) | the user's choices, 2026-11-28 |
| `scope: project`, connection adapters | **with** Firebase/PocketBase and service binding (the user, 2026-11-26: "start the other things one by one") |
| Add/Remove a service in the running app (add, install, remove version, remove service) | done: the user tested it 2026-11-26, works; New Project's auto-install also tested and works |
| macOS through CI (`workflow_dispatch` on `dev-1.0`) | CI passes on macOS, Windows and Linux at `36a5bf2` (2026-11-27). Smoke run at `ab34fc8` failed (macOS hung on a hosts prompt, Linux 6 failures); fixed 2026-11-28, uncommitted, smoke to re-run ([session](../sessions/2026-11-28-smoke-tunnels-hydradb.md)) |

## In progress: phase 29, services for projects at create and clone

Plan: [../plans/active/phase-29-service-binding.md](../plans/active/phase-29-service-binding.md). Step 1 built 2026-11-27 (manifest `binding:`, New Project's Services section, Connect on the Overview, S3 buckets); next: try it in the app, then disconnect and more framework adapters.

## Next release: 0.7.0 (merged to `main`, tagged, draft release; **not published**)

2026-11-29: PR #25 merged (`fe0ff16`), `v0.7.0` pushed there, draft release made. Then n8n's install was found broken (`{{ui.url}}`); fixed with a test for every set-up step, not pushed yet. The tag has to move to the fixed commit (ask the user). LampRabit's GitHub pages and downloads 404 for the public and Actions doesn't run: the user is contacting GitHub Support. **Don't publish until the user confirms** ([session](../sessions/2026-11-29-release-n8n.md)).

Checked 2026-11-28 on `dev-1.0` at `a9b7626`: CI green on Windows, macOS and Linux; the full smoke run's only failures (OpenSearch's Java, RabbitMQ's Erlang in CI, Elasticsearch on Intel Macs) were fixed in `b240e2d`/`a9b7626` and their re-run passed on all four systems. Next: tag `v0.7.0` when the user says so.

Version 0.7.0 in package.json, tauri.conf.json, Cargo.toml and the lock files; `CHANGELOG.md` has its section (from `docs/since-0.6.md`, which starts over once 0.7.0 ships). Releasing is tagging `v0.7.0` per RELEASING.md, when the user says so. The user, 2026-11-28: the next release from `dev-1.0` is **0.7.0** ("we need to release a build … before another new build"), so people get a stable build; finish phase 27's leftovers and leave no known bug, but **don't release until the user says so**. Then PHP to YAML.

## Earlier plan: 0.8

The user, 2026-11-24: 0.8 ships from `dev-1.0` with a lot more features, **only once they're all built and tested**. Commits carry no AI attribution.

Done on `dev-1.0` since phase 27: UI polish and Home's status strip + Needs attention (2026-11-23), fixes from the owner's notes (selection Start/Stop, phpMyAdmin after install, other stacks' Windows services and PATH, Windows Security exclusion), **phase 28 command palette**, complete (2026-11-24, [plan](../plans/active/phase-28-command-palette.md)). Usability fixes from the user's two 2026-11-24 lists (ports, admin kill, .test domains, NVM, live refresh, Cloudflare on your domain, default database app on Services, dependent services, pgAdmin 9.19 skipped, pip/uv/conda and Gradle projects): [session](../sessions/2026-11-24-usability-fixes.md); code signing stays in the backlog (the user, 2026-11-26; [backlog](../plans/backlog/usability-2026-11-24.md)). The owner's 12-item list of 2026-11-25 (title bar, Laravel serve commands, links start their service, Git branch pull/push and tags, Python/templates, templates from CLI/MCP, Node on a fresh PATH, Home layouts): [session](../sessions/2026-11-25-owner-list.md). 2026-11-26: compact tiles with detail, menus that no dimmed card can fade, a Git Stashes tab, PostgreSQL extensions per database: [session](../sessions/2026-11-26-tiles-stashes-pg-extensions.md); 2026-11-27: phase 27 E7c–e (19 runtimes as YAML), New Project installs missing dependencies, phase 29 started. Everything since 0.6.0 is listed in [docs/since-0.6.md](../../docs/since-0.6.md).

## Next after phase 27

The user's feature context of 2026-11-21 was filed into the backlog with feasibility checked against the code. The order, confirmed by the user on 2026-11-21, is in the [roadmap](../plans/roadmap.md) under "Next": command palette → project model (endpoints, kinds) → Tools tab + dynamic dashboard → deep link and branch-aware snapshots → .NET → Flutter/Mobile → KarotX, Docker, plugin SDK. Linked projects from any folder/drive are approved (unordered).

## 2026-11-21

The AI context was reorganised into `.ai/`; the developer feed and Playground ideas were dropped; the 2026-11-21 feature context was filed (decisions: [project-model](../context/decisions/project-model.md), [ux-principles](../context/decisions/ux-principles.md), [product](../context/decisions/product.md)).
