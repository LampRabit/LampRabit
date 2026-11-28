import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { KeyRound, Plus } from "lucide-react";
import clsx from "clsx";
import { api, type NgrokToken } from "../lib/api";
import { useAppStore, notifyError } from "../lib/store";
import { openUrl } from "../lib/open";
import { Button, Card, Pill, inputClass } from "./ui";

/**
 * Saved ngrok authtokens: several, each under a name, one of them the default a share uses.
 * The tokens themselves go to the system keychain (Windows Credential Manager, macOS
 * Keychain, the Secret Service on Linux) and never come back to the page: it only sees a
 * name and the last four characters. Shown on ngrok's Services page and in Settings → Sharing.
 */
export default function NgrokTokens({ onServicesPage = false }: { onServicesPage?: boolean }) {
  const queryClient = useQueryClient();
  const notify = useAppStore((s) => s.notify);
  const openService = useAppStore((s) => s.openService);
  const tokens = useQuery({ queryKey: ["ngrok-tokens"], queryFn: api.ngrokTokens });
  const installed = useQuery({ queryKey: ["installed"], queryFn: api.installedRuntimes });
  const hasNgrok = !!installed.data?.find((i) => i.runtime === "ngrok")?.active;
  const [label, setLabel] = useState("");
  const [token, setToken] = useState("");
  // Adding without ngrok installed asks for it first instead of saving a token nothing uses.
  const [askInstall, setAskInstall] = useState(false);
  const [removing, setRemoving] = useState<string | null>(null);
  const list = tokens.data ?? [];
  const refresh = () => queryClient.invalidateQueries({ queryKey: ["ngrok-tokens"] });

  const add = useMutation({
    mutationFn: () => api.addNgrokToken(label.trim(), token.trim()),
    onSuccess: () => {
      notify("info", `${label.trim()} saved to your system keychain`);
      setLabel("");
      setToken("");
      refresh();
    },
    onError: notifyError,
  });
  const remove = useMutation({
    mutationFn: (t: NgrokToken) => api.removeNgrokToken(t.id),
    onSuccess: (_, t) => {
      notify("info", `${t.label} removed from your system keychain`);
      setRemoving(null);
      refresh();
    },
    onError: notifyError,
  });
  const makeDefault = useMutation({ mutationFn: (t: NgrokToken) => api.setDefaultNgrokToken(t.id), onSuccess: refresh, onError: notifyError });

  const submit = () => {
    if (!hasNgrok) {
      setAskInstall(true);
      return;
    }
    add.mutate();
  };

  const body = (
    <>
      {list.length > 0 && (
        <ul className="mb-4 divide-y divide-line rounded-xl border border-line" aria-label="Saved ngrok tokens">
          {list.map((t) => (
            <li key={t.id} className="flex flex-wrap items-center gap-3 px-3 py-2.5 text-sm">
              <KeyRound size={15} className="shrink-0 text-muted" />
              <span className="font-medium">{t.label}</span>
              <span className="font-mono text-xs text-muted" aria-label={`ends in ${t.last4}`}>
                ••••{t.last4}
              </span>
              {t.default && <Pill tone="muted">Default</Pill>}
              <span className="flex-1" />
              {removing === t.id ? (
                <>
                  <span className="text-xs text-muted">Remove from the keychain?</span>
                  <Button size="sm" variant="danger" onClick={() => remove.mutate(t)} disabled={remove.isPending}>
                    Remove
                  </Button>
                  <Button size="sm" onClick={() => setRemoving(null)}>
                    Cancel
                  </Button>
                </>
              ) : (
                <>
                  {!t.default && list.length > 1 && (
                    <Button size="sm" onClick={() => makeDefault.mutate(t)} disabled={makeDefault.isPending}>
                      Make default
                    </Button>
                  )}
                  <Button size="sm" onClick={() => setRemoving(t.id)} aria-label={`Remove ${t.label}`}>
                    Remove
                  </Button>
                </>
              )}
            </li>
          ))}
        </ul>
      )}
      <form
        className="flex flex-wrap gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          submit();
        }}
      >
        <input
          className={clsx(inputClass, "w-40 flex-none")}
          placeholder={list.length === 0 ? "Default" : "Name, e.g. Work"}
          value={label}
          onChange={(e) => setLabel(e.target.value)}
          maxLength={40}
          aria-label="Token name"
        />
        <input
          type="password"
          className={clsx(inputClass, "min-w-48 flex-1")}
          placeholder="Paste an authtoken"
          value={token}
          onChange={(e) => {
            setToken(e.target.value);
            setAskInstall(false);
          }}
          autoComplete="off"
          aria-label="Ngrok authtoken"
        />
        <Button type="submit" variant="primary" className="h-auto" disabled={!label.trim() || !token.trim() || add.isPending}>
          <Plus size={15} /> Add
        </Button>
      </form>
      {askInstall && (
        <div role="alert" className="mt-3 flex flex-wrap items-center gap-3 rounded-xl border border-warn/40 bg-warn/10 px-3 py-2.5 text-sm">
          <span className="flex-1">Ngrok isn't installed yet. Install it{onServicesPage ? " above" : ""} first; its tokens are only used by it.</span>
          {!onServicesPage && (
            <Button size="sm" variant="primary" onClick={() => openService("ngrok")}>
              Install Ngrok
            </Button>
          )}
        </div>
      )}
      <p className="mt-3 text-xs text-muted">
        Tokens are kept in your system keychain, never in LampRabit's files. Get one free at{" "}
        <button type="button" className="text-accent hover:underline" onClick={() => openUrl("https://dashboard.ngrok.com/get-started/your-authtoken")}>
          dashboard.ngrok.com
        </button>
        . With several, Share asks which one to use; the free plan gives one random URL per token at a time.
      </p>
    </>
  );

  if (!onServicesPage) return body;
  return (
    <Card className="mb-5 p-5">
      <div className="mb-3 flex items-center gap-2">
        <KeyRound size={18} className="text-muted" />
        <h2 className="font-medium">Authtokens</h2>
      </div>
      {body}
    </Card>
  );
}
