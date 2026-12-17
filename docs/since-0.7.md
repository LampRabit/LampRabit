# What's new since 0.7.0

Everything added, changed and fixed on the way to the next release, written for the website and the release notes. 0.7.0 is the latest release (2026-11-29). Add a line here with every feature or fix; when the release ships, this becomes its CHANGELOG.md section and the file starts over.

## New

### Frameworks
- **Laravel for Go and Laravel for Rust** (beta): New project makes them with Laravel's own CLI, which LampRabit installs (Services → Laravel CLI, checksum checked) along with Go or Rust and Node.js. They run on the port LampRabit picks, with PostgreSQL connected when you ask for a database.
- **19 new templates**: Slim and Yii for PHP; SvelteKit (with its add-ons), React Router, Angular, Hono, Fastify and AdonisJS for JavaScript; Litestar and Streamlit for Python; Echo, Fiber and Chi for Go; Actix Web and Rocket for Rust; Quarkus and Micronaut for Java.
- Templates can name the command-line tools they need (`requires.tools`), which New project installs first ([docs/templates.md](templates.md)).
- **`lamprabit project create` and the MCP `create_project` tool install what's missing first**, as New project does: PHP, Node.js (with NVM), the template's language and tools, and the database server. `--engine` (and `engine` for MCP) picks the database server.

### New project, redesigned
- **One screen instead of three steps**: templates grouped by language on the left (type to filter, ↑/↓ to move), the project's name and settings on the right, and Enter creates it. It opens on the template you used last.
- HTTPS and the web server moved under **More options**; the footer says what will be installed first (a language, a database server, a CLI).

### Services for projects
- **Disconnect** a service from a project on its Overview: every line connecting wrote goes back to what it was, commented-out lines included. A value you changed since is kept, and the service, its bucket and the packages stay.
- **Django, Flask, FastAPI and Spring Boot** can connect Redis, Mailpit, S3 storage (RustFS, MinIO), Meilisearch and RabbitMQ. Their lines go in `.env`, which LampRabit now passes to the dev server and processes of Python and Java projects (they don't read `.env` themselves); Python packages (`redis`, `boto3`, `django-storages`, `meilisearch`) are added with the project's uv, Poetry or pip.
- **Code to copy, never written**: where a framework needs code in its own files (Django's `CACHES`, a Spring starter in `pom.xml`, Laravel's RabbitMQ connection in `config/queue.php`, WordPress's Redis constants in `wp-config.php`), the Overview shows it with a Copy button. LampRabit only edits `.env` files.
- **RabbitMQ gets a virtual host per project**, and Laravel connects to it (`vladimir-yuldashev/laravel-queue-rabbitmq`).
- **Projects stay apart on shared services**: Laravel's Redis and cache keys and Scout's indexes are prefixed with the project's name.

- With no web server installed, opening a project, phpMyAdmin, Mailpit's inbox or any tool's .test address asks you to install Apache, Nginx or Caddy (one click installs it and opens the page) instead of a browser tab that can't load. The Open buttons show a warning until one is installed, and Home lists it under Needs attention. Tools with a port of their own (Mailpit, KarotX, pgAdmin) can still open on localhost.

- Your own php.ini settings go in `etc/php/php.custom.ini`, which LampRabit adds after its own and keeps (php.ini is rewritten every time PHP starts, so edits there were lost). The generated php.ini says so at the top, and the command palette and `lamprabit files` list the file.
- Projects moved from WSL, a server or Valet: the project doctor finds, in any language, a cookie or session domain browsers refuse here, `.env` addresses still on the old domain (one fix swaps them), route domains Laravel and Symfony answer on that aren't served yet (one fix adds them), a Laravel config cache made elsewhere, and `node_modules` or a Python `.venv` built on Linux (one fix reinstalls).
- Domains → **Pass the domain to the app**: a Node, Python, Go or Ruby app behind a domain can be sent the domain asked for instead of `127.0.0.1`, so one app can answer differently on `admin.shop.test` and `shop.test`. The doctor suggests it when a project has several domains.

## Changed

- **Updates for KarotX and the Laravel CLI**: Services now offers updates for every service file, including ones added without code. LampRabit's own tools and command-line tools that only publish their newest release (Laravel CLI, Bun, uv) update to any newer version; languages and servers still only get patches in their line.
- **PHP is defined by a service file** like every other runtime (and ngrok since): its Services page says the Windows builds are SHA-256 checked, links to PHP's documentation, and search finds it by "laravel", "symfony", "wordpress" or "extensions". The versions offered are the same: 8.1 and newer.
- Service files can set the oldest version offered (`oldest`), pick a file by its key in a vendor's list, and use `*` in label maps ([docs/services.md](services.md)).
- ngrok installs a numbered version checked against its published SHA-256 (it was ngrok's unversioned "stable" download, checked only by HTTPS), and gets update notices like every other tool.
- **More of LampRabit is described by service files** instead of code ([docs/services.md](services.md)): which database each web tool opens and how (`opens`), which services each setup-guide stack installs (`recommended`), phpRedisAdmin's Predis download (`install.fetch`), the `ollama`, `python`, `python3` and `pip` commands (`commands`, with `projects: true` for each project's Python), and where NVM comes from, where an installed one is and which of its commands install and switch Node versions (`nvm.yaml`, `node.yaml`). Nothing changes in use, except that phpPgAdmin now shows on Home's shortcuts too.

## Fixed

- Moving the LampRabit folder checks what's installed first: with conda installed, a new location with a space in its path is refused (Miniforge can't live there, not even reinstalled), and on Windows it warns that Python projects' virtual environment commands (`pip.exe`, `flask.exe`) keep the old path. Which installs can't move is in their service files (`moving:`).
- The clean-up of Garnet (the Redis replacement LampRabit 0.1 used) no longer runs on every start.

- PHP on Windows can make HTTPS requests with cURL (Laravel's `Http`, Guzzle, Stripe, Socialite…): it had no CA bundle and failed with "cURL error 60". It now trusts what Windows trusts, company proxies and antivirus included, and LampRabit's own CA, so one local site can call another over HTTPS.

- A project whose template only uses PostgreSQL (Laravel for Go and Rust) failed with "need PostgreSQL for their database" right after installing PostgreSQL, when neither MariaDB nor MySQL was installed.
- New project's progress gets its own "Creating …" line after the installs, so a failure is no longer marked against the last install.
- KarotX 0.2.1 (the database client) starts where the OS has no keychain (WSL, servers, minimal Linux desktops): it keeps its keys in a file only you can read instead of exiting.
- Service menus list what each service really has: every config file it names (PostgreSQL's `postgresql.conf` and `pg_hba.conf`, FrankenPHP's Caddyfile and `conf.d`), its data folder or log. One installed outside LampRabit (the Ollama app) shows only its own folder and log where there is one, not LampRabit's unused files.
