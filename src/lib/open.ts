import { openUrl as openInBrowser } from "@tauri-apps/plugin-opener";
import { api } from "./api";
import { useAppStore } from "./store";
import { hasWebServer, needsWebServer } from "./webServer";

/**
 * Opens a page in the browser. A .test address gets what answers it ready first: the web
 * server (started, or told about the domain) and, for a tool's domain, the service behind it
 * (KarotX, pgAdmin and its PostgreSQL, a database for phpMyAdmin). Without that, a link
 * that looks fine lands on "service unavailable".
 *
 * With no web server installed at all, nothing can answer such an address: the "install a
 * web server" dialog opens instead of a browser tab that can't load.
 */
export const openUrl = async (url: string) => {
  if (await serverMissing(url)) {
    useAppStore.getState().askWebServer({ url });
    return;
  }
  // A service that has to start first can take a while (pgAdmin, Neo4j); say so instead of nothing happening.
  const slow = setTimeout(() => useAppStore.getState().notify("info", `Getting ${hostOf(url)} ready…`), 700);
  return Promise.resolve()
    .then(() => api.prepareUrl(url))
    .then(
      (started) => {
        if (started?.length) useAppStore.getState().notify("info", `Started ${started.join(" and ")} to open ${hostOf(url)}`);
      },
      () => {},
    )
    .finally(() => clearTimeout(slow))
    .then(() => openInBrowser(url));
};

/** Whether the URL needs a web server and none is installed. Unknown (an error) counts as fine. */
async function serverMissing(url: string): Promise<boolean> {
  try {
    const settings = await api.getSettings();
    if (!needsWebServer(url, settings.tld)) return false;
    return !hasWebServer(await api.listServices());
  } catch {
    return false;
  }
}

const hostOf = (url: string) => url.replace(/^[a-z]+:\/\//, "").split(/[/?#]/)[0];
