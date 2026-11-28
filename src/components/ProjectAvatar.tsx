import clsx from "clsx";
import type { AppStatus, Site } from "../lib/api";
import { isActive } from "./ProjectRun";

/**
 * A project's initial (its framework's, else its name's) with a dot while its domain is
 * served by a process (green) or one is starting (amber). Sites and Home show the same.
 */
export default function ProjectAvatar({ site, status, size = "md" }: { site: Site; status?: AppStatus; size?: "sm" | "md" | "lg" }) {
  return (
    <span className="relative shrink-0">
      <span
        className={clsx(
          "flex items-center justify-center bg-surface-2 font-medium text-muted",
          size === "lg" ? "size-12 rounded-xl text-lg" : size === "md" ? "size-9 rounded-lg text-sm" : "size-8 rounded-lg text-sm",
        )}
        aria-hidden
      >
        {(site.framework && site.framework !== "PHP" && site.framework !== "Static" ? site.framework : site.name).charAt(0).toUpperCase()}
      </span>
      {(isActive(status) || site.route) && (
        <span
          className={clsx("absolute -right-0.5 -bottom-0.5 rounded-full border-2 border-surface", size === "lg" ? "size-3.5" : "size-3", site.route || status?.state === "running" ? "bg-ok" : "bg-warn")}
          title={site.route ? `Served from port ${site.route.port}` : "Starting"}
        />
      )}
    </span>
  );
}
