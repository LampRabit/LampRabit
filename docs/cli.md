# The `lamprabit` command line and MCP server

`lamprabit` controls LampRabit from a terminal, a script or an AI assistant. It's in LampRabit's own terminal (the title bar's terminal button), and in every terminal once **Settings → Terminal → Add LampRabit's commands to PATH** is on.

It talks to the running app, so everything goes through the same code as the buttons. When LampRabit isn't running, the command starts it in the background (in the tray, no window) and waits for it; `--no-launch` fails instead.

## Commands

| Command | What it does |
|---|---|
| `lamprabit status` | Version, folder, installed services with state and port, number of projects |
| `lamprabit services` | Every service and its state |
| `lamprabit service start\|stop\|restart <id>` | One service (`apache`, `nginx`, `mariadb`, `mysql`, `postgres`, `redis`, `mailpit`…) |
| `lamprabit start [<profile>]` | Everything installed except the heavy services (Elasticsearch, OpenSearch, ClickHouse, Neo4j, Ollama, n8n, RabbitMQ), or a stack profile |
| `lamprabit stop` | Every service |
| `lamprabit restart` | The running services, one at a time; prints any that failed |
| `lamprabit profiles` | Stack profiles |
| `lamprabit projects` | Projects in `www/` with their `.test` URLs |
| `lamprabit project start\|stop <name>` | A project's dev server |
| `lamprabit project open <name>` | Its site, in the browser |
| `lamprabit project edit <name>` | Its folder, in your editor (Settings → General → Editor command) |
| `lamprabit terminal [<project>]` | A terminal in the project (or `www`) with LampRabit's `php`, `composer`… first on PATH |
| `lamprabit project create <name> --template <id> [--php <v>] [--database <db>] [--engine <server>]` | A new project from a template (`lamprabit templates` lists them). What the template needs and isn't installed (PHP, Node.js, its language, CLI tools such as the Laravel CLI, the database server) is installed first, as New project does; `--engine` picks `mariadb`, `mysql`, `postgres` or `sqlite` |
| `lamprabit template show <id>` | A template's YAML (yours or built-in), to start a new one from |
| `lamprabit template example` | The annotated example: every step kind and placeholder |
| `lamprabit template from <project>` | A draft template that recreates a project's setup (Git remote, packages, `.env`, database, dev server…) |
| `lamprabit template save <file.yaml> [--replace]` | Check a template and add it to your templates; `-` reads it from stdin |
| `lamprabit runtimes [--available <id>]` | Installed runtimes, or what `<id>` can install |
| `lamprabit runtime install <id> [version]` | Download (checksum checked) and use it; a line like `8.4` picks its newest |
| `lamprabit runtime use <id> <version>` | Switch the version in use |
| `lamprabit runtime remove <id> <version> --yes` | Delete a version |
| `lamprabit php extensions [--php <version>]` | PHP's extensions: on, off, or available to download (the active PHP by default) |
| `lamprabit php enable\|disable <extension> [--php <version>]` | Turn one on (downloading it when needed) or off; the web servers restart |
| `lamprabit logs [--source <id>] [--lines N] [--follow]` | Recent log lines; the source is a service id, `php`, `system` or `project:<name>` |
| `lamprabit doctor <project> [--fix <id> \| --fix-all] [--dry-run]` | The project doctor; `--dry-run` shows what the fixes would do |
| `lamprabit git <project>` | Branch, upstream, changed files |
| `lamprabit config [key.path]` | The settings, or one value (`lamprabit config ports.http`) |
| `lamprabit files` | Every config file with its path: each service's, `php.custom.ini` (your own PHP settings, kept when `php.ini` is rewritten on every start), `php.ini` per PHP version, Composer's `config.json`, `settings.toml`, the hosts file |
| `lamprabit mcp` | The MCP server on stdin/stdout |
| `lamprabit service check <file>` | Checks a service file (`service.yaml`) and says what it downloads, runs and uses; works without the app |
| `lamprabit service try <file>` | Installs the service with what it needs, starts it, checks its health, starts it again (nothing new may spawn) and stops it, in a throwaway folder with its own settings; your LampRabit isn't touched. The folder is deleted when the run passes |

Options: `--json` prints the answer as JSON; `--yes` confirms a destructive action; `--dry-run` shows a change without making it; `--no-launch` doesn't start LampRabit.

Exit codes: `0` done, `1` the request failed (the message says why), `2` usage, `3` LampRabit couldn't be reached, `4` `doctor` found errors (handy in scripts: `lamprabit doctor shop || exit 1`).

## MCP for AI assistants

No terminal needed: **Settings → AI assistants** does it from the app.

- **Connect** adds LampRabit to supported clients from Settings → AI assistants. Integrations include Claude Desktop, Claude Code, Codex, Cursor, VS Code, GitHub Copilot CLI, Windsurf, Gemini CLI, Antigravity, LM Studio, Cline, Roo Code, Kiro and opencode. LampRabit updates the relevant MCP config while preserving other entries; **Disconnect** removes its entry. The client can start LampRabit's MCP server even when the window is closed.
- **Run the MCP server in LampRabit** serves it over HTTP at `http://127.0.0.1:39813/mcp` (Settings → Ports → MCP server) for assistants that connect by URL. Only this computer can reach it; requests need the token shown there (`Authorization: Bearer …`), and requests from web pages are refused. The section shows the `claude mcp add` command and the JSON to copy.

By hand, `lamprabit mcp` is the same server over stdio, for example:

```json
{ "mcpServers": { "lamprabit": { "command": "C:\\lampRabit\\shims\\lamprabit.cmd", "args": ["mcp"] } } }
```

Tools that only read: `status`, `list_services`, `list_projects`, `read_logs`, `project_doctor`, `git_status`, `list_runtimes`, `list_templates`, `get_template`, `template_format`, `draft_template_from_project`, `list_config_files`, `list_php_extensions`.

Tools that change something, which clients ask about first (`readOnlyHint: false`; stopping and fixing are also `destructiveHint`): `start_service`, `stop_service`, `restart_service`, `start_project`, `stop_project`, `fix_project_issue`, `create_project` (a user template's risky steps are refused), `save_template`, `install_runtime`, `set_php_extension`, `restart_running_services`, `open_project_in_editor`.

The same actions are in the app's command palette (Ctrl/Cmd+K): the palette, the command line and MCP go through the same requests.

The settings aren't exposed, and nothing returns a password or token: local services have none, and Git remotes come back with credentials stripped.

## How it works

The app listens on `127.0.0.1` only, on a free port, and writes the port and a random token to `control.json` in its config folder (readable by the user only); requests without the token are refused. Each connection carries one JSON line, `{"token","cmd","args"}`, answered by one line `{"ok":true,"data":…}` or `{"ok":false,"error":"…"}`; `logs.follow` streams `{"line":…}` lines. See `src-tauri/src/control.rs`, `cli.rs` and `mcp.rs`.

The in-app HTTP endpoint is also bound to loopback and requires its bearer token. LampRabit refuses requests with a browser `Origin`, which prevents ordinary web pages from using the local endpoint. MCP tools expose project and service operations, not passwords, tokens or the full settings file.
