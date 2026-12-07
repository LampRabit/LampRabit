# 2026-12-03: smoke re-run, KarotX 0.2.1, more frameworks, New Project redesign

## What the user asked

1. "Okay where we are at ?" (answered from status.md: 0.7.0 out; PHP-as-YAML and phase 29 uncommitted; smoke re-run and KarotX 0.2.1 open).
2. "Okay, Wrap up with the Smoke re-runs and KarotX changes, The I've further priority in queue.
   1. We need to add more frameworks from all supported languages. Also dd support for Laravel new frameworks for GO and Rust.
   2. Update the New project popup as It looks so much bulky, do some random experiments on it to make it more versitile, you can also change steps and do whatever make it better for use.
   We need to do this on prioruty today. then we see whats next to do."

## Done

- **Committed** the pending work on `dev-1.0` (PHP as YAML, phase 29, smoke fixes; `git log`), pushed, and started the full smoke run on all four runners (run 47147439651). Linux failed before testing: Launchpad's Erlang PPA answered 503 (an outage). macOS (Apple silicon) got no runner and was cancelled after 15 minutes. Windows and Intel macOS were still running at the time of writing; re-run the failed jobs (`gh run rerun 47147439651 --failed`).
- **KarotX 0.2.1** (repo `../KarotX`, commit `e62f5d3`, tag `v0.2.1` pushed): `internal/secrets` falls back to `karotx.keys` (0600, JSON) next to the workspace when the OS keychain errors (anything but "not found"); the keychain stays first, and a key in the file is found even once a keychain exists. Unit tests; checked in WSL without D-Bus (starts, reopens the workspace). The Release workflow built a **draft**: the user publishes it. After that, the Linux smoke job's GNOME Keyring step can go.
- **Phase 30** ([plan](../plans/active/phase-30-frameworks-new-project.md)): 19 templates, the Laravel CLI as a bundled service, `requires.tools`, `needsNode`, and the one-screen New Project. Decisions in [projects.md](../context/decisions/projects.md); traps in [pitfalls.md](../instructions/pitfalls.md); user-facing lines in `docs/since-0.7.md` and `docs/templates.md`.

## Checked

- Template code built from each template's files: Echo, Fiber, Chi (go build), Actix Web, Rocket (cargo build), Quarkus (`mvnw package`). Micronaut needs Java 25 (only 23 here): template now requires 25, not built here.
- Create commands run in a scratch folder: SvelteKit (+ add-ons with their options), React Router, Hono, Fastify, AdonisJS (with `github:adonisjs/<kit>-starter-kit`), Litestar and Streamlit installs, Slim, Yii (with `--ignore-platform-req=php`). Angular's CLI refused Node 24.13 (needs 24.15+): flags not run here.
- Not run: the Laravel CLI (the session wasn't allowed to execute the downloaded binary). **The user should try Laravel for Go and Rust in the app.**
- `cargo test --lib` 187 passed, `npm test` 116 passed, `tsc` clean. Screenshots `new-project*` in `scripts/screenshots/out/` (views added to shoot.mjs; fixtures now include the template catalog).

## Later the same day

3. "Okay, publish the KarotX the update came automatically for KarotX right ? Next, apart from macOs and Marketplace, what's next in our features." KarotX 0.2.1 published; no, update checks didn't cover services without an enum variant.
4. "1. I'm currently creating Laravel Go project 2. Fill the small gaps till Creating a project from the CLI or MCP still asks you to install missing dependencies first, while the app installs them itself."
5. The user's Laravel for Go attempt failed after installing PostgreSQL ("need PostgreSQL for their database"); screenshot showed the error against Redis.

Done: the engine bug, CLI/MCP installs, update checks for every service file, smoke NVM and keyring changes; see the plan's section 3. `cargo test --lib` 190 passed, `npm test` 116, `tsc` clean. Smoke run 47147439651 (attempt 1): Windows 74 ok/1 failed and Intel macOS 65 ok/1 failed, both n8n needing NVM (fixed, uncommitted); Linux failed on Launchpad; its failed jobs were re-run on the same commit (n8n will fail again there until this is pushed).

## Next

1. The user retries Laravel for Go (the engine fix); then Laravel for Rust.
2. After committing, run the smoke workflow again (n8n/NVM fix, no keyring step).
3. The user tries the new New Project and a few new templates (Laravel for Go/Rust, SvelteKit, AdonisJS, Quarkus); commit phase 30 when they're happy (not committed yet).
