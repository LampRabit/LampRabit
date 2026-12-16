import { lazy, Suspense, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { PageActiveContext } from "./lib/pageActive";
import PageBoundary from "./components/PageBoundary";
import clsx from "clsx";
import { openPath } from "@tauri-apps/plugin-opener";
import { listen } from "@tauri-apps/api/event";
import { useQueryClient } from "@tanstack/react-query";
import {
  api,
  runtimeLabels,
  serviceLabels,
  type InstallProgress,
  type RawLogLine,
  type Crash,
  type StatusEvent,
} from "./lib/api";
import { useAppStore, notifyError } from "./lib/store";
import { useAppUpdate } from "./lib/updates";
import Overview from "./pages/Overview";
import Notices from "./components/Notices";
import BottomNav, { navLayout } from "./components/BottomNav";
import { PageHeader, PageToolbarProvider } from "./components/PageToolbar";
import Titlebar from "./components/Titlebar";
import Diagnostics from "./components/Diagnostics";
import FirstRunDialog from "./components/FirstRunDialog";
import ShortcutsDialog from "./components/ShortcutsDialog";
import CommandPalette from "./components/CommandPalette";
import WebServerDialog from "./components/WebServerDialog";
import { useHotkeys } from "./lib/shortcuts";
import { useStack } from "./lib/stack";
import type { PageId } from "./lib/store";

function useBackendEvents() {
  const queryClient = useQueryClient();
  const { pushLog, loadHistory, notify, setInstall, record } = useAppStore.getState();

  useEffect(() => {
    const unlisten = [
      listen<StatusEvent>("service-status", ({ payload }) => {
        queryClient.invalidateQueries({ queryKey: ["services"] });
        const label = serviceLabels[payload.kind];
        if (payload.state === "running") record(`${label} started`, label, "ok");
        if (payload.state === "stopped") record(`${label} stopped`, label, "muted");
        if (payload.state === "error") record(payload.message ?? `${label} failed to start`, label, "error");
        if (payload.message) notify("error", payload.message);
      }),
      listen("service-health", () => queryClient.invalidateQueries({ queryKey: ["services"] })),
      listen("tunnels-changed", () => queryClient.invalidateQueries({ queryKey: ["tunnels"] })),
      // A project's process or dev server crashed: say so with its last lines, wherever you are.
      listen<Crash>("process-crashed", ({ payload }) => {
        const [project, process] = payload.name.split("/");
        const who = process ? `${process} (${project})` : `${project}'s dev server`;
        const code = payload.exitCode != null ? ` with exit code ${payload.exitCode}` : "";
        const next = payload.gaveUp ? ". It crashed 3 times in a few minutes, so it's left stopped." : payload.restarting ? ", restarting it." : ".";
        notify("error", `${who} crashed${code}${next}`, payload.lines);
        record(`${who} crashed`, project, "error");
      }),
      // A project's dev server came up or went away: its domain moved.
      listen<string[]>("routes-changed", ({ payload }) => {
        queryClient.invalidateQueries({ queryKey: ["sites"] });
        for (const note of payload) notify("info", note);
      }),
      // Sent in batches every 50 ms (logs.rs).
      listen<RawLogLine[]>("log-lines", ({ payload }) => payload.forEach(pushLog)),
      listen<InstallProgress>("install-progress", ({ payload }) => {
        setInstall(payload);
        if (payload.stage === "done" || payload.stage === "error") {
          queryClient.invalidateQueries({ queryKey: ["installed"] });
          // Installing Git (MinGit) makes the Git tab usable without a restart.
          if (payload.runtime === "git") queryClient.invalidateQueries({ queryKey: ["git-version"] });
          queryClient.invalidateQueries({ queryKey: ["services"] });
        }
        if (payload.stage === "done") {
          record(`${runtimeLabels[payload.runtime]} ${payload.version} installed`, "Services", "info");
        }
      }),
    ];
    // Subscribe first, then backfill, so no line falls in between.
    Promise.all(unlisten).then(() => api.logHistory().then(loadHistory)).catch(() => {});
    return () => unlisten.forEach((p) => p.then((off) => off()));
  }, [queryClient, pushLog, loadHistory, notify, setInstall, record]);
}

function useStartupUpdateCheck() {
  useEffect(() => {
    api
      .takeStartupWarnings()
      .then((warnings) => warnings.forEach((w) => useAppStore.getState().notify("error", w)))
      .catch(() => {});
    api
      .getSettings()
      .then((s) => {
        if (s.checkUpdates) useAppUpdate.getState().checkNow();
      })
      .catch(() => {});
  }, []);
}

const pageKeys: PageId[] = ["overview", "sites", "services", "logs", "settings"];

/** Shortcuts that work on every page (see lib/shortcuts.ts for the full list). */
function useGlobalShortcuts() {
  const { navigate, setShortcutsOpen, setNewProjectOpen } = useAppStore.getState();
  const stack = useStack();
  useHotkeys({
    "?": () => setShortcutsOpen(true),
    ...Object.fromEntries(pageKeys.map((p, i) => [String(i + 1), () => navigate(p)])),
    "shift+s": () => stack.startStack(),
    "shift+x": () => stack.stopAll(),
    "shift+r": () => stack.running.length > 0 && stack.restartRunning(),
    n: () => setNewProjectOpen(true),
    t: () => api.openTerminal(null).catch(notifyError),
    w: () =>
      api
        .envPaths()
        .then((p) => openPath(p.www))
        .catch(notifyError),
  });
  // Ctrl/Cmd+K opens the command palette from anywhere, also while typing in a field.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === "k") {
        e.preventDefault();
        const s = useAppStore.getState();
        s.setPaletteOpen(!s.paletteOpen);
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);
}

// Home loads with the app; the other pages and the big dialogs are separate chunks, loaded
// in the background once Home is on screen (preload), so opening them doesn't wait.
const loadSites = () => import("./pages/Sites");
const loadServices = () => import("./pages/Services");
const loadLogs = () => import("./pages/Logs");
const loadSettings = () => import("./pages/Settings");
const loadNewProject = () => import("./components/NewProject");
const loadTemplateEditor = () => import("./components/TemplateEditor");
const Sites = lazy(loadSites);
const Services = lazy(loadServices);
const Logs = lazy(loadLogs);
const Settings = lazy(loadSettings);
const NewProject = lazy(loadNewProject);
const TemplateEditor = lazy(loadTemplateEditor);

function usePreload() {
  useEffect(() => {
    const timer = setTimeout(() => {
      for (const load of [loadSites, loadServices, loadLogs, loadSettings, loadNewProject, loadTemplateEditor]) load().catch(() => {});
    }, 800);
    return () => clearTimeout(timer);
  }, []);
}

const pages: Record<PageId, ReactNode> = {
  overview: <Overview />,
  sites: <Sites />,
  services: <Services />,
  logs: <Logs />,
  settings: <Settings />,
};

export default function App() {
  const page = useAppStore((s) => s.page);
  const nav = navLayout(useAppStore((s) => s.navPosition));
  // Mounted only while open (each resets itself on opening).
  const newProjectOpen = useAppStore((s) => s.newProjectOpen);
  const templateEditorOpen = useAppStore((s) => !!s.templateEditor);
  const webServerAsk = useAppStore((s) => s.webServerAsk);
  usePreload();
  useGlobalShortcuts();
  useStartupUpdateCheck();
  const scroller = useRef<HTMLDivElement>(null);
  useBackendEvents();
  // Pages stay mounted once visited, hidden when another is shown, so switching tabs keeps
  // where you were: the selected service or project, open tabs, filters, unsaved edits.
  const [visited, setVisited] = useState<PageId[]>([page]);
  useEffect(() => setVisited((v) => (v.includes(page) ? v : [...v, page])), [page]);
  // Each page's scroll position, put back when it's shown again.
  const scrolls = useRef<Partial<Record<PageId, number>>>({});
  useLayoutEffect(() => {
    scroller.current?.scrollTo({ top: scrolls.current[page] ?? 0 });
  }, [page]);

  return (
    <PageToolbarProvider>
      <div className="flex h-full flex-col">
        <Titlebar />
        {/* The tab bar floats over the pages at its edge; the scroller pads that edge by the
            bar's size (--nav-*), so content scrolls under the bar and still ends in view. */}
        <div data-app-body className="relative flex min-h-0 flex-1 flex-col">
          <div
            ref={scroller}
            data-page-scroller
            onScroll={(e) => (scrolls.current[page] = e.currentTarget.scrollTop)}
            className={clsx("min-h-0 min-w-0 flex-1 overflow-x-hidden", page === "logs" ? "overflow-hidden" : "overflow-y-auto")}
            style={{ padding: "var(--nav-top, 0px) var(--nav-right, 0px) var(--nav-bottom, 0px) var(--nav-left, 0px)" }}
          >
            {visited.map((id) => (
              <main
                key={id}
                hidden={id !== page}
                className={clsx(
                  "motion-page mx-auto px-6 pb-10 sm:px-10",
                  id === "overview" ? "max-w-[90rem] pt-8" : id === "sites" ? "max-w-[90rem] pt-4" : id === "logs" ? "flex h-full min-h-0 max-w-7xl flex-col overflow-hidden pt-4 pb-3" : "max-w-7xl pt-4",
                )}
              >
                <PageActiveContext.Provider value={id === page}>
                  {id !== "overview" && <PageHeader page={id} />}
                  <PageBoundary>
                    <Suspense fallback={null}>{pages[id]}</Suspense>
                  </PageBoundary>
                </PageActiveContext.Provider>
              </main>
            ))}
          </div>
          <div className={nav.wrapper}>
            <BottomNav />
          </div>
        </div>
        <Notices />
        <Diagnostics />
        <Suspense fallback={null}>
          {newProjectOpen && <NewProject />}
          {templateEditorOpen && <TemplateEditor />}
        </Suspense>
        <FirstRunDialog />
        <ShortcutsDialog />
        <CommandPalette />
        {webServerAsk && <WebServerDialog url={webServerAsk.url} onClose={() => useAppStore.getState().askWebServer(null)} />}
      </div>
    </PageToolbarProvider>
  );
}
