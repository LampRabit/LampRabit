import { useQuery } from "@tanstack/react-query";
import { allServers, api, type Server, type ServiceInfo } from "./api";

/**
 * The web servers offered when none is installed, the usual choice first. FrankenPHP stays
 * on the Services page: it's a PHP app server more than a general one.
 */
export const OFFERED_SERVERS: Server[] = ["apache", "nginx", "caddy"];

/** The tooltip and button text on an Open that can't work yet. */
export const NO_SERVER_HINT = "Needs a web server: install Apache, Nginx or Caddy first";

export const hasWebServer = (services: ServiceInfo[]) => services.some((s) => (allServers as string[]).includes(s.kind) && s.installed);

/**
 * Whether a URL only answers through a web server: a .test domain (projects, phpMyAdmin,
 * mail.test…) or a tool's localhost/<tool>/ alias. A port of its own (localhost:8025,
 * Mailpit's) answers without one.
 */
export function needsWebServer(url: string, tld: string): boolean {
  const authority = url.replace(/^[a-z]+:\/\//i, "").split(/[/?#]/)[0].toLowerCase();
  const host = authority.replace(/:\d+$/, "");
  if (tld && host.endsWith(`.${tld}`)) return true;
  return (host === "localhost" || host === "127.0.0.1") && authority === host;
}

/** Where a tool also answers on its own port, so it can open without a web server (Mailpit, KarotX, pgAdmin). */
export function directUrl(url: string, tools: { domain: string; proxy: string | null }[] | undefined): string | null {
  const rest = url.replace(/^[a-z]+:\/\//i, "");
  const host = rest.split(/[/?#:]/)[0].toLowerCase();
  const tool = tools?.find((t) => t.domain === host);
  const port = tool?.proxy?.replace(/\/$/, "").match(/:(\d+)$/)?.[1];
  if (!port) return null;
  const path = rest.slice(rest.split(/[/?#]/)[0].length) || "/";
  return `http://localhost:${port}${path}`;
}

/**
 * True once the services have loaded and no web server is installed (false while loading,
 * so no warning flashes on start).
 */
export function useNoWebServer(): boolean {
  const services = useQuery({ queryKey: ["services"], queryFn: api.listServices });
  return !!services.data && !hasWebServer(services.data);
}
