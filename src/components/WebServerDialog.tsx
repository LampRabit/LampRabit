import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import clsx from "clsx";
import { TriangleAlert } from "lucide-react";
import Dialog from "./Dialog";
import { Button } from "./ui";
import { tileFor } from "./runtimes";
import { api, runtimeLabels, type Server } from "../lib/api";
import { installKey, notifyError, useAppStore } from "../lib/store";
import { openUrl } from "../lib/open";
import { directUrl, OFFERED_SERVERS } from "../lib/webServer";

const blurbs: Record<string, string> = {
  apache: "The usual choice for PHP: reads .htaccess files, so WordPress and Laravel work as they are.",
  nginx: "Fast and light. Ignores .htaccess; LampRabit writes its rules for your projects.",
  caddy: "Simple, with HTTPS built in. A good fit for apps that run their own server.",
};

/**
 * Asks for a web server when an Open can't work without one: projects, phpMyAdmin and every
 * tool's .test address go through it. Installs the one picked, makes it the web server in
 * use and opens what was asked for. Mounted only while open.
 */
export default function WebServerDialog({ url, onClose }: { url?: string; onClose: () => void }) {
  const queryClient = useQueryClient();
  const notify = useAppStore((s) => s.notify);
  const installs = useAppStore((s) => s.installs);
  const [pick, setPick] = useState<Server>("apache");
  const sites = useQuery({ queryKey: ["sites"], queryFn: api.listSites });
  const host = url?.replace(/^[a-z]+:\/\//i, "").split(/[/?#]/)[0];
  // Mailpit, KarotX, pgAdmin… also answer on their own port: that works right now.
  const direct = url ? directUrl(url, sites.data?.tools) : null;

  const install = useMutation({
    mutationFn: async (server: Server) => {
      const [release] = await api.runtimeCatalog(server);
      if (!release) throw new Error(`No ${runtimeLabels[server]} download for this computer. Try another web server, or check your connection.`);
      await api.installRuntime(release);
      await api.setActiveVersion(server, release.version);
      // None was installed, so the enabled list only named servers that aren't there.
      const settings = await api.getSettings();
      if (settings.webServers.length !== 1 || settings.webServers[0] !== server) await api.saveSettings({ ...settings, webServers: [server] });
    },
    onSuccess: (_, server) => {
      notify("info", `${runtimeLabels[server]} is installed and serves your projects and tools`);
      onClose();
      // Opening starts the new server first (prepareUrl).
      if (url) openUrl(url).catch(notifyError);
    },
    onError: notifyError,
    onSettled: () => {
      for (const key of ["installed", "services", "settings", "sites"]) queryClient.invalidateQueries({ queryKey: [key] });
    },
  });

  // The download's progress, from the install events.
  const progress = Object.entries(installs).find(([k]) => k.startsWith(installKey(pick, "")))?.[1];
  const percent = progress?.total ? Math.round((progress.downloaded / progress.total) * 100) : null;
  const busyText = progress?.stage === "downloading" && percent != null ? `Downloading ${percent}%…` : `Installing ${runtimeLabels[pick]}…`;

  return (
    <Dialog
      open
      onClose={() => !install.isPending && onClose()}
      title="Install a web server first"
      icon={<TriangleAlert size={18} className="text-warn" />}
      width="max-w-xl"
      footer={
        <>
          <Button onClick={onClose} disabled={install.isPending}>
            Not now
          </Button>
          {direct && (
            <Button
              onClick={() => {
                onClose();
                openUrl(direct).catch(notifyError);
              }}
              disabled={install.isPending}
              title={`Opens ${direct}, without the .test address`}
            >
              Open on localhost:{direct.match(/:(\d+)/)?.[1]} instead
            </Button>
          )}
          <Button variant="primary" onClick={() => install.mutate(pick)} disabled={install.isPending} data-autofocus>
            {install.isPending ? busyText : url ? `Install ${runtimeLabels[pick]} and open` : `Install ${runtimeLabels[pick]}`}
          </Button>
        </>
      }
    >
      <p className="text-sm">
        {host ? (
          <>
            <span className="font-medium">{host}</span> opens through a web server, and none is installed.
          </>
        ) : (
          "No web server is installed."
        )}{" "}
        Your projects, phpMyAdmin, Adminer, Mailpit's inbox and every tool's .test address need one. Pick one to install:
      </p>
      <div role="radiogroup" aria-label="Web server" className="mt-4 space-y-2">
        {OFFERED_SERVERS.map((server) => {
          const tile = tileFor(server);
          const on = pick === server;
          return (
            <button
              key={server}
              type="button"
              role="radio"
              aria-checked={on}
              disabled={install.isPending}
              onClick={() => setPick(server)}
              className={clsx(
                "flex w-full items-center gap-3 rounded-xl border px-3 py-2.5 text-left transition-colors disabled:opacity-60",
                on ? "border-accent bg-accent-soft/40" : "border-line hover:bg-surface-2",
              )}
            >
              <span className={clsx("flex size-8 shrink-0 items-center justify-center rounded-lg", tile.className)} aria-hidden>
                {tile.icon(16)}
              </span>
              <span className="min-w-0 flex-1">
                <span className="block text-sm font-medium">
                  {runtimeLabels[server]}
                  {server === "apache" && <span className="ml-2 text-xs font-normal text-muted">Recommended</span>}
                </span>
                <span className="block text-xs text-muted">{blurbs[server]}</span>
              </span>
              <span className={clsx("size-4 shrink-0 rounded-full border-2", on ? "border-accent bg-accent shadow-[inset_0_0_0_2px_var(--surface)]" : "border-line")} aria-hidden />
            </button>
          );
        })}
      </div>
      <p className="mt-3 text-xs text-muted">You can add another web server, or switch, later on the Services page and in Settings.</p>
    </Dialog>
  );
}
