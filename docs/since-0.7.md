# What's new since 0.7.0

Everything added, changed and fixed on the way to the next release, written for the website and the release notes. 0.7.0 is the latest release (2026-11-29). Add a line here with every feature or fix; when the release ships, this becomes its CHANGELOG.md section and the file starts over.

## New

### Services for projects
- **Disconnect** a service from a project on its Overview: every line connecting wrote goes back to what it was, commented-out lines included. A value you changed since is kept, and the service, its bucket and the packages stay.
- **Django, Flask, FastAPI and Spring Boot** can connect Redis, Mailpit, S3 storage (RustFS, MinIO), Meilisearch and RabbitMQ. Their lines go in `.env`, which LampRabit now passes to the dev server and processes of Python and Java projects (they don't read `.env` themselves); Python packages (`redis`, `boto3`, `django-storages`, `meilisearch`) are added with the project's uv, Poetry or pip.
- **Code to copy, never written**: where a framework needs code in its own files (Django's `CACHES`, a Spring starter in `pom.xml`, Laravel's RabbitMQ connection in `config/queue.php`, WordPress's Redis constants in `wp-config.php`), the Overview shows it with a Copy button. LampRabit only edits `.env` files.
- **RabbitMQ gets a virtual host per project**, and Laravel connects to it (`vladimir-yuldashev/laravel-queue-rabbitmq`).
- **Projects stay apart on shared services**: Laravel's Redis and cache keys and Scout's indexes are prefixed with the project's name.

## Changed

- **PHP is defined by a service file** like every other runtime (only ngrok is left in code): its Services page says the Windows builds are SHA-256 checked, links to PHP's documentation, and search finds it by "laravel", "symfony", "wordpress" or "extensions". The versions offered are the same: 8.1 and newer.
- Service files can set the oldest version offered (`oldest`), pick a file by its key in a vendor's list, and use `*` in label maps ([docs/services.md](services.md)).

## Fixed
