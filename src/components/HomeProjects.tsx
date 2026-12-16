import { useEffect, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { openPath } from "@tauri-apps/plugin-opener";
import { Code2, Copy, ExternalLink, FolderOpen, GitBranch, Layers, Play, Plus, Radio, Share2, Square, TriangleAlert } from "lucide-react";
import { api, type AppStatus, type Site } from "../lib/api";
import { useAppStore, notifyError } from "../lib/store";
import { openUrl } from "../lib/open";
import { NO_SERVER_HINT, useNoWebServer } from "../lib/webServer";
import Menu, { type MenuItem } from "./Menu";
import ProjectAvatar from "./ProjectAvatar";
import { isActive, useAppActions, useAppStatuses } from "./ProjectRun";
import { choices, useProjectTunnel, useProviders, useTunnelActions } from "./Tunnels";

const providerName = { cloudflare: "Cloudflare", "cloudflare-domain": "your domain", ngrok: "Ngrok" } as const;

/**
 * Every project on Home, most recently changed first (five rows, then it scrolls): each row
 * runs or stops its dev server and opens its site in one click, and its ⋮ menu holds the
 * rest (editor, folder, sharing, Git). The subtitle is Git (branch, uncommitted changes) or
 * the address, and marks a project that's shared.
 */
export default function HomeProjects({ sites, onNew }: { sites: Site[]; onNew: () => void }) {
  const statuses = useAppStatuses();
  // Every project, the most recently changed first (the backend's `modified` follows file
  // edits and Git); five rows show, the rest scroll.
  const recent = [...sites].sort((a, b) => b.modified - a.modified);
  return (
    <>
      {recent.length === 0 && <p className="px-1 py-2 text-sm text-muted">Each folder in www becomes a site.</p>}
      <ul className="-mx-1 max-h-62 space-y-0.5 overflow-y-auto px-1 scrollbar-thin" aria-label="Projects, most recently changed first">
        {recent.map((site) => (
          <ProjectRow key={site.path} site={site} status={statuses[site.name]} />
        ))}
      </ul>
      <button
        onClick={onNew}
        className="mt-1.5 flex w-full items-center justify-center gap-1.5 rounded-xl border border-dashed border-line py-2 text-sm font-medium text-muted hover:border-accent/50 hover:bg-accent-soft/40 hover:text-accent-text"
        title="New project (N)"
      >
        <Plus size={14} /> New project
      </button>
    </>
  );
}

function ProjectRow({ site, status }: { site: Site; status?: AppStatus }) {
  // No web server installed: the open button warns, and asks to install one.
  const noServer = useNoWebServer();
  const openSite = useAppStore((s) => s.openSite);
  const openService = useAppStore((s) => s.openService);
  const notify = useAppStore((s) => s.notify);
  const { start, stop } = useAppActions(site.name);
  const active = isActive(status);
  // The same rule as Sites: a dev server to run (Node, or a project served by its process).
  const canRun = site.nodeProject || site.serveMode === "dynamic";
  // Only a Git project is asked, and the answer is shared with its Git tab.
  // Asked only once the row is on screen: with many projects, Home would otherwise run
  // git status for each of them at once.
  const row = useRef<HTMLLIElement>(null);
  const seen = useSeen(row);
  const git = useQuery({ queryKey: ["git-status", site.name], queryFn: () => api.gitStatus(site.name), enabled: !!site.gitBranch && seen, staleTime: 15_000 });
  const changes = git.data?.repo ? git.data.files.length : null;
  const tunnel = useProjectTunnel(site);
  const providers = useProviders();
  const share = useTunnelActions();
  const available = (["cloudflare-domain", "cloudflare", "ngrok"] as const).filter((p) => providers[p]);

  const items: MenuItem[] = [
    { label: "Open in editor", icon: <Code2 size={14} />, onSelect: () => api.openInEditor(site.path).catch(notifyError) },
    { label: "Open folder", icon: <FolderOpen size={14} />, onSelect: () => openPath(site.path).catch(notifyError) },
    ...(tunnel?.url
      ? [
          {
            label: "Copy public URL",
            icon: <Copy size={14} />,
            onSelect: () => navigator.clipboard.writeText(tunnel.url!).then(() => notify("info", `Copied ${tunnel.url}`), notifyError),
          },
          { label: "Stop sharing", icon: <Square size={14} />, onSelect: () => share.stop.mutate(tunnel.id) },
        ]
      : tunnel
        ? []
        : available.length === 0
          ? [{ label: "Share…", icon: <Share2 size={14} />, onSelect: () => openService("tunnels") }]
          : choices(available, providers.ngrokTokens).map(({ provider, token }) => ({
              label: token ? `Share with Ngrok · ${token.label}` : `Share with ${providerName[provider]}`,
              icon: <Share2 size={14} />,
              onSelect: () => share.start.mutate({ provider, site: site.name, port: null, ngrokToken: token?.id ?? null }),
            }))),
    ...(git.data?.repo
      ? [{ label: changes ? `Git · ${changes} ${changes === 1 ? "change" : "changes"}` : "Git", icon: <GitBranch size={14} />, onSelect: () => openSite(site.path, "git") }]
      : []),
    { label: "Open on Sites", icon: <Layers size={14} />, onSelect: () => openSite(site.path) },
  ];

  return (
    // A fixed height, so the list shows exactly five before it scrolls (5 × 3rem + gaps).
    <li ref={row} className="group flex h-12 items-center gap-1 rounded-xl hover:bg-surface-2/60">
      <button type="button" onClick={() => openSite(site.path)} className="flex min-w-0 flex-1 items-center gap-3 px-2 py-2 text-left" title={`${site.name}: open its card on Sites`}>
        <ProjectAvatar site={site} status={status} size="sm" />
        <span className="min-w-0 flex-1">
          <span className="block truncate text-sm font-medium">{site.name}</span>
          <span className="flex min-w-0 items-center gap-1 text-xs text-muted">
            {/* Git first (branch, uncommitted changes); a project without Git shows its address. */}
            {site.gitBranch ? (
              <>
                <GitBranch size={10} className="shrink-0" aria-hidden />
                <span className="min-w-0 truncate">{site.gitBranch}</span>
              </>
            ) : (
              <span className="min-w-0 truncate">{site.domain}</span>
            )}
            {/* Status in a few pixels: uncommitted work, and a public link. */}
            {!!changes && (
              <span className="flex shrink-0 items-center gap-0.5 pl-0.5 tabular-nums" title={`${changes} uncommitted ${changes === 1 ? "change" : "changes"}`}>
                <span className="size-1.5 rounded-full bg-warn" aria-hidden />
                {changes}
                <span className="sr-only">uncommitted {changes === 1 ? "change" : "changes"}</span>
              </span>
            )}
            {tunnel && (
              <span className="flex shrink-0 items-center gap-0.5 pl-0.5 text-violet-500" title={tunnel.url ? `Shared at ${tunnel.url}` : "Connecting…"}>
                <Radio size={10} aria-hidden />
                <span className="sr-only">{tunnel.url ? "shared" : "sharing"}</span>
              </span>
            )}
          </span>
        </span>
      </button>
      {canRun &&
        (active ? (
          <button
            type="button"
            onClick={() => stop.mutate()}
            disabled={stop.isPending}
            className="rounded-lg p-1.5 text-muted hover:bg-surface hover:text-danger-text"
            title="Stop dev server"
            aria-label={`Stop ${site.name}`}
          >
            <Square size={12} className="fill-current" />
          </button>
        ) : (
          <button
            type="button"
            onClick={() => start.mutate()}
            disabled={start.isPending}
            className="rounded-lg p-1.5 text-muted hover:bg-surface hover:text-accent-text"
            title="Start dev server"
            aria-label={`Start ${site.name}`}
          >
            <Play size={13} />
          </button>
        ))}
      <button
        type="button"
        onClick={() => openUrl(site.url).catch(notifyError)}
        className={noServer ? "rounded-lg p-1.5 text-warn hover:bg-surface" : "rounded-lg p-1.5 text-muted hover:bg-surface hover:text-accent-text"}
        title={noServer ? NO_SERVER_HINT : `Open ${site.url}`}
        aria-label={noServer ? `Open ${site.domain} (${NO_SERVER_HINT})` : `Open ${site.domain}`}
      >
        {noServer ? <TriangleAlert size={14} /> : <ExternalLink size={14} />}
      </button>
      <Menu items={items} label={`More for ${site.name}`} plain />
    </li>
  );
}

/** Whether an element has been on screen at least once (scrolled into its list's view). */
function useSeen(ref: React.RefObject<HTMLElement | null>) {
  const [seen, setSeen] = useState(false);
  useEffect(() => {
    const el = ref.current;
    if (seen || !el) return;
    if (typeof IntersectionObserver === "undefined") {
      setSeen(true);
      return;
    }
    const watch = new IntersectionObserver(([entry]) => entry?.isIntersecting && setSeen(true));
    watch.observe(el);
    return () => watch.disconnect();
  }, [ref, seen]);
  return seen;
}
