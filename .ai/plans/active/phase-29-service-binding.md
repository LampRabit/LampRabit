# Phase 29: services for projects at create and clone (service binding)

Started 2026-11-27 on `dev-1.0`. Moved from [../backlog/service-binding.md](../backlog/service-binding.md).

## What the user asked (2026-11-27)

"while creating or cloning project it is currently asking for Database only, it should Ask for other services too it the project supports it, like redis, rust fs or minIO and other available services."

## Built (step 1, 2026-11-27)

- **Manifest `binding:`** (docs/services.md, "How projects use it"): `role` (one service per role: cache, mail, storage, search, queue), `label`, `keys` (every variable name apps use, with LampRabit's value), `frameworks.<name>` adapters (`env`, `file`, `php_extensions`, `composer`, `npm`), `creates: s3_bucket`; `{{project}}` placeholder (the project as a bucket name). Filled for Redis, Memcached, Mailpit, RustFS, MinIO, Meilisearch, Typesense (Laravel; Symfony for Redis/Mailpit in `.env.local`; Next.js, Nuxt, NestJS, Express for Redis, Mailpit, S3, Meilisearch) and RabbitMQ (keys only).
- **`binding.rs`**: which services a project is offered (its framework's adapters; for an existing or cloned project also any service whose `keys` its `.env`/`.env.example` names; only those names are filled), whether it's already connected, writing the lines (a missing `.env` starts from `.env.example`), and S3 bucket creation with AWS Signature V4 (hand-written HMAC on sha2; checked against RFC 4231 vectors and AWS's documented "GET Bucket Lifecycle" signature).
- **Commands**: `project_service_offers`, `template_service_offers`, `bind_project_service` (start the service, bucket, PHP extensions through the same path as the doctor, `.env`, `composer require`/npm add in the project's task log).
- **New Project**: a Services section after the database, one choice per role ("None" by default); picked services join "Installs first" and are connected after the project is made; a failure to connect leaves the project and says so.
- **Project Overview** (Database & Environment): the project's services with Connect (installs the service first when missing) and Connected; services named in its `.env` are highlighted. A cloned project lands on its Overview, so this is where clones get it.

## Next

- Disconnect (undo the lines; LampRabit doesn't record bindings in `lamprabit.toml` yet).
- Adapters for Django/Flask/FastAPI (settings files, not `.env`), Spring Boot (`application-local.properties`), WordPress (wp-config constants), and a Laravel RabbitMQ adapter (needs a package).
- Per-project isolation beyond buckets: Redis key prefix or DB index, Meilisearch index prefix, RabbitMQ vhost (see the backlog's table).
- Try in the app: New Project (Laravel + Redis + RustFS) and Connect on a cloned project.
