# Project doctor

The Health panel on a project's Overview checks whether the project is ready to run. Open **Sites**, select a project, and review its Health panel. Each finding explains the issue and why it matters. When LampRabit can make a change, inspect the preview and choose **Fix**.

Checks cover:

- Web server installation, service state, domain/hosts entries, and stale or invalid site configuration.
- PHP version constraints from `composer.json` and required PHP extensions.
- Composer and npm dependencies that are missing or out of date compared with their lockfiles.
- `.env` presence when `.env.example` exists, and Laravel's `APP_URL`.
- Database runtime, server state and project database availability.
- Local certificate trust and Git author identity.
- A project moved from somewhere else (WSL, a server, Valet), in any language: a cookie or session domain in `.env` (`SESSION_DOMAIN`, `SESSION_COOKIE_DOMAIN`, `COOKIE_DOMAIN`…) that browsers refuse on the project's `.test` domain, and `.env` addresses still on the old domain (`APP_URL`, `ALLOWED_HOSTS`, `NEXTAUTH_URL`, `ADMIN_DOMAIN`…), swapped for the project's domain in one fix (other companies' domains, like `MAILGUN_DOMAIN`, stay).
- Dependencies built on another system: `node_modules` with only Linux (or macOS) builds of esbuild, Rollup, SWC or Tailwind, and a Python `.venv` made in WSL. The fix deletes the folder and reinstalls.
- Apps with several domains: route domains Laravel (`route:list`) and Symfony (`debug:router`) answer on that LampRabit doesn't serve (added in one fix), `{tenant}` wildcards, a Laravel config cache made on another computer, and dev-server apps that are sent `127.0.0.1` instead of the domain (Domains → **Pass the domain to the app**).

Available fixes use LampRabit's project and service actions: select a compatible PHP version, install or enable an extension, install dependencies, copy the example environment file, start a service, create or switch a database, correct `APP_URL`, apply site configuration, or trust the local certificate authority. LampRabit reruns the checks after a fix.

You can also run the doctor from a terminal:

```sh
lamprabit doctor my-project
lamprabit doctor my-project --json
lamprabit doctor my-project --fix-all --dry-run
lamprabit doctor my-project --fix <issue-id>
```

`--dry-run` previews changes. `--fix-all` applies available fixes after confirmation; `--yes` is useful for automation. The command returns exit code `4` when the project still has errors, which makes it useful in scripts and CI-style checks.

For AI clients, the MCP `project_doctor` tool reads findings; `fix_project_issue` applies a selected fix after the client requests confirmation.
