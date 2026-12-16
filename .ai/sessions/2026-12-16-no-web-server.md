# 2026-12-16: installed app's error, "install a web server first"

## What the user asked

1. "I've installed the lamprabit, but It is showing an error, can you analyze that and let me know what wrong there"
2. "without any proxy server like Apache or nginx, phpmyadmin, mailpit or any other service doesn't work. So If none of them installed, Ask user to install and without that show something on the open buttons which can tell strongly install the any of the apache, nginx or caddy."

## Findings (1)

The installed 0.7.0's log (`<root>/logs/lampRabit.log`) showed the Laravel template failing on 2026-12-10: Composer 2.11 refused every `laravel/framework` 13.x because of the advisories published 2026-12-02 and 2026-12-09 (`policy.advisories.block`). Not a LampRabit bug; Laravel 13.47/13.48 aren't affected and a dry run with LampRabit's own Composer resolved 13.48.0 on 2026-12-16. Also seen: every service stopped at once at 00:59 on 2026-12-11 (Windows shutdown exit codes), harmless Apache proxy timeouts for karotx.test. Recorded in `instructions/pitfalls.md`. Offered (not done): a clearer New Project message when Composer blocks for advisories.

## Built (2)

- `src/lib/webServer.ts`: `needsWebServer` (a .test domain or `localhost/<tool>/`), `hasWebServer`, `directUrl` (a tool's own port), `useNoWebServer`; unit tests in `webServer.test.ts`.
- `lib/open.ts`: `openUrl` opens the dialog instead of the browser when the URL needs a web server and none is installed; this covers every Open in the app.
- `components/WebServerDialog.tsx` (store `webServerAsk`): Apache (recommended), Nginx, Caddy; installs the newest release, makes it the active version and the only enabled server, then opens the page. "Open on localhost:PORT instead" for tools with their own port.
- Warnings: Home quick shortcuts, service rows' Open, the Services page Open, Home's project list, the Sites "Open site" button (clickable, "Install a web server to open"), and a Needs attention item.
- Screenshot views `no-web-server`, `no-web-server-dialog(-dark)`, `no-web-server-sites` (harness `?noServer=1&askServer=1`).

Decision recorded in `context/decisions/web-servers.md`; user-facing line in `docs/since-0.7.md`.

## State

tsc, `npm test` (121) and `npm run build` pass; screenshots checked in both themes. Uncommitted. Next: the user tries it in the app (install with no web server, click an Open).
