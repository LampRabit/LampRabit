# Install LampRabit from a terminal

Asked by the user on 2026-11-28: "we need to ship the LampRabit to ship via terminal … we can ship hosted install files for different terminal apps like powershell, command prompt, bash and other OSes windows." State: **not started; decisions taken 2026-11-28. On hold: the user said "Don't start it yet" (2026-11-28).**

## The user's choices (2026-11-28)

1. **Hosting:** "better to host it over github files or cloudflare something reliable … ship the things over github or cloudflare where ever it's seems better." Chosen: **GitHub releases hold everything** (scripts and app files, already where the binaries and `latest.json` are; `releases/latest/download/<file>` always resolves to the newest published release). **The Cloudflare website (the existing Worker) only gives the short URLs**: `/install.ps1` and `/install.sh` answer with a 302 to `https://github.com/LampRabit/LampRabit/releases/latest/download/install.ps1` (or `.sh`). Binaries stay off Cloudflare (Workers/Pages size limits, and a second copy to keep in sync). The GitHub URL is documented too, as the fallback if the website is down.
2. **Windows: the per-user setup** (NSIS `_x64-setup.exe`, `/S`, no admin), not the MSI.
3. **Linux: the `.deb` by default** (`sudo apt install ./LampRabit_<v>_amd64.deb`). Distros without apt/dpkg (Fedora, Arch…) get the AppImage in `~/.local/bin`, which `--appimage` also picks on Debian/Ubuntu.
4. **Order: Windows first, then macOS, then Linux** (scripts, and later the package managers: winget → Homebrew cask → apt).
5. **Short URLs on the website's current `workers.dev` address** (the user, 2026-11-28: "Use the cloudflare worker.dev domain we are currently using"), the one README links to; a custom domain can replace it later without changing the scripts.

## The idea

One command installs (or updates) LampRabit, copied from the website or README:

| Terminal | Command (`<site>` is the website's domain; the GitHub fallback is `github.com/LampRabit/LampRabit/releases/latest/download/`) |
|---|---|
| PowerShell (Windows) | `irm https://<site>/install.ps1 \| iex` |
| Command Prompt (Windows) | `powershell -NoProfile -ExecutionPolicy Bypass -Command "irm https://<site>/install.ps1 \| iex"` |
| bash / zsh / sh (Linux, macOS) | `curl -fsSL https://<site>/install.sh \| sh` |
| fish, Git Bash, WSL | the `install.sh` line (Git Bash on Windows hands over to `install.ps1`) |

Later, the same releases through package managers: `winget install LampRabit.LampRabit`, Scoop bucket, Homebrew cask (`brew install --cask lamprabit`), maybe an apt repository for the `.deb`.

## What exists today (checked 2026-11-28)

- `release.yml` publishes to a draft GitHub release: `_x64-setup.exe` (NSIS), `_x64_en-US.msi`, `_amd64.AppImage`, `_amd64.deb`, `_aarch64.dmg`, `_x64.dmg`, `.app.tar.gz` (updater), each with a Tauri updater `.sig`, plus `latest.json` (version and download URL per platform).
- `latest.json` already says which file is current for each platform: the scripts can read it instead of hard-coding versions.
- `docs/website/installation.md` documents installing by hand.
- The app's `lamprabit` CLI goes on PATH through Settings → Terminal; the installer can turn that on.

## Plan

1. **`install.ps1`** (Windows x64; arm64 says it isn't built yet): read `latest.json` → download the NSIS setup to `%TEMP%` → check its SHA-256 → run it silently (`/S`, per-user, no admin) → print where it went and how to start it. Options: `-Version x.y.z`, `-NoLaunch`.
2. **`install.sh`**: detect OS/arch (`uname`), then
   - Linux: the `.deb` with `sudo apt install ./…` (apt pulls in WebKitGTK); without apt, or with `--appimage`, the AppImage into `~/.local/bin/lamprabit` + a `.desktop` file and icon (no root), warning about the WebKitGTK/FUSE libraries it needs.
   - macOS: the right `.dmg` (Apple silicon or Intel) → mount → copy `LampRabit.app` to `/Applications` (or `~/Applications` without rights) → unmount.
   - Plain POSIX `sh` (dash on Ubuntu), `curl` or `wget`, `set -eu`, every path quoted.
3. **Checksums**: `release.yml` adds a `SHA256SUMS` asset; both scripts refuse a file that doesn't match (the `.sig` files are minisign signatures for the updater; checking them in a script would need minisign).
4. **Hosting** (decided above): both scripts committed in the repository (`scripts/install/`) and attached to every release by `release.yml`; the Worker redirects the two short paths to `releases/latest/download/`. Note: `latest` is the newest *published* release, so a draft never reaches users.
5. **Uninstall/update**: running the line again updates; `--uninstall` points to the app's own uninstaller (decisions: [app-and-platform.md](../../context/decisions/app-and-platform.md), uninstall).
6. **Tests**: CI job on windows-latest, ubuntu-24.04, macos-latest that runs each script against the draft release and checks the app binary exists afterwards.
7. **Docs**: `docs/website/installation.md` and README get the one-liners at the top; `docs/since-0.7.md` (or whichever `since-*.md` is current) lists it.

## Things to know

- Files fetched by `irm`/`curl` carry no "downloaded from the internet" mark, so Windows SmartScreen and macOS Gatekeeper's quarantine prompt don't appear, which matters while the app isn't code-signed ([usability-2026-11-24.md](usability-2026-11-24.md), signing). The page must still say plainly what the script does, and link to its source.
- `irm | iex` and `curl | sh` run code from the network: keep the scripts short and readable, served over HTTPS only, from LampRabit's own domain or GitHub.
- Package managers (winget, Homebrew cask) need a stable download URL and SHA-256 per release, the same `SHA256SUMS`; winget submissions can be automated with `wingetcreate` in `release.yml`.

## Build order

1. `install.ps1` + `SHA256SUMS` in `release.yml` + the Worker's `/install.ps1` redirect + CI on windows-latest + installation docs.
2. `install.sh` for macOS (both `.dmg`s) + CI on macos-latest.
3. `install.sh` for Linux (`.deb`, AppImage fallback) + CI on ubuntu-24.04.
4. winget (`wingetcreate` in `release.yml`), then a Homebrew cask, then an apt repository.

