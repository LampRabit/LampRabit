# 2026-12-16: installed app's error, "install a web server first", multi-domain projects moved from WSL

## What the user asked

1. "I've installed the lamprabit, but It is showing an error, can you analyze that and let me know what wrong there"
2. "without any proxy server like Apache or nginx, phpmyadmin, mailpit or any other service doesn't work. So If none of them installed, Ask user to install and without that show something on the open buttons which can tell strongly install the any of the apache, nginx or caddy."
3. A friend's Laravel project needs several domains (admin.project.com, staff.project.com…). He moved it from WSL to Windows and tried LampRabit: Redis and PostgreSQL worked, but "there was a lot of troubleshooting with the php.ini" and the multi-domain setup didn't work well. "can you try analysing if possible to fix that."
4. "don't keep it only for laravel, make sure if this problem can exists into any other framework or language / runtime, fix for that too."
5. "few of the apps doesn't actually have the config files or they are user installed, so at that time managing them from here LampRabit doesn't allow them. Instead don't show the options which isn't available to do. Like currently Ollama is system installed and LampRabit doesn't allowed to edit it's config, so either provide option to update that else, remove that option from the ollama service's context menu"
6. "Make sure this is dynamic context menu and not only for ollama"
7. "ngrok is currently hardcorded and I verify that the ngrok's stable build provide the checksum to verify the signature. can you make it similar embeded to the service.yaml file ? If any challenge or technical difficulties let me know"
8. "Any other service left hardcoded yet ?" (answered with a list: Predis, web-tool lists, RustFS/MinIO storage, Ollama/Python shims, Node/NVM)
9. "1. Add the phpRedisAdmin's install step into the it's corresponding service file. 2. Add the web tools into the services file too. Also keep recommended services and other install requirements into the service file too. 3. Yes, add the RustFs and MinIO's required things into the service folder. 4. Do for the ollama and python too to keep things in shims. 5. Can we do something like, download the nvm or detect the system installed keep a service file which tells that also keep the version installation as command based by keeping a type in the source key and everytime someone ask to change the version or install it . it uses the nvm's command to install it through or something similar idea for this one."

10. (2026-12-17) "Remove Garnet install. Add conda or any other dependency check before moving lamprabit folder."

## Findings (1)

The installed 0.7.0's log (`<root>/logs/lampRabit.log`) showed the Laravel template failing on 2026-12-10: Composer 2.11 refused every `laravel/framework` 13.x because of the advisories published 2026-12-02 and 2026-12-09 (`policy.advisories.block`). Not a LampRabit bug; Laravel 13.47/13.48 aren't affected and a dry run with LampRabit's own Composer resolved 13.48.0 on 2026-12-16. Also seen: every service stopped at once at 00:59 on 2026-12-11 (Windows shutdown exit codes), harmless Apache proxy timeouts for karotx.test. Recorded in `instructions/pitfalls.md`. Offered (not done): a clearer New Project message when Composer blocks for advisories.

## Built (2)

- `src/lib/webServer.ts`: `needsWebServer` (a .test domain or `localhost/<tool>/`), `hasWebServer`, `directUrl` (a tool's own port), `useNoWebServer`; unit tests in `webServer.test.ts`.
- `lib/open.ts`: `openUrl` opens the dialog instead of the browser when the URL needs a web server and none is installed; this covers every Open in the app.
- `components/WebServerDialog.tsx` (store `webServerAsk`): Apache (recommended), Nginx, Caddy; installs the newest release, makes it the active version and the only enabled server, then opens the page. "Open on localhost:PORT instead" for tools with their own port.
- Warnings: Home quick shortcuts, service rows' Open, the Services page Open, Home's project list, the Sites "Open site" button (clickable, "Install a web server to open"), and a Needs attention item.
- Screenshot views `no-web-server`, `no-web-server-dialog(-dark)`, `no-web-server-sites` (harness `?noServer=1&askServer=1`).

Decision recorded in `context/decisions/web-servers.md`; user-facing line in `docs/since-0.7.md`.

## Findings and work (3, 4)

No logs from the friend; analysed the code and reproduced what could be:

- **php.ini**: regenerated on every start, and the palette/CLI/MCP pointed people at it, so hand edits vanished. Now `etc/php/php.custom.ini` (kept, appended last, also for FrankenPHP); the generated file says so; listed first in `all_config_files` (the `php.ini` label is unchanged: the smoke test keys on it).
- **cURL on Windows** (reproduced with PHP 8.5.13): no CA bundle, so `Http::`/Guzzle failed with error 60 while streams worked. `curl.cainfo` → `etc/php/cacert.pem` (Windows roots via `rustls-native-certs` + LampRabit's CA); verified a bundle exported from the store fixes it.
- **Multi-domain**: extra domains must be subdomains of `<folder>.test` (decision kept), the hosts file has no wildcards, and nothing told a moved project why its domains didn't work. Doctor now: cookie/session domain keys, `.env` own-address keys on the old domain (one-click swap), Laravel/Symfony route domains not served (one-click add), `{tenant}` wildcards, Laravel config cache from elsewhere.
- **Other languages (4)**: same `.env` checks for every framework; `node_modules`/`.venv` built on Linux (one-click reinstall); non-PHP apps get `127.0.0.1` as Host, so a project setting "Pass the domain to the app" (Domains tab) plus a doctor nudge.
- Tests: 7 new Rust tests (doctor helpers, `.env` swap, route-list parsing for both frameworks, other-system deps, keep-host, php.ini). Screenshot views `doctor-moved`, `domains`, `domains-node(-dark)`; harness `?moved=1`, `?project=`.

Not done, worth asking: projects living in the WSL filesystem (`\\wsl$`) can't be served (backlog "projects anywhere"); Python processes don't get the Windows CA bundle (see the runtimes decision).

## Built (5, 6)


`external.config`/`external.log` in manifests (Ollama's set); `ServiceInfo.files` (`services::menu_files`: every `config_files` entry or the one `config`, file or folder, then the log) plus `systemInstall`; the Home service menu and the palette are built from that list only (labels by `lib/serviceFiles.ts`), the Mailpit and "Ollama app" special cases are gone, and the start-up check for an outside copy already serving works for any manifest with `external`; "View logs" goes for a copy LampRabit didn't start; the Services page's Config files card lists only the outside copy's folder. Tests `a_copy_installed_elsewhere_offers_only_its_own_files` (ran the system-install branch on this machine), `every_service_menu_comes_from_its_manifest`, `serviceFiles.test.ts`. Decision in `runtimes-and-downloads.md`.

## Built (7)

`services/ngrok.yaml` (kind `cli`, `page` source with `text: true` over the release archive, SHA-256 per file); `ngrok_releases`, the catalog's ngrok fallback and the `marker` special case removed from Rust; ngrok in the update check and in `smoke.yml`. Test `ngrok_versions_and_sha256_from_its_archive`; `live_manifest_catalogs` gives `ngrok 3.39.15 [sha256]`; a throwaway live test downloaded, checked, extracted and ran `ngrok version 3.39.15` (then removed). Decision reversal recorded in `services-manifests.md`, phase 27 plan, status, download sources, pitfalls.

## Built (9)

Format additions (all in `docs/services.md`): `install.fetch` (download, optional SHA-256 or `none` for own manifests, unpack into the install) and `install.write`; `elevated: true` on a set-up step (Windows, UAC); `{{json:<file>:<key>}}`, `|version`, `{{external}}`; `commands` allowed on services, with `projects: true` (version files) and `if: installed.<id>`/`{{external}}` cases; `opens:` and `recommended:`; `kind: manager` and `source.manager` (own manifests only; `manifest::MANAGED`, `manifest::managed()`, not in the catalog's runtimes).

1. `phpredisadmin.yaml` fetches Predis at the version its `composer.json` pins (v2.4.1 for 1.29.0) and writes the autoloader; `runtimes::add_predis` is gone. Test `predis_comes_at_the_version_phpredisadmin_asks_for`; the archive's layout checked live.
2. Web tools: `sites::tools()` serves every installed `kind: tool`; `dependents`, `is_tool`, Remove use the manifest kind; database clients come from `opens:` (`DB_CLIENTS` in `lib/tools.ts` replaced by `api.ts`'s `dbClients`, filled by `applyCatalog`), `start_behind` too; Home's shortcuts list every web tool with `opens` (phpPgAdmin appears there now). The setup guide's stacks come from `recommended:` (`Catalog.recommended`); titles and icons stay in `FirstRunDialog.tsx`. Catalog group lists by hand stay: they only set the order.
3. RustFS/MinIO: `data: storage` drives the settings fingerprint and the Services page's storage folder (`RuntimeInfo.storage`).
4. `ollama.yaml` and `python.yaml` declare their commands; `shims.rs` has one generic loop for every manifest's `commands` (the Ollama and Python code is gone).
5. `services/nvm.yaml` (`kind: manager`: nvm-windows installer from GitHub with its digest, elevated; nvm-sh's install.sh, no checksum published; `external` finds an installed NVM; its `nvm` command) and `services/node.yaml` (`source.manager`: nodejs.org list, NVM's install/uninstall/use/list/current/version arguments). `node.rs` reads both; it keeps reading NVM's own files (version folders, settings.txt, symlink, default alias). Test `node_yaml_says_which_nvm_commands_to_run`.

Not done: `install_nvm` wasn't run live this session (it needs a machine without NVM; the smoke test's "install NVM" step covers it); the catalog's group order lists.

## Built (10)

Garnet's start-up clean-up (`remove_garnet`, its warning, `GarnetServer` in `reap_orphans`) removed. Move check: new manifest key `moving: { warn, no_spaces }` (conda's file has both); `relocate::check` reads every installed manifest's, so conda's hardcoded warning is gone and a target with a space is refused while conda is installed; Windows project venvs warn. Checked what else records its location: Rust (env vars), n8n (relative npm shims), pgAdmin (`repair_venvs`) move fine. Test extended in `targets_inside_or_around_the_folder_are_refused`.

## State

tsc, `npm test` (121), `npm run build`, `cargo test --lib` (197 + new) pass; screenshots checked in both themes. Uncommitted. After 9: `cargo test --lib` (204), clippy (only older warnings), tsc, `npm test` (125), `npm run build` pass. Next: the user tries both in the app (Node install/switch, phpRedisAdmin install, Ollama's command); ideally the friend runs the doctor on his project.
