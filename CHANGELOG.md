# Changelog

What changed in each LampRabit release. Downloads are on the [Releases page](https://github.com/LampRabit/LampRabit/releases).

## 0.7.0

**Services are now files you can read, add and share**, and LampRabit has its own database client. Every built-in service is defined by a YAML manifest, you can add your own from a file, and KarotX opens every local database. Home, projects and sharing do more from one place, and this release fixes the MariaDB install on Linux ([#24](https://github.com/LampRabit/LampRabit/issues/24)).

### New
- **Every service is a YAML file** (a manifest): its downloads, ports, settings, health check, backups, config files and docs. Apache, Nginx, Caddy, FrankenPHP, Tomcat, MariaDB, MySQL, PostgreSQL, MongoDB, Redis, Memcached, Mailpit, ClickHouse, Neo4j, Meilisearch, Typesense, MinIO, RustFS, Elasticsearch, OpenSearch, RabbitMQ, Ollama, n8n, pgAdmin and most languages and tools run from theirs.
- **Add a service from a file**: Services → Add a service, pick its `service.yaml`, review what it does, approve. It's kept across updates and moves with the LampRabit folder. `lamprabit service check <file>` reviews one offline; `lamprabit service try <file>` installs, starts, checks and stops it in a throwaway folder.
- Each service's page lists its **config files** (open, reveal, copy path), its **documentation** and its **settings**; the Services search finds a service by other words ("db", "queue", "s3").
- **KarotX, LampRabit's own database client**, installs from Services and opens every local database (MariaDB, MySQL, PostgreSQL, MongoDB, Redis, ClickHouse, Neo4j and your projects' SQLite files), running or not. It's the default database app; pick another per database on its Services page or in Settings → Databases. It's also first in Home's Quick shortcuts.
- **Command palette**: Ctrl+K / Cmd+K (or Search in the title bar) finds every action, project, service, setting, config file and docs page, and a project's tabs, logs and dev server.
- **Home**: a status strip (services, projects, memory with each service's share) and **Needs attention**, with a one-click fix for each problem; three layouts for the services (rows, tiles, compact tiles); stack profiles in one row of pills; tick services to save them as a profile or update the active one.
- **Home's project list** shows every project, the most recently changed first (five, then it scrolls). Each row runs or stops the dev server and opens the site; its ⋮ menu opens it in your editor or its folder, shares it, and opens its Git changes. The row shows the Git branch and uncommitted changes, and whether it's shared.
- **Services for your projects, not only a database**: New Project offers Redis or Memcached, Mailpit, S3 storage (RustFS or MinIO, with a bucket made for the project) and search (Meilisearch, Typesense) when the framework supports them. A cloned project's Overview offers the services its .env.example names, one click each.
- **New Project installs what's missing** as its first steps: PHP (a fitting one), Node.js with NVM, Python, Java, Go or Rust, uv, Conda or Bun, and a database server.
- **More templates and choices**: Laravel's starter kits (React, Vue, Livewire) and Pest, Symfony as a web app or skeleton, Django REST framework, Flask-SQLAlchemy, Spring Boot's Initializr dependencies and a Gradle variant; Python projects choose venv + pip, uv or conda.
- **Laravel's own dev server**: Start dev server runs `composer run dev` or `php artisan serve` on a port LampRabit picks.
- **Git**: pull from or push to any branch; a **Tags** view (create, push, delete, fetch, branch from a tag); a **Stashes** view (stash by name, look inside, restore, apply, branch, delete).
- **PostgreSQL extensions** per database on PostgreSQL's Services page.
- **Sharing**: Cloudflare Tunnel on your own domain, and **several ngrok authtokens**, each under a name and kept in your system keychain (Services → Ngrok or Settings → Sharing). Share asks which one to use; your existing token becomes "Default".
- **Templates from the CLI and AI assistants**: `lamprabit template show|example|from|save` and matching MCP tools. Also new on the command line: `files`, `restart`, `terminal [project]`, `project edit`, `php extensions`, `php enable|disable`, with MCP tools to match.

### Changed
- **A quieter look**: neutral icons with colour only for status, sentence-case labels; each page has its own header, and the title bar keeps only what's the same everywhere.
- **Tiles line up** in rows of the same height; running services have a green border and tint, selected ones a stronger border and ring, and services outside the active stack profile are faded.
- **Links open what they need**: opening karotx.test, pgadmin.test, phpMyAdmin, a service's console or a project starts the web server and the service behind it first. Install buttons go to that service's page.
- **"Recent" follows your edits**: a project counts as changed when its files change or Git commits, stages or switches branch.
- **Rust on Windows** uses the MSVC toolchain when Visual Studio's C++ Build Tools are installed, and moves an existing Rust to it. Without them it keeps the GNU toolchain, which can't build most Rust web frameworks (axum, actix); a project that fails that way says what to install.
- The app refreshes everywhere after any change, and when you come back to the window.

### Fixed
- **MariaDB on Linux** installed a plugin archive instead of the server ("archive does not contain bin/mariadbd", [#24](https://github.com/LampRabit/LampRabit/issues/24)).
- **Large downloads that broke off** ("error decoding response body") pick up where they stopped instead of failing.
- **Sharing a stopped Python, Go, Rust or Java project** showed a listing of its folder, source included, to anyone with the link. These projects now show a "not running" page that reloads by itself.
- Restarting a project's dev server could move it to another port and switch its domain to the files in between.
- New projects failed with "Install MariaDB, MySQL or PostgreSQL first" when the default database wasn't installed but another was.
- Spring Boot projects didn't start where Windows doesn't run programs from the current folder ("mvnw.cmd is not recognized"), and new ones answered `/` with a 404 page.
- New Django projects accept forms sent through a shared link.
- "Node.js isn't installed" inside LampRabit while every terminal finds node: commands now use PATH as a new terminal sees it (NVM, Volta, fnm, the nodejs.org installer).
- With "Manage hosts file" off, installing a web tool still asked for administrator rights.
- Windows: when LampRabit's folder path has spaces, conda no longer installs into your user folder instead; Miniforge doesn't support spaces, and the install says so.
- Freeing a port held by an administrator's process, or by Windows' http.sys on port 80, asks for admin rights instead of failing; a port error no longer stays after the port is changed.
- phpMyAdmin answered "unavailable" right after installing; MySQL backups couldn't be restored (GTID lines); pgAdmin 9.19, published without its JavaScript, is skipped.
- Windows: another stack's Windows service holding a port can be freed, LampRabit's commands can go first in the system PATH, and Settings → Troubleshooting can exclude LampRabit from Windows Security scans (which stalled Composer).
- MySQL on Intel Macs says it has no build any more instead of failing on a missing checksum.
- **OpenSearch** didn't start where `JAVA_HOME` points to an older Java ("OpenSearch requires Java 21"): it now always uses the Java it ships with.
- **RabbitMQ on Linux**: the install hint pointed to Ubuntu's own Erlang, which is too old for RabbitMQ 4; it now gives RabbitMQ's Erlang PPA (and Erlang 26.2+ as the requirement).
- Elasticsearch on Intel Macs says it has no build any more (Elastic stopped publishing them) instead of failing on a missing checksum.
- Home and Settings no longer crash on a service added from a file.

## 0.6.0

**macOS is supported.** It's no longer a preview: Apple silicon and Intel, checked by hand end to end (sites over HTTPS, databases, Mailpit, Apache and Nginx, the terminal and PATH). A few services have no build for macOS or Intel Macs; the [installation guide](docs/website/installation.md#what-can-be-installed-on-each-platform) now lists what can be installed on each OS and processor.

### New
- **Dependencies tab** in every project: each package manager's packages (Composer, npm, pnpm, Yarn, Bun, Deno, uv, Poetry, pip, Cargo, Go, Maven, Gradle) with what the project asks for and what's installed. Check for updates, then install, add, update, upgrade or remove; every change shows its command and runs only when you confirm.
- **Bun, Deno, uv and conda (Miniforge)** install from Services → Package managers, with `bun`, `bunx`, `deno`, `uv`, `uvx`, `conda` and `mamba` in your terminal. pnpm and Yarn turn on from the Node.js card (through corepack).
- **More project commands:** deno.json tasks, pyproject.toml scripts, requirements.txt, Maven phases and Gradle tasks (through the project's `mvnw`/`gradlew`), Cargo and Go.
- **npm behind company proxies:** everything LampRabit runs uses your system's certificates, so `npm install` works where a proxy, VPN or antivirus re-signs HTTPS (Node.js 22.19 / 24.6 or newer). When a certificate error still happens, the message explains it.

### Changed
- **Start all** (and the tray, start on launch and `lamprabit start`) leaves out the heavy services: Elasticsearch, OpenSearch, ClickHouse, Neo4j, Ollama, n8n and RabbitMQ. Start them from their card or a stack profile.
- **LampRabit's commands are on your PATH by default** on new installs (Settings → Terminal turns it off).
- **App updates stop your services cleanly** before installing, so databases shut down properly.
- macOS: the window buttons sit in the middle of the title bar.

### Faster
- The app opens with half the code it used to load; the other pages load in the background.
- Busy logs no longer slow the window: lines arrive in batches.
- Pages you aren't looking at stop refreshing, and process scans no longer hold up the window.

### Fixed and hardened
- The window now runs with a strict content security policy, and the tokens that guard the command line's and the MCP server's local ports come from the system's random source.
- macOS: updating `/etc/hosts` works when LampRabit's folder name contains quotes.
- The MCP server's port no longer appears in the main web server's settings.
- Error rows in Logs line up with the others.
- Updates and runtime downloads use the LampRabit organisation's address on GitHub (older addresses still work).
