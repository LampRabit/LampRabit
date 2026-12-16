import type { ServiceMenuFile } from "./api";
/** A menu line for one of a service's files: "Open config file" when it has just one,
 * its name when it has several (postgresql.conf, pg_hba.conf). */
export function fileMenuLabel(f: ServiceMenuFile, all: ServiceMenuFile[], systemInstall: boolean): string {
  if (f.role === "log") return systemInstall ? "Open its log" : "Open error log";
  if (all.filter((x) => x.role !== "log").length > 1) return `Open ${f.label}`;
  return f.role === "folder" ? "Open data folder" : "Open config file";
}
