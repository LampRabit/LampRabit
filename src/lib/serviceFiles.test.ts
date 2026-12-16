import { describe, expect, it } from "vitest";
import type { ServiceMenuFile } from "./api";
import { fileMenuLabel } from "./serviceFiles";

const log: ServiceMenuFile = { role: "log", label: "x.log", path: "/logs/x.log" };

describe("fileMenuLabel", () => {
  it("names the one config file or folder plainly", () => {
    const conf: ServiceMenuFile = { role: "config", label: "redis.conf", path: "/etc/redis.conf" };
    const data: ServiceMenuFile = { role: "folder", label: "mailpit", path: "/data/mailpit" };
    expect(fileMenuLabel(conf, [conf, log], false)).toBe("Open config file");
    expect(fileMenuLabel(data, [data, log], false)).toBe("Open data folder");
    expect(fileMenuLabel(log, [conf, log], false)).toBe("Open error log");
  });

  it("names each file when a service has several", () => {
    const a: ServiceMenuFile = { role: "config", label: "postgresql.conf", path: "/d/postgresql.conf" };
    const b: ServiceMenuFile = { role: "config", label: "pg_hba.conf (who may connect)", path: "/d/pg_hba.conf" };
    expect(fileMenuLabel(b, [a, b, log], false)).toBe("Open pg_hba.conf (who may connect)");
  });

  it("calls an outside copy's log its own", () => {
    expect(fileMenuLabel(log, [log], true)).toBe("Open its log");
  });
});
