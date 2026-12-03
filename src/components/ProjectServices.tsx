import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Check, Copy, Plug } from "lucide-react";
import { api, type ServiceOffer, type Site } from "../lib/api";
import { meet } from "../lib/catalog";
import { useAppStore, notifyError } from "../lib/store";
import { Button } from "./ui";

/** What connecting a service writes, for a title or a review line. */
export function offerDetail(o: ServiceOffer): string {
  const parts = [
    o.lines.length > 0 ? `${o.file}: ${o.lines.map(([k]) => k).join(", ")}` : "",
    ...o.packages,
    ...o.phpExtensions.map((e) => `PHP extension ${e}`),
    o.snippet ? `code to add to ${o.snippet.file}` : "",
  ];
  return parts.filter(Boolean).join(" · ");
}

/** Installs a service that's missing (with what it needs), then connects the project to it. */
export async function connectService(project: string, o: ServiceOffer): Promise<string[]> {
  if (!o.installed) {
    const plan = await api.projectRequirements([[o.service, null]]);
    for (const r of plan) if (r.action.kind === "unavailable") throw new Error(`${r.label}: ${r.action.reason}`);
    await meet(plan);
  }
  return api.bindProjectService(project, o.service);
}

/**
 * A project's other services: Redis, Mailpit, S3 storage, search… The ones its framework
 * knows, and the ones its .env or .env.example names (a cloned project's). Each can be
 * connected in one click: installed when missing, started, its bucket made, the .env written.
 */
export default function ProjectServices({ site }: { site: Site }) {
  const queryClient = useQueryClient();
  const notify = useAppStore((s) => s.notify);
  const offers = useQuery({ queryKey: ["service-offers", site.name], queryFn: () => api.projectServiceOffers(site.name) });
  const refresh = () => {
    for (const key of ["service-offers", "project-facts", "installed", "services", "settings", "sites"]) queryClient.invalidateQueries({ queryKey: [key] });
  };
  const connect = useMutation({
    mutationFn: (o: ServiceOffer) => connectService(site.name, o),
    onSuccess: (lines, o) => {
      notify("info", `${site.name} uses ${o.name} now`, [...lines.slice(0, 8), ...(o.snippet ? [`Add the code shown under ${o.name} to ${o.snippet.file}`] : [])]);
      refresh();
    },
    onError: (e) => {
      notifyError(e);
      offers.refetch();
    },
  });
  const disconnect = useMutation({
    mutationFn: (o: ServiceOffer) => api.unbindProjectService(site.name, o.service),
    onSuccess: (kept, o) => {
      notify(
        "info",
        `${site.name} no longer uses ${o.name}`,
        kept.length > 0 ? [`Kept ${kept.join(", ")}: changed since it was connected`] : [`${o.file} is back to how it was. ${o.name} and its packages stay installed.`],
      );
      refresh();
    },
    onError: notifyError,
  });
  const busyAny = connect.isPending || disconnect.isPending;
  const list = (offers.data ?? []).filter((o) => !o.unavailable || o.bound);
  if (list.length === 0) return null;
  // One service per role: once one is connected, the others for that role step back.
  const taken = new Set(list.filter((o) => o.bound).map((o) => o.role));
  const named = list.filter((o) => o.named && !o.bound);

  return (
    <div className="space-y-1.5">
      <span className="flex items-center justify-between gap-2 text-xs font-medium text-muted">
        Services
        {named.length > 0 && <span className="font-normal">{named.map((o) => o.name).join(", ")} named in its .env</span>}
      </span>
      <ul className="divide-y divide-line/60 rounded-lg border border-line/60">
        {list.map((o) => {
          const busy = connect.isPending && connect.variables?.service === o.service;
          const leaving = disconnect.isPending && disconnect.variables?.service === o.service;
          return (
            <li key={o.service} className="px-3 py-2">
              <div className="flex items-center gap-3">
              <Plug size={14} className="shrink-0 text-muted" aria-hidden />
              <span className="min-w-0 flex-1">
                <span className="block text-sm text-fg">
                  {o.name}
                  <span className="ml-2 text-xs text-muted">{o.roleLabel}</span>
                </span>
                <span className="block truncate text-[11px] text-muted" title={offerDetail(o)}>
                  {o.bound ? `Connected · ${o.file}` : o.installed ? offerDetail(o) : `Not installed: connecting installs it · ${offerDetail(o)}`}
                </span>
              </span>
              {o.bound && (
                <span className="inline-flex items-center gap-1 text-xs font-medium text-ok">
                  <Check size={12} /> Connected
                </span>
              )}
              {o.connected && (
                <Button size="sm" variant="ghost" onClick={() => disconnect.mutate(o)} disabled={busyAny} title={`Put ${o.file}'s lines back as they were before connecting`}>
                  {leaving ? "Disconnecting…" : "Disconnect"}
                </Button>
              )}
              {!o.bound && (
                <Button
                  size="sm"
                  variant={o.named ? "primary" : "secondary"}
                  onClick={() => connect.mutate(o)}
                  disabled={busyAny}
                  title={taken.has(o.role) ? `Another ${o.roleLabel.toLowerCase()} service is connected; this one replaces its lines` : offerDetail(o)}
                >
                  {busy ? "Connecting…" : o.connected ? "Connect again" : "Connect"}
                </Button>
              )}
              </div>
              {o.snippet && (o.bound || o.connected) && (
                <details className="mt-1.5 pl-[26px]">
                  <summary className="cursor-pointer text-[11px] text-muted hover:text-fg">Add to {o.snippet.file}: LampRabit doesn't change your code</summary>
                  <div className="relative mt-1">
                    <pre className="max-h-56 overflow-auto rounded-md border border-line/60 bg-surface-2 p-2 pr-9 font-mono text-[11px] leading-relaxed text-fg">{o.snippet.text}</pre>
                    <Button
                      size="sm"
                      variant="ghost"
                      className="absolute right-1 top-1"
                      onClick={() => navigator.clipboard.writeText(o.snippet!.text).then(() => notify("info", "Code copied"), notifyError)}
                      aria-label={`Copy the code for ${o.snippet.file}`}
                      title="Copy"
                    >
                      <Copy size={13} />
                    </Button>
                  </div>
                </details>
              )}
            </li>
          );
        })}
      </ul>
    </div>
  );
}
