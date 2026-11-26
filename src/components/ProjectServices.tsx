import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Check, Plug } from "lucide-react";
import { api, type ServiceOffer, type Site } from "../lib/api";
import { meet } from "../lib/catalog";
import { useAppStore, notifyError } from "../lib/store";
import { Button } from "./ui";

/** What connecting a service writes, for a title or a review line. */
export function offerDetail(o: ServiceOffer): string {
  const parts = [o.lines.length > 0 ? `${o.file}: ${o.lines.map(([k]) => k).join(", ")}` : "", ...o.packages, ...o.phpExtensions.map((e) => `PHP extension ${e}`)];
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
  const connect = useMutation({
    mutationFn: (o: ServiceOffer) => connectService(site.name, o),
    onSuccess: (lines, o) => {
      notify("info", `${site.name} uses ${o.name} now`, lines.slice(0, 8));
      for (const key of ["service-offers", "project-facts", "installed", "services", "settings", "sites"]) queryClient.invalidateQueries({ queryKey: [key] });
    },
    onError: (e) => {
      notifyError(e);
      offers.refetch();
    },
  });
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
          return (
            <li key={o.service} className="flex items-center gap-3 px-3 py-2">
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
              {o.bound ? (
                <span className="inline-flex items-center gap-1 text-xs font-medium text-ok">
                  <Check size={12} /> Connected
                </span>
              ) : (
                <Button
                  size="sm"
                  variant={o.named ? "primary" : "secondary"}
                  onClick={() => connect.mutate(o)}
                  disabled={connect.isPending}
                  title={taken.has(o.role) ? `Another ${o.roleLabel.toLowerCase()} service is connected; this one replaces its lines` : offerDetail(o)}
                >
                  {busy ? "Connecting…" : "Connect"}
                </Button>
              )}
            </li>
          );
        })}
      </ul>
    </div>
  );
}
