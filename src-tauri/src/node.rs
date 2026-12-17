//! Node.js versions through NVM: nvm-windows on Windows, nvm (nvm-sh) on macOS and Linux.
//! NVM is only installed when the user asks; an existing installation is used as is.
//!
//! The service files say what can be said as data: `services/nvm.yaml` where NVM comes from,
//! where an installed one is and how to run it; `services/node.yaml` which Node versions to
//! offer and which NVM commands install, switch, list and remove them. What stays here is
//! reading NVM's own files (its version folders, nvm-windows' settings.txt and symlink, nvm-sh's
//! default alias), which every project start needs without running NVM.

use std::{path::PathBuf, process::Stdio};

use serde::Serialize;
use tauri::AppHandle;
use tokio::io::{AsyncBufReadExt, BufReader};

use crate::{
    config::Settings,
    error::{Error, Result},
    layout::Layout,
    logs::{self, Level},
    manifest::{self, Ctx, ManagerSource, Manifest},
    procgroup,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeStatus {
    /// "nvm-windows" or "nvm"; None when NVM isn't installed.
    pub manager: Option<&'static str>,
    pub manager_version: Option<String>,
    pub current: Option<String>,
    pub installed: Vec<String>,
    /// Windows: switching versions needs admin rights unless Developer Mode is on.
    pub needs_elevation: bool,
    /// pnpm and Yarn for the default Node version: whether corepack's commands are there.
    pub package_managers: Vec<NodeTool>,
    /// The default Node version ships corepack (Node 25 and later don't; it's added from npm).
    pub corepack: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeTool {
    pub id: &'static str,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeRelease {
    pub version: String,
    pub major: u32,
    /// LTS codename ("Jod"), None for Current releases.
    pub lts: Option<String>,
}

/// An environment variable from the process, or (Windows) from the registry, where a
/// fresh NVM install writes it without the running app seeing it. Service files' `{{env.X}}`
/// read it this way too.
pub fn env_var(name: &str) -> Option<String> {
    if let Ok(v) = std::env::var(name)
        && !v.is_empty() {
            return Some(v);
        }
    #[cfg(windows)]
    for key in [r"HKCU\Environment", r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment"] {
        let mut cmd = std::process::Command::new("reg");
        cmd.args(["query", key, "/v", name]);
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(crate::procgroup::CREATE_NO_WINDOW);
        }
        if let Ok(out) = cmd.output() {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Some(line) = text.lines().find(|l| l.trim_start().starts_with(name)) {
                let value = line.split("REG_").nth(1).and_then(|r| r.split_once(char::is_whitespace)).map(|(_, v)| v.trim().to_string());
                if let Some(v) = value.filter(|v| !v.is_empty()) {
                    return Some(expand(&v));
                }
            }
        }
    }
    None
}

/// Expands %VAR% references (REG_EXPAND_SZ values).
#[cfg(windows)]
fn expand(value: &str) -> String {
    let mut out = String::new();
    let mut rest = value;
    while let Some(start) = rest.find('%') {
        let Some(len) = rest[start + 1..].find('%') else { break };
        out.push_str(&rest[..start]);
        let name = &rest[start + 1..start + 1 + len];
        out.push_str(&std::env::var(name).unwrap_or_else(|_| format!("%{name}%")));
        rest = &rest[start + len + 2..];
    }
    out.push_str(rest);
    out
}

/// node.yaml's `source.manager`: the NVM commands for each job, and where versions are listed.
fn manager() -> &'static ManagerSource {
    manifest::managed("node").and_then(|m| m.source.here()).and_then(|s| s.manager.as_ref()).expect("node.yaml installs through a manager")
}

/// The manager's own service file (nvm.yaml).
fn nvm_manifest() -> &'static Manifest {
    manifest::managed(&manager().with).expect("node.yaml's manager is built in")
}

/// What nvm.yaml is rendered with: it only reads environment variables, so no settings or
/// LampRabit folders are involved.
fn blank() -> (Settings, Layout) {
    (Settings::default(), Layout::new(std::env::temp_dir()))
}

/// The installed NVM (nvm.yaml's `external`): nvm-windows' nvm.exe, nvm-sh's nvm.sh.
fn nvm_location() -> Option<PathBuf> {
    let (settings, layout) = blank();
    nvm_manifest().external_path(&settings, &layout)
}

/// NVM's own folder: NVM_HOME on Windows, NVM_DIR elsewhere.
fn nvm_dir() -> Option<PathBuf> {
    nvm_location().and_then(|p| p.parent().map(PathBuf::from))
}

/// nvm-windows' symlink to the active version, the folder that should answer `node`.
pub fn nvm_symlink() -> Option<PathBuf> {
    if !cfg!(windows) || nvm_location().is_none() {
        return None;
    }
    env_var("NVM_SYMLINK").map(PathBuf::from).filter(|l| !l.as_os_str().is_empty())
}

/// NVM (nvm-windows, or nvm-sh elsewhere) is there to install Node versions with.
pub fn nvm_installed() -> bool {
    nvm_location().is_some()
}

fn developer_mode() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let out = std::process::Command::new("reg")
            .args(["query", r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock", "/v", "AllowDevelopmentWithoutDevLicense"])
            .creation_flags(crate::procgroup::CREATE_NO_WINDOW)
            .output();
        return out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("0x1"));
    }
    #[allow(unreachable_code)]
    false
}

/// Runs an NVM command (nvm.yaml's `nvm` command, then `args`), mirroring its output to the
/// System log. Returns stdout.
async fn nvm(app: &AppHandle, args: &[String]) -> Result<String> {
    if !nvm_installed() {
        return Err(Error::msg("NVM isn't installed"));
    }
    let m = nvm_manifest();
    let c = m.commands.first().ok_or_else(|| Error::msg("nvm.yaml has no nvm command"))?;
    let (settings, layout) = blank();
    let ctx = Ctx::any(m, &settings, &layout);
    let program = ctx.text(&c.program)?.ok_or_else(|| Error::msg("NVM doesn't run on this platform"))?;
    let mut cmd = tokio::process::Command::new(&program);
    cmd.args(ctx.args(&c.args)?).args(args);
    for (key, value) in c.env.iter() {
        if let Some(value) = ctx.text(value)? {
            cmd.env(key, value);
        }
    }
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    procgroup::prepare(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| Error::msg(format!("Couldn't run nvm: {e}")))?;
    let mut out = String::new();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if !line.trim().is_empty() {
            logs::push(app, "system", "output", format!("[nvm] {line}"));
        }
        out.push_str(&line);
        out.push('\n');
    }
    let mut err = String::new();
    let mut elines = BufReader::new(child.stderr.take().unwrap()).lines();
    while let Ok(Some(line)) = elines.next_line().await {
        err.push_str(&line);
        err.push('\n');
    }
    let status = child.wait().await?;
    if !status.success() {
        let msg = if err.trim().is_empty() { out.trim() } else { err.trim() };
        return Err(Error::msg(format!("nvm {} failed: {msg}", args.join(" "))));
    }
    Ok(out)
}

/// Version numbers in nvm's list output (either flavour), without the "v".
fn parse_versions(text: &str) -> (Vec<String>, Option<String>) {
    let mut versions = Vec::new();
    let mut current = None;
    for line in text.lines() {
        // nvm-sh alias lines ("default -> 20 (-> v20.1.0)") aren't installations.
        if line.contains("default") || line.contains("node ->") || line.contains("stable") || line.contains("lts/") {
            continue;
        }
        let marked = line.contains('*') || line.trim_start().starts_with("->");
        let Some(v) = line
            .split(|c: char| c.is_whitespace() || c == '(')
            .map(|t| t.trim_start_matches('v'))
            .find(|t| t.split('.').count() == 3 && t.split('.').all(|p| p.parse::<u32>().is_ok()))
        else {
            continue;
        };
        if marked {
            current = Some(v.to_string());
        }
        if !versions.iter().any(|x| x == v) {
            versions.push(v.to_string());
        }
    }
    (versions, current)
}

pub async fn status(app: &AppHandle) -> NodeStatus {
    if !nvm_installed() {
        return NodeStatus { manager: None, manager_version: None, current: None, installed: vec![], needs_elevation: false, package_managers: vec![], corepack: false };
    }
    let manager_name = if cfg!(windows) { "nvm-windows" } else { "nvm" };
    let args = |list: &[manifest::Arg]| ManagerSource::args(list, "");
    let mgr = manager();
    let manager_version = nvm(app, &args(&mgr.version)).await.ok().map(|v| v.trim().to_string());
    let list = nvm(app, &args(&mgr.installed)).await.unwrap_or_default();
    let (installed, mut current) = parse_versions(&list);
    if current.is_none() {
        current = nvm(app, &args(&mgr.current)).await.ok().map(|c| c.trim().trim_start_matches('v').to_string()).filter(|c| c.contains('.'));
    }
    let bin = for_project(None, std::path::Path::new(".")).ok().map(|(_, bin)| bin);
    let has = |name: &str| bin.as_ref().is_some_and(|b| b.join(if cfg!(windows) { format!("{name}.cmd") } else { name.to_string() }).exists());
    NodeStatus {
        manager: Some(manager_name),
        manager_version,
        current,
        installed,
        needs_elevation: cfg!(windows) && !developer_mode(),
        package_managers: ["pnpm", "yarn"].into_iter().map(|id| NodeTool { id, enabled: has(id) }).collect(),
        corepack: has("corepack"),
    }
}

/// Turns on pnpm and Yarn for NVM's default Node through corepack, which then runs the
/// version a project's package.json asks for ("packageManager"). Node 25 and later no longer
/// ship corepack, so it's installed from npm first.
pub async fn enable_package_managers(app: &AppHandle, layout: &Layout) -> Result<()> {
    let (version, bin) = for_project(None, std::path::Path::new("."))?;
    let path = crate::apps::node_path(&bin, layout);
    let tool = |name: &str| bin.join(if cfg!(windows) { format!("{name}.cmd") } else { name.to_string() });
    if !tool("corepack").exists() {
        logs::system(app, Level::Info, format!("Node {version} has no corepack: installing it with npm"));
        run_tool(&tool("npm"), &["install", "-g", "corepack", "--no-audit", "--no-fund"], &path).await?;
    }
    run_tool(&tool("corepack"), &["enable", "pnpm", "yarn"], &path).await?;
    logs::system(app, Level::Info, format!("pnpm and Yarn are on for Node {version}"));
    Ok(())
}

async fn run_tool(program: &std::path::Path, args: &[&str], path: &std::ffi::OsString) -> Result<()> {
    // .cmd files run through cmd on Windows (Rust refuses to start them directly with arguments).
    let mut cmd = if cfg!(windows) {
        let mut c = tokio::process::Command::new("cmd");
        c.arg("/C").arg(program).args(args);
        c
    } else {
        let mut c = tokio::process::Command::new(program);
        c.args(args);
        c
    };
    cmd.env("PATH", path).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    procgroup::prepare(&mut cmd);
    let out = cmd.output().await.map_err(|e| Error::msg(format!("Couldn't run {}: {e}", program.display())))?;
    if out.status.success() {
        return Ok(());
    }
    let last = crate::error::last_line(&out.stderr).unwrap_or_else(|| "it failed".into());
    Err(Error::msg(format!("{} {} failed: {last}", program.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), args.join(" "))))
}

/// The newest release of each recent major, from the list node.yaml names (nodejs.org).
pub async fn available(client: &reqwest::Client) -> Result<Vec<NodeRelease>> {
    let list = &manager().list;
    let err = |e: reqwest::Error| Error::msg(format!("Couldn't load Node versions: {e}"));
    let index: Vec<serde_json::Value> = client.get(&list.url).send().await.and_then(|r| r.error_for_status()).map_err(err)?.json().await.map_err(err)?;
    let mut out: Vec<NodeRelease> = Vec::new();
    for r in index {
        let Some(v) = r[list.version.as_str()].as_str() else { continue };
        let v = v.trim_start_matches('v');
        let Some(major) = v.split('.').next().and_then(|m| m.parse::<u32>().ok()) else { continue };
        if list.min.is_some_and(|min| u64::from(major) < min) || out.iter().any(|x| x.major == major) {
            continue;
        }
        let lts = list.label.as_deref().and_then(|l| r[l].as_str()).map(str::to_string);
        out.push(NodeRelease { version: v.to_string(), major, lts });
        if list.keep.is_some_and(|keep| out.len() >= keep) {
            break;
        }
    }
    Ok(out)
}

pub async fn install_version(app: &AppHandle, version: &str) -> Result<()> {
    logs::system(app, Level::Info, format!("Installing Node {version} with NVM"));
    nvm(app, &ManagerSource::args(&manager().install, version)).await?;
    logs::system(app, Level::Info, format!("Installed Node {version}"));
    Ok(())
}

/// Makes a version the default (node.yaml's `use`): nvm-windows switches the global
/// symlink; nvm-sh sets the default alias for new shells.
pub async fn use_version(app: &AppHandle, version: &str) -> Result<()> {
    nvm(app, &ManagerSource::args(&manager().use_, version)).await?;
    logs::system(app, Level::Info, format!("Node {version} is now the default"));
    Ok(())
}

pub async fn uninstall_version(app: &AppHandle, version: &str) -> Result<()> {
    nvm(app, &ManagerSource::args(&manager().uninstall, version)).await?;
    logs::system(app, Level::Info, format!("Removed Node {version}"));
    Ok(())
}

/// Installs NVM as nvm.yaml says: its newest release (nvm-windows' installer, checksum
/// checked, run elevated; nvm-sh's install script, which adds itself to your shell profile),
/// downloaded into a scratch folder that's removed afterwards.
pub async fn install_nvm(app: &AppHandle, client: &reqwest::Client, layout: &Layout) -> Result<()> {
    let m = nvm_manifest();
    let src = m.source.here().ok_or_else(|| manifest::no_download(m))?;
    let url = manifest::catalog_url(src).ok_or_else(|| manifest::no_download(m))?;
    let release = crate::runtimes::get_json(client, &url).await?;
    let found = manifest::select(m, src, &release)?.into_iter().next().ok_or_else(|| manifest::no_download(m))?;
    let home = layout.bin(&m.id, &found.version);
    let name = src.save_as.as_deref().unwrap_or("nvm-setup").replace("{version}", &found.version);
    let result = async {
        crate::runtimes::fetch_into(client, layout, &found.url, found.sha256.as_deref(), found.archive, std::path::Path::new(&name), &home).await?;
        logs::system(app, Level::Info, if cfg!(windows) { "Running the nvm-windows installer (needs administrator approval)" } else { "Running the nvm install script" });
        crate::setup::install(client, m, &Settings::default(), layout, &found.version, &[]).await
    }
    .await;
    let _ = std::fs::remove_dir_all(&home);
    result.map_err(|e| Error::msg(format!("Installing NVM failed: {e}")))?;
    logs::system(app, Level::Info, "NVM installed");
    Ok(())
}

/// Where NVM keeps installed versions: nvm-windows' NVM_HOME\v<version>, nvm-sh's
/// $NVM_DIR/versions/node/v<version>.
fn versions_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        // nvm-windows installs into `root:` from its settings.txt, which needn't be NVM_HOME.
        let home = nvm_dir()?;
        let settings = std::fs::read_to_string(home.join("settings.txt")).unwrap_or_default();
        Some(settings_root(&settings).map_or(home, PathBuf::from))
    } else {
        nvm_dir().map(|d| d.join("versions").join("node"))
    }
}

/// The `root:` line of nvm-windows' settings.txt.
fn settings_root(text: &str) -> Option<&str> {
    text.lines().find_map(|l| l.trim().strip_prefix("root:")).map(str::trim).filter(|r| !r.is_empty())
}

/// The folder with a version's `node` and `npm`.
fn bin_of(version: &str) -> Option<PathBuf> {
    let dir = versions_dir()?.join(format!("v{version}"));
    Some(if cfg!(windows) { dir } else { dir.join("bin") })
}

/// Versions installed with NVM, newest first, read from disk (no nvm process, so it's
/// cheap enough to call on every app start).
pub fn installed_versions() -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(versions_dir().unwrap_or_default())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_prefix('v').map(str::to_string))
        .filter(|v| v.split('.').count() == 3 && v.split('.').all(|p| p.parse::<u32>().is_ok()))
        .collect();
    out.sort_by_key(|v| std::cmp::Reverse(v.split('.').filter_map(|p| p.parse::<u32>().ok()).collect::<Vec<_>>()));
    out
}

/// The installed version a spec asks for: "22", "22.1", "v22.1.0"; "node", "lts/*" and
/// LTS names pick the newest installed one.
pub fn resolve(spec: &str, installed: &[String]) -> Option<String> {
    let spec = spec.trim().trim_start_matches('v');
    if spec == "node" || spec == "stable" || spec.starts_with("lts") {
        return installed.first().cloned();
    }
    installed.iter().find(|v| *v == spec || v.starts_with(&format!("{spec}."))).cloned()
}

/// NVM's default: nvm-windows' active version (its symlink), nvm-sh's `default` alias.
fn default_version(installed: &[String]) -> Option<String> {
    if cfg!(windows) {
        let target = std::fs::read_link(env_var("NVM_SYMLINK")?).ok()?;
        let name = target.file_name()?.to_str()?.trim_start_matches('v').to_string();
        installed.contains(&name).then_some(name)
    } else {
        let alias = std::fs::read_to_string(nvm_dir()?.join("alias").join("default")).ok()?;
        resolve(alias.trim(), installed)
    }
}

/// The Node version and folder a project's processes use: the one chosen for it, else
/// its .nvmrc, else NVM's default. Running from that folder means each project gets its
/// own version without switching NVM's global one.
pub fn for_project(chosen: Option<&str>, project: &std::path::Path) -> Result<(String, PathBuf)> {
    let installed = installed_versions();
    let wanted = chosen.map(str::to_string).or_else(|| project_version(project));
    // A Node that NVM's folder doesn't list (a fresh NVM the app hasn't seen yet, nvm-sh set up
    // only in .zshrc, Volta, fnm, the nodejs.org installer) still runs the project when it's
    // the version wanted: a terminal finds it, so LampRabit must too.
    let on_path = || {
        system_node().filter(|(v, _)| wanted.as_deref().is_none_or(|spec| resolve(spec, std::slice::from_ref(v)).is_some()))
    };
    if installed.is_empty() {
        return on_path().ok_or_else(|| Error::msg("No Node.js versions are installed. Install one from Services → Node.js."));
    }
    let version = match &wanted {
        Some(spec) => match resolve(spec, &installed) {
            Some(v) => v,
            None => {
                return on_path().ok_or_else(|| {
                    Error::msg(format!("This project wants Node {spec}, which isn't installed. Install it from Services → Node.js, or pick another version."))
                });
            }
        },
        None => default_version(&installed).unwrap_or_else(|| installed[0].clone()),
    };
    match bin_of(&version).filter(|b| b.join(if cfg!(windows) { "node.exe" } else { "node" }).is_file()) {
        Some(bin) => Ok((version, bin)),
        None => on_path().ok_or_else(|| Error::msg("NVM isn't installed. Install it from Services → Node.js.")),
    }
}

/// The `node` a new terminal would run, with its version: found on the current PATH (see
/// `overrides::fresh_path`), so it works for Node installed any way at all.
pub fn system_node() -> Option<(String, PathBuf)> {
    let exe = if cfg!(windows) { "node.exe" } else { "node" };
    let dir = std::env::split_paths(&crate::overrides::fresh_path()).find(|d| d.join(exe).is_file())?;
    let mut cmd = std::process::Command::new(dir.join(exe));
    cmd.arg("--version").stdin(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(crate::procgroup::CREATE_NO_WINDOW);
    }
    let out = cmd.output().ok()?;
    let version = String::from_utf8_lossy(&out.stdout).trim().trim_start_matches('v').to_string();
    (out.status.success() && version.split('.').count() == 3).then_some((version, dir))
}

/// The Node version a project asks for in .nvmrc / .node-version, if any.
pub fn project_version(dir: &std::path::Path) -> Option<String> {
    [".nvmrc", ".node-version"]
        .iter()
        .find_map(|f| std::fs::read_to_string(dir.join(f)).ok())
        .map(|v| v.trim().trim_start_matches('v').to_string())
        .filter(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_nvmrc_specs() {
        let installed = vec!["24.22.1".to_string(), "22.23.4".to_string(), "22.1.0".to_string()];
        assert_eq!(resolve("22", &installed).as_deref(), Some("22.23.4"));
        assert_eq!(resolve("v22.1", &installed).as_deref(), Some("22.1.0"));
        assert_eq!(resolve("lts/jod", &installed).as_deref(), Some("24.22.1"));
        assert_eq!(resolve("2", &installed), None, "a major must match exactly, not as a prefix");
        assert_eq!(resolve("20", &installed), None);
    }

    #[test]
    fn node_yaml_says_which_nvm_commands_to_run() {
        let m = manager();
        assert_eq!(m.with, "nvm");
        assert_eq!(ManagerSource::args(&m.install, "22.1.0"), ["install", "22.1.0"]);
        assert_eq!(ManagerSource::args(&m.uninstall, "22.1.0"), ["uninstall", "22.1.0"]);
        let switch = ManagerSource::args(&m.use_, "22.1.0");
        if cfg!(windows) {
            assert_eq!(switch, ["use", "22.1.0"]);
        } else {
            assert_eq!(switch, ["alias", "default", "22.1.0"]);
        }
        assert!(nvm_manifest().commands.iter().any(|c| c.name == "nvm"));
        assert!(nvm_manifest().external.is_some(), "an NVM already on the computer is found through nvm.yaml");
    }

    #[test]
    fn reads_nvm_windows_root() {
        assert_eq!(settings_root("root: D:\\node versions\r\npath: C:\\nvm4w\\nodejs\r\n"), Some("D:\\node versions"));
        assert_eq!(settings_root("path: C:\\nvm4w\\nodejs\n"), None);
        assert_eq!(settings_root("root: \n"), None);
    }

    #[test]
    fn parses_nvm_windows_list() {
        let text = "\n  * 26.9.0 (Currently using 64-bit executable)\n    24.13.1\n";
        let (v, c) = parse_versions(text);
        assert_eq!(v, vec!["26.9.0", "24.13.1"]);
        assert_eq!(c.as_deref(), Some("26.9.0"));
    }

    #[test]
    fn parses_nvm_sh_list() {
        let text = "       v18.20.4\n->     v20.17.0\ndefault -> 20 (-> v20.17.0)\nnode -> stable (-> v20.17.0) (default)\nlts/* -> lts/jod (-> N/A)\n";
        let (v, c) = parse_versions(text);
        assert_eq!(v, vec!["18.20.4", "20.17.0"]);
        assert_eq!(c.as_deref(), Some("20.17.0"));
    }
}
