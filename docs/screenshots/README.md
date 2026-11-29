# Product screenshots

These are the images embedded in the root README. They're captured from the real pages with a fake backend (`scripts/screenshots/`), so no real environment's project names, paths or credentials appear in them.

From the repository root, with Node.js dependencies installed and Edge or Chrome available:

```sh
npm run screenshots -- home-tiles home-dark palette sites services-database git-changes assistants
```

The harness writes PNGs to `scripts/screenshots/out/`. Copy them here under these names:

| View | File |
|---|---|
| `home-tiles` | `overview.png` |
| `home-dark` | `overview-dark.png` |
| `palette` | `command-palette.png` |
| `sites` | `sites.png` |
| `services-database` | `services.png` |
| `git-changes` | `git-workflow.png` |
| `assistants` | `ai-assistants.png` |

Look at each one before copying it. The fixtures are sample data, not a live user's services; never commit a screenshot that shows a personal path or a real token. Refresh the fixtures first when the catalog changed: `cargo test --lib write_ui_fixtures -- --ignored` in `src-tauri/`.

If `npm run screenshots` doesn't exit after writing the files, the Vite server it started is still running: stop it, or start `npx vite --port 1430 --strictPort` yourself and run `node scripts/screenshots/shoot.mjs <views>` without `--serve`. The first capture after the server starts can time out while Vite prepares the dependencies; run it again.

More views (first run, setup guide, project health, Git history/branches/tags/stashes, logs, dependencies, macOS and Linux title bars) are listed in `scripts/screenshots/shoot.mjs`; the query options are at the top of `scripts/screenshots/harness.tsx`.
