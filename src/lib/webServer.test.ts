import { describe, expect, it } from "vitest";
import type { ServiceInfo } from "./api";
import { directUrl, hasWebServer, needsWebServer } from "./webServer";

const service = (kind: string, installed: boolean) => ({ kind, installed }) as unknown as ServiceInfo;

describe("needsWebServer", () => {
  it("is true for .test domains and the localhost/<tool>/ alias", () => {
    expect(needsWebServer("https://phpmyadmin.test/?server=1", "test")).toBe(true);
    expect(needsWebServer("https://blog.test/", "test")).toBe(true);
    expect(needsWebServer("http://localhost/phpmyadmin/", "test")).toBe(true);
    expect(needsWebServer("http://127.0.0.1/", "test")).toBe(true);
  });

  it("is false for a tool's own port and for outside pages", () => {
    expect(needsWebServer("http://localhost:8025/", "test")).toBe(false);
    expect(needsWebServer("https://github.com/LampRabit/LampRabit", "test")).toBe(false);
    expect(needsWebServer("https://blog.test/", "local")).toBe(false);
  });
});

describe("hasWebServer", () => {
  it("counts only installed web servers", () => {
    expect(hasWebServer([service("mariadb", true), service("apache", false)])).toBe(false);
    expect(hasWebServer([service("mariadb", true), service("caddy", true)])).toBe(true);
  });
});

describe("directUrl", () => {
  const tools = [
    { domain: "mail.test", proxy: "http://127.0.0.1:8025/" },
    { domain: "phpmyadmin.test", proxy: null },
  ];
  it("gives the tool's own port, keeping the path", () => {
    expect(directUrl("https://mail.test/", tools)).toBe("http://localhost:8025/");
    expect(directUrl("https://mail.test/view/1?x=2", tools)).toBe("http://localhost:8025/view/1?x=2");
  });
  it("is null for tools the web server serves", () => {
    expect(directUrl("https://phpmyadmin.test/", tools)).toBeNull();
    expect(directUrl("https://blog.test/", tools)).toBeNull();
  });
});
