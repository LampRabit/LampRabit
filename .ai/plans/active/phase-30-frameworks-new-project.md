# Phase 30: more frameworks, Laravel for Go and Rust, a lighter New Project

Started 2026-12-03 on `dev-1.0`, at the user's request, as today's priority:

> 1. We need to add more frameworks from all supported languages. Also add support for Laravel new frameworks for GO and Rust.
> 2. Update the New project popup as It looks so much bulky, do some random experiments on it to make it more versatile, you can also change steps and do whatever make it better for use.

## 1. Frameworks

19 new built-in templates (`src-tauri/templates/`), each checked by `built_in_templates_load`:

| Language | New | Already there |
|---|---|---|
| PHP | Slim, Yii 2 | Laravel, Symfony, WordPress, CakePHP, CodeIgniter, Drupal, Magento, Statamic, Blank |
| JavaScript | SvelteKit, React Router, Angular, Hono, Fastify, AdonisJS | Vite, Next.js, Nuxt, Astro, Express, NestJS |
| Python | Litestar, Streamlit | Django, Flask, FastAPI |
| Go | Echo, Fiber, Chi, **Laravel for Go** | net/http, Gin |
| Rust | Actix Web, Rocket, **Laravel for Rust** | Axum |
| Java | Quarkus, Micronaut | Spring Boot (Maven, Gradle), Java web app |

**Laravel for Go and Rust** (laravel.com/go, laravel.com/rust; beta, 2026-12): made by the new Laravel CLI (`laravel new <app> --go|--rust`), which downloads the starter app (github.com/laravel/go, the Rust one), writes `.env` with a key, runs `npm install` and compiles it. `laravel dev` = `npm run dev` (server + queue + Vite through `concurrently`). The server listens on `SERVER_PORT`/`SERVER_HOST` (both frameworks), which LampRabit already sets for every app. PostgreSQL by default (`DATABASE_URL`); other drivers need code changes, so the templates offer PostgreSQL only.

- The CLI is a `kind: cli` service, `services/laravel-cli.yaml` (GitHub `laravel/cli-releases`, cargo-dist archives, checksums by GitHub digest), with a `laravel` command shim. We don't pipe `install.ps1`/`install.sh` into a shell.
- New template key **`requires.tools: [<service id>]`**: command-line tools a template's steps run. New Project installs the missing ones first (`projectNeeds`), and `projects::check_requirements` refuses to start without them. Generic, so later templates can need other CLIs.
- Checked by hand 2026-12-03: Echo, Fiber, Chi, Actix Web and Rocket build from the template's code; the npm/pip/Composer/Maven create commands of the others were run in a scratch folder (see the session file for the results). The Laravel CLI itself wasn't run here (the downloaded binary wasn't allowed to run in this session): **the user tries Laravel for Go/Rust in the app**.

Known limits: a Rust project named like its framework (`rocket`, `axum`) can't be created (Cargo refuses a dependency with the package's own name); Angular's latest CLI needs Node.js 22.22+ or 24.15+; Micronaut 5 needs Java 25 (the template asks for it, so Create installs it).

New in the template catalog: `TemplateInfo.needs_node` (a required step needs Node.js, so New Project installs it), and `node_steps` now means "a Node step uses `{{pm…}}`" (Laravel for Go doesn't get a package-manager choice its CLI would ignore).

## 2. New Project dialog

One screen instead of the three-step wizard (`src/components/NewProject.tsx`):

- Left: templates grouped by language (PHP, JavaScript, Python, Go, Rust, Java, Other; `languageOf`), a search that also matches the language, ↑/↓ in the search moves the selection, Enter jumps to the name. Double-click a template focuses the name.
- Right: the template's name, description and duration; the project name with the address preview (Enter creates); runtime fields side by side; database switch with the engine and database name on one row; services; the template's questions and optional steps; HTTPS and the web server under a collapsed **More options**; risky steps (your own templates).
- Footer: "Installs first: Go 1.27+, Laravel CLI" (or a one-line summary), Cancel, Create project. "New template" and "Your templates" moved to the header.
- It opens on the last template used (`localStorage` `lamprabit.newProject.template`).
- Screenshot views: `new-project`, `new-project-dark`, `new-project-go`, `new-project-node` (`?newProject=<template id>` in the harness).

The decision is recorded in [projects.md](../../context/decisions/projects.md); it waits for the user's verdict.

## 3. Small gaps (the user, 2026-12-03: "Fill the small gaps")

- **CLI and MCP install what's missing**: `cmd::projects::install_project_needs` (planning in `project_needs`, the backend twin of `projectNeeds.ts`) runs before `create_project` on the control channel's `project.create`, so `lamprabit project create` and the MCP `create_project` install PHP, Node.js (NVM first), the template's language and `tools`, uv/conda/Bun and the database server, then say what they installed in the result's note. New `--engine` (CLI) / `engine` (MCP).
- **Updates for every service file**: `runtimes::updates` checks `Runtime::all()` (so KarotX, the Laravel CLI and other plugin manifests too) except ngrok, cloudflared and Rust. `any_newer`: LampRabit's own tools (`maintainers: [LampRabit]`) and non-server tools whose source has `versions: latest|newest|newest-tag` may update across minor lines; languages with lines and every server stay on patches.
- **Bug found by the user's Laravel for Go test**: `projects::engine` lost the requested engine when no MariaDB/MySQL was installed (`?` inside `.or(...)`), so the project failed right after PostgreSQL installed. Fixed with a test. New Project also shows a "Creating <name>" line after the installs so an error isn't drawn against the last install.
- Smoke: installs NVM when a service needs Node.js and the runner has none (n8n failed on Windows and Intel macOS in run 47147439651); the GNOME Keyring step is gone now that KarotX 0.2.1 is out.

## Next

- The user creates a project from a few of the new templates in the app (Laravel for Go/Rust first).
- Smoke: add `laravel-cli` to the smoke lists (done in `smoke.yml`).
