//! Public tunnels (ngrok, Cloudflare).

use crate::*;

/// Shares a site (by folder name) or a local port on a public URL.
#[tauri::command]
pub(crate) async fn tunnel_start(
    app: AppHandle,
    state: State<'_, AppState>,
    provider: tunnels::Provider,
    site: Option<String>,
    port: Option<u16>,
    // Which saved ngrok token (an id); None uses the default one.
    ngrok_token: Option<String>,
) -> Result<tunnels::Tunnel> {
    let (settings, layout) = state.snapshot().await;
    // A menu opened before a token was removed can still offer it.
    if let Some(id) = &ngrok_token
        && !settings.ngrok_tokens.iter().any(|t| &t.id == id) {
            return Err(Error::msg("That ngrok token was removed. Share again and pick another one."));
        }
    let site = match site {
        Some(name) => Some(
            sites::served(&settings, &layout)
                .into_iter()
                .find(|s| s.name == name)
                .ok_or_else(|| Error::msg(format!("No site called {name}")))?,
        ),
        None => None,
    };
    if let Some(s) = &site {
        let kind = server_kind(s.server);
        if !state.supervisor.is_running(kind).await {
            return Err(Error::msg(format!("Start {} first; the tunnel forwards to it.", kind.label())));
        }
    }
    state.tunnels.start(&app, &settings, &layout, provider, site.as_ref(), port, ngrok_token.as_deref()).await
}

#[tauri::command]
pub(crate) async fn tunnel_stop(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<()> {
    state.tunnels.stop(&app, &id).await;
    Ok(())
}

#[tauri::command]
pub(crate) async fn tunnel_list(state: State<'_, AppState>) -> Result<Vec<tunnels::Tunnel>> {
    Ok(state.tunnels.list().await)
}

/// Whether Cloudflare is connected (`cloudflared tunnel login` done) for sharing on your domain.
#[tauri::command]
pub(crate) fn cloudflare_connected() -> bool {
    tunnels::cloudflare_connected()
}

/// Connects Cloudflare through the browser; returns once the sign-in is finished.
#[tauri::command]
pub(crate) async fn cloudflare_login(app: AppHandle, state: State<'_, AppState>) -> Result<()> {
    let (settings, layout) = state.snapshot().await;
    tunnels::cloudflare_login(&app, &settings, &layout).await
}

/// A saved ngrok authtoken as the pages list it: its name, last four characters, and
/// whether shares use it by default. The token itself never leaves the keychain.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NgrokTokenInfo {
    id: String,
    label: String,
    last4: String,
    default: bool,
}

/// The saved ngrok authtokens. The single token LampRabit kept before becomes "Default".
#[tauri::command]
pub(crate) async fn ngrok_tokens(state: State<'_, AppState>) -> Result<Vec<NgrokTokenInfo>> {
    // Several parts of a page ask at once on first load: one moves the old token, the
    // others then see it moved (not a second "Default").
    static MIGRATING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _one = MIGRATING.lock().await;
    let (settings, _) = state.snapshot().await;
    let settings = match settings.ngrok_tokens.is_empty().then(tunnels::migrate_ngrok_token).flatten() {
        Some(old) => {
            state
                .update_settings(|s| {
                    s.ngrok_default = Some(old.id.clone());
                    s.ngrok_tokens.push(old);
                })
                .await?
        }
        None => settings,
    };
    let default = settings.ngrok_default.clone().or_else(|| settings.ngrok_tokens.first().map(|t| t.id.clone()));
    Ok(settings
        .ngrok_tokens
        .iter()
        .map(|t| NgrokTokenInfo { id: t.id.clone(), label: t.label.clone(), last4: t.last4.clone(), default: default.as_deref() == Some(t.id.as_str()) })
        .collect())
}

/// Saves an ngrok authtoken in the system keychain under a name. Ngrok has to be installed:
/// a token is only of use to it. The first one saved is the default.
#[tauri::command]
pub(crate) async fn add_ngrok_token(app: AppHandle, state: State<'_, AppState>, label: String, token: String) -> Result<()> {
    let _op = state.ops.lock().await;
    let (settings, _) = state.snapshot().await;
    if settings.versions.ngrok.is_none() {
        return Err(Error::msg("Install Ngrok first (Services → Ngrok), then add its authtoken."));
    }
    let (label, token) = (label.trim().to_string(), token.trim().to_string());
    tunnels::check_ngrok_token(&settings, &label, &token)?;
    let saved = tunnels::store_ngrok_token(&label, &token)?;
    state
        .update_settings(|s| {
            if s.ngrok_default.is_none() {
                s.ngrok_default = Some(saved.id.clone());
            }
            s.ngrok_tokens.push(saved);
        })
        .await?;
    logs::system(&app, logs::Level::Info, format!("Ngrok authtoken {label} saved to the system keychain"));
    Ok(())
}

/// Deletes a saved ngrok authtoken from the keychain; the next one becomes the default.
#[tauri::command]
pub(crate) async fn remove_ngrok_token(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<()> {
    let _op = state.ops.lock().await;
    let (settings, _) = state.snapshot().await;
    let label = settings.ngrok_tokens.iter().find(|t| t.id == id).map(|t| t.label.clone()).ok_or_else(|| Error::msg("That token isn't saved any more."))?;
    tunnels::forget_ngrok_token(&id)?;
    state
        .update_settings(|s| {
            s.ngrok_tokens.retain(|t| t.id != id);
            if s.ngrok_default.as_deref() == Some(id.as_str()) {
                s.ngrok_default = s.ngrok_tokens.first().map(|t| t.id.clone());
            }
        })
        .await?;
    logs::system(&app, logs::Level::Info, format!("Ngrok authtoken {label} removed from the system keychain"));
    Ok(())
}

/// Makes a saved ngrok authtoken the one shares use unless another is picked.
#[tauri::command]
pub(crate) async fn set_default_ngrok_token(state: State<'_, AppState>, id: String) -> Result<()> {
    let (settings, _) = state.snapshot().await;
    if !settings.ngrok_tokens.iter().any(|t| t.id == id) {
        return Err(Error::msg("That token isn't saved any more."));
    }
    state.update_settings(|s| s.ngrok_default = Some(id)).await?;
    Ok(())
}
