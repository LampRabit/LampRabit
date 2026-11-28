# 2026-11-28: smoke test fixes, sharing app projects, phase 27 E7f, readying 0.7.0

## What the user asked

1. "the macOS CI was running lastly, can you check it's completed or not"
2. "Fix that issues. I found cloudflare tunnel isn't pointing to the python flask project I've made, it's not pointing to the python project, Also make sure it works with the go, rust and java. Also analyse other related things"
3. "We need to explore and add the HydraDB in the LampRabit, add this into our list." Later: "For hydraDB, I'm contacting with the team for adding support, so wait for my green flag on this."
4. "Also we need to ship the LampRabit to ship via terminal … hosted install files for different terminal apps like powershell, command prompt, bash and other OSes windows." Answers the same day: GitHub releases + Cloudflare redirects, per-user setup, `.deb` default, Windows → macOS → Linux, the current `workers.dev` address; "Don't start it yet". All in [plans/backlog/terminal-install.md](../plans/backlog/terminal-install.md) and `context/decisions/product.md`.
5. "show me our queue" (answered from the roadmap and status).
6. With a screenshot of New Project failing ("Install MariaDB, MySQL or PostgreSQL first"): "make sure it works with go, rust and java … Fix this issue then continue with the things you left off. phase 27".
7. "check this one and fix it too": [issue #24](https://github.com/LampRabit/LampRabit/issues/24) (MariaDB on Ubuntu, 0.6.0).
8. "we need to release a build 7.1 before the another new build. So complete the phase you have started off. So the person get the stable build. make sure we are not lefting any bug. Don't release it yet, just complete the left over things and then we will discuss later about this."

9. "there is not option to manage Ngrok tokens, we can manage multiple tokens for ngrok, Every token must be saved securely in system, If Ngrok isn't install and user try to add token, ask them to install ngrok. Also what's left for the current things?" Built: several named tokens in the system keychain (`context/decisions/app-and-platform.md`).
10. "Dev build is being failed": the tray instance started by a test's `lamprabit --cli` held `target/debug/lamprabit.exe`; stopped (pitfall noted).

11. With a screenshot of Home's Projects card: "make this section more necessary … Run the project, open site, Git changes … if git initiated, open in editor, open the folder, Share it over tunnel … don't compromise in the design and keep the things minimal"; ngrok tokens confirmed working. Built `components/HomeProjects.tsx` (Run/Stop, Open, ⋮ menu; ●N changes, shared mark) and the shared `ProjectAvatar`. Next: the user checks it, then release prep.

12. "fit all the project in the widget … 5 projects height and rest can be scrollable; we don't need the framework name … place git changes there; sort the projects recent changes wise; add the KarotX into the Quick Shortcut". Done: all projects, `max-h-62` scroll; subtitle Git or address; `sites::last_change` (top level + source folders + .git index/HEAD log); KarotX first in Quick shortcuts.

13. "commit and bump the 0.7 release", then "I've pushed the commits, run the CI and test, If something breaks, do the fix and bump the release". Committed `3e2d70c` + `cb013e5` (0.7.0); full smoke found OpenSearch on an older JAVA_HOME, RabbitMQ's Erlang hint (Ubuntu's is too old) and Elasticsearch on Intel Macs: fixed in `b240e2d`, `a9b7626`; all green. Version stays 0.7.0 (never tagged).

## Decisions (the user's)

- Rust on Windows: MSVC when the C++ Build Tools are installed, GNU otherwise (`context/decisions/runtimes-and-downloads.md`).
- Next release is **0.7.0** from `dev-1.0`, not released until the user says so; PHP moves to YAML after it; ngrok stays in Rust (`progress/status.md`, phase 27 plan).
- HydraDB waits for the user's go-ahead; install scripts on hold.

## Findings and fixes (uncommitted on `dev-1.0`)

- **Smoke run 45876172910**: macOS hung on an `osascript` hosts prompt and Linux failed because `sync_sites` ignored "Manage hosts file" (fixed); MariaDB's plugin archives matched the Linux pattern (`mariadb-{version}-…`); the smoke test expected PHP's Windows-only extension manager everywhere; MySQL has no Intel macOS builds (`unavailable`).
- **Tunnels**: Cloudflare → web server → app works; a stopped app-only project (Python, Go, Rust, Java, JS without index.html) listed its folder, source included, to the public URL. Now a self-reloading "not running" page (`Site::app_only`). A restart could move the app's port (wait up to 3 s for it). Checked for real through Cloudflare: Flask, Go, Gin, axum, Spring Boot (running → app, stopped → page).
- **New Project**: with the default database not installed, the request's missing engine failed; `projects::pick_engine` picks an installed server the template takes (SQLite last).
- **Issue #24**: MariaDB fix above, plus `runtimes::fetch` resumes a download that broke off (Range, up to 4 times; restart when ranges are ignored), tested with a local flaky server. **Hotfix branch** `hotfix-0.6.1` (worktree `../lampRabit-hotfix`, from `origin/main`) has both fixes and passes its 121 tests; the user chose 0.7.0 instead, so it may be dropped.
- **Rust on Windows** couldn't build axum/actix with LampRabit's GNU toolchain (`dlltool` without an assembler; `llvm-ar` as dlltool made crashing binaries, reverted). MSVC switch implemented (`msvc_build_tools`, `rust_to_msvc`, `if: msvc`, `RUST_GNU_HINT`), and the user's install was switched and checked.
- **Spring Boot**: `mvnw.cmd` "not recognized" when `NoDefaultCurrentDirectoryInExePath` is set (`projects::local_program`, `.\mvnw.cmd`); the template's project answered `/` with 404 (now a HelloController, `{{vars.package|path}}` filter).
- **Phase 27 E7f**: SQLite, conda and Rust as YAML; engine: `page.text`, SHA3, `install.expect/remove`, command `env`, `|backslash`. Smoke-installed for real on Windows.
- Release notes: `docs/since-0.6.md` (Fixed, Rust on Windows).

## State

- Full Windows smoke run: 50 ok, 2 skipped (Typesense, ClickHouse: no Windows builds), 0 failed. Ngrok tokens: 179 Rust tests, 112 frontend tests (4 new), build fine.
- Checks: `cargo test --lib` 178 passed; clippy only the 3 old warnings; `tsc`, `npm test` (108), `npm run build`, `npm run screenshots` fine (fixtures refreshed). A full Windows smoke run was started at the end of the session.
- Test projects `lrtest-go`, `lrtest-gin`, `lrtest-axum`, `lrtest-spring-boot` are in the user's `www/` (delete from Sites).

## Next

1. Read the full Windows smoke run's result; fix what fails.
2. The user rebuilds and tries: New Project (Laravel + PostgreSQL only), a Rust project, Spring Boot, sharing a stopped project.
3. Commit (when the user asks), push `dev-1.0`, run CI and the smoke test on all three OSes (`gh workflow run smoke.yml --ref dev-1.0 -f full=true`).
4. Version 0.7.0 bump (`package.json`, `tauri.conf.json`, `Cargo.toml`) and release only when the user says so; then PHP to YAML.
