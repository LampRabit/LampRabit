import { useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { openPath } from "@tauri-apps/plugin-opener";
import { openUrl } from "../lib/open";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertTriangle,
  Download,
  ArrowLeft,
  Box,
  Boxes,
  Cake,
  Check,
  ChevronRight,
  Code2,
  Coffee,
  Droplet,
  ExternalLink,
  FileText,
  Flame,
  FlameKindling,
  FolderCog,
  Plus,
  FolderOpen,
  FolderPlus,
  Layers,
  Leaf,
  Loader2,
  Newspaper,
  Search,
  SquareTerminal,
  X,
  Zap,
  type LucideIcon,
} from "lucide-react";
import clsx from "clsx";
import { api, runtimeLabels, type DbEngine, type PackageManager, type PythonManager, type ProjectProgress, type ProjectTemplate, type Server } from "../lib/api";
import { useAppStore, notifyError } from "../lib/store";
import { meet } from "../lib/catalog";
import { atLeast, projectNeeds } from "../lib/projectNeeds";
import { Button, Segmented, Switch, inputClass } from "./ui";

/** Icons a template can name (`icon:`); anything else gets a box. */
export const icons: Record<string, LucideIcon> = {
  coffee: Coffee,
  leaf: Leaf,
  terminal: SquareTerminal,
  code: Code2,
  file: FileText,
  flame: Flame,
  "flame-kindling": FlameKindling,
  boxes: Boxes,
  newspaper: Newspaper,
  cake: Cake,
  droplet: Droplet,
  zap: Zap,
  layers: Layers,
  box: Box,
};

/** Tile colours a template can name (`color:`), spelled out so Tailwind keeps them. */
export const tiles: Record<string, string> = {
  red: "bg-red-500/10 text-red-500",
  orange: "bg-orange-500/10 text-orange-500",
  amber: "bg-amber-500/10 text-amber-600",
  sky: "bg-sky-500/10 text-sky-600",
  blue: "bg-blue-500/10 text-blue-600",
  indigo: "bg-indigo-500/10 text-indigo-500",
  pink: "bg-pink-500/10 text-pink-600",
  rose: "bg-rose-500/10 text-rose-600",
  teal: "bg-teal-500/10 text-teal-600",
  green: "bg-green-600/10 text-green-700 dark:text-green-400",
  zinc: "bg-zinc-500/15 text-fg",
};

/** Folder name → database name: lowercase, dashes become underscores. */
const dbName = (name: string) => name.toLowerCase().replace(/[^a-z0-9_]/g, "_").slice(0, 64);
const validName = (name: string) => /^[A-Za-z0-9][A-Za-z0-9_-]{0,62}$/.test(name);

/**
 * A template condition, read as the backend reads it (templates.rs): `database`, `!database`,
 * `vars.x == y`, `vars.x != y`. Empty, "false" and "none" are false.
 */
function holds(condition: string | null, values: Record<string, string>) {
  if (!condition) return true;
  const text = condition.trim();
  const name = (s: string) => s.trim().replace(/^\{\{|\}\}$/g, "").trim();
  for (const [op, equal] of [["!=", false], ["==", true]] as const) {
    const at = text.indexOf(op);
    if (at >= 0) {
      const value = text.slice(at + 2).trim().replace(/^["']|["']$/g, "");
      return ((values[name(text.slice(0, at))] ?? "") === value) === equal;
    }
  }
  const negate = text.startsWith("!");
  const v = values[name(negate ? text.slice(1) : text)] ?? "";
  return (v !== "" && v !== "false" && v !== "none") !== negate;
}

type Phase = { kind: "form" } | { kind: "running" } | { kind: "done"; url: string; note: string | null } | { kind: "failed"; error: string };

/** The template list's groups, in this order. */
const LANGUAGES = { php: "PHP", js: "JavaScript", python: "Python", go: "Go", rust: "Rust", java: "Java", other: "Other" } as const;
type Language = keyof typeof LANGUAGES;

/** A template's group: its main language (Laravel for Go is Go, though its steps run npm). */
export function languageOf(t: Pick<ProjectTemplate, "usesPhp" | "usesNode" | "python" | "go" | "rust" | "java">): Language {
  if (t.usesPhp) return "php";
  if (t.go) return "go";
  if (t.rust) return "rust";
  if (t.python) return "python";
  if (t.java) return "java";
  if (t.usesNode) return "js";
  return "other";
}

/** The template picked last time, so a second project of the same kind is a name and Enter. */
const LAST_TEMPLATE = "lamprabit.newProject.template";

export default function NewProject() {
  const open = useAppStore((s) => s.newProjectOpen);
  const setOpen = useAppStore((s) => s.setNewProjectOpen);
  const queryClient = useQueryClient();
  const settings = useQuery({ queryKey: ["settings"], queryFn: api.getSettings, enabled: open });
  const installed = useQuery({ queryKey: ["installed"], queryFn: api.installedRuntimes, enabled: open });
  const paths = useQuery({ queryKey: ["paths"], queryFn: api.envPaths, enabled: open });
  const sites = useQuery({ queryKey: ["sites"], queryFn: api.listSites, enabled: open });
  // Read every time it opens, so templates you just added show up.
  const catalog = useQuery({ queryKey: ["templates"], queryFn: api.listTemplates, enabled: open, staleTime: 0 });
  const nodeStatus = useQuery({ queryKey: ["node"], queryFn: api.nodeStatus, enabled: open });

  const [name, setName] = useState("");
  const [templateId, setTemplateId] = useState("blank");
  const [php, setPhp] = useState<string | null>(null);
  const [server, setServer] = useState<Server | null>(null);
  const [ssl, setSsl] = useState(true);
  const [withDb, setWithDb] = useState(false);
  const [db, setDb] = useState("");
  const [dbEdited, setDbEdited] = useState(false);
  const [engine, setEngine] = useState<DbEngine | null>(null);
  const [variables, setVariables] = useState<Record<string, string>>({});
  const [optional, setOptional] = useState<Record<string, boolean>>({});
  const [approved, setApproved] = useState(false);
  const [nodeVersion, setNodeVersion] = useState<string | null>(null);
  const [packageManager, setPackageManager] = useState<PackageManager>("npm");
  const [pythonManager, setPythonManager] = useState<PythonManager>("pip");
  // Other services to connect, one per role (cache, mail, storage, search): role -> service.
  const [picked, setPicked] = useState<Record<string, string>>({});
  const [phase, setPhase] = useState<Phase>({ kind: "form" });
  const [steps, setSteps] = useState<string[]>([]);
  const [output, setOutput] = useState<string[]>([]);
  const outputEnd = useRef<HTMLDivElement>(null);
  const nameInput = useRef<HTMLInputElement>(null);
  const [templateSearch, setTemplateSearch] = useState("");
  // HTTPS and the web server: set once in Settings, rarely changed per project.
  const [moreOpen, setMoreOpen] = useState(false);

  const templates = catalog.data?.templates ?? [];
  const template: ProjectTemplate | undefined = templates.find((t) => t.id === templateId) ?? templates[0];
  // The list, grouped by language, filtered by the search (name, description, id, language).
  const groups = useMemo(() => {
    const q = templateSearch.trim().toLowerCase();
    const shown = templates.filter((t) => !q || [t.name, t.description ?? "", t.id, LANGUAGES[languageOf(t)]].some((f) => f.toLowerCase().includes(q)));
    return (Object.keys(LANGUAGES) as Language[]).map((l) => [l, shown.filter((t) => languageOf(t) === l)] as const).filter(([, list]) => list.length > 0);
  }, [templates, templateSearch]);
  const listed = groups.flatMap(([, list]) => list);
  const phpVersions = installed.data?.find((i) => i.runtime === "php")?.versions ?? [];
  // The installed servers this template can use, the default database first.
  const engines = (template?.engines ?? ["mariadb", "mysql"])
    // SQLite is a file: PHP reads it without anything installed.
    .filter((e) => e === "sqlite" || installed.data?.some((i) => i.runtime === e && i.active))
    .sort((a, b) => Number(b === settings.data?.defaultDatabase) - Number(a === settings.data?.defaultDatabase));
  const chosenEngine = engine && engines.includes(engine) ? engine : (engines[0] ?? null);
  const hasDatabase = engines.length > 0;
  const dbLabel = chosenEngine ? runtimeLabels[chosenEngine] : "MariaDB";
  const engineNames = (template?.engines ?? ["mariadb", "mysql"]).map((e) => runtimeLabels[e]).join(", ").replace(/, ([^,]*)$/, " or $1");
  const taken = sites.data?.sites.some((s) => s.name.toLowerCase() === name.toLowerCase());
  const nameError = name && !validName(name) ? "Letters, numbers, dashes and underscores; start with a letter or number." : taken ? "A folder with this name already exists in www." : null;
  const needsPhp = !!template?.usesPhp && phpVersions.length === 0;
  const nodeVersions = nodeStatus.data?.installed ?? [];
  const phpInUse = php ?? settings.data?.versions.php ?? null;
  const phpTooOld = !!template?.minPhp && !!phpInUse && !atLeast(phpInUse, template.minPhp);
  const dbUse = template?.database ?? "none";
  // What's missing is installed at the start of Create instead of blocking it: PHP, Node.js
  // (NVM first), the template's language, uv/Conda/Bun when picked, and a database server
  // (the default one when the template can use it).
  const serviceOffers = useQuery({ queryKey: ["template-service-offers", template?.id], queryFn: () => api.templateServiceOffers(template!.id, ""), enabled: open && !!template });
  const offers = (serviceOffers.data ?? []).filter((o) => !o.unavailable);
  const roles = [...new Set(offers.map((o) => o.role))];
  const chosen = offers.filter((o) => picked[o.role] === o.service);
  const { toInstall, installEngine } = projectNeeds({
    template,
    versions: (settings.data?.versions ?? {}) as Record<string, string | null | undefined>,
    phpVersions,
    phpInUse,
    nodeVersions: nodeStatus.isLoading ? null : nodeVersions,
    hasDatabase,
    withDb,
    pythonManager,
    packageManager,
    defaultDatabase: settings.data?.defaultDatabase,
    services: chosen.map((o) => ({ id: o.service, installed: o.installed })),
  });
  const installNames = toInstall.map(([id, min]) => `${id === "node" ? "Node.js" : (runtimeLabels[id as keyof typeof runtimeLabels] ?? id)}${min ? ` ${min}+` : ""}`);
  const dbMissing = dbUse === "required" && !hasDatabase && !installEngine;
  const tld = settings.data?.tld ?? "test";
  const domain = `${(name || "my-project").toLowerCase().replace(/_/g, "-")}.${tld}`;
  // What conditions see: the database choice and the variables.
  const conditionValues: Record<string, string> = {
    database: withDb && dbUse !== "none" ? db : "",
    ...Object.fromEntries(Object.entries(variables).map(([k, v]) => [`vars.${k}`, v])),
  };
  const shownVariables = (template?.variables ?? []).filter((v) => holds(v.when, conditionValues));
  const shownOptional = (template?.optionalSteps ?? []).filter((o) => holds(o.when, conditionValues));
  const missingRequired = shownVariables.some((v) => v.required && !(variables[v.id] ?? "").trim());
  // Options can follow earlier answers; a choice whose pick disappeared moves to the first one left.
  const shownOptions = (v: (typeof shownVariables)[number]) => v.options.filter((o) => holds(o.when, conditionValues));
  useEffect(() => {
    for (const v of shownVariables) {
      if (v.type !== "choice") continue;
      const options = shownOptions(v);
      if (options.length > 0 && !options.some((o) => o.value === variables[v.id])) {
        setVariables((cur) => ({ ...cur, [v.id]: options[0].value }));
      }
    }
  });
  // Risky steps count only when they'll run (optional ones can be unticked).
  const risks = (template?.risks ?? []).filter((r) => {
    const opt = template?.optionalSteps.find((o) => o.id === r.step);
    return !opt || (holds(opt.when, conditionValues) && (optional[opt.id] ?? opt.default));
  });

  // Reset when reopened; follow the HTTPS default.
  useEffect(() => {
    if (!open) return;
    setName("");
    setTemplateId(localStorage.getItem(LAST_TEMPLATE) ?? "blank");
    setTemplateSearch("");
    setMoreOpen(false);
    setPhp(null);
    setServer(null);
    setSsl(settings.data?.httpsByDefault ?? true);
    setDb("");
    setDbEdited(false);
    setPhase({ kind: "form" });
    setSteps([]);
    setOutput([]);
  }, [open, settings.data?.httpsByDefault]);

  // A different template brings its own defaults.
  useEffect(() => {
    if (!template) return;
    setVariables(Object.fromEntries(template.variables.map((v) => [v.id, v.default ?? (v.type === "choice" ? (v.options[0]?.value ?? "") : v.type === "bool" ? "false" : "")])));
    setOptional(Object.fromEntries(template.optionalSteps.map((o) => [o.id, o.default])));
    setApproved(false);
    setPicked({});
    setWithDb(template.database === "required" || (template.database === "optional" && hasDatabase));
  }, [template?.id, template?.source, hasDatabase]);

  useEffect(() => {
    if (!dbEdited) setDb(dbName(name));
  }, [name, dbEdited]);

  useEffect(() => {
    if (!open) return;
    const off = listen<ProjectProgress>("project-progress", ({ payload }) => {
      if (payload.step) setSteps((s) => [...s, payload.step!]);
      if (payload.line) setOutput((o) => [...o.slice(-300), payload.line!]);
    });
    return () => {
      off.then((f) => f());
    };
  }, [open]);

  useEffect(() => {
    outputEnd.current?.scrollIntoView({ block: "end" });
  }, [output.length]);

  const usesDb = withDb && dbUse !== "none";
  const canCreate = useMemo(
    () =>
      !!template &&
      validName(name) &&
      !taken &&
      !dbMissing &&
      !missingRequired &&
      (!usesDb || chosenEngine === "sqlite" || /^[A-Za-z0-9_]{1,64}$/.test(db)) &&
      (risks.length === 0 || approved),
    [template, name, taken, dbMissing, missingRequired, usesDb, chosenEngine, db, risks.length, approved],
  );

  if (!open) return null;
  const running = phase.kind === "running";

  const create = async () => {
    if (!template || !canCreate) return;
    localStorage.setItem(LAST_TEMPLATE, template.id);
    setPhase({ kind: "running" });
    setSteps([]);
    setOutput([]);
    try {
      let projectPhp = template.usesPhp ? php : null;
      if (toInstall.length > 0) {
        // Node.js comes through NVM, so NVM goes first.
        if (toInstall.some(([id]) => id === "node") && !nodeStatus.data?.manager) {
          setSteps((s) => [...s, "Installing NVM"]);
          await api.nvmInstall();
        }
        const plan = await api.projectRequirements(toInstall);
        for (const r of plan) {
          const a = r.action;
          if (a.kind === "unavailable") throw new Error(`${r.label}: ${a.reason}`);
          if (r.runtime === "php") {
            // PHP: the project gets the version that fits; the default PHP only changes when
            // there was none.
            if (a.kind === "install") {
              setSteps((s) => [...s, `Installing PHP ${a.release.version}`]);
              await api.installRuntime(a.release);
              if (needsPhp) await api.setActiveVersion("php", a.release.version);
              projectPhp = needsPhp ? null : a.release.version;
            } else if (a.kind === "activate" || a.kind === "ready") {
              projectPhp = a.version;
            }
            continue;
          }
          if (a.kind === "ready") continue;
          const version = a.kind === "install" ? a.release.version : a.version;
          setSteps((s) => [...s, `${a.kind === "install" || a.kind === "installNode" ? "Installing" : "Switching to"} ${r.label} ${version}`]);
          await meet([r]);
        }
        for (const key of ["installed", "settings", "services", "node"]) await queryClient.invalidateQueries({ queryKey: [key] });
        // Its own line, so an error from here on isn't marked against the last install.
        setSteps((s) => [...s, `Creating ${name}`]);
      }
      const created = await api.createProject({
        name,
        template: template.id,
        php: projectPhp,
        server,
        ssl,
        database: usesDb ? db : null,
        engine: usesDb ? (chosenEngine ?? installEngine) : null,
        variables,
        optional,
        approveRisky: approved,
        node: template.usesNode ? nodeVersion : null,
        packageManager: template.usesNode || template.nodeSteps ? packageManager : null,
        pythonManager: template.python ? pythonManager : null,
      });
      // Then the services picked: started, the bucket made, the .env written. A failure here
      // leaves the project as it is and says what didn't connect.
      const failed: string[] = [];
      for (const o of chosen) {
        setSteps((st) => [...st, `Connecting ${o.name}`]);
        try {
          await api.bindProjectService(name, o.service);
        } catch (e) {
          failed.push(`${o.name}: ${String(e)}`);
        }
      }
      const note = [created.note, failed.length ? `Not connected: ${failed.join("; ")}. Connect them from the project's Overview.` : null].filter(Boolean).join(" ");
      setPhase({ kind: "done", url: created.url, note: note || null });
    } catch (e) {
      setPhase({ kind: "failed", error: String(e) });
    }
    for (const key of ["sites", "settings", "services", "php-status"]) queryClient.invalidateQueries({ queryKey: [key] });
  };

  // Arrow keys in the search move through the list; Enter goes on to the name.
  const onSearchKey = (e: React.KeyboardEvent) => {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp" && e.key !== "Enter") return;
    e.preventDefault();
    if (e.key === "Enter") return nameInput.current?.focus();
    const at = listed.findIndex((t) => t.id === template?.id);
    const next = listed[Math.max(0, Math.min(listed.length - 1, at + (e.key === "ArrowDown" ? 1 : -1)))];
    if (next) {
      setTemplateId(next.id);
      document.getElementById(`template-${next.id}`)?.scrollIntoView({ block: "nearest" });
    }
  };

  const Icon = icons[template?.icon ?? ""] ?? Box;
  const showRuntime = !!(template?.usesPhp || template?.usesNode || template?.python || template?.nodeSteps);
  const multiServer = !!settings.data && settings.data.webServers.length > 1;

  return (
    <div className="motion-backdrop fixed inset-0 z-[60] flex items-center justify-center bg-black/40 p-4 sm:p-6" onMouseDown={() => !running && setOpen(false)}>
      <div
        role="dialog"
        aria-label="New project"
        className="motion-dialog flex h-[min(640px,100%)] w-full max-w-4xl flex-col overflow-hidden rounded-2xl border border-line bg-surface shadow-float"
        onMouseDown={(e) => e.stopPropagation()}
        onKeyDown={(e) => e.key === "Escape" && !running && setOpen(false)}
      >
        <div className="flex items-center gap-1 border-b border-line py-2.5 pr-3 pl-5">
          <h2 className="flex-1 text-base font-medium tracking-tight">New project</h2>
          {phase.kind === "form" && (
            <>
              <Button
                variant="ghost"
                size="sm"
                onClick={() => {
                  setOpen(false);
                  useAppStore.getState().openTemplateEditor({ fromWizard: true });
                }}
                title="Make a template with a guided form"
              >
                <Plus size={14} /> New template
              </Button>
              <Button
                variant="ghost"
                size="sm"
                onClick={() => api.openTemplatesFolder().catch(notifyError)}
                title={catalog.data ? `Add your own templates (.yaml) in ${catalog.data.folder}` : undefined}
              >
                <FolderCog size={14} /> Your templates
              </Button>
            </>
          )}
          {!running && (
            <button aria-label="Close" onClick={() => setOpen(false)} className="ml-1 rounded-lg p-1.5 text-muted hover:bg-surface-2 hover:text-fg">
              <X size={17} />
            </button>
          )}
        </div>

        {phase.kind === "form" ? (
          <div className="flex min-h-0 flex-1">
            {/* Templates, grouped by language */}
            <aside className="flex w-52 shrink-0 flex-col border-r border-line bg-surface-2/40 sm:w-60" aria-label="Templates">
              <div className="p-2.5 pb-1">
                <div className="relative">
                  <Search size={14} className="pointer-events-none absolute top-2.5 left-2.5 text-muted" />
                  <input
                    type="search"
                    placeholder="Find a framework…"
                    aria-label="Find a template"
                    value={templateSearch}
                    onChange={(e) => setTemplateSearch(e.target.value)}
                    onKeyDown={onSearchKey}
                    className={clsx(inputClass, "h-8 pl-8 text-sm")}
                  />
                </div>
              </div>
              <div className="min-h-0 flex-1 overflow-y-auto px-2 pb-2">
                {catalog.isLoading && <p className="px-2 py-3 text-sm text-muted">Loading templates…</p>}
                {catalog.error && <p className="px-2 py-3 text-sm text-danger-text">{String(catalog.error)}</p>}
                {!catalog.isLoading && listed.length === 0 && <p className="px-2 py-3 text-sm text-muted">Nothing matches “{templateSearch}”.</p>}
                {groups.map(([lang, list]) => (
                  <div key={lang} role="group" aria-label={LANGUAGES[lang]}>
                    <div className="px-2 pt-3 pb-1 text-xs text-muted">{LANGUAGES[lang]}</div>
                    {list.map((t) => {
                      const TIcon = icons[t.icon ?? ""] ?? Box;
                      const selected = template?.id === t.id;
                      return (
                        <button
                          key={t.id}
                          id={`template-${t.id}`}
                          onClick={() => setTemplateId(t.id)}
                          onDoubleClick={() => nameInput.current?.focus()}
                          aria-pressed={selected}
                          title={t.description}
                          className={clsx(
                            "flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left text-sm transition-colors",
                            selected ? "bg-accent-soft font-medium text-accent-text" : "text-fg hover:bg-surface-2",
                          )}
                        >
                          <span className={clsx("flex size-6 shrink-0 items-center justify-center rounded-md", tiles[t.color ?? ""] ?? "bg-surface-2 text-fg")}>
                            <TIcon size={13} />
                          </span>
                          <span className="min-w-0 flex-1 truncate">{t.name}</span>
                          {t.source === "user" && <span className="shrink-0 text-[11px] text-muted">yours</span>}
                        </button>
                      );
                    })}
                  </div>
                ))}
                {(catalog.data?.broken.length ?? 0) > 0 && (
                  <div className="mx-1 mt-3 rounded-lg border border-warn/40 bg-warn/10 p-2.5 text-xs">
                    <p className="font-medium text-fg">Some of your templates couldn't be read</p>
                    <ul className="mt-1 space-y-0.5 text-muted">
                      {catalog.data!.broken.map((b) => (
                        <li key={b.file}>
                          <span className="font-mono">{b.file.split(/[\\/]/).pop()}</span>: {b.error}
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
              </div>
            </aside>

            {/* The picked template's settings */}
            <div className="min-h-0 flex-1 space-y-5 overflow-y-auto px-5 py-4">
              {template && (
                <div className="flex items-start gap-3">
                  <span className={clsx("flex size-10 shrink-0 items-center justify-center rounded-xl", tiles[template.color ?? ""] ?? "bg-surface-2 text-fg")}>
                    <Icon size={19} />
                  </span>
                  <div className="min-w-0">
                    <div className="font-medium">{template.name}</div>
                    <p className="text-sm text-muted">{template.description}</p>
                    {template.duration && <p className="mt-0.5 text-xs text-muted">{template.duration}</p>}
                  </div>
                </div>
              )}

              <label className="block">
                <span className="mb-1.5 block text-sm font-medium">Project name</span>
                <input
                  ref={nameInput}
                  autoFocus
                  className={inputClass}
                  placeholder="my-project"
                  value={name}
                  onChange={(e) => setName(e.target.value.trim())}
                  onKeyDown={(e) => e.key === "Enter" && canCreate && create()}
                />
                {nameError ? (
                  <span className="mt-1.5 block text-xs text-danger-text">{nameError}</span>
                ) : (
                  <span className="mt-1.5 block truncate font-mono text-xs text-muted">
                    www/{name || "my-project"} → {ssl ? "https" : "http"}://{domain}
                  </span>
                )}
              </label>

              {showRuntime && (
                <section className="grid gap-x-4 gap-y-3 sm:grid-cols-2" aria-label="Runtime">
                  {template?.usesPhp && (
                    <label className="block">
                      <span className="mb-1.5 block text-sm font-medium">PHP</span>
                      <select className={inputClass} value={php ?? ""} onChange={(e) => setPhp(e.target.value || null)}>
                        <option value="">Default ({settings.data?.versions.php ?? "not installed"})</option>
                        {phpVersions.map((v) => (
                          <option key={v} value={v}>
                            {v}
                          </option>
                        ))}
                      </select>
                      {needsPhp ? (
                        <span className="mt-1.5 block text-xs text-muted">Not installed yet: Create installs the newest{template.minPhp ? ` (${template.minPhp}+)` : ""} first.</span>
                      ) : phpTooOld ? (
                        <span className="mt-1.5 block text-xs text-muted">Needs {template.minPhp}+: this project gets one that fits, your default stays.</span>
                      ) : (
                        template.minPhp && <span className="mt-1.5 block text-xs text-muted">{template.minPhp} or newer.</span>
                      )}
                    </label>
                  )}
                  {template?.python && (
                    <label className="block">
                      <span className="mb-1.5 block text-sm font-medium">Python environment</span>
                      <select className={inputClass} value={pythonManager} onChange={(e) => setPythonManager(e.target.value as PythonManager)}>
                        <option value="pip">venv and pip (requirements.txt)</option>
                        <option value="uv">uv (pyproject.toml and uv.lock){settings.data?.versions.uv ? "" : ", not installed"}</option>
                        <option value="conda">Conda environment{settings.data?.versions.conda ? "" : ", not installed"}</option>
                      </select>
                    </label>
                  )}
                  {template?.usesNode && (
                    <label className="block">
                      <span className="mb-1.5 block text-sm font-medium">Node.js</span>
                      <select className={inputClass} value={nodeVersion ?? ""} onChange={(e) => setNodeVersion(e.target.value || null)}>
                        <option value="">NVM's default ({nodeStatus.data?.current ?? "none"})</option>
                        {nodeVersions.map((v) => (
                          <option key={v} value={v}>
                            {v}
                          </option>
                        ))}
                      </select>
                    </label>
                  )}
                  {(template?.usesNode || template?.nodeSteps) && (
                    <div>
                      <span className="mb-1.5 block text-sm font-medium">Package manager</span>
                      <Segmented
                        value={packageManager}
                        onChange={(v: PackageManager) => setPackageManager(v)}
                        options={[
                          { value: "npm", label: "npm" },
                          { value: "pnpm", label: "pnpm" },
                          { value: "yarn", label: "Yarn" },
                          { value: "bun", label: "Bun" },
                        ]}
                      />
                      {!template?.usesNode && <span className="mt-1.5 block text-xs text-muted">For the frontend build, when it's ticked below.</span>}
                    </div>
                  )}
                </section>
              )}

              {dbUse !== "none" && (
                <section className="space-y-2.5" aria-label="Database">
                  <div className="flex items-center justify-between gap-4">
                    <div className="min-w-0">
                      <div className="text-sm font-medium">{dbUse === "required" ? "Database" : "Create a database"}</div>
                      <div className={clsx("text-xs", dbMissing ? "text-danger-text" : "text-muted")}>
                        {hasDatabase
                          ? `${dbLabel}, user root without a password`
                          : installEngine
                            ? `${runtimeLabels[installEngine]} is installed first (user root without a password)`
                            : dbUse === "required"
                              ? `${template?.name} needs ${engineNames}.`
                              : `Switch it on to install ${engineNames} with the project.`}
                      </div>
                    </div>
                    {dbUse === "optional" && <Switch checked={withDb} onChange={setWithDb} label="Create a database" />}
                  </div>
                  {usesDb && hasDatabase && (
                    <div className="flex flex-wrap items-center gap-2">
                      {engines.length > 1 && (
                        <Segmented value={chosenEngine ?? engines[0]} onChange={(e: DbEngine) => setEngine(e)} options={engines.map((e) => ({ value: e, label: runtimeLabels[e] }))} />
                      )}
                      {chosenEngine === "sqlite" ? (
                        <span className="text-xs text-muted">A file at database/database.sqlite; nothing to install or start.</span>
                      ) : (
                        <input
                          className={clsx(inputClass, "h-8 w-auto min-w-0 flex-1 font-mono text-sm")}
                          value={db}
                          onChange={(e) => {
                            setDb(e.target.value);
                            setDbEdited(true);
                          }}
                          aria-label="Database name"
                          title="Database name"
                          placeholder="database_name"
                        />
                      )}
                    </div>
                  )}
                </section>
              )}

              {roles.length > 0 && (
                <section className="space-y-3" aria-label="Services">
                  {roles.map((role) => {
                    const choices = offers.filter((o) => o.role === role);
                    const current = picked[role] ?? "";
                    const o = choices.find((c) => c.service === current);
                    return (
                      <div key={role} className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1.5">
                        <div className="min-w-0">
                          <div className="text-sm font-medium">{choices[0].roleLabel}</div>
                          <div className="text-xs text-muted">
                            {o
                              ? `${o.installed ? "Started" : "Installed, started"} and written into ${o.file}${o.packages.length ? `, with ${o.packages.map((p) => p.split(": ")[1]).join(", ")}` : ""}${o.phpExtensions.length ? `; PHP's ${o.phpExtensions.join(", ")} turned on` : ""}`
                              : "Not used"}
                          </div>
                        </div>
                        <Segmented
                          value={current}
                          onChange={(v: string) => setPicked((p) => ({ ...p, [role]: v }))}
                          options={[{ value: "", label: "None" }, ...choices.map((c) => ({ value: c.service as string, label: c.name }))]}
                        />
                      </div>
                    );
                  })}
                </section>
              )}

              {(shownVariables.length > 0 || shownOptional.length > 0) && (
                <section className="space-y-3" aria-label="Options">
                  {shownVariables.length > 0 && (
                    <div className="grid gap-x-4 gap-y-3 sm:grid-cols-2">
                      {shownVariables.map((v) => {
                        const Field = v.type === "multi" ? "div" : "label";
                        return (
                          <Field key={v.id} className={clsx("block", (v.type === "bool" || v.type === "multi") && "sm:col-span-2")}>
                            {v.type === "bool" ? (
                              <span className="flex items-center justify-between gap-4">
                                <span>
                                  <span className="block text-sm font-medium">{v.label}</span>
                                  {v.help && <span className="block text-xs text-muted">{v.help}</span>}
                                </span>
                                <Switch checked={variables[v.id] === "true"} onChange={(on) => setVariables((cur) => ({ ...cur, [v.id]: String(on) }))} label={v.label} />
                              </span>
                            ) : (
                              <>
                                <span className="mb-1.5 block text-sm font-medium">
                                  {v.label}
                                  {v.required && <span className="text-danger-text"> *</span>}
                                </span>
                                {v.type === "choice" ? (
                                  <select className={inputClass} value={variables[v.id] ?? ""} onChange={(e) => setVariables((cur) => ({ ...cur, [v.id]: e.target.value }))}>
                                    {shownOptions(v).map((o) => (
                                      <option key={o.value} value={o.value}>
                                        {o.label}
                                      </option>
                                    ))}
                                  </select>
                                ) : v.type === "multi" ? (
                                  <span className="flex flex-wrap gap-1.5" role="group" aria-label={v.label}>
                                    {shownOptions(v).map((o) => {
                                      const picks = (variables[v.id] ?? "").split(",").filter(Boolean);
                                      const on = picks.includes(o.value);
                                      return (
                                        <button
                                          key={o.value}
                                          type="button"
                                          aria-pressed={on}
                                          onClick={() => setVariables((cur) => ({ ...cur, [v.id]: (on ? picks.filter((x) => x !== o.value) : [...picks, o.value]).join(",") }))}
                                          className={clsx(
                                            "flex items-center gap-1.5 rounded-lg border px-2.5 py-1 text-xs font-medium transition-colors",
                                            on ? "border-accent bg-accent-soft text-accent-text" : "border-line text-muted hover:border-accent/40 hover:text-fg",
                                          )}
                                        >
                                          {on && <Check size={12} />}
                                          {o.label}
                                        </button>
                                      );
                                    })}
                                  </span>
                                ) : (
                                  <input className={inputClass} value={variables[v.id] ?? ""} onChange={(e) => setVariables((cur) => ({ ...cur, [v.id]: e.target.value }))} />
                                )}
                                {v.help && <span className="mt-1.5 block text-xs text-muted">{v.help}</span>}
                              </>
                            )}
                          </Field>
                        );
                      })}
                    </div>
                  )}
                  {shownOptional.length > 0 && (
                    <div className="space-y-1.5">
                      {shownOptional.map((o) => (
                        <label key={o.id} className="flex cursor-pointer items-center gap-2.5 text-sm">
                          <input type="checkbox" className="size-4 accent-(--accent)" checked={optional[o.id] ?? o.default} onChange={(e) => setOptional((cur) => ({ ...cur, [o.id]: e.target.checked }))} />
                          {o.label}
                        </label>
                      ))}
                    </div>
                  )}
                </section>
              )}

              {/* Set once in Settings; here for the odd project that differs. */}
              <section>
                <button type="button" onClick={() => setMoreOpen((v) => !v)} aria-expanded={moreOpen} className="flex items-center gap-1 text-sm text-muted hover:text-fg">
                  <ChevronRight size={15} className={clsx("transition-transform", moreOpen && "rotate-90")} />
                  More options
                  {!moreOpen && (
                    <span className="ml-1 text-xs">
                      ({ssl ? "HTTPS" : "HTTP"}
                      {multiServer ? `, ${runtimeLabels[server ?? settings.data!.webServers[0]]}` : ""})
                    </span>
                  )}
                </button>
                {moreOpen && (
                  <div className="mt-3 space-y-3 pl-5">
                    <div className="flex items-center justify-between gap-4">
                      <div>
                        <div className="text-sm font-medium">HTTPS</div>
                        <div className="text-xs text-muted">A trusted local certificate for {domain}</div>
                      </div>
                      <Switch checked={ssl} onChange={setSsl} label="HTTPS" />
                    </div>
                    {multiServer && (
                      <label className="block">
                        <span className="mb-1.5 block text-sm font-medium">Web server</span>
                        <select className={inputClass} value={server ?? ""} onChange={(e) => setServer((e.target.value || null) as Server | null)}>
                          <option value="">Default ({runtimeLabels[settings.data!.webServers[0]]})</option>
                          {settings.data!.webServers.map((s) => (
                            <option key={s} value={s}>
                              {runtimeLabels[s]}
                            </option>
                          ))}
                        </select>
                      </label>
                    )}
                  </div>
                )}
              </section>

              {risks.length > 0 && (
                <div className="rounded-xl border border-danger/30 bg-danger-soft p-4 text-sm">
                  <p className="flex items-center gap-2 font-medium text-danger-text">
                    <AlertTriangle size={16} /> This template runs steps that need your OK
                  </p>
                  <p className="mt-1 text-danger-text/90">It didn't come with LampRabit, so check what these steps do before running them.</p>
                  <ul className="mt-2 space-y-2">
                    {risks.map((r) => (
                      <li key={r.step} className="text-danger-text">
                        <span className="block text-xs font-medium">{r.heading}</span>
                        <code className="selectable mt-0.5 block rounded-md bg-surface/70 px-2 py-1 font-mono text-xs break-all">{r.command}</code>
                        <span className="mt-0.5 block text-xs opacity-80">{r.reasons.join(" · ")}</span>
                      </li>
                    ))}
                  </ul>
                  <label className="mt-3 flex cursor-pointer items-center gap-2 font-medium text-danger-text">
                    <input type="checkbox" className="size-4 accent-(--danger)" checked={approved} onChange={(e) => setApproved(e.target.checked)} />
                    I've checked these steps; run them
                  </label>
                </div>
              )}
            </div>
          </div>
        ) : (
          <div className="min-h-0 flex-1 space-y-4 overflow-y-auto px-5 py-4">
            <ol className="space-y-2">
              {steps.map((step, i) => {
                const current = running && i === steps.length - 1;
                const failed = phase.kind === "failed" && i === steps.length - 1;
                return (
                  <li key={i} className="flex items-center gap-2.5 text-sm">
                    {current ? (
                      <Loader2 size={16} className="animate-spin text-accent-text" />
                    ) : failed ? (
                      <X size={16} className="text-danger-text" />
                    ) : (
                      <Check size={16} className="text-accent-text" />
                    )}
                    <span className={clsx(current && "font-medium")}>{step}</span>
                  </li>
                );
              })}
              {running && steps.length === 0 && (
                <li className="flex items-center gap-2.5 text-sm">
                  <Loader2 size={16} className="animate-spin text-accent-text" /> Preparing…
                </li>
              )}
            </ol>
            {output.length > 0 && (
              <pre className="selectable max-h-72 overflow-auto rounded-xl bg-terminal p-3 font-mono text-[11.5px] leading-relaxed text-slate-300">
                {output.join("\n")}
                <div ref={outputEnd} />
              </pre>
            )}
            {phase.kind === "done" && (
              <div className="rounded-xl border border-accent/30 bg-accent-soft p-4">
                <div className="font-medium text-accent-text">{name} is ready</div>
                <div className="mt-1 text-sm text-muted">{phase.note ?? "If your system asked to update the hosts file, approve it so the domain resolves."}</div>
              </div>
            )}
            {phase.kind === "failed" && (
              <div className="selectable rounded-xl border border-danger/30 bg-danger-soft p-4 text-sm whitespace-pre-wrap text-danger-text">{phase.error}</div>
            )}
          </div>
        )}

        <div className="flex flex-wrap items-center justify-end gap-2 border-t border-line px-5 py-3">
          {phase.kind === "form" && (
            <>
              <p className="mr-auto flex min-w-0 items-center gap-1.5 text-xs text-muted">
                {installNames.length > 0 ? (
                  <>
                    <Download size={13} className="shrink-0" aria-hidden />
                    <span className="truncate">Installs first: {installNames.join(", ")}</span>
                  </>
                ) : (
                  template && <span className="truncate">{[template.name, chosen.length ? chosen.map((c) => c.name).join(", ") : null, usesDb ? (chosenEngine === "sqlite" ? "SQLite" : dbLabel) : null].filter(Boolean).join(" · ")}</span>
                )}
              </p>
              <Button onClick={() => setOpen(false)}>Cancel</Button>
              <Button variant="primary" onClick={create} disabled={!canCreate} title={canCreate ? "Enter in the name field does the same" : name ? undefined : "Give the project a name"}>
                <FolderPlus size={16} /> Create project
              </Button>
            </>
          )}
          {running && <span className="text-sm text-muted">Working… you can keep this open.</span>}
          {phase.kind === "failed" && (
            <>
              <span className="mr-auto text-xs text-muted">Nothing was left behind; you can try again.</span>
              <Button onClick={() => setPhase({ kind: "form" })}>
                <ArrowLeft size={16} /> Back
              </Button>
            </>
          )}
          {phase.kind === "done" && (
            <>
              <Button onClick={() => paths.data && openPath(`${paths.data.www}/${name}`)}>
                <FolderOpen size={16} /> Open folder
              </Button>
              <Button onClick={() => setOpen(false)}>Done</Button>
              <Button variant="primary" onClick={() => openUrl(phase.url)}>
                <ExternalLink size={16} /> Open site
              </Button>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
