# Phase 29: services for projects at create and clone (service binding)

Started 2026-11-27 on `dev-1.0`. Moved from [../backlog/service-binding.md](../backlog/service-binding.md). **Complete 2026-11-29** (the user: "complete the Phase 29"), not released yet (next release after 0.7.0).

## What the user asked (2026-11-27)

"while creating or cloning project it is currently asking for Database only, it should Ask for other services too it the project supports it, like redis, rust fs or minIO and other available services."

## Built (step 1, 2026-11-27)

- **Manifest `binding:`** (docs/services.md, "How projects use it"): `role` (one service per role: cache, mail, storage, search, queue), `label`, `keys` (every variable name apps use, with LampRabit's value), `frameworks.<name>` adapters (`env`, `file`, `php_extensions`, `composer`, `npm`), `creates: s3_bucket`; `{{project}}` placeholder (the project as a bucket name). Filled for Redis, Memcached, Mailpit, RustFS, MinIO, Meilisearch, Typesense (Laravel; Symfony for Redis/Mailpit in `.env.local`; Next.js, Nuxt, NestJS, Express for Redis, Mailpit, S3, Meilisearch) and RabbitMQ (keys only).
- **`binding.rs`**: which services a project is offered (its framework's adapters; for an existing or cloned project also any service whose `keys` its `.env`/`.env.example` names; only those names are filled), whether it's already connected, writing the lines (a missing `.env` starts from `.env.example`), and S3 bucket creation with AWS Signature V4 (hand-written HMAC on sha2; checked against RFC 4231 vectors and AWS's documented "GET Bucket Lifecycle" signature).
- **Commands**: `project_service_offers`, `template_service_offers`, `bind_project_service` (start the service, bucket, PHP extensions through the same path as the doctor, `.env`, `composer require`/npm add in the project's task log).
- **New Project**: a Services section after the database, one choice per role ("None" by default); picked services join "Installs first" and are connected after the project is made; a failure to connect leaves the project and says so.
- **Project Overview** (Database & Environment): the project's services with Connect (installs the service first when missing) and Connected; services named in its `.env` are highlighted. A cloned project lands on its Overview, so this is where clones get it.

## Built (step 2, 2026-11-29): completes the phase

- **Disconnect** (`unbind_project_service`): each Connect records in `SiteSettings.bindings` (settings.toml, this machine) the file, every line written and each line's whole text before (`None`: absent). Disconnect restores those texts (a commented line comes back commented, a new one goes) where the value is still LampRabit's; a line changed since is kept and named. Connecting again keeps the first "before" (`binding::merge`). Service, bucket, vhost, packages and PHP extensions stay.
- **Snippets** (`snippet: { file, text }` in an adapter): code for the project's own files, rendered with placeholders, shown on the Overview with Copy (a `<details>` under a connected row), never written. The backlog rule "never edit source code silently" holds: LampRabit only edits `.env` files.
- **`.env` for Python and Java processes** (`binding::process_env`): Django, Flask, FastAPI and Spring Boot don't read `.env`, so the dev server and processes LampRabit starts for a Python or Java project get it in their environment (LampRabit's own PORT/HOST and a process's own env win). Not for PHP or Node: they read `.env` themselves, Next.js again on every change, and a copy would hide edits.
- **Adapters**: Django, Flask, FastAPI (`pip:` packages through `deps::plan` with the project's uv, Poetry or pip) and Spring Boot (`SPRING_DATA_REDIS_*`, `SPRING_MAIL_*`, `SPRING_RABBITMQ_*`, Spring Cloud AWS S3; starters as `pom.xml` snippets) for Redis, Mailpit, RustFS, MinIO, Meilisearch (Python only) and RabbitMQ; WordPress for Redis (wp-config.php constants for the Redis Object Cache plugin, `php_extensions: [redis]`); Laravel for RabbitMQ (`vladimir-yuldashev/laravel-queue-rabbitmq`, `config/queue.php` snippet, QUEUE_CONNECTION left alone until the connection exists). WordPress mail needs nothing: LampRabit's PHP sends `mail()` to Mailpit. Template ids find adapters with trailing `-parts` dropped (`spring-boot-gradle`).
- **Isolation**: Laravel `REDIS_PREFIX`/`CACHE_PREFIX` and Scout's `SCOUT_PREFIX` take the project's name (Laravel's defaults come from APP_NAME, "Laravel" in many projects); RabbitMQ `creates: rabbitmq_vhost` (management API as `RABBITMQ_USER`, permissions set) and its URLs end in `/{{project}}`. Redis database indexes weren't used: a prefix needs no allocation and works with every client.
- **Checks**: binding unit tests (round trip to the exact original file, changed values kept, connecting twice, adapters per template, snippets rendered, `.env` only for Python/Java); `ProjectServices.test.tsx`; a smoke step "services connected to a project" (Redis, RustFS, MinIO, RabbitMQ when installed: real bucket and vhost, a Python project's processes get the line, `.env` back byte for byte after each Disconnect), passed on Windows 2026-11-29. CI runs it with Redis/RustFS/MinIO on every smoke run, RabbitMQ in the weekly heavy run.

## Left for the user

- Click through in the app: New Project (Laravel + Redis + RustFS), Connect and Disconnect on a cloned project, a Django project's snippet.

## Not in this phase (backlog)

- Typesense adapters beyond Laravel; .NET, Rails, Go/Rust adapters (no project support yet for .NET/Rails); a diff preview before Connect writes; a "test connection" button.
