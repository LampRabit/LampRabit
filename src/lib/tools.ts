import { dbClients, mainPorts, type Runtime, type ServiceKind, type Settings, type SitesInfo } from "./api";

/**
 * Where a developer tool opens: its own domain once the hosts file knows it, otherwise
 * the localhost alias (which works without the hosts file).
 */
export function toolUrl(runtime: Runtime, sites: SitesInfo | undefined, mailUi: number | undefined, direct?: number): string | undefined {
  // Mailpit is its own web server too, at mail.test.
  if (runtime === "mailpit") direct = mailUi ?? 0;
  const tool = sites?.tools.find((t) => t.tool === runtime);
  if (!tool) return undefined;
  // A service that's its own web server (pgAdmin, KarotX…) has no localhost/<tool>/ alias:
  // its port is given.
  if (direct !== undefined) return sites?.hostsOk ? tool.url : direct ? `http://localhost:${direct}/` : undefined;
  return sites?.hostsOk ? tool.url : `http://localhost/${runtime}/`;
}

/** The apps that can open a database, installed or not, from their service files' `opens:` (KarotX first). */
export const clientsOf = (db: string): Runtime[] => dbClients.filter((c) => c.opens.some((o) => o.service === db)).map((c) => c.tool);

export type DbKind = ServiceKind;
/** Every database some client opens, in the clients' order. */
export const dbKinds = (): DbKind[] => [...new Set(dbClients.flatMap((c) => c.opens.map((o) => o.service)))];
export const isDbKind = (k: string): k is DbKind => dbClients.some((c) => c.opens.some((o) => o.service === k));

/** The databases a client can open (phpMyAdmin: MariaDB and MySQL). */
export const databasesOf = (client: string): DbKind[] => dbClients.find((c) => c.tool === client)?.opens.map((o) => o.service) ?? [];

/** An installed client's address on one database server, and what opens one database there. */
export interface DbTool {
  tool: Runtime;
  url: string;
  /** Added to `url` to open one database (`{db}`), when the client can. */
  database: string | null;
}

/**
 * The installed apps that open a database server, each with the URL that lands on that
 * server, as their service files' `opens:` say: phpMyAdmin numbers its servers (`{index}`,
 * default database first, as configs.rs writes them), Adminer takes the address (`{port}`),
 * pgAdmin and KarotX have LampRabit's databases in their own lists.
 */
export function dbTools(kind: ServiceKind, sites: SitesInfo | undefined, settings: Settings | undefined): DbTool[] {
  const mailUi = settings?.ports.services["mailpit.ui"];
  const port = mainPorts[kind] ? settings?.ports.services[mainPorts[kind]] : undefined;
  return dbClients.flatMap((c) => {
    const opens = c.opens.find((o) => o.service === kind);
    if (!opens) return [];
    const direct = c.uiPort ? settings?.ports.services[`${c.tool}.${c.uiPort}`] : undefined;
    const url = toolUrl(c.tool, sites, mailUi, direct);
    if (!url) return [];
    const installed = c.opens
      .map((o) => o.service)
      .filter((d) => settings?.versions[d])
      .sort((a, b) => Number(b === settings?.defaultDatabase) - Number(a === settings?.defaultDatabase));
    const index = Math.max(1, installed.indexOf(kind) + 1);
    const path = opens.path.split("{port}").join(String(port ?? "")).split("{index}").join(String(index));
    return [{ tool: c.tool, url: `${url}${path}`, database: opens.database }];
  });
}

/**
 * The tool a database opens in: the one chosen on the Services page (or in Settings) while
 * it's installed, else KarotX, else the first installed.
 */
export const preferredTool = <T extends { tool: Runtime }>(kind: ServiceKind, tools: T[], settings: Settings | undefined) =>
  tools.find((t) => t.tool === settings?.dbClients?.[kind]) ?? tools[0];

/** A project's database in the default tool of the default database server, on that database where the tool can. */
export function databaseUrl(db: string | null | undefined, sites: SitesInfo | undefined, settings: Settings | undefined): string | null {
  const kind = settings?.defaultDatabase ?? "mariadb";
  const tool = preferredTool(kind, dbTools(kind, sites, settings), settings);
  if (!tool) return null;
  // phpMyAdmin and Adminer open a named database (`database:` in their files); the others land on the server.
  return db && tool.database ? `${tool.url}${tool.database.split("{db}").join(encodeURIComponent(db))}` : tool.url;
}
