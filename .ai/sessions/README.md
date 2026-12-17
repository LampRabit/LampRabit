# Sessions

Every working session with an AI agent, newest first. Two kinds of files:

- `<date>-<short id>.md`: the user's prompts, **verbatim**, exported from the transcripts with [../tools/export-prompts.py](../tools/export-prompts.py). Raw material: the decisions taken from them already live in `context/decisions/`, so read these only to check what exactly was asked.
- `<date>-<topic>.md`: a handoff note written by the agent (asks, decisions, done, next step). Write one at the end of each session ([../instructions/agent-rules.md](../instructions/agent-rules.md) §3).

| Date | Prompts | Handoff | Topic |
|---|---|---|---|
| 2026-12-16 | — | [notes](2026-12-16-no-web-server.md) | Analysed the installed 0.7.0's logs (Laravel create blocked by Composer's security-advisory policy, not a LampRabit bug); "install a web server first" prompt and warnings on Open buttons; multi-domain projects moved from WSL: php.custom.ini, cURL CA bundle on Windows, doctor checks for every framework, "Pass the domain to the app"; dynamic service menus; ngrok, Predis, web-tool clients, setup-guide stacks, Ollama/Python commands and NVM/Node moved to service files |
| 2026-12-03 | — | [notes](2026-12-03-frameworks-new-project.md) | Pending work committed and full smoke started; KarotX 0.2.1 key-file fallback tagged; phase 30: 19 templates, Laravel for Go and Rust via the Laravel CLI, `requires.tools`, New Project as one screen; CLI/MCP create installs what's missing, updates for every service file, PostgreSQL-only engine fix |
| 2026-11-29 | — | [notes](2026-11-29-release-n8n.md) | 0.7.0 merged, tagged and later published as Latest; `docs/since-0.7.md` started; PHP to YAML; phase 29 completed; n8n install fix and a test for every set-up step; 12 untested manifests smoke-tested and added to CI; LampRabit's GitHub pages 404 for the public |
| 2026-11-28 | — | [notes](2026-11-28-smoke-tunnels-hydradb.md) | Smoke test failures fixed, shared app projects no longer expose their files (checked with Flask, Go, Gin, axum, Spring Boot), issue #24, Rust on Windows uses MSVC, phase 27 E7f (SQLite, conda, Rust in YAML), 0.7.0 readied; HydraDB and install scripts on hold |
| 2026-11-26 | — | [notes](2026-11-26-tiles-stashes-pg-extensions.md) | Compact tiles with detail, opaque menus (portal), Git Stashes tab, PostgreSQL extensions panel |
| 2026-11-25 | — | [notes](2026-11-25-owner-list.md) | Owner's 12 items: title bar, Laravel serve commands, links start their service, Git branch pull/push and tags, Python/templates, templates from CLI/MCP, docs/since-0.6.md, Node on a fresh PATH, Home profile button and layouts |
| 2026-11-24 | — | [notes](2026-11-24-usability-fixes.md) | Usability fixes: freeing ports (admin), stale port errors, .test domains, pgAdmin, NVM, live refresh; second list: dependent services, default database app on Services, pgAdmin 9.19 skipped, pip/uv/conda |
| 2026-11-21 | (this session) | [handoff](2026-11-21-ai-context-and-feature-plans.md) | `.ai/` folder; feed/Playground dropped; 2026-11-21 feature context filed into plans |
| 2026-11-15 | [77567282](2026-11-15-77567282.md) | [handoff](2026-11-15-pluggable-services-handoff.md) | Pluggable services: YAML manifests, phase 27 A/B1/B2 on `dev-1.0` |
| 2026-11-14 | [5f567e1a](2026-11-14-5f567e1a.md) | — | Phases 23/25, pre-release review and refactors, Mac testing, 0.6.0 released as Latest |
| 2026-11-14 | [1da92e5f](2026-11-14-1da92e5f.md) | — | Pre-release for macOS testing |
| 2026-11-13 | [68284ea5](2026-11-13-68284ea5.md) | — | Floating tab bar, MCP with Claude Desktop and other assistants, doctor for every language, setup guide with imports, template editor |
| 2026-11-12 | [68016aa3](2026-11-12-68016aa3.md) | — | Phases 11/13/17/18, testers' findings, Git panel redesign, macOS smoke tests, movable tab bar, MCP from the app |
| 2026-11-05 | [bd640a1d](2026-11-05-bd640a1d.md) | — | Project card tabs, domains, Commands and processes, run history, logs, MinIO workflow |
| 2026-11-04 | [db5108d9](2026-11-04-db5108d9.md) | — | Bug fixes, service dependencies, auto-restart, smoke tests, extra domains, project header |
| 2026-11-01 | [1dac5d03](2026-11-01-1dac5d03.md) | — | New services and languages decided; Caddy, Tomcat, PostgreSQL, MongoDB, n8n; movable folder |
| 2026-10-29 | [a33526d6](2026-10-29-a33526d6.md) | — | LLM product spec → phases 10+, Redis/Memcached builds, uninstall, project templates, Node projects, port routing, 0.2 |
| 2026-10-28 | [0f1cfc97](2026-10-28-0f1cfc97.md) | — | Single instance, Composer, Linux fixes, stack profiles, MySQL, dashboard, phpRedisAdmin |
| 2026-10-24 | [52709a7b](2026-10-24-52709a7b.md) | — | Project start: plan, UI, phases 0–8, first release, website, repository rename |

## Exporting a session's prompts

```sh
python .ai/tools/export-prompts.py ~/.claude/projects/<project-slug> .ai/sessions <current-session-id>
```

Then add a row above. Other assistants: paste the user's prompts into a `<date>-<short id>.md` file in the same format.
