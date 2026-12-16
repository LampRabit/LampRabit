import { useEffect, useState, type ReactNode } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ExternalLink, FilePlus2, FolderOpen, Hexagon, Search, X, Play, Puzzle, RefreshCw, RotateCw, Share2, Square, Trash2, TriangleAlert } from "lucide-react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import AddServiceDialog from "../components/AddServiceDialog";
import NgrokTokens from "../components/NgrokTokens";
import ConfigFiles from "../components/ConfigFiles";
import ExtensionsDialog from "../components/ExtensionsDialog";
import { openPath } from "@tauri-apps/plugin-opener";
import { openUrl } from "../lib/open";
import clsx from "clsx";
import {
  api,
  type InstalledRuntime,
  type Release,
  type Requirement,
  type Runtime,
  type ServiceFile,
} from "../lib/api";
import { infoFor, labelFor, meet, needsNote, serviceLink, unmet, useCatalog } from "../lib/catalog";
import RequirementsDialog from "../components/RequirementsDialog";
import { installKey, readPref, useAppStore, writePref, notifyError } from "../lib/store";
import { toolUrl } from "../lib/tools";
import { needsWebServer, NO_SERVER_HINT, useNoWebServer } from "../lib/webServer";
import { useRuntimeUpdates } from "../lib/updates";
import { runtimeTiles, tileFor } from "../components/runtimes";
import { Button, Card, IconTile } from "../components/ui";
import { usePageToolbar } from "../components/PageToolbar";
import NodeCard from "../components/NodeCard";
import ServiceSettings from "../components/ServiceSettings";
import RelatedPanel from "../components/RelatedPanel";
import DbClientPanel from "../components/DbClientPanel";
import NeedsRunning from "../components/NeedsRunning";
import BackupsPanel from "../components/BackupsPanel";
import PgExtensionsPanel from "../components/PgExtensionsPanel";
import { ActiveTile, AvailableList, InstalledTile, InstalledTiles, NoActiveTile, VersionsLayout } from "../components/versions";
import { TunnelsPanel } from "../components/Tunnels";

const versionKey = (v: string) => v.split(".").map(Number);
const newestFirst = (a: string, b: string) => {
  const [x, y] = [versionKey(a), versionKey(b)];
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    if ((x[i] ?? 0) !== (y[i] ?? 0)) return (y[i] ?? 0) - (x[i] ?? 0);
  }
  return 0;
};

/** A runtime id from the backend's catalog, or the two lists that aren't runtimes. */
type ServiceSelection = Runtime | "node" | "tunnels";

/**
 * What a PHP site needs, and the usual companions: what the list shows in Essentials, next to
 * anything already installed. The full catalog (forty-odd entries) hid the basic path from
 * new users.
 */
const ESSENTIALS: ServiceSelection[] = ["apache", "nginx", "php", "composer", "node", "git", "mariadb", "mysql", "mailpit", "redis", "karotx", "phpmyadmin"];

export default function Services() {
  const [selected, setSelected] = useState<ServiceSelection>("apache");
  const installed = useQuery({ queryKey: ["installed"], queryFn: api.installedRuntimes });
  const sites = useQuery({ queryKey: ["sites"], queryFn: api.listSites });
  const settings = useQuery({ queryKey: ["settings"], queryFn: api.getSettings });
  const ollamaElsewhere = useQuery({ queryKey: ["ollama-elsewhere"], queryFn: api.ollamaElsewhere, staleTime: 60_000 });
  const services = useQuery({ queryKey: ["services"], queryFn: api.listServices });
  const catalog = useCatalog();
  const find = (r: Runtime) => installed.data?.find((i) => i.runtime === r);
  const [scope, setScopeState] = useState<"essentials" | "all">(() => (readPref("services-scope") === "all" ? "all" : "essentials"));
  const setScope = (v: "essentials" | "all") => {
    setScopeState(v);
    writePref("services-scope", v);
  };
  const [filter, setFilter] = useState("");
  // Opened on one service from elsewhere (the command palette): show it, even outside Essentials.
  const serviceFocus = useAppStore((s) => s.serviceFocus);
  useEffect(() => {
    if (!serviceFocus) return;
    setSelected(serviceFocus as ServiceSelection);
    if (!ESSENTIALS.includes(serviceFocus as ServiceSelection)) setScope("all");
    setFilter("");
    useAppStore.getState().openService(null);
  }, [serviceFocus]);
  const allGroups = catalog.data?.groups ?? [];
  // Essentials keeps what's installed too, so nothing in use disappears from the list.
  const groups = allGroups
    .map((g) => ({
      ...g,
      items: (g.items as ServiceSelection[]).filter((item) => {
        const q = filter.trim().toLowerCase();
        if (q) return `${item} ${labelFor(catalog.data, item)} ${g.title} ${infoFor(catalog.data, item)?.keywords?.join(" ") ?? ""}`.toLowerCase().includes(q);
        return scope === "all" || ESSENTIALS.includes(item) || (item !== "node" && item !== "tunnels" && (find(item)?.versions.length ?? 0) > 0);
      }),
    }))
    .filter((g) => g.items.length > 0);
  const hiddenCount = allGroups.reduce((n, g) => n + g.items.length, 0) - groups.reduce((n, g) => n + g.items.length, 0);
  const defaultDb = settings.data?.defaultDatabase ?? "mariadb";
  const selectedGroup = allGroups.find((g) => g.items.includes(selected));
  const isRuntime = selected !== "node" && selected !== "tunnels";
  const runtime = isRuntime ? selected as Runtime : null;
  const backup = (["sqlite", "mariadb", "mysql", "postgres", "mongodb"] as const).find((e) => e === runtime);

  let openUrl: string | undefined;
  let note: string | undefined;
  if (runtime === "mariadb" || runtime === "mysql") {
    if (find(runtime)?.active && runtime === defaultDb) note = "Default database: new projects and the mysql command use it.";
  } else if (runtime === "redis" && find("redis")?.active && !settings.data?.addToPath) {
    note = "redis-cli works in LampRabit's terminal. Enable Add LampRabit's commands to PATH in Settings → Terminal to use it anywhere.";
  } else if (runtime === "mongodb" && find("mongodb")?.active && !find("mongosh")?.active) {
    note = "Install mongosh too: the MongoDB shell, which also lets LampRabit stop MongoDB cleanly.";
  }
  // The PHP tools are folders the web server serves; services link to their own page.
  if (runtime === "phpmyadmin" || runtime === "adminer" || runtime === "phpredisadmin" || runtime === "phppgadmin") {
    openUrl = toolUrl(runtime, sites.data, settings.data?.ports.services["mailpit.ui"]);
  } else if (runtime) {
    openUrl = serviceLink(infoFor(catalog.data, runtime), sites.data, settings.data)?.url;
  }


  const status = (item: ServiceSelection) => {
    if (item === "node") return "NVM managed";
    if (item === "tunnels") return "Public URLs";
    if (installed.isLoading) return "Checking…";
    const info = find(item);
    // This catalog entry installs LampRabit's portable MinGit. Project Git can still
    // use a system Git executable, so the generic status sounds more absolute than it is.
    if (item === "git" && !info?.active && !info?.versions.length) return "MinGit not installed";
    if (!info?.active) return info?.versions.length ? `${info.versions.length} installed` : "Not installed";
    // "In use" is the version chosen; for services, whether it's running comes after it.
    const svc = services.data?.find((s) => s.kind === item);
    const run = svc ? (svc.state === "running" ? " · running" : svc.state === "error" ? " · failed" : svc.state === "stopped" ? " · stopped" : ` · ${svc.state}`) : "";
    return `${info.active} in use${run}`;
  };
  const icon = (item: ServiceSelection) =>
    item === "node" ? <Hexagon size={16} strokeWidth={1.75} /> : item === "tunnels" ? <Share2 size={16} strokeWidth={1.75} /> : tileFor(item).icon(16);
  const iconClass = (item: ServiceSelection) =>
    tileFor(item).className;
  const itemLabel = (item: ServiceSelection) => (item === "tunnels" ? "Active tunnels" : labelFor(catalog.data, item));

  const queryClient = useQueryClient();
  const notify = useAppStore((s) => s.notify);
  const [adding, setAdding] = useState<{ path: string; file: ServiceFile } | null>(null);
  const chooseServiceFile = async () => {
    const path = await openDialog({ title: "Choose a service file", filters: [{ name: "Service file", extensions: ["yaml", "yml"] }] });
    if (typeof path !== "string") return;
    try {
      setAdding({ path, file: await api.inspectServiceFile(path) });
    } catch (e) {
      notifyError(e);
    }
  };
  const refreshServices = () => {
    for (const key of ["runtime-info", "installed", "services", "settings", "sites"]) queryClient.invalidateQueries({ queryKey: [key] });
  };
  const removeService = useMutation({
    mutationFn: (id: string) => api.removeLocalService(id),
    onSuccess: (_, id) => {
      notify("info", `${labelFor(catalog.data, id)} removed`);
      setSelected("apache");
      refreshServices();
    },
    onError: notifyError,
  });
  const [confirmRemoveService, setConfirmRemoveService] = useState<string | null>(null);

  usePageToolbar("services", {
    title: "Services",
    subtitle: "Versions, settings and tools for each service",
    actions: (
      <Button size="sm" variant="ghost" onClick={chooseServiceFile} title="Add a service from its service.yaml file">
        <FilePlus2 size={14} /> Add a service
      </Button>
    ),
  });

  return (
    <>
      <div className="grid items-start gap-6 lg:grid-cols-[16rem_minmax(0,1fr)]">
        {/* Sized to the space under the header (title bar, page header, room for the tab bar), so the list scrolls on its own and the page only when a service's details are taller. */}
        <nav aria-label="Services" className="scrollbar-thin hidden lg:block lg:sticky lg:top-4 lg:max-h-[calc(100dvh-12rem)] lg:overflow-y-auto lg:overscroll-contain lg:pr-2">
          <div className="mb-4 space-y-2">
            <label className="flex h-9 items-center gap-2 rounded-lg border border-line bg-surface px-2.5 focus-within:border-accent">
              <Search size={14} className="shrink-0 text-muted" aria-hidden />
              <input value={filter} onChange={(e) => setFilter(e.target.value)} placeholder="Find a service" aria-label="Find a service" className="w-full bg-transparent text-sm outline-none placeholder:text-muted" />
              {filter && (
                <button type="button" onClick={() => setFilter("")} aria-label="Clear" className="rounded p-0.5 text-muted hover:text-fg">
                  <X size={13} />
                </button>
              )}
            </label>
            <div className="grid grid-cols-2 gap-0.5 rounded-lg border border-line bg-bg p-1 text-xs font-medium" role="group" aria-label="Which services to list">
              {(["essentials", "all"] as const).map((v) => (
                <button
                  key={v}
                  type="button"
                  onClick={() => setScope(v)}
                  aria-pressed={scope === v}
                  className={clsx("rounded-md px-2 py-1", scope === v ? "bg-surface text-fg shadow-card" : "text-muted hover:text-fg")}
                  title={v === "essentials" ? "A web server, PHP, a database and the usual tools, plus everything installed" : "Every service LampRabit can install"}
                >
                  {v === "essentials" ? "Essentials" : "Everything"}
                </button>
              ))}
            </div>
            {scope === "essentials" && !filter && hiddenCount > 0 && (
              <p className="px-1 text-[11px] text-muted">
                Start with a web server, PHP and a database.{" "}
                <button type="button" onClick={() => setScope("all")} className="font-medium text-accent-text hover:underline">
                  {hiddenCount} more services
                </button>
              </p>
            )}
            {filter && groups.length === 0 && <p className="px-1 text-xs text-muted">No service matches "{filter}".</p>}
          </div>
          <div className="space-y-6">
            {groups.map((group) => (
              <section key={group.id} aria-labelledby={`service-group-${group.id}`}>
                <h2 id={`service-group-${group.id}`} className="px-3 pb-2 text-xs font-medium text-muted">{group.title}</h2>
                <ul className="space-y-0.5">
                  {(group.items as ServiceSelection[]).map((item) => (
                    <li key={item}>
                      <button
                        type="button"
                        onClick={() => setSelected(item)}
                        aria-current={selected === item ? "true" : undefined}
                        className={clsx(
                          "flex w-full items-center gap-2.5 rounded-r-lg border-l-2 px-2.5 py-2 text-left transition-colors",
                          selected === item ? "border-accent bg-surface-2 text-fg" : "border-transparent text-fg hover:bg-surface-2",
                        )}
                      >
                        <span className={clsx("flex size-7 shrink-0 items-center justify-center rounded-md", iconClass(item))}>{icon(item)}</span>
                        <span className="min-w-0 flex-1">
                          <span className="block truncate text-sm font-medium">{itemLabel(item)}</span>
                          <span className="block truncate text-[11px] text-muted">{status(item)}</span>
                        </span>
                      </button>
                    </li>
                  ))}
                </ul>
              </section>
            ))}
          </div>
        </nav>

        <section aria-label="Service details" className="min-w-0">
          <div className="mb-4 lg:hidden">
            <label className="block text-xs font-medium text-muted" htmlFor="service-picker">Service</label>
            <select id="service-picker" value={selected} onChange={(e) => setSelected(e.target.value as ServiceSelection)} className="mt-1 h-10 w-full rounded-lg border border-line bg-surface px-3 text-sm">
              {allGroups.map((group) => <optgroup key={group.id} label={group.title}>{(group.items as ServiceSelection[]).map((item) => <option key={item} value={item}>{itemLabel(item)}</option>)}</optgroup>)}
            </select>
          </div>
          <div className="mb-3">
            <p className="text-sm text-muted">{selectedGroup?.blurb}</p>
          </div>
          {runtime === "ollama" && ollamaElsewhere.data && !find("ollama")?.active ? (
            <SystemOllamaCard path={ollamaElsewhere.data} />
          ) : runtime ? (
            <RuntimeCard
              key={runtime}
              runtime={runtime}
              installed={find(runtime)}
              openUrl={openUrl}
              note={note}
              action={
                runtime === "compass" && find("compass")?.active ? (
                  <Button size="sm" variant="soft" onClick={() => api.openCompass().catch(notifyError)}>
                    <ExternalLink size={14} /> Open Compass
                  </Button>
                ) : undefined
              }
            />
          ) : selected === "node" ? <NodeCard /> : <TunnelsPanel />}
          {runtime && <NeedsRunning key={`needs-${runtime}`} runtime={runtime} installed={installed.data} />}
          {runtime && <RelatedPanel key={`related-${runtime}`} runtime={runtime} installed={installed.data} onSelect={setSelected} />}
          {runtime && <DbClientPanel key={`clients-${runtime}`} runtime={runtime} installed={installed.data} onSelect={setSelected} />}
          {runtime && <ServiceSettings key={`settings-${runtime}`} runtime={runtime} />}
          {runtime && services.data?.some((s) => s.kind === runtime) && <ConfigFiles key={`config-${runtime}`} kind={runtime} docs={infoFor(catalog.data, runtime)?.docs ?? null} />}
          {/* SQLite databases are project files: they can be backed up without the shell installed. */}
          {runtime === "postgres" && find("postgres")?.active && <PgExtensionsPanel />}
          {runtime === "ngrok" && <NgrokTokens key="ngrok-tokens" onServicesPage />}
          {backup && (backup === "sqlite" || find(backup)?.active) && <BackupsPanel key={`backups-${backup}`} engine={backup} />}
          {selected === "tunnels" && <p className="mt-3 text-xs text-muted">Share a project from Sites or use this panel to share any local port.</p>}
          {runtime && infoFor(catalog.data, runtime)?.local && (
            <Card className="mt-4 flex flex-wrap items-center justify-between gap-3 px-5 py-3">
              <p className="text-sm text-muted">You added this service from a file. Removing it keeps its data folder.</p>
              {confirmRemoveService === runtime ? (
                <span className="flex gap-2">
                  <Button size="sm" variant="danger" onClick={() => removeService.mutate(runtime, { onSettled: () => setConfirmRemoveService(null) })} disabled={removeService.isPending} autoFocus>
                    <Trash2 size={13} /> Remove service
                  </Button>
                  <Button size="sm" variant="ghost" onClick={() => setConfirmRemoveService(null)} disabled={removeService.isPending}>
                    Cancel
                  </Button>
                </span>
              ) : (
                <Button size="sm" variant="ghost" onClick={() => setConfirmRemoveService(runtime)}>
                  <Trash2 size={13} /> Remove service
                </Button>
              )}
            </Card>
          )}
        </section>
      </div>
      {adding && (
        <AddServiceDialog
          path={adding.path}
          file={adding.file}
          onClose={() => setAdding(null)}
          onAdded={(id) => {
            setAdding(null);
            notify("info", `${adding.file.review.name} ${adding.file.replaces ? "updated" : "added"}`);
            refreshServices();
            setSelected(id);
          }}
        />
      )}
    </>
  );
}
/**
 * One runtime: the version in use as a large tile, other installed versions next to it,
 * and the versions available to download as a list.
 */
function RuntimeCard({
  runtime,
  installed,
  openUrl: url,
  note,
  action,
}: {
  runtime: Runtime;
  installed?: InstalledRuntime;
  /** Shown as an Open button once the tool is installed. */
  openUrl?: string;
  /** A requirement or tip shown under the title. */
  note?: string;
  /** An extra button in the header. */
  action?: ReactNode;
}) {
  const queryClient = useQueryClient();
  const notify = useAppStore((s) => s.notify);
  const installs = useAppStore((s) => s.installs);
  const [extOpen, setExtOpen] = useState(false);
  // Asked for from the command palette.
  const extensionsFocus = useAppStore((s) => s.extensionsFocus);
  useEffect(() => {
    if (!extensionsFocus || runtime !== "php") return;
    setExtOpen(true);
    useAppStore.getState().openExtensions(false);
  }, [extensionsFocus, runtime]);
  const [confirmRemove, setConfirmRemove] = useState(false);
  const catalogInfo = useCatalog();
  const info = infoFor(catalogInfo.data, runtime);
  const label = labelFor(catalogInfo.data, runtime);
  const paths = useQuery({ queryKey: ["paths"], queryFn: api.envPaths });
  // What the version in use (or the newest download) needs, for the note under the title.
  const needs = useQuery({ queryKey: ["requirements", runtime], queryFn: () => api.runtimeRequirements(runtime), enabled: (info?.needs.length ?? 0) > 0 });
  const [asking, setAsking] = useState<{ release: Release; requirements: Requirement[] } | null>(null);
  const os = paths.data?.os;
  // The tool's page is at a .test address and no web server is installed: Open says so.
  const tld = useQuery({ queryKey: ["settings"], queryFn: api.getSettings }).data?.tld ?? "test";
  const noWeb = useNoWebServer() && !!url && needsWebServer(url, tld);
  const updates = useRuntimeUpdates().data?.filter((u) => u.runtime === runtime) ?? [];

  const catalog = useQuery({
    queryKey: ["catalog", runtime],
    queryFn: () => api.runtimeCatalog(runtime),
    staleTime: 10 * 60 * 1000,
  });

  // Catalogs are cached for a few hours; this asks for a fresh one.
  const recheck = useMutation({
    mutationFn: () => api.runtimeCatalog(runtime, true),
    onSuccess: (data) => queryClient.setQueryData(["catalog", runtime], data),
    onError: notifyError,
  });
  const refresh = () => {
    for (const key of ["installed", "services", "settings", "requirements"]) queryClient.invalidateQueries({ queryKey: [key] });
  };
  const install = useMutation({
    // Needs first (the versions that fit this release), then the release itself.
    mutationFn: async ({ release, requirements = [] }: { release: Release; requirements?: Requirement[] }) => {
      await meet(requirements);
      await api.installRuntime(release);
    },
    onSuccess: (_, { release, requirements = [] }) => {
      const extra = unmet(requirements).map((r) => r.label);
      notify("info", `${label} ${release.version} installed${extra.length ? `, with ${extra.join(" and ")}` : ""}`);
      setAsking(null);
      refresh();
      queryClient.invalidateQueries({ queryKey: ["runtime-updates"] });
    },
    onError: (e) => {
      // Whatever got installed before the failure is real; show it.
      refresh();
      notifyError(e);
    },
  });
  // Asks first when this version needs something that isn't in use yet.
  const checkAndInstall = useMutation({
    mutationFn: (release: Release) => (info?.needs.length ? api.runtimeRequirements(runtime, release.version) : Promise.resolve([])),
    onSuccess: (requirements, release) => {
      const missing = unmet(requirements);
      if (missing.length === 0) install.mutate({ release });
      else setAsking({ release, requirements: missing });
    },
    onError: notifyError,
  });
  const activate = useMutation({ mutationFn: (v: string) => api.setActiveVersion(runtime, v), onSuccess: refresh, onError: notifyError });
  const remove = useMutation({
    mutationFn: (v: string) => api.removeRuntime(runtime, v),
    onSuccess: refresh,
    onError: notifyError,
  });

  const services = useQuery({ queryKey: ["services"], queryFn: api.listServices });
  const service = services.data?.find((s) => s.kind === runtime);
  const startService = useMutation({
    mutationFn: () => api.startService(service!.kind),
    onSuccess: refresh,
    onError: notifyError,
  });
  const stopService = useMutation({
    mutationFn: () => api.stopService(service!.kind),
    onSuccess: refresh,
    onError: notifyError,
  });
  const restartService = useMutation({
    mutationFn: () => api.restartService(service!.kind),
    onSuccess: refresh,
    onError: notifyError,
  });
  const serviceBusy = startService.isPending || stopService.isPending || restartService.isPending;

  const have = [...(installed?.versions ?? [])].sort(newestFirst);
  const active = installed?.active ?? null;
  const others = have.filter((v) => v !== active);
  const available = (catalog.data ?? []).filter((r) => !have.includes(r.version)).sort((a, b) => newestFirst(a.version, b.version));
  const folder = (v: string) => (paths.data ? `${paths.data.root}${os === "windows" ? "\\" : "/"}bin${os === "windows" ? "\\" : "/"}${runtime}${os === "windows" ? "\\" : "/"}${v}` : null);
  const progressOf = (v: string) => installs[installKey(runtime, v)];
  const update = (v: string) => updates.find((u) => u.installed === v);
  const needsWarning = info?.unavailable ?? needsNote(needs.data);

  return (
    <Card className="overflow-hidden">
      <div className="flex flex-wrap items-center gap-4 border-b border-line px-5 py-4">
        <IconTile className={tileFor(runtime).className}>{tileFor(runtime).icon(22)}</IconTile>
        <div className="min-w-0 flex-1 basis-60">
          <h3 className="text-lg font-medium tracking-tight">{label}</h3>
          <p className="text-sm text-muted">
            {info ? `${info.blurb} · ${info.source}` : null}
          </p>
          {needsWarning && <p className={clsx("mt-1 text-xs font-medium", info?.unavailable ? "text-danger-text" : "text-warn")}>{needsWarning}</p>}
          {note && <p className="mt-1 text-xs font-medium text-accent-text">{note}</p>}
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {action}
          {service && service.installed && (
            service.state === "running" ? (
              <div className="flex items-center gap-1.5">
                <span className="mr-1.5 inline-flex items-center gap-1.5 text-xs font-medium text-fg">
                  <span className="size-1.5 rounded-full bg-ok" />
                  Running{service.port ? <span className="font-mono text-muted tabular-nums">:{service.port}</span> : null}
                </span>
                <Button size="sm" onClick={() => stopService.mutate()} disabled={serviceBusy} aria-label={`Stop ${label}`} title="Stop service">
                  <Square size={11} className="fill-current" /> Stop
                </Button>
                <Button size="sm" variant="ghost" onClick={() => restartService.mutate()} disabled={serviceBusy} aria-label={`Restart ${label}`} title="Restart service">
                  <RotateCw size={14} className={clsx(restartService.isPending && "animate-spin")} />
                </Button>
              </div>
            ) : (
              <div className="flex items-center gap-1.5">
                <span className="inline-flex items-center gap-1.5 rounded-full bg-surface-2 px-2.5 py-1 text-xs font-medium text-muted">
                  <span className="size-1.5 rounded-full bg-muted/60" />
                  Stopped
                </span>
                <Button size="sm" variant="primary" onClick={() => startService.mutate()} disabled={serviceBusy} aria-label={`Start ${label}`} title="Start service">
                  <Play size={12} /> Start
                </Button>
              </div>
            )
          )}
          {runtime === "php" && active && os === "windows" && (
            <Button size="sm" variant="soft" onClick={() => setExtOpen(true)}>
              <Puzzle size={14} /> Extensions
            </Button>
          )}
          {url && active && (
            <Button size="sm" variant="soft" onClick={() => openUrl(url).catch(notifyError)} title={noWeb ? NO_SERVER_HINT : undefined} className={clsx(noWeb && "border-warn/50 text-warn")}>
              {noWeb ? <TriangleAlert size={14} /> : <ExternalLink size={14} />} {noWeb ? "Open (needs a web server)" : "Open"}
            </Button>
          )}
          <Button size="sm" variant="ghost" onClick={() => recheck.mutate()} disabled={catalog.isFetching || recheck.isPending} aria-label={`Check for new ${label} versions`} title="Check for new versions">
            <RefreshCw size={14} className={clsx((catalog.isFetching || recheck.isPending) && "animate-spin")} />
          </Button>
        </div>
      </div>
      {runtime === "php" && <ExtensionsDialog open={extOpen} onClose={() => setExtOpen(false)} />}
      {asking && (
        <RequirementsDialog
          name={`${label} ${asking.release.version}`}
          requirements={asking.requirements}
          busy={install.isPending}
          onConfirm={() => install.mutate(asking)}
          onClose={() => setAsking(null)}
        />
      )}

      <VersionsLayout
        active={
          active ? (
            <ActiveTile
              version={active}
              state={service?.installed ? service.state : undefined}
              details={
                <>
                  {(catalog.data?.find((r) => r.version === active)?.label || have.length > 1) && (
                    <div className="flex flex-wrap gap-1.5">
                      {catalog.data?.find((r) => r.version === active)?.label && (
                        <span className="rounded-md bg-surface-2 px-1.5 py-0.5 font-mono text-fg">{catalog.data.find((r) => r.version === active)!.label}</span>
                      )}
                      {have.length > 1 && <span>{have.length} versions installed</span>}
                    </div>
                  )}
                  {update(active) && !progressOf(update(active)!.release.version) && (
                    <button
                      onClick={() => checkAndInstall.mutate(update(active)!.release)}
                      className="text-left font-medium text-accent-text hover:underline"
                      title="Installs alongside; switch to it when you're ready"
                    >
                      ↑ {update(active)!.release.version} available, install it
                    </button>
                  )}
                </>
              }
            >
              {folder(active) && (
                <Button size="sm" onClick={() => openPath(folder(active)!).catch(notifyError)}>
                  <FolderOpen size={13} /> Folder
                </Button>
              )}
              {/* Removing the version in use asks twice; another installed version takes over. */}
              {confirmRemove ? (
                <>
                  <Button size="sm" variant="danger" onClick={() => remove.mutate(active, { onSettled: () => setConfirmRemove(false) })} disabled={remove.isPending} autoFocus>
                    {remove.isPending ? "Removing…" : `Remove ${active}`}
                  </Button>
                  <Button size="sm" variant="ghost" onClick={() => setConfirmRemove(false)} disabled={remove.isPending}>
                    Keep
                  </Button>
                </>
              ) : (
                <Button size="sm" variant="ghost" onClick={() => setConfirmRemove(true)} aria-label={`Remove ${label} ${active}`} title="Remove">
                  <Trash2 size={13} /> Remove
                </Button>
              )}
            </ActiveTile>
          ) : (
            <NoActiveTile text="Pick a version from the list to install it. The first one you install is used automatically." />
          )
        }
      >
        {others.length > 0 && (
          <InstalledTiles>
            {others.map((v) => (
              <InstalledTile
                key={v}
                version={v}
                label={catalog.data?.find((r) => r.version === v)?.label}
                name={`${label} ${v}`}
                busy={activate.isPending || remove.isPending}
                onUse={() => activate.mutate(v)}
                onRemove={() => remove.mutate(v)}
              />
            ))}
          </InstalledTiles>
        )}
        <AvailableList
          title={active ? "Available to download" : "Choose a version"}
          name={label}
          loading={catalog.isLoading}
          error={catalog.isError ? catalog.error : undefined}
          items={available.map((r) => {
            const p = progressOf(r.version);
            const pct = p?.total ? Math.round((p.downloaded / p.total) * 100) : null;
            return {
              version: r.version,
              label: r.label,
              progress: p ? (p.stage === "downloading" ? pct : null) : undefined,
              // npm, pip or rustup still working after the download.
              stage: p?.stage === "setup" ? "Setting up" : p?.stage,
            };
          })}
          onInstall={(v) => {
            const release = available.find((r) => r.version === v);
            if (release) checkAndInstall.mutate(release);
          }}
        />
      </VersionsLayout>
    </Card>
  );
}

/**
 * Ollama already installed on the computer: LampRabit uses it (and its models) rather
 * than offering a second copy to download.
 */
function SystemOllamaCard({ path }: { path: string }) {
  return (
    <Card className="overflow-hidden">
      <div className="flex flex-wrap items-center gap-4 px-5 py-4">
        <IconTile className={runtimeTiles.ollama.className}>{runtimeTiles.ollama.icon(22)}</IconTile>
        <div className="min-w-0 flex-1 basis-60">
          <h3 className="text-lg font-medium tracking-tight">Ollama</h3>
          <p className="text-sm text-muted">Using the Ollama installed on this computer, with the models you already have.</p>
          <p className="mt-1 truncate font-mono text-xs text-muted" title={path}>
            {path}
          </p>
        </div>
        <Button size="sm" onClick={() => openPath(path.replace(/[\\/][^\\/]+$/, "")).catch(notifyError)}>
          <FolderOpen size={14} /> Folder
        </Button>
      </div>
      <p className="border-t border-line px-5 py-3 text-xs text-muted">
        Start it from Home (or let the Ollama app run it); the ollama command in LampRabit's terminal talks to it. Update it with Ollama's own updater.
      </p>
    </Card>
  );
}
