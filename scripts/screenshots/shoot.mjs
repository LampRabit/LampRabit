// Captures every main view of the app with a fake backend (harness.tsx) in headless Edge
// or Chrome, into scripts/screenshots/out/. Start `npx vite --port 1430` first, or pass
// --serve to have this script start it. Usage: node scripts/screenshots/shoot.mjs [nameÃ¢â‚¬Â¦]
import { spawn, execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const out = join(here, "out");
mkdirSync(out, { recursive: true });

const browsers = [
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
];
const browser = browsers.find(existsSync);
if (!browser) throw new Error("No Edge or Chrome found for screenshots.");

const views = {
  home: "page=overview",
  "home-dark": "page=overview&theme=dark",
  "home-issues": "page=overview&issues=1",
  "home-tiles": "page=overview&layout=tiles&profiles=1",
  "home-compact": "page=overview&layout=compact&profiles=1&theme=dark",
  "home-compact-light": "page=overview&layout=compact&profiles=1",
  // A profile picked: the services outside it fade.
  "home-profile": "page=overview&layout=compact&profiles=1&active=API",
  "home-list": "page=overview&profiles=1",
  palette: "page=overview&palette=1",
  "no-web-server": "page=overview&noServer=1",
  "no-web-server-dialog": "page=overview&noServer=1&askServer=1",
  "no-web-server-dialog-dark": "page=overview&noServer=1&askServer=1&theme=dark",
  "no-web-server-sites": "page=sites&noServer=1",
  "palette-dark": "page=overview&palette=1&theme=dark",
  sites: "page=sites",
  "sites-services": "page=sites&height=1700",
  "git-changes": "page=sites&tab=git&file=README.md",
  "git-changes-dark": "page=sites&tab=git&file=README.md&theme=dark",
  "git-clean-ahead": "page=sites&tab=git&clean=1&ahead=2",
  "git-no-remote": "page=sites&tab=git&clean=1&noRemote=1",
  "git-history": "page=sites&tab=git&gitView=history",
  "git-history-file": "page=sites&tab=git&gitView=history&file=.editorconfig",
  "git-branches": "page=sites&tab=git&gitView=branches",
  "git-remotes": "page=sites&tab=git&gitView=remotes",
  "git-tags": "page=sites&tab=git&gitView=tags",
  "git-stashes": "page=sites&tab=git&gitView=stashes",
  "services-postgres": "page=services&service=postgres&pg=1&height=2200",
  services: "page=services",
  "services-database": "page=services&service=mariadb",
  "services-client": "page=services&service=phpmyadmin",
  logs: "page=logs",
  "logs-filters": "page=logs&filters=1",
  "logs-dark": "page=logs&theme=dark",
  settings: "page=settings",
  assistants: "page=settings&settings=assistants&mcpOn=1",
  "doctor-issues": "page=sites",
  "doctor-healthy": "page=sites&healthy=1",
  "doctor-moved": "page=sites&moved=1",
  domains: "page=sites&tab=domains",
  "domains-dark": "page=sites&tab=domains&theme=dark",
  "domains-node": "page=sites&project=LampVites&tab=domains",
  "domains-node-dark": "page=sites&project=LampVites&tab=domains&theme=dark",
  "first-run": "page=overview&firstRun=1",
  "setup-guide": "page=overview&guide=guide",
  "setup-guide-dark": "page=overview&guide=guide&theme=dark",
  "import-projects": "page=overview&guide=import",
  "new-project": "page=overview&newProject=laravel",
  "new-project-dark": "page=overview&newProject=laravel&theme=dark",
  "new-project-go": "page=overview&newProject=laravel-go",
  "new-project-node": "page=overview&newProject=sveltekit&width=1100&height=760",
  "template-editor": "page=overview&templateEditor=1",
  "template-editor-dark": "page=overview&templateEditor=1&theme=dark",
  "titlebar-macos": "page=overview&os=macos",
  "titlebar-macos-narrow": "page=sites&os=macos&width=900",
  "titlebar-linux": "page=sites&os=linux&width=900",
  "narrow-sites": "page=sites&tab=git&width=900",
  dependencies: "page=sites&tab=dependencies",
  "dependencies-dark": "page=sites&tab=dependencies&theme=dark",
};

let server;
if (process.argv.includes("--serve")) {
  server = spawn(process.platform === "win32" ? "npx.cmd" : "npx", ["vite", "--port", "1430", "--strictPort"], { stdio: "ignore", shell: process.platform === "win32" });
  await new Promise((r) => setTimeout(r, 4000));
}

// A throwaway profile: without one, a browser that's already open takes the job and the
// headless run writes no file.
const profile = mkdtempSync(join(tmpdir(), "lamprabit-shots-"));
const only = process.argv.slice(2).filter((a) => !a.startsWith("--"));
for (const [name, query] of Object.entries(views)) {
  if (only.length && !only.includes(name)) continue;
  const width = /width=(\d+)/.exec(query)?.[1] ?? "1440";
  const file = join(out, `${name}.png`);
  execFileSync(browser, ["--headless=new", "--disable-gpu", "--hide-scrollbars", `--window-size=${width},${new URLSearchParams(query).get("height") ?? 900}`, `--user-data-dir=${profile}`, "--virtual-time-budget=6000", `--screenshot=${file}`, `http://localhost:1430/scripts/screenshots/index.html?${query}`], { stdio: "ignore" });
  console.log(file);
}
server?.kill();
rmSync(profile, { recursive: true, force: true });
