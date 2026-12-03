// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import type { ServiceOffer, Site } from "../lib/api";

/**
 * A project's services on its Overview: Connect writes the lines, Disconnect puts them back
 * (only for what LampRabit connected), and code for the project's own files is shown to copy,
 * never written.
 */

const calls: { cmd: string; args: unknown[] }[] = [];
let offers: ServiceOffer[] = [];
const record =
  (cmd: string, result: unknown = undefined) =>
  (...args: unknown[]) => {
    calls.push({ cmd, args });
    return Promise.resolve(typeof result === "function" ? (result as (...a: unknown[]) => unknown)(...args) : result);
  };

vi.mock("../lib/api", async (importOriginal) => {
  const original = await importOriginal<typeof import("../lib/api")>();
  const table: Record<string, unknown> = {
    projectServiceOffers: record("projectServiceOffers", () => offers),
    bindProjectService: record("bindProjectService", () => ["REDIS_URL=redis://127.0.0.1:6379"]),
    unbindProjectService: record("unbindProjectService", () => []),
  };
  return { ...original, api: new Proxy({}, { get: (_, name: string) => table[name] ?? record(name) }) };
});

const { default: ProjectServices } = await import("./ProjectServices");

const offer = (o: Partial<ServiceOffer>): ServiceOffer => ({
  service: "redis",
  name: "Redis",
  role: "cache",
  roleLabel: "Cache, queues and sessions",
  installed: true,
  unavailable: null,
  bound: false,
  named: false,
  file: ".env",
  lines: [["REDIS_URL", "redis://127.0.0.1:6379"]],
  packages: ["pip: redis"],
  phpExtensions: [],
  connected: false,
  snippet: { file: "settings.py", text: 'CACHES = {"default": {"LOCATION": os.environ["REDIS_URL"]}}' },
  ...o,
});

function show() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={client}>
      <ProjectServices site={{ name: "shop" } as Site} />
    </QueryClientProvider>,
  );
}

afterEach(() => {
  cleanup();
  calls.length = 0;
  offers = [];
});

describe("ProjectServices", () => {
  it("connects a service and says the code is the project's to add", async () => {
    offers = [offer({})];
    show();
    expect(await screen.findByText(/code to add to settings.py/)).toBeTruthy();
    expect(screen.queryByText("Disconnect")).toBeNull();
    expect(screen.queryByText(/Add to settings.py/)).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Connect" }));
    expect(calls.some((c) => c.cmd === "bindProjectService" && c.args[0] === "shop" && c.args[1] === "redis")).toBe(true);
  });

  it("disconnects what LampRabit connected and shows the code to copy", async () => {
    offers = [offer({ bound: true, connected: true })];
    show();
    expect(await screen.findByText("Connected")).toBeTruthy();
    expect(screen.getByText(/Add to settings.py/)).toBeTruthy();
    expect(screen.getByText(/os.environ\["REDIS_URL"\]/)).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Disconnect" }));
    expect(calls.some((c) => c.cmd === "unbindProjectService" && c.args[1] === "redis")).toBe(true);
  });

  it("offers no Disconnect for lines it didn't write", async () => {
    offers = [offer({ bound: true, connected: false, snippet: null })];
    show();
    expect(await screen.findByText("Connected")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Disconnect" })).toBeNull();
  });
});
