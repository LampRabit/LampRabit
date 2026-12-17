# Current status

Last updated 2026-12-16. Keep this short: where things stand and what comes next. History goes in [history.md](history.md).

## Today (2026-12-03): phase 30, committed 2026-12-07

[Plan](../plans/active/phase-30-frameworks-new-project.md), [session](../sessions/2026-12-03-frameworks-new-project.md). 19 new templates (every language), Laravel for Go and Rust through the Laravel CLI (a bundled service), `requires.tools`, and New Project as one screen. Waiting for the user to try it (their first Laravel for Go run hit an engine bug, now fixed). Also done: CLI/MCP `project create` installs what's missing, update checks cover every service file (KarotX, Laravel CLI), smoke installs NVM and has no keyring step. KarotX v0.2.1 is published. Smoke run 47147439651: Windows and Intel macOS failed only on n8n/NVM, Linux on a Launchpad 503 (both fixed). Committed and pushed 2026-12-07; full smoke run 47869301011 started.

## 2026-12-16

With no web server installed, every Open of a .test address asks to install Apache, Nginx or Caddy, and Open buttons warn. Projects moved from WSL with several domains: `php.custom.ini`, a cURL CA bundle on Windows, doctor checks for every framework (cookie domains, `.env` on the old domain, route domains, deps built on Linux) and "Pass the domain to the app" ([session](../sessions/2026-12-16-no-web-server.md)). Then the service menus became dynamic, and ngrok, Predis, the web tools' databases (`opens`), the setup guide's stacks (`recommended`), RustFS/MinIO storage, the Ollama/Python commands and NVM/Node (`nvm.yaml`, `node.yaml`) moved to service files. Uncommitted, waiting for the user to try it.

## Released

- **0.7.0** is the current stable release, published as Latest on 2026-11-29 (tag `v0.7.0` on `c306d9e`, PR #26, 15 installers). Its notes are the 0.7.0 section of `CHANGELOG.md`. The docs and screenshots for it were merged afterwards (PR #27, `af3e373`); `main` and `dev-1.0` are level.
- **Changes since 0.7.0** go in [docs/since-0.7.md](../../docs/since-0.7.md), one user-facing line per feature or fix, in the same session (`since-0.6.md` became the CHANGELOG section and was removed).
- Since 0.7.0 on `dev-1.0`: PHP as YAML (phase 27 E7g) and phase 29, committed 2026-12-03 (`git log`); phase 30 uncommitted.
- Still open from 0.6.0: macOS checks by hand (Redis, Memcached, MySQL, folder names with spaces, CA removal, no leftover processes after quitting).

## Next

Phase 27 has nothing left before 1.0 but `scope: project`/adapters (ngrok moved to YAML on 2026-12-16, with checksums), which go with phase 29. The marketplace (step D) waits for a stable 1.0. Also waiting: phase 29's next steps (try it in the app, more framework adapters), then the roadmap order below.

## In progress: phase 27, pluggable services (branch `dev-1.0`)

Plan: [../plans/active/phase-27-pluggable-services.md](../plans/active/phase-27-pluggable-services.md). Decisions: [../context/decisions/services-manifests.md](../context/decisions/services-manifests.md).

| Step | State |
|---|---|
| A. Engine and 24 manifests | done, committed in `f18e816` |
| B1. Downloads from YAML (17 of 24 services) | done, committed in `f18e816` |
| B2. `settings:` options in the Services page | done, committed in `f18e816` |
| B3. Services without an enum variant (`ServiceKind::Plugin`, `Ports.extra`) | done, commit `981d67d` |
| C. Local services from a file, `lamprabit service check/try` | done, commit `e2700d6` |
| D. Registry repo, signed index, marketplace | **after a stable 1.0 release** (the user, 2026-11-29); don't start it before |
| KarotX bundled as LampRabit's own database client (`connects`) | done 2026-11-21; services file (every local database) 2026-11-22; repo and v0.1.0 release public, installs checked 2026-11-22 |
| E1–E6: every service (and KarotX) defined only by YAML; only the site engine (`engine:`) stays Rust | done, commits `469dca5`, `6d37942`, `d272dba`, `508bdb0` |
| E7a keywords/docs/config files, E7b backup hooks (+ smoke round trip, MySQL restore fix) | done, `1325049`, `0785179` |
| E7c `kind: cli`/`tool`, `commands` (shims), `source.prefix`, `{{root}}`; Bun, Deno, uv, mongosh, Adminer moved to YAML | done 2026-11-26 |
| E7d Composer, Java, Go, Maven, Gradle, Erlang, cloudflared, Compass, Mongotools, phpMyAdmin, phpRedisAdmin, phpPgAdmin in YAML (the user, 2026-11-26: "continue making the dependencies yamls and make them dynamic too") | done 2026-11-27; Java now offers LTS lines only |
| E7e Git (MinGit, `.windows.1` tags) and Python (`json` over its GitHub release, `version_match`) in YAML | done 2026-11-27 |
| E7f SQLite (page `text: true` with SHA3), conda and Rust (installers through `install:` with `env`, `expect`, `remove`; `|backslash` filter) in YAML | done 2026-11-28; real installs checked by the smoke test on Windows |
| E7g PHP in YAML (`services/php.yaml`; engine: object `files` with `@key`, `oldest`, `*` in label maps) | done 2026-11-29, uncommitted; live catalog and Windows smoke pass |
| E7 rest: PHP moves to YAML **after the 0.7.0 release**; ngrok stayed in Rust (one unversioned URL, no checksum) until 2026-12-16, when the user found its checksummed archive: now `services/ngrok.yaml` | the user's choices, 2026-11-28 |
| `scope: project`, connection adapters | **with** Firebase/PocketBase and service binding (the user, 2026-11-26: "start the other things one by one") |
| Add/Remove a service in the running app (add, install, remove version, remove service) | done: the user tested it 2026-11-26, works; New Project's auto-install also tested and works |
| macOS through CI (`workflow_dispatch` on `dev-1.0`) | CI passes on macOS, Windows and Linux at `36a5bf2` (2026-11-27). Smoke run at `ab34fc8` failed (macOS hung on a hosts prompt, Linux 6 failures); fixed 2026-11-28, uncommitted, smoke to re-run ([session](../sessions/2026-11-28-smoke-tunnels-hydradb.md)) |

## Done, not released: phase 29, services for projects at create and clone

[Plan](../plans/completed/phase-29-service-binding.md). Complete 2026-11-29 (uncommitted): Connect and Disconnect (lines restored exactly), snippets to copy, Django/Flask/FastAPI/Spring Boot/WordPress adapters and Laravel RabbitMQ, `.env` passed to Python and Java processes, per-project prefixes and RabbitMQ vhosts. Smoke step passes on Windows. Left: the user clicks through it in the app.

## How 0.7.0 shipped (2026-11-29)

PR #25 merged and tagged, then n8n's install was found broken (`{{ui.url}}`) and fixed with a test for every set-up step (`0177380`, `ba7e444`); PR #26 merged that, `v0.7.0` moved to `c306d9e`, the Release workflow built the installers and the user published it ([session](../sessions/2026-11-29-release-n8n.md)). The GitHub 404s for signed-out visitors that day were the user's to raise with GitHub Support.

## Earlier plan: 0.8

The user, 2026-11-24: 0.8 ships from `dev-1.0` with a lot more features, **only once they're all built and tested**. Commits carry no AI attribution.

Done on `dev-1.0` since phase 27: UI polish and Home's status strip + Needs attention (2026-11-23), fixes from the owner's notes (selection Start/Stop, phpMyAdmin after install, other stacks' Windows services and PATH, Windows Security exclusion), **phase 28 command palette**, complete (2026-11-24, [plan](../plans/active/phase-28-command-palette.md)). Usability fixes from the user's two 2026-11-24 lists (ports, admin kill, .test domains, NVM, live refresh, Cloudflare on your domain, default database app on Services, dependent services, pgAdmin 9.19 skipped, pip/uv/conda and Gradle projects): [session](../sessions/2026-11-24-usability-fixes.md); code signing stays in the backlog (the user, 2026-11-26; [backlog](../plans/backlog/usability-2026-11-24.md)). The owner's 12-item list of 2026-11-25 (title bar, Laravel serve commands, links start their service, Git branch pull/push and tags, Python/templates, templates from CLI/MCP, Node on a fresh PATH, Home layouts): [session](../sessions/2026-11-25-owner-list.md). 2026-11-26: compact tiles with detail, menus that no dimmed card can fade, a Git Stashes tab, PostgreSQL extensions per database: [session](../sessions/2026-11-26-tiles-stashes-pg-extensions.md); 2026-11-27: phase 27 E7c–e (19 runtimes as YAML), New Project installs missing dependencies, phase 29 started. Everything since 0.6.0 is listed in [docs/since-0.6.md](../../docs/since-0.6.md).

## Next after phase 27

The user's feature context of 2026-11-21 was filed into the backlog with feasibility checked against the code. The order, confirmed by the user on 2026-11-21, is in the [roadmap](../plans/roadmap.md) under "Next": command palette → project model (endpoints, kinds) → Tools tab + dynamic dashboard → deep link and branch-aware snapshots → .NET → Flutter/Mobile → KarotX, Docker, plugin SDK. Linked projects from any folder/drive are approved (unordered).

## 2026-11-21

The AI context was reorganised into `.ai/`; the developer feed and Playground ideas were dropped; the 2026-11-21 feature context was filed (decisions: [project-model](../context/decisions/project-model.md), [ux-principles](../context/decisions/ux-principles.md), [product](../context/decisions/product.md)).
