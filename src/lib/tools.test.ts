// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { applyCatalog, type RuntimeCatalog, type Settings, type SitesInfo } from "./api";
import { clientsOf, databaseUrl, databasesOf, dbKinds, dbTools, preferredTool } from "./tools";
import fixtures from "../../scripts/screenshots/fixtures.json";

// The real catalog, as the app loads it before its first render: the clients come from the
// service files' `opens:`.
applyCatalog(fixtures.catalog as unknown as RuntimeCatalog);

const sites = { hostsOk: true, tools: ["phpmyadmin", "adminer", "karotx"].map((tool) => ({ tool, url: `https://${tool}.test/` })) } as unknown as SitesInfo;
const settings = { defaultDatabase: "mariadb", versions: { mariadb: "11.8" }, ports: { services: { "mariadb.mysql": 3306, "karotx.http": 8090 } } } as unknown as Settings;
const choosing = (tool: string) => ({ ...settings, dbClients: { mariadb: tool } }) as Settings;

describe("database tools", () => {
  it("opens the default chosen for the database, KarotX until one is chosen", () => {
    const tools = dbTools("mariadb", sites, settings);
    expect(tools.map((t) => t.tool)).toEqual(["karotx", "phpmyadmin", "adminer"]);
    expect(preferredTool("mariadb", tools, settings)?.tool).toBe("karotx");
    expect(preferredTool("mariadb", tools, choosing("adminer"))?.tool).toBe("adminer");
    expect(databaseUrl("shop", sites, choosing("adminer"))).toBe("https://adminer.test/?server=127.0.0.1:3306&username=root&db=shop");
    expect(databaseUrl("shop", sites, choosing("phpmyadmin"))).toBe("https://phpmyadmin.test/?server=1&db=shop");
    // A chosen app that was removed falls back to KarotX.
    expect(preferredTool("mariadb", tools, choosing("pgadmin"))?.tool).toBe("karotx");
  });

  it("knows which databases each client opens", () => {
    expect(databasesOf("phpmyadmin")).toEqual(["mariadb", "mysql"]);
    expect(databasesOf("karotx")).toEqual(["mariadb", "mysql", "postgres", "mongodb", "redis"]);
    expect(databasesOf("apache")).toEqual([]);
    expect(clientsOf("postgres")[0]).toBe("karotx");
    expect(clientsOf("postgres")).toEqual(expect.arrayContaining(["pgadmin", "phppgadmin", "adminer"]));
    expect(clientsOf("redis")).toEqual(["karotx", "phpredisadmin"]);
    expect(dbKinds()).toEqual(expect.arrayContaining(["mariadb", "mysql", "postgres", "mongodb", "redis"]));
  });

  it("puts PostgreSQL's address into Adminer's link", () => {
    const pg = { ...settings, versions: { postgres: "18" }, ports: { services: { "postgres.postgres": 5432 } } } as unknown as Settings;
    const withAdminer = { hostsOk: true, tools: [{ tool: "adminer", url: "https://adminer.test/" }] } as unknown as SitesInfo;
    expect(dbTools("postgres", withAdminer, pg)).toEqual([{ tool: "adminer", url: "https://adminer.test/?pgsql=127.0.0.1:5432&username=root&db=postgres", database: null }]);
  });
});
