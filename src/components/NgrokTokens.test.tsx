// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import type { NgrokToken } from "../lib/api";

/**
 * Several ngrok authtokens under names, one the default; adding one without ngrok installed
 * asks for ngrok first instead of saving it. The page never sees a token, only its last four.
 */

const calls: { cmd: string; args: unknown[] }[] = [];
let ngrokInstalled = true;
let tokens: NgrokToken[] = [];
const record =
  (cmd: string, result: unknown = undefined) =>
  (...args: unknown[]) => {
    calls.push({ cmd, args });
    return Promise.resolve(typeof result === "function" ? (result as (...a: unknown[]) => unknown)(...args) : result);
  };

vi.mock("../lib/api", async (importOriginal) => {
  const original = await importOriginal<typeof import("../lib/api")>();
  const table: Record<string, unknown> = {
    ngrokTokens: record("ngrokTokens", () => tokens),
    installedRuntimes: record("installedRuntimes", () => (ngrokInstalled ? [{ runtime: "ngrok", active: "3-stable", versions: ["3-stable"] }] : [])),
  };
  return { ...original, api: new Proxy({}, { get: (_, name: string) => table[name] ?? record(name) }) };
});

const { default: NgrokTokens } = await import("./NgrokTokens");

function show(onServicesPage = false) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={client}>
      <NgrokTokens onServicesPage={onServicesPage} />
    </QueryClientProvider>,
  );
}

afterEach(() => {
  cleanup();
  calls.length = 0;
  ngrokInstalled = true;
  tokens = [];
});

describe("NgrokTokens", () => {
  it("lists saved tokens by name and last four, with the default marked", async () => {
    tokens = [
      { id: "a", label: "Work", last4: "WXYZ", default: true },
      { id: "b", label: "Personal", last4: "1234", default: false },
    ];
    show();
    expect(await screen.findByText("Work")).toBeTruthy();
    expect(screen.getByText("••••1234")).toBeTruthy();
    expect(screen.getByText("Default")).toBeTruthy();
    // Only the other one can be made the default.
    expect(screen.getAllByRole("button", { name: "Make default" })).toHaveLength(1);
    await userEvent.click(screen.getByRole("button", { name: "Make default" }));
    expect(calls.find((c) => c.cmd === "setDefaultNgrokToken")?.args).toEqual(["b"]);
  });

  it("adds a named token", async () => {
    show();
    await screen.findByLabelText("Ngrok authtoken");
    await userEvent.type(screen.getByLabelText("Token name"), "Work");
    await userEvent.type(screen.getByLabelText("Ngrok authtoken"), "2abcDEFghiJKLmnoPQRstuVWX_yz0123");
    await userEvent.click(screen.getByRole("button", { name: /Add/ }));
    expect(calls.find((c) => c.cmd === "addNgrokToken")?.args).toEqual(["Work", "2abcDEFghiJKLmnoPQRstuVWX_yz0123"]);
  });

  it("asks for ngrok first when it isn't installed, and saves nothing", async () => {
    ngrokInstalled = false;
    show();
    await screen.findByLabelText("Ngrok authtoken");
    // Let the installed list arrive.
    await new Promise((r) => setTimeout(r, 0));
    await userEvent.type(screen.getByLabelText("Token name"), "Work");
    await userEvent.type(screen.getByLabelText("Ngrok authtoken"), "2abcDEFghiJKLmnoPQRstuVWX_yz0123");
    await userEvent.click(screen.getByRole("button", { name: /Add/ }));
    expect(screen.getByRole("alert").textContent).toMatch(/Ngrok isn't installed/);
    expect(screen.getByRole("button", { name: "Install Ngrok" })).toBeTruthy();
    expect(calls.some((c) => c.cmd === "addNgrokToken")).toBe(false);
  });

  it("asks before removing a token from the keychain", async () => {
    tokens = [{ id: "a", label: "Work", last4: "WXYZ", default: true }];
    show();
    await userEvent.click(await screen.findByRole("button", { name: "Remove Work" }));
    expect(calls.some((c) => c.cmd === "removeNgrokToken")).toBe(false);
    expect(screen.getByText("Remove from the keychain?")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Remove" }));
    expect(calls.find((c) => c.cmd === "removeNgrokToken")?.args).toEqual(["a"]);
  });
});
