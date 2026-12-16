use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}, process::Stdio, sync::Arc, time::Duration};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use tokio::{
    fs::{File, OpenOptions},
    io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader},
    process::Command,
    sync::{Mutex, mpsc, oneshot},
};

use crate::{
    config::Settings,
    config::Server,
    configs,
    diagnose::{self, Probe, Problem},
    manifest::{self, Check, Manifest},
    php::{self, PhpPools, PoolPlan},
    error::{Error, Result},
    logs::{self, Level},
    sites,
    layout::Layout,
    procgroup::{self, ProcGroup},
    runtimes,
};

/// How long a graceful stop may take before the process tree is killed.
const STOP_TIMEOUT: Duration = Duration::from_secs(15);
/// How long a slow service (JVM, Python, Node) may take to answer after it's spawned.
const READY_TIMEOUT: Duration = Duration::from_secs(90);
/// A service that crashes more often than this within `RESTART_WINDOW` is left stopped:
/// restarting it again would only hide a problem that needs looking at.
const MAX_RESTARTS: u32 = 3;
const RESTART_WINDOW: Duration = Duration::from_secs(300);

/// Serialized as its id (`"mariadb"`, or a non-built-in manifest's id).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ServiceKind {
    Apache,
    Nginx,
    Mariadb,
    /// Catches outgoing mail (SMTP) and shows it in a web inbox.
    Mailpit,
    /// Redis, for caches, sessions and queues.
    Redis,
    /// Memcached, an in-memory cache.
    Memcached,
    /// Oracle MySQL, next to MariaDB on its own port.
    Mysql,
    /// Caddy, a web server with a short config file of its own (Caddyfile).
    Caddy,
    /// Caddy with PHP built in.
    Frankenphp,
    /// Apache Tomcat for Java web apps, behind the web servers.
    Tomcat,
    Postgres,
    /// pgAdmin 4's web server, behind the web servers at pgadmin.test.
    Pgadmin,
    Mongodb,
    Clickhouse,
    /// Neo4j, with Neo4j Browser behind the web servers at neo4j.test.
    Neo4j,
    Meilisearch,
    Typesense,
    Rustfs,
    Ollama,
    Minio,
    Elasticsearch,
    Opensearch,
    /// n8n, behind the web servers at n8n.test.
    N8n,
    Rabbitmq,
    /// A service that exists only as a manifest (not built in): an index into
    /// `manifest::extras()`.
    Plugin(u16),
}

impl Serialize for ServiceKind {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(self.id())
    }
}

impl<'de> Deserialize<'de> for ServiceKind {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let id = String::deserialize(d)?;
        Self::from_id(&id).ok_or_else(|| serde::de::Error::custom(format!("unknown service \"{id}\"")))
    }
}


impl ServiceKind {
    pub fn all() -> Vec<Self> {
        let mut all = vec![Self::Apache, Self::Nginx, Self::Caddy, Self::Frankenphp, Self::Tomcat, Self::Mariadb, Self::Mysql, Self::Postgres, Self::Mongodb, Self::Clickhouse, Self::Neo4j, Self::Meilisearch, Self::Typesense, Self::Rustfs, Self::Minio, Self::Elasticsearch, Self::Opensearch, Self::Rabbitmq, Self::Ollama, Self::N8n, Self::Mailpit, Self::Redis, Self::Memcached, Self::Pgadmin];
        // Only manifests of services: an added command-line tool never runs.
        all.extend(manifest::extra_indexes().into_iter().filter(|&i| manifest::extra(i).kind == manifest::Kind::Service).map(Self::Plugin));
        all
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::all().into_iter().find(|k| k.id() == id)
    }

    /// The web servers' services, in `Server::ALL` order.
    pub const WEB: [ServiceKind; 4] = [ServiceKind::Apache, ServiceKind::Nginx, ServiceKind::Caddy, ServiceKind::Frankenphp];

    pub fn web_server(self) -> Option<Server> {
        match self {
            Self::Apache => Some(Server::Apache),
            Self::Nginx => Some(Server::Nginx),
            Self::Caddy => Some(Server::Caddy),
            Self::Frankenphp => Some(Server::Frankenphp),
            _ => None,
        }
    }

    pub fn for_server(server: Server) -> Self {
        match server {
            Server::Apache => Self::Apache,
            Server::Nginx => Self::Nginx,
            Server::Caddy => Self::Caddy,
            Server::Frankenphp => Self::Frankenphp,
        }
    }

    /// Its manifest (src-tauri/services/<id>.yaml): label, ports, health check, launch.
    pub fn manifest(self) -> &'static Manifest {
        manifest::get(self.id()).unwrap_or_else(|| panic!("no manifest for {}", self.id()))
    }

    /// Takes a while to come up: it stays Starting until its health check passes, so
    /// nothing (the UI, Start all, tools) treats it as ready while it's still loading.
    fn slow(self) -> bool {
        self.manifest().behaviour.slow
    }

    /// Services that need a lot of memory (a JVM, a model server, Erlang) or several seconds
    /// to start: "Start all", the tray and start-on-launch leave them out; they start from
    /// their own card or a stack profile that lists them.
    pub fn heavy(self) -> bool {
        self.manifest().behaviour.heavy
    }

    /// Web servers only run when Settings → Web server includes them.
    pub fn enabled(self, settings: &Settings) -> bool {
        self.web_server().is_none_or(|s| settings.server_enabled(s))
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Apache => "apache",
            Self::Nginx => "nginx",
            Self::Caddy => "caddy",
            Self::Frankenphp => "frankenphp",
            Self::Tomcat => "tomcat",
            Self::Postgres => "postgres",
            Self::Pgadmin => "pgadmin",
            Self::Mongodb => "mongodb",
            Self::Clickhouse => "clickhouse",
            Self::Neo4j => "neo4j",
            Self::Meilisearch => "meilisearch",
            Self::Typesense => "typesense",
            Self::Rustfs => "rustfs",
            Self::Ollama => "ollama",
            Self::Minio => "minio",
            Self::Elasticsearch => "elasticsearch",
            Self::Opensearch => "opensearch",
            Self::N8n => "n8n",
            Self::Rabbitmq => "rabbitmq",
            Self::Mariadb => "mariadb",
            Self::Mysql => "mysql",
            Self::Mailpit => "mailpit",
            Self::Redis => "redis",
            Self::Memcached => "memcached",
            Self::Plugin(i) => &manifest::extra(i).id,
        }
    }

    pub fn label(self) -> &'static str {
        &self.manifest().name
    }

    /// Each service runs its own runtime, under the same id.
    fn runtime(self) -> &'static str {
        self.id()
    }

    fn version(self, settings: &Settings) -> Option<String> {
        settings.versions.get(self.runtime()).cloned()
    }

    /// What "Open config" opens: the manifest's `config` (its config file, or the data
    /// folder for services configured on the command line).
    pub fn config_path(self, settings: &Settings, layout: &Layout) -> PathBuf {
        let m = self.manifest();
        match m.config.as_ref() {
            Some(config) => manifest::Ctx::any(m, settings, layout).text(config).ok().flatten().map(PathBuf::from).unwrap_or_else(|| layout.etc(self.id())),
            None => match self {
                Self::Tomcat => configs::tomcat_base(layout).join("conf").join("server.xml"),
                _ => layout.etc(self.id()),
            },
        }
    }

    /// The service's own error log (stdout/stderr go to `<id>-output.log`).
    pub fn log_path(self, layout: &Layout) -> PathBuf {
        layout.logs().join(self.manifest().log_file())
    }

    /// The main port: the web servers' come from Settings → Web server (which one is
    /// primary), the others' from their manifest.
    fn port(self, settings: &Settings) -> u16 {
        match self.web_server() {
            Some(server) => settings.server_ports(server).0,
            None => {
                let m = self.manifest();
                m.main_port().and_then(|p| m.port(settings, p)).unwrap_or_default()
            }
        }
    }

    /// How apps connect to it: a URL and .env lines.
    pub fn connection(self, settings: &Settings, layout: &Layout) -> Option<manifest::ConnectionInfo> {
        if self.web_server().is_some() {
            let port = self.port(settings);
            let url = format!("http://localhost{}", if port == 80 { String::new() } else { format!(":{port}") });
            return Some(manifest::ConnectionInfo { env: vec![("APP_URL".into(), url.clone())], url });
        }
        manifest::connection(self.id(), settings, layout)
    }

    /// The port the service listens on (its main one), for checks outside the supervisor.
    pub fn port_of(self, settings: &Settings) -> u16 {
        self.port(settings)
    }

    /// Whether the service answers right now (the smoke test's health check).
    pub async fn probe_now(self, settings: &Settings, client: &reqwest::Client) -> bool {
        matches!(self.probe(settings, client).await, Probe::Ok)
    }

    /// Asks the service whether it answers, the way its manifest's `health` says (on the
    /// port it names: Mailpit's main port is SMTP, its health endpoint the web inbox's).
    async fn probe(self, settings: &Settings, client: &reqwest::Client) -> Probe {
        let m = self.manifest();
        let port = |name: &str| if self.web_server().is_some() || name.is_empty() { self.port(settings) } else { m.port(settings, name).unwrap_or_default() };
        match m.check_kind() {
            Check::Http(p, path) => diagnose::probe_http(client, &format!("http://127.0.0.1:{}{path}", port(&p))).await,
            Check::Tcp(p) => diagnose::probe_tcp(port(&p)).await,
            Check::Mysql(p) => diagnose::probe_mysql(port(&p)).await,
            Check::Postgres(p) => diagnose::probe_postgres(port(&p)).await,
            Check::Line(p, send, expect) => diagnose::probe_line(port(&p), send.as_bytes(), &expect).await,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ServiceState {
    Stopped,
    Starting,
    Running,
    Stopping,
    Error,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceInfo {
    pub kind: ServiceKind,
    pub label: &'static str,
    pub state: ServiceState,
    pub pid: Option<u32>,
    pub port: u16,
    pub version: Option<String>,
    pub installed: bool,
    /// Unix time in milliseconds when the service came up.
    pub started_at: Option<u64>,
    /// What its menu can open, from its manifest: config files, data folder, log. Empty when
    /// the copy in use (one installed outside LampRabit) names none of its own.
    pub files: Vec<ServiceFile>,
    /// The copy in use was installed outside LampRabit (the Ollama app): LampRabit doesn't
    /// manage its settings or capture its output.
    pub system_install: bool,
    /// Result of the latest health probe while running.
    pub health: Option<Health>,
    /// Why the last start failed or the service stopped unexpectedly.
    pub problem: Option<Problem>,
    /// Running, but not started by LampRabit (the Ollama app): it can't be stopped here.
    pub external: bool,
    /// Left out of "Start all" (`ServiceKind::heavy`).
    pub heavy: bool,
    /// How apps connect: a URL and .env lines (from its manifest).
    pub connection: Option<manifest::ConnectionInfo>,
}

/// A file or folder a service's menu opens.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceFile {
    /// "config", "folder" (a data folder, for services configured on the command line) or "log".
    pub role: &'static str,
    /// The manifest's label, or the file's name.
    pub label: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Health {
    /// "checking" right after start, then "healthy" or "degraded".
    pub status: &'static str,
    pub detail: Option<String>,
    pub checked_at: u64,
    #[serde(skip)]
    failures: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatusEvent {
    pub kind: ServiceKind,
    pub state: ServiceState,
    pub message: Option<String>,
}

struct LaunchSpec {
    program: PathBuf,
    args: Vec<String>,
    cwd: PathBuf,
    /// Directories prepended to PATH (e.g. PHP's DLLs for mod_php).
    path_prepend: Vec<PathBuf>,
    /// Command that asks the service to shut down cleanly.
    stop_cmd: Option<(PathBuf, Vec<String>)>,
    env: Vec<(&'static str, String)>,
    /// Arguments that check the config without starting (web servers): `httpd -t`,
    /// `nginx -t`, `caddy validate`.
    test: Option<Vec<String>>,
}
/// The admin API port of Caddy and FrankenPHP, which reload and stop go through.
fn admin_port(kind: ServiceKind, settings: &Settings) -> Option<u16> {
    match kind {
        ServiceKind::Caddy => Some(settings.ports.caddy_admin),
        ServiceKind::Frankenphp => Some(settings.ports.frankenphp_admin),
        _ => None,
    }
}

/// A copy installed outside LampRabit (its manifest's `external`), when there is one.
pub fn external_program(kind: ServiceKind, settings: &Settings, layout: &Layout) -> Option<PathBuf> {
    let m = kind.manifest();
    let x = m.external.as_ref()?;
    let ctx = manifest::Ctx::any(m, settings, layout);
    ctx.args(&x.paths).ok()?.into_iter().map(PathBuf::from).find(|p| p.exists())
}

/// Whether the copy in use is the one installed outside LampRabit.
pub fn uses_external(kind: ServiceKind, settings: &Settings, layout: &Layout) -> bool {
    kind.version(settings).is_none() && external_program(kind, settings, layout).is_some()
}

/// The first of that copy's `config` or `log` paths that exists.
fn external_file(kind: ServiceKind, settings: &Settings, layout: &Layout, pick: fn(&manifest::External) -> &[manifest::Arg]) -> Option<PathBuf> {
    let m = kind.manifest();
    let x = m.external.as_ref()?;
    let ctx = manifest::Ctx::any(m, settings, layout);
    ctx.args(pick(x)).ok()?.into_iter().map(PathBuf::from).find(|p| p.exists())
}

/// The config and log "Open" offers: the copy in use's own, LampRabit's otherwise.
pub fn files_in_use(kind: ServiceKind, settings: &Settings, layout: &Layout) -> (Option<PathBuf>, Option<PathBuf>) {
    if uses_external(kind, settings, layout) {
        (external_file(kind, settings, layout, |x| &x.config), external_file(kind, settings, layout, |x| &x.log))
    } else {
        (Some(kind.config_path(settings, layout)), Some(kind.log_path(layout)))
    }
}

/// Everything a service's menu can open, from its manifest alone: each of its `config_files`
/// (or its single `config`) and its log; for a copy installed outside LampRabit, only that
/// copy's own (`external.config`/`log`) that exist. LampRabit's own files may not exist yet
/// (written on first start): they're still offered, and say so when opened.
pub fn menu_files(kind: ServiceKind, settings: &Settings, layout: &Layout) -> Vec<ServiceFile> {
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // A path without an extension that isn't a file yet is a folder still to be made ({{data}}).
    let role = |p: &Path| if p.is_dir() || (!p.is_file() && p.extension().is_none()) { "folder" } else { "config" };
    let mut out = Vec::new();
    let m = kind.manifest();
    let external = uses_external(kind, settings, layout);
    if !external && !m.config_files.is_empty() {
        let ctx = manifest::Ctx::any(m, settings, layout);
        for f in &m.config_files {
            let Ok(path) = ctx.render(&f.path).map(PathBuf::from) else { continue };
            out.push(ServiceFile { role: role(&path), label: f.label.clone().unwrap_or_else(|| name(&path)), path });
        }
    }
    let (config, log) = files_in_use(kind, settings, layout);
    if out.is_empty()
        && let Some(path) = config {
            out.push(ServiceFile { role: role(&path), label: name(&path), path });
        }
    if let Some(path) = log {
        out.push(ServiceFile { role: "log", label: name(&path), path });
    }
    out
}

/// That copy's command line, used while LampRabit has none of its own.
fn external_spec(kind: ServiceKind, settings: &Settings, layout: &Layout) -> Option<LaunchSpec> {
    if kind.version(settings).is_some() {
        return None;
    }
    let m = kind.manifest();
    let x = m.external.as_ref()?;
    let program = external_program(kind, settings, layout)?;
    let ctx = manifest::Ctx::any(m, settings, layout);
    let env: Vec<(&'static str, String)> = x.env.iter().filter_map(|(k, v)| ctx.pick(v).and_then(|v| ctx.render(v).ok()).map(|v| (k.as_str(), v))).collect();
    Some(LaunchSpec {
        cwd: program.parent().map(Path::to_path_buf).unwrap_or_default(),
        args: ctx.args(&x.args).ok()?,
        program,
        test: None,
        stop_cmd: None,
        path_prepend: vec![],
        env,
    })
}

/// Whether something already answers on a service's port on this machine.
fn answers(port: u16) -> bool {
    std::net::TcpStream::connect_timeout(&std::net::SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_millis(150)).is_ok()
}

fn launch_spec(kind: ServiceKind, settings: &Settings, layout: &Layout) -> Result<LaunchSpec> {
    let m = kind.manifest();
    if let Some(spec) = external_spec(kind, settings, layout) {
        return Ok(spec);
    }
    // A half-finished install (n8n's npm step, an interrupted download) has no marker yet.
    if let Some(binary) = manifest::Ctx::new(m, settings, layout)?.binary()
        && !binary.exists() {
            return Err(Error::msg(format!("{}'s install isn't complete (it may still be installing). Start it once it has finished, or reinstall it on the Services page.", m.name)));
        }
    manifest_spec(kind, settings, layout)
}

/// The command line of a service from its manifest's `run` and `stop`, with what it
/// `needs` found and checked first.
/// `{{needs.<id>.home}}` and `{{needs.<id>.bin}}` for a service at `version`: what it
/// runs on, checked to be installed in a version that works.
pub(crate) fn need_values(m: &Manifest, settings: &Settings, layout: &Layout, version: Option<&str>) -> Result<Vec<(String, String)>> {
    let mut out = Vec::new();
    for need in m.needs.iter().filter(|n| n.applies(version)) {
        let (home, bin) = need_home(m, need, settings, layout)?;
        out.push((format!("needs.{}.home", need.runtime), home.to_string_lossy().into_owned()));
        out.push((format!("needs.{}.bin", need.runtime), bin.to_string_lossy().into_owned()));
    }
    Ok(out)
}

fn manifest_spec(kind: ServiceKind, settings: &Settings, layout: &Layout) -> Result<LaunchSpec> {
    let m: &'static Manifest = kind.manifest();
    let mut ctx = manifest::Ctx::new(m, settings, layout)?;
    let version = kind.version(settings);
    for (k, v) in need_values(m, settings, layout, version.as_deref())? {
        ctx.set(k, v);
    }
    for need in m.system_needs.iter().filter(|n| manifest::matches(&n.on)) {
        if !std::env::var_os("PATH").is_some_and(|p| crate::apps::on_path(&need.command, &p)) {
            return Err(Error::msg(need.hint.clone()));
        }
    }
    let run = m.run.as_ref().ok_or_else(|| Error::msg(format!("{}'s manifest has no run section", m.name)))?;
    let program = ctx.pick(&run.program).ok_or_else(|| Error::msg(format!("{} has no program for {}", m.name, manifest::platform())))?;
    let stop_cmd = match &m.stop {
        Some(stop) => {
            let other = stop.if_installed.as_ref().map(|id| settings.versions.get(id).map(|v| (id, layout.bin(id, v))));
            match other {
                Some(None) => None,
                found => {
                    if let Some(Some((id, home))) = found {
                        ctx.set(format!("runtime.{id}.home"), home.to_string_lossy());
                    }
                    let mut command = ctx.args(&stop.command)?.into_iter();
                    let program = PathBuf::from(command.next().unwrap_or_default());
                    // A runtime that's set active but whose files are gone can't stop anything.
                    (stop.if_installed.is_none() || program.exists()).then(|| (program, command.collect()))
                }
            }
        }
        None => None,
    };
    let env = run.env.iter().filter_map(|(k, v)| ctx.pick(v).map(|v| ctx.render(v).map(|v| (k.as_str(), v)))).collect::<Result<_>>()?;
    // Elevated on Windows: LampRabit starts it and stands in for it (`run.elevated`).
    if let Some(e) = run.elevated.as_ref().filter(|_| cfg!(windows) && procgroup::elevated()) {
        let mut stop = ctx.args(&e.stop)?.into_iter();
        let stop_program = stop.next().map(PathBuf::from);
        return Ok(LaunchSpec {
            program: std::env::current_exe()?,
            args: ctx.args(&e.args)?,
            cwd: ctx.home(),
            path_prepend: vec![],
            stop_cmd: stop_program.map(|p| (p, stop.collect())),
            env: vec![],
            test: None,
        });
    }
    Ok(LaunchSpec {
        program: PathBuf::from(ctx.render(program)?),
        args: ctx.args(&run.args)?,
        cwd: match run.cwd.as_ref().and_then(|c| ctx.pick(c)) {
            Some(cwd) => PathBuf::from(ctx.render(cwd)?),
            None => ctx.home(),
        },
        path_prepend: ctx.args(&run.path)?.into_iter().map(PathBuf::from).collect(),
        stop_cmd,
        env,
        test: Some(ctx.args(&run.test)?).filter(|t| !t.is_empty()),
    })
}

/// The folder of a runtime a service runs on (its home, and where its programs are), when
/// it's installed in a version that works.
fn need_home(m: &Manifest, need: &manifest::Need, settings: &Settings, layout: &Layout) -> Result<(PathBuf, PathBuf)> {
    let label = match need.runtime.as_str() {
        "java" => "Java",
        "erlang" => "Erlang",
        "node" => "Node.js",
        "python" => "Python",
        "postgres" => "PostgreSQL",
        other => other,
    };
    let min = need.min.as_deref();
    let wanted = min.map(|v| format!("{label} {v}")).unwrap_or_else(|| label.to_string());
    // Node.js is NVM's, not a LampRabit runtime.
    if need.runtime == "node" {
        let major = min.and_then(|v| crate::version::numbers(v).first().copied()).unwrap_or(0) as u32;
        let bin = runtimes::n8n_node(major)?;
        return Ok((bin.clone(), bin));
    }
    let version = settings
        .versions
        .get(&need.runtime)
        .ok_or_else(|| Error::msg(format!("{}. Install {wanted} on the Services page first.", need.why)))?;
    let have = crate::version::numbers(version);
    if let Some(min) = min {
        let want = crate::version::numbers(min);
        if have.iter().take(want.len()).cloned().collect::<Vec<_>>() < want {
            return Err(Error::msg(format!("{} needs {label} {min} or newer, and the active {label} is {version}. Install {wanted} on the Services page.", m.name)));
        }
    }
    if let Some(max) = need.max.as_deref() {
        let top = crate::version::numbers(max);
        if have.iter().take(top.len()).cloned().collect::<Vec<_>>() > top {
            return Err(Error::msg(format!("{} works with {label} up to {max}, and the active {label} is {version}. Switch to an older {label} on the Services page.", m.name)));
        }
    }
    let home = layout.bin(&need.runtime, version);
    let bin = if need.runtime == "python" && cfg!(windows) { home.clone() } else { home.join("bin") };
    Ok((home, bin))
}

/// Writes configs and does first-run setup for a service. Web servers return the PHP
/// pools their sites need.
async fn prepare(app: &AppHandle, kind: ServiceKind, settings: &Settings, layout: &Layout) -> Result<Vec<PoolPlan>> {
    layout.ensure()?;
    match kind {
        ServiceKind::Apache | ServiceKind::Nginx | ServiceKind::Caddy | ServiceKind::Frankenphp => {
            let server = kind.web_server().unwrap();
            configs::write_tools(settings, layout)?;
            let sites = sites::served(settings, layout);
            let plan = php::plan(settings, layout, &sites);
            if sites::write_config(settings, layout, &sites, &plan, server)? {
                logs::system(app, Level::Info, "Created the local certificate authority for HTTPS sites");
            }
            match kind {
                ServiceKind::Apache => {
                    configs::write_apache(settings, layout, &plan)?;
                    let _ = std::fs::remove_file(configs::apache_pid_file(layout));
                }
                ServiceKind::Nginx => {
                    configs::nginx_prefix(layout)?;
                }
                ServiceKind::Frankenphp => {
                    configs::write_frankenphp_ini(settings, layout)?;
                    std::fs::create_dir_all(layout.tmp().join("frankenphp"))?;
                }
                _ => std::fs::create_dir_all(layout.tmp().join("caddy"))?,
            }
            // In the background: the admin prompt can sit unanswered for minutes.
            let (app, settings, layout) = (app.clone(), settings.clone(), layout.clone());
            tauri::async_runtime::spawn(async move { sync_hosts(&app, &settings, &layout, &sites).await });
            Ok(plan)
        }
        ServiceKind::Tomcat => {
            configs::write_tomcat(settings, layout, &sites::tomcat_apps(settings, layout))?;
            Ok(vec![])
        }
        _ => {
            // Its manifest's `dirs` and `files`, library links, then a new data folder's set-up.
            let m = kind.manifest();
            manifest::Ctx::new(m, settings, layout)?.prepare()?;
            crate::setup::libraries(m, settings, layout)?;
            crate::setup::init(m, settings, layout).await?;
            if let Err(e) = crate::setup::once(m, settings, layout).await {
                logs::system(app, Level::Warn, format!("{}'s one-time step failed: {e}", m.name));
            }
            Ok(vec![])
        }
    }
}

/// Every port a service will listen on: its manifest's, or for a web server its HTTP
/// port, its HTTPS one when a site uses it, and Caddy's admin API.
pub fn required_ports(kind: ServiceKind, settings: &Settings, layout: &Layout) -> Vec<u16> {
    let Some(server) = kind.web_server() else {
        return kind.manifest().port_numbers(settings);
    };
    let mut ports = vec![kind.port(settings)];
    if sites::served(settings, layout).iter().any(|s| s.ssl && s.server == server) {
        ports.push(settings.server_ports(server).1);
    }
    ports.extend(admin_port(kind, settings));
    ports
}

/// `httpd -t`: catches config mistakes (including user files in etc/apache/sites/)
/// before Apache is started for real.
/// Apache's config test for the diagnostics report: None when Apache isn't installed or
/// has never been started (no generated config yet).
pub async fn config_test(kind: ServiceKind, settings: &Settings, layout: &Layout) -> Option<std::result::Result<(), String>> {
    let spec = launch_spec(kind, settings, layout).ok()?;
    if !spec.program.exists() || !kind.config_path(settings, layout).exists() {
        return None;
    }
    Some(match server_config_test(&spec).await {
        None => Ok(()),
        Some(err) => Err(err),
    })
}

/// `httpd -t` / `nginx -t` / `caddy validate`. None when the config is valid, otherwise
/// the error output.
async fn server_config_test(spec: &LaunchSpec) -> Option<String> {
    let mut cmd = Command::new(&spec.program);
    cmd.args(spec.test.as_ref()?).current_dir(&spec.cwd).envs(spec.env.iter().map(|(k, v)| (*k, v)));
    if !spec.path_prepend.is_empty() {
        let existing = std::env::var_os("PATH").unwrap_or_default();
        let paths = spec.path_prepend.iter().cloned().chain(std::env::split_paths(&existing));
        cmd.env("PATH", std::env::join_paths(paths).unwrap_or(existing));
    }
    procgroup::prepare(&mut cmd);
    let out = cmd.output().await.ok()?;
    if out.status.success() {
        return None;
    }
    let text = format!("{}{}", String::from_utf8_lossy(&out.stderr), String::from_utf8_lossy(&out.stdout));
    Some(text.trim().to_string())
}

/// Brings the hosts file in line with the site list. A failure (e.g. a cancelled admin
/// prompt) is logged but never blocks Apache from starting.
pub async fn sync_hosts(app: &AppHandle, settings: &Settings, layout: &Layout, sites: &[sites::Site]) {
    // Apache and Nginx starting together would otherwise ask for admin rights twice.
    static HOSTS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _one_at_a_time = HOSTS.lock().await;
    if !settings.manage_hosts || !sites::needs_hosts_file(settings) || sites::hosts_in_sync(sites) {
        return;
    }
    logs::system(app, Level::Info, format!("Updating the hosts file for {} site(s)", sites.len()));
    match sites::update_hosts(layout, sites).await {
        Ok(()) => logs::system(app, Level::Info, "Hosts file updated"),
        Err(e) => logs::system(app, Level::Warn, format!("{e} Sites may not resolve until the hosts file is updated.")),
    }
}

/// Server processes left running from LampRabit's bin/ folder by a previous run that
/// ended without shutting them down (a crash, or the app being killed). They hold ports
/// and files, so they're stopped when LampRabit starts. Only one LampRabit runs at a time,
/// so none of them can belong to another copy. CLI tools (`php`, `mysql`…) that the user
/// may be running from a terminal are left alone. Returns what was stopped.
pub fn reap_orphans(layout: &Layout) -> Vec<String> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    const SERVERS: &[&str] = &["httpd", "nginx", "caddy", "frankenphp", "postgres", "mongod", "clickhouse", "meilisearch", "typesense-server", "rustfs", "ollama", "minio", "epmd", "erl", "beam.smp", "mariadbd", "mysqld", "php-fpm", "php-cgi", "mailpit", "redis-server", "memcached",
        // Redis before 0.2, so one left running is stopped before its folder is removed.
        "GarnetServer"];
    let bin = layout.root().join("bin");
    let mut system = System::new();
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_exe(UpdateKind::Always).with_cmd(UpdateKind::Always));
    let mut stopped = Vec::new();
    // Threads are listed as processes on Linux; only whole processes are stopped.
    for (pid, process) in system.processes().iter().filter(|(_, p)| p.thread_kind().is_none()) {
        let Some(exe) = process.exe() else { continue };
        // Linux marks a program whose file was replaced (a reinstalled runtime) "(deleted)".
        let exe_text = exe.to_string_lossy();
        let exe = Path::new(exe_text.strip_suffix(" (deleted)").unwrap_or(&exe_text));
        let name = exe.file_stem().and_then(|n| n.to_str()).unwrap_or_default();
        // Tomcat runs as LampRabit's java; Java programs started from the terminal don't
        // run Tomcat's Bootstrap class, so they're left alone.
        // Tomcat and Neo4j run on LampRabit's java, recognised by their main classes.
        let tomcat = name == "java"
            && process.cmd().iter().any(|a| {
                let a = a.to_string_lossy();
                a == "org.apache.catalina.startup.Bootstrap" || a.starts_with("org.neo4j.server.")
            });
        // pgAdmin's virtual environment only ever runs pgAdmin.
        let pgadmin = exe.starts_with(bin.join("pgadmin"));
        // Elasticsearch and OpenSearch run on the Java bundled in their own folders.
        let search = exe.starts_with(bin.join("elasticsearch")) || exe.starts_with(bin.join("opensearch"));
        // n8n runs on NVM's Node, which may live elsewhere; its script is LampRabit's. An
        // n8n the user runs from their own folder is left alone.
        let n8n = process.cmd().iter().any(|a| Path::new(a).starts_with(bin.join("n8n")));
        if ((exe.starts_with(&bin) && (SERVERS.contains(&name) || tomcat || pgadmin || search)) || n8n) && process.kill() {
            stopped.push(format!("{name} (PID {pid})"));
        }
    }
    stopped
}

pub fn port_free(port: u16) -> bool {
    use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream};
    // A test bind alone can succeed on Windows while another program listens on the
    // IPv6 or loopback address, so first see whether anything answers.
    let answers = |addr: SocketAddr| TcpStream::connect_timeout(&addr, Duration::from_millis(150)).is_ok();
    if answers((Ipv4Addr::LOCALHOST, port).into()) || answers((Ipv6Addr::LOCALHOST, port).into()) {
        return false;
    }
    // Nobody answered, so "permission denied" only means a privileged port (below 1024 on
    // Linux), which allow_low_ports deals with; it isn't taken.
    let bindable = |addr: (&str, u16)| match TcpListener::bind(addr) {
        Ok(_) => true,
        Err(e) => e.kind() == std::io::ErrorKind::PermissionDenied,
    };
    bindable(("0.0.0.0", port)) && bindable(("127.0.0.1", port))
}

/// Linux reserves ports below 1024 for root, so a web server on 80/443 needs that limit
/// lowered. Asked for once (pkexec) and kept in /etc/sysctl.d, so it survives reboots.
#[cfg(target_os = "linux")]
async fn allow_low_ports(app: &AppHandle, label: &str, ports: &[u16]) -> Result<()> {
    const LIMIT: &str = "/proc/sys/net/ipv4/ip_unprivileged_port_start";
    let Some(lowest) = ports.iter().copied().min() else { return Ok(()) };
    let limit: u16 = std::fs::read_to_string(LIMIT).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(1024);
    // SAFETY: geteuid has no preconditions and can't fail.
    if lowest >= limit || unsafe { libc::geteuid() } == 0 {
        return Ok(());
    }
    logs::system(app, Level::Info, format!("Asking for administrator rights to let {label} use port {lowest}"));
    let script = format!(
        "printf '# Lets LampRabit serve sites on standard ports without root.\nnet.ipv4.ip_unprivileged_port_start = {lowest}\n' > /etc/sysctl.d/50-lamprabit.conf && sysctl -q -w net.ipv4.ip_unprivileged_port_start={lowest}"
    );
    let allowed = Command::new("pkexec").args(["sh", "-c", &script]).status().await.is_ok_and(|s| s.success());
    if allowed {
        logs::system(app, Level::Info, format!("Ports from {lowest} up can now be used without administrator rights"));
        Ok(())
    } else {
        Err(Error::msg(format!(
            "{label} needs port {lowest}, and Linux only lets administrators use ports below 1024. Allow it when asked, or choose ports above 1024 (such as 8080 and 8443) in Settings → Ports."
        )))
    }
}

use crate::diagnose::now_ms;

struct Handle {
    pid: Option<u32>,
    state: ServiceState,
    started_at: Option<u64>,
    /// Taken when a stop has been requested.
    stop_tx: Option<oneshot::Sender<()>>,
}

/// Crash restarts counted against `MAX_RESTARTS`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Budget {
    used: u32,
    /// When the first restart of the current window happened (ms since epoch).
    since: u64,
}

impl Budget {
    /// Takes one restart at `now`, returning the attempt number, or None when the service
    /// already crashed `MAX_RESTARTS` times within `RESTART_WINDOW`. Uptime doesn't
    /// refill it: a service that comes up and crashes every minute isn't fixed by
    /// restarting it forever.
    fn take(&mut self, now: u64) -> Option<u32> {
        if self.used == 0 || now.saturating_sub(self.since) > RESTART_WINDOW.as_millis() as u64 {
            *self = Budget { used: 0, since: now };
        }
        if self.used >= MAX_RESTARTS {
            return None;
        }
        self.used += 1;
        Some(self.used)
    }
}

pub struct Supervisor {
    running: Arc<Mutex<HashMap<ServiceKind, Handle>>>,
    /// PHP FastCGI pools, started and stopped with the web servers.
    pub php: Arc<PhpPools>,
    problems: Arc<std::sync::Mutex<HashMap<ServiceKind, Problem>>>,
    health: Arc<std::sync::Mutex<HashMap<ServiceKind, Health>>>,
    /// Services that crashed and wait for `restart_crashed`; Stop or Start clears them.
    pending: Arc<std::sync::Mutex<HashSet<ServiceKind>>>,
    budgets: Arc<std::sync::Mutex<HashMap<ServiceKind, Budget>>>,
    crashed_tx: mpsc::UnboundedSender<ServiceKind>,
    crashed_rx: std::sync::Mutex<Option<mpsc::UnboundedReceiver<ServiceKind>>>,
}

impl Default for Supervisor {
    fn default() -> Self {
        let (crashed_tx, crashed_rx) = mpsc::unbounded_channel();
        Self {
            running: Arc::default(),
            php: Arc::default(),
            problems: Arc::default(),
            health: Arc::default(),
            pending: Arc::default(),
            budgets: Arc::default(),
            crashed_tx,
            crashed_rx: std::sync::Mutex::new(Some(crashed_rx)),
        }
    }
}

impl Supervisor {
    /// Services that exited unexpectedly, for the app to restart when Settings says so
    /// (it has the settings; the exit watcher doesn't). Can be taken once.
    pub fn crashes(&self) -> Option<mpsc::UnboundedReceiver<ServiceKind>> {
        self.crashed_rx.lock().unwrap().take()
    }

    /// Restarts a crashed service, unless it was stopped or started by hand meanwhile or
    /// it keeps crashing.
    pub async fn restart_crashed(&self, app: &AppHandle, kind: ServiceKind, settings: &Settings, layout: &Layout) -> Result<()> {
        if !self.pending.lock().unwrap().remove(&kind) || !settings.restarts_after_crash(kind.id()) {
            return Ok(());
        }
        let Some(attempt) = self.budgets.lock().unwrap().entry(kind).or_default().take(now_ms()) else {
            logs::system(
                app,
                Level::Error,
                format!("{} crashed {MAX_RESTARTS} times in a few minutes, so it isn't restarted again; check its log, then start it yourself", kind.label()),
            );
            return Ok(());
        };
        logs::system(app, Level::Warn, format!("Restarting {} after a crash (attempt {attempt} of {MAX_RESTARTS})", kind.label()));
        self.start_service(app, kind, settings, layout).await
    }

    pub async fn list(&self, settings: &Settings, layout: &Layout) -> Vec<ServiceInfo> {
        let running = self.running.lock().await;
        // A port conflict is over once its port is free again or no longer the service's
        // (changed in Settings): the error goes without a restart.
        self.problems.lock().unwrap().retain(|&kind, p| p.port.is_none_or(|port| !port_free(port) && required_ports(kind, settings, layout).contains(&port)));
        let problems = self.problems.lock().unwrap().clone();
        let health = self.health.lock().unwrap().clone();
        ServiceKind::all()
            .into_iter()
            .map(|kind| {
                let handle = running.get(&kind);
                let installed = launch_spec(kind, settings, layout)
                    .map(|s| s.program.exists())
                    .unwrap_or(false);
                // A copy installed outside LampRabit (the Ollama app) usually serves on its
                // own; that counts as running.
                let external = handle.is_none() && kind.manifest().external.is_some() && installed && answers(kind.port(settings));
                ServiceInfo {
                    kind,
                    label: kind.label(),
                    external,
                    state: if external { ServiceState::Running } else { handle.map_or(ServiceState::Stopped, |h| h.state) },
                    pid: handle.and_then(|h| h.pid),
                    port: kind.port(settings),
                    version: kind.version(settings),
                    installed,
                    started_at: handle.and_then(|h| h.started_at),
                    files: menu_files(kind, settings, layout),
                    system_install: kind.manifest().external.is_some() && uses_external(kind, settings, layout),
                    health: handle.filter(|h| h.state == ServiceState::Running).and_then(|_| health.get(&kind).cloned()),
                    problem: problems.get(&kind).cloned(),
                    heavy: kind.heavy(),
                    connection: kind.connection(settings, layout),
                }
            })
            .collect()
    }

    pub fn clear_problem(&self, kind: ServiceKind) {
        self.problems.lock().unwrap().remove(&kind);
    }

    fn set_problem(&self, kind: ServiceKind, problem: Problem) {
        self.problems.lock().unwrap().insert(kind, problem);
    }

    /// The services running now (or starting).
    pub async fn running_kinds(&self) -> std::collections::HashSet<ServiceKind> {
        self.running.lock().await.keys().copied().collect()
    }

    /// PIDs of everything LampRabit runs, to recognise its own ports.
    pub async fn pids(&self) -> HashMap<u32, ServiceKind> {
        self.running.lock().await.iter().filter_map(|(k, h)| Some((h.pid?, *k))).collect()
    }

    /// Probes every running service and emits `service-health` when a status changes.
    pub async fn check_health(&self, app: &AppHandle, settings: &Settings, client: &reqwest::Client) {
        let running: Vec<(ServiceKind, u64)> = self
            .running
            .lock()
            .await
            .iter()
            .filter(|(_, h)| h.state == ServiceState::Running)
            .filter_map(|(k, h)| Some((*k, h.started_at?)))
            .collect();
        self.health.lock().unwrap().retain(|k, _| running.iter().any(|(r, _)| r == k));

        for (kind, started_at) in running {
            let probe = kind.probe(settings, client).await;
            // Slow services are only Running once they answered; give the rest a moment.
            let young = now_ms().saturating_sub(started_at) < 15_000;
            let changed = {
                let mut map = self.health.lock().unwrap();
                let prev = map.get(&kind).cloned();
                let failures = match &probe {
                    Probe::Ok => 0,
                    Probe::Bad(_) => prev.as_ref().map_or(0, |p| p.failures) + 1,
                };
                // One failed probe can be a blip; two in a row is a real problem.
                let (status, detail) = match probe {
                    Probe::Ok => ("healthy", None),
                    Probe::Bad(_) if young => ("checking", None),
                    Probe::Bad(d) if failures >= 2 => ("degraded", Some(d)),
                    Probe::Bad(_) => prev.as_ref().map_or(("checking", None), |p| (p.status, p.detail.clone())),
                };
                let changed = prev.as_ref().is_none_or(|p| p.status != status || p.detail != detail);
                if changed && status == "degraded" {
                    logs::system(app, Level::Warn, format!("{} is not responding: {}", kind.label(), detail.clone().unwrap_or_default()));
                }
                if changed && status == "healthy" && prev.as_ref().is_some_and(|p| p.status == "degraded") {
                    logs::system(app, Level::Info, format!("{} is responding again", kind.label()));
                }
                map.insert(kind, Health { status, detail, checked_at: now_ms(), failures });
                changed
            };
            if changed {
                let _ = app.emit("service-health", kind);
            }
        }
    }

    pub async fn is_running(&self, kind: ServiceKind) -> bool {
        self.running.lock().await.contains_key(&kind)
    }

    /// Waits until a stopping service has fully exited.
    pub async fn wait_stopped(&self, kind: ServiceKind) {
        let deadline = tokio::time::Instant::now() + STOP_TIMEOUT + Duration::from_secs(2);
        while self.is_running(kind).await && tokio::time::Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    pub async fn start(
        &self,
        app: &AppHandle,
        kind: ServiceKind,
        settings: &Settings,
        layout: &Layout,
    ) -> Result<()> {
        // Started by hand: a restart that was waiting isn't needed, and the crash count
        // starts over since someone is looking at it.
        self.pending.lock().unwrap().remove(&kind);
        self.budgets.lock().unwrap().remove(&kind);
        self.start_service(app, kind, settings, layout).await
    }

    async fn start_service(&self, app: &AppHandle, kind: ServiceKind, settings: &Settings, layout: &Layout) -> Result<()> {
        // A copy installed outside LampRabit already serving (the Ollama app) is what's
        // wanted; there's nothing to start.
        if kind.manifest().external.is_some() && uses_external(kind, settings, layout) && !self.is_running(kind).await && answers(kind.port(settings)) {
            logs::system(app, Level::Info, format!("{} is already running (installed outside LampRabit); LampRabit uses it as is", kind.label()));
            return Ok(());
        }
        {
            let mut running = self.running.lock().await;
            if running.contains_key(&kind) {
                return Ok(());
            }
            // Reserve the slot so concurrent starts don't race during setup.
            running.insert(
                kind,
                Handle { pid: None, state: ServiceState::Starting, started_at: None, stop_tx: None },
            );
        }
        self.clear_problem(kind);
        self.health.lock().unwrap().remove(&kind);
        emit_status(app, kind, ServiceState::Starting, None);
        let version = kind.version(settings).unwrap_or_default();
        logs::system(app, Level::Info, format!("Starting {} {version}", kind.label()));

        match self.spawn(app, kind, settings, layout).await {
            Ok(()) => Ok(()),
            Err(e) => {
                self.running.lock().await.remove(&kind);
                if !self.problems.lock().unwrap().contains_key(&kind) {
                    self.set_problem(kind, Problem::new(format!("{} couldn't start", kind.label()), e.to_string(), &[]));
                }
                // Error without a message: the UI records it as a failed start; the caller shows the error.
                emit_status(app, kind, ServiceState::Error, None);
                logs::system(app, Level::Error, format!("{} failed to start: {e}", kind.label()));
                Err(e)
            }
        }
    }

    async fn spawn(&self, app: &AppHandle, kind: ServiceKind, settings: &Settings, layout: &Layout) -> Result<()> {
        let spec = launch_spec(kind, settings, layout)?;
        if !spec.program.exists() {
            return Err(Error::msg(format!(
                "{} binary not found at {}",
                kind.label(),
                spec.program.display()
            )));
        }
        let port = kind.port(settings);
        #[cfg(target_os = "linux")]
        if kind.web_server().is_some() {
            allow_low_ports(app, kind.label(), &required_ports(kind, settings, layout)).await?;
        }
        for p in required_ports(kind, settings, layout) {
            if !port_free(p) {
                let problem = diagnose::port_problem(kind.label(), p, diagnose::port_owner(p).await);
                let message = problem.detail.clone();
                self.set_problem(kind, problem);
                return Err(Error::msg(message));
            }
        }
        // Its data from a newer release line would be damaged by an older one.
        let upgrade_from = match crate::setup::guard(kind.manifest(), settings, layout) {
            Ok(previous) => previous,
            Err(e) => {
                self.set_problem(kind, Problem::new(&format!("{} data is from a newer version", kind.label()), e.to_string(), &["Switch back on the Services page."]));
                return Err(e);
            }
        };
        let plan = prepare(app, kind, settings, layout).await?;
        if upgrade_from.is_none() {
            crate::setup::mark_new(kind.manifest(), settings, layout)?;
        }
        if kind.web_server().is_some() {
            if let Some(output) = server_config_test(&spec).await {
                let line = output
                    .lines()
                    .find(|l| l.contains("rror") || l.contains("emerg"))
                    .unwrap_or(&output)
                    .to_string();
                self.set_problem(
                    kind,
                    Problem::new(
                        format!("{} configuration error", kind.label()),
                        line.clone(),
                        &["If the error points into etc/apache/sites/, fix or remove that file. LampRabit's own config files are regenerated on every start."],
                    ),
                );
                return Err(Error::msg(format!("{} configuration test failed: {line}", kind.label())));
            }
            // PHP has to be listening before the web server takes requests. FrankenPHP
            // runs PHP itself.
            let plan = if kind == ServiceKind::Frankenphp { Vec::new() } else { plan };
            if let Err(e) = self.php.ensure(app, settings, layout, &plan).await {
                self.set_problem(kind, Problem::new("PHP couldn't start", e.to_string(), &[]));
                return Err(e);
            }
        }

        let log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(layout.logs().join(format!("{}-output.log", kind.id())))
            .await?;
        let log = Arc::new(Mutex::new(log));

        let mut cmd = Command::new(&spec.program);
        cmd.args(&spec.args)
            .current_dir(&spec.cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if !spec.path_prepend.is_empty() {
            let existing = std::env::var_os("PATH").unwrap_or_default();
            let paths = spec.path_prepend.iter().cloned().chain(std::env::split_paths(&existing));
            cmd.env("PATH", std::env::join_paths(paths).unwrap_or(existing));
        }
        for (k, v) in &spec.env {
            cmd.env(k, v);
        }
        procgroup::prepare(&mut cmd);

        let mut child = cmd.spawn()?;
        let group = ProcGroup::attach(&child);
        if let Err(e) = &group {
            eprintln!("could not attach {} to a process group: {e}", kind.label());
        }
        pipe_output(app.clone(), kind, child.stdout.take(), log.clone());
        pipe_output(app.clone(), kind, child.stderr.take(), log);

        let (stop_tx, stop_rx) = oneshot::channel();
        logs::system(
            app,
            Level::Info,
            format!("{} started (PID {}, port {port})", kind.label(), child.id().unwrap_or_default()),
        );
        let slow = kind.slow();
        let state = if slow { ServiceState::Starting } else { ServiceState::Running };
        self.running.lock().await.insert(
            kind,
            Handle { pid: child.id(), state, started_at: Some(now_ms()), stop_tx: Some(stop_tx) },
        );
        emit_status(app, kind, state, None);
        if slow {
            let (running, health, app, settings) = (self.running.clone(), self.health.clone(), app.clone(), settings.clone());
            tauri::async_runtime::spawn(async move {
                let client = reqwest::Client::builder().timeout(Duration::from_secs(2)).build().unwrap_or_default();
                let deadline = tokio::time::Instant::now() + READY_TIMEOUT;
                let mut answered = false;
                while !answered && tokio::time::Instant::now() < deadline {
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    // Stopped, crashed or replaced meanwhile: the exit watcher reports that.
                    if !running.lock().await.get(&kind).is_some_and(|h| h.state == ServiceState::Starting) {
                        return;
                    }
                    answered = matches!(kind.probe(&settings, &client).await, Probe::Ok);
                }
                {
                    let mut running = running.lock().await;
                    let Some(h) = running.get_mut(&kind).filter(|h| h.state == ServiceState::Starting) else { return };
                    h.state = ServiceState::Running;
                }
                // Still running but not answering: it's up, though not healthy, and the
                // health checks keep trying.
                let (status, detail) = if answered {
                    ("healthy", None)
                } else {
                    let secs = READY_TIMEOUT.as_secs();
                    logs::system(&app, Level::Warn, format!("{} didn't answer within {secs} s; check its log", kind.label()));
                    ("degraded", Some(format!("No answer within {secs} s of starting")))
                };
                health.lock().unwrap().insert(kind, Health { status, detail, checked_at: now_ms(), failures: if answered { 0 } else { 2 } });
                emit_status(&app, kind, ServiceState::Running, None);
                let _ = app.emit("service-health", kind);
            });
        }
        // Once it answers: the upgrade after a move to a newer release line, then its
        // `after_start` commands.
        if upgrade_from.is_some() || !kind.manifest().after_start.is_empty() {
            let (app, settings, layout) = (app.clone(), settings.clone(), layout.clone());
            tauri::async_runtime::spawn(async move {
                let client = reqwest::Client::new();
                for _ in 0..120 {
                    if kind.probe_now(&settings, &client).await {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(500)).await;
                }
                let m = kind.manifest();
                if let Some(previous) = upgrade_from {
                    logs::system(&app, Level::Info, format!("Upgrading {}'s data from {previous}", m.name));
                    match crate::setup::upgrade(m, &settings, &layout).await {
                        Ok(_) => logs::system(&app, Level::Info, format!("{} upgrade finished", m.name)),
                        Err(e) => logs::system(&app, Level::Error, e.to_string()),
                    }
                }
                if let Err(e) = crate::setup::after_start(m, &settings, &layout).await {
                    logs::system(&app, Level::Warn, format!("{}'s start-up step failed: {e}", m.name));
                }
            });
        }

        let running = self.running.clone();
        let problems = self.problems.clone();
        let (pending, crashed) = (self.pending.clone(), self.crashed_tx.clone());
        let pools = self.php.clone();
        let logs_to_read = [kind.log_path(layout), layout.logs().join(format!("{}-output.log", kind.id()))];
        let app = app.clone();
        let stop_cmd = spec.stop_cmd;
        // The stop command (mysqladmin, nginx -s quit) needs the same library path.
        let stop_env = spec.env.clone();
        tauri::async_runtime::spawn(async move {
            let group = group.ok();
            let (state, message) = tokio::select! {
                status = child.wait() => match status {
                    Ok(s) if s.success() => (ServiceState::Stopped, None),
                    Ok(s) => {
                        let tail: String = logs_to_read.iter().map(|p| diagnose::tail(p, 8 * 1024)).collect();
                        let problem = diagnose::explain_exit(kind.label(), s.code(), &tail);
                        let message = format!("{}: {}", problem.title, problem.detail);
                        problems.lock().unwrap().insert(kind, problem);
                        (ServiceState::Error, Some(message))
                    }
                    Err(e) => (ServiceState::Error, Some(e.to_string())),
                },
                _ = stop_rx => {
                    let asked = match &stop_cmd {
                        Some((program, args)) => {
                            let mut c = Command::new(program);
                            c.args(args).envs(stop_env.iter().map(|(k, v)| (*k, v))).stdout(Stdio::null()).stderr(Stdio::null());
                            procgroup::prepare(&mut c);
                            c.status().await.is_ok_and(|s| s.success())
                        }
                        None => group.as_ref().is_some_and(|g| g.signal_term()),
                    };
                    if !asked || tokio::time::timeout(STOP_TIMEOUT, child.wait()).await.is_err() {
                        match &group {
                            Some(g) => g.kill(),
                            None => { let _ = child.start_kill(); }
                        }
                    }
                    let _ = child.wait().await;
                    (ServiceState::Stopped, None)
                }
            };
            // Clean up anything the service left behind (e.g. Apache's worker process).
            if let Some(g) = &group {
                g.kill();
            }
            drop(group);
            let web_servers_left = {
                let mut running = running.lock().await;
                running.remove(&kind);
                running.keys().any(|k| k.web_server().is_some())
            };
            if kind.web_server().is_some() && !web_servers_left {
                pools.stop_all(&app).await;
            }
            match &message {
                Some(m) => logs::system(&app, Level::Error, m.clone()),
                None => logs::system(&app, Level::Info, format!("{} stopped", kind.label())),
            }
            emit_status(&app, kind, state, message);
            // Only a crash: a clean exit or a requested stop ends with Stopped.
            if state == ServiceState::Error {
                pending.lock().unwrap().insert(kind);
                let _ = crashed.send(kind);
            }
        });

        Ok(())
    }

    pub async fn stop(&self, app: &AppHandle, kind: ServiceKind) {
        if self.pending.lock().unwrap().remove(&kind) {
            logs::system(app, Level::Info, format!("{} won't be restarted after its crash", kind.label()));
        }
        let mut running = self.running.lock().await;
        if let Some(handle) = running.get_mut(&kind)
            && let Some(tx) = handle.stop_tx.take() {
                handle.state = ServiceState::Stopping;
                let _ = tx.send(());
                emit_status(app, kind, ServiceState::Stopping, None);
                logs::system(app, Level::Info, format!("Stopping {}", kind.label()));
            }
    }

    /// Applies changed sites to a running web server without dropping its connections:
    /// Nginx re-reads its config (`-s reload`, every OS) and Apache on Linux and macOS
    /// restarts gracefully (SIGUSR1). The PHP pools are matched to the sites first, and the
    /// new config is tested before the server sees it, since Apache exits on a graceful
    /// restart with a broken config. Returns false when the server has to be restarted
    /// instead: Apache on Windows has no graceful restart as a console process.
    pub async fn reload(&self, app: &AppHandle, kind: ServiceKind, settings: &Settings, layout: &Layout) -> Result<bool> {
        let Some(server) = kind.web_server() else { return Ok(false) };
        let pid = match self.running.lock().await.get(&kind) {
            Some(h) if h.state == ServiceState::Running => h.pid,
            _ => return Ok(true),
        };
        if cfg!(windows) && kind == ServiceKind::Apache {
            return Ok(false);
        }
        let sites = sites::served(settings, layout);
        let plan = php::plan(settings, layout, &sites);
        if kind != ServiceKind::Frankenphp {
            self.php.ensure(app, settings, layout, &plan).await?;
        }
        sites::write_config(settings, layout, &sites, &plan, server)?;
        if kind == ServiceKind::Apache {
            configs::write_apache(settings, layout, &plan)?;
        }
        let spec = launch_spec(kind, settings, layout)?;
        if let Some(output) = server_config_test(&spec).await {
            return Err(Error::msg(format!("{} kept its current sites because the new config has an error:\n{output}", kind.label())));
        }
        if let Some(admin) = admin_port(kind, settings) {
            // Through the admin API: Caddy swaps configs without dropping connections.
            let mut args = spec.test.clone().unwrap_or_default();
            args[0] = "reload".into();
            args.extend(["--address".into(), format!("127.0.0.1:{admin}")]);
            let mut cmd = Command::new(&spec.program);
            cmd.args(args).current_dir(&spec.cwd).envs(spec.env.iter().map(|(k, v)| (*k, v)));
            procgroup::prepare(&mut cmd);
            let out = cmd.output().await?;
            if !out.status.success() {
                return Err(Error::msg(format!("{} didn't reload: {}", kind.label(), String::from_utf8_lossy(&out.stderr).trim())));
            }
        } else if kind == ServiceKind::Nginx {
            let (program, mut args) = spec.stop_cmd.ok_or_else(|| Error::msg("Nginx has no control command"))?;
            if let Some(last) = args.last_mut() {
                *last = "reload".into();
            }
            let mut cmd = Command::new(program);
            cmd.args(args).current_dir(&spec.cwd);
            procgroup::prepare(&mut cmd);
            let out = cmd.output().await?;
            if !out.status.success() {
                return Err(Error::msg(format!("Nginx didn't reload: {}", String::from_utf8_lossy(&out.stderr).trim())));
            }
        } else {
            #[cfg(unix)]
            if let Some(pid) = pid {
                // SAFETY: signals the Apache parent process this supervisor started.
                unsafe { libc::kill(pid as i32, libc::SIGUSR1) };
            }
            #[cfg(not(unix))]
            let _ = pid;
        }
        logs::system(app, Level::Info, format!("{} reloaded its sites", kind.label()));
        Ok(true)
    }

    /// Stops everything and waits (bounded) for the processes to exit.
    pub async fn shutdown(&self) {
        {
            let mut running = self.running.lock().await;
            for handle in running.values_mut() {
                if let Some(tx) = handle.stop_tx.take() {
                    let _ = tx.send(());
                }
            }
        }
        let deadline = tokio::time::Instant::now() + STOP_TIMEOUT + Duration::from_secs(2);
        while tokio::time::Instant::now() < deadline {
            if self.running.lock().await.is_empty() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

fn emit_status(app: &AppHandle, kind: ServiceKind, state: ServiceState, message: Option<String>) {
    let _ = app.emit("service-status", StatusEvent { kind, state, message });
}

fn pipe_output<R>(app: AppHandle, kind: ServiceKind, reader: Option<R>, log: Arc<Mutex<File>>)
where
    R: AsyncRead + Unpin + Send + 'static,
{
    let Some(reader) = reader else { return };
    tauri::async_runtime::spawn(async move {
        let mut lines = BufReader::new(reader).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let _ = log.lock().await.write_all(format!("{line}\n").as_bytes()).await;
            crate::logs::push(&app, kind.id(), "output", line);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtimes::Runtime;

    const MIN: u64 = 60_000;

    const ECHO: &str = r#"
schema: 1
id: echo
name: Echo
category: tools
blurb: Says things back
source:
  github: someone/echo
  assets:
    windows: { file: "echo-{version}-windows.zip", archive: zip }
    linux: { file: "echo-{version}-linux.tar.gz", archive: targz }
    macos: { file: "echo-{version}-macos.tar.gz", archive: targz }
binary: "echo{{exe}}"
ports:
  http: { default: 7000, label: Web }
run:
  program: "{{home}}/echo{{exe}}"
  args: [--port, "{{port.http}}"]
health: { http: { path: /health } }
"#;

    /// Registers the community service once for every test that needs it (they share the
    /// process, and ids must be unique).
    fn echo() -> u16 {
        static INDEX: std::sync::OnceLock<u16> = std::sync::OnceLock::new();
        *INDEX.get_or_init(|| manifest::register(manifest::parse(ECHO, false).unwrap()).unwrap())
    }

    #[test]
    fn a_manifest_only_service_works_without_an_enum_variant() {
        let i = echo();
        let kind = ServiceKind::from_id("echo").unwrap();
        assert_eq!(kind, ServiceKind::Plugin(i));
        assert_eq!(serde_json::to_string(&kind).unwrap(), "\"echo\"");
        assert_eq!(serde_json::from_str::<ServiceKind>("\"echo\"").unwrap(), kind);
        assert_eq!(kind.label(), "Echo");

        let runtime = Runtime::from_id("echo").unwrap();
        assert_eq!(runtime, Runtime::Plugin(i));
        assert_eq!(serde_json::from_str::<Runtime>("\"echo\"").unwrap(), runtime);
        assert_eq!(runtime.marker(), PathBuf::from(if cfg!(windows) { "echo.exe" } else { "echo" }));
        assert_eq!(crate::cmd::dependents(runtime), vec![kind]);

        // Its default port is another service's and 7001 is busy: it gets 7002, kept on reinstall.
        let mut settings = Settings::default();
        settings.ports.services.insert("other.http".into(), 7000);
        kind.manifest().assign_ports(&mut settings, |p| p != 7001);
        assert_eq!(settings.ports.services.get("echo.http"), Some(&7002));
        kind.manifest().assign_ports(&mut settings, |_| true);
        assert_eq!(kind.port_of(&settings), 7002);

        // It launches from its manifest once installed.
        settings.versions.set("echo", Some("1.0".into()));
        let layout = Layout::new(std::env::temp_dir().join("lr-plugin-service"));
        let home = layout.bin("echo", "1.0");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join(runtime.marker()), "").unwrap();
        let spec = launch_spec(kind, &settings, &layout).unwrap();
        assert_eq!(spec.program, home.join(runtime.marker()));
        assert_eq!(spec.args, vec!["--port".to_string(), "7002".to_string()]);

        // The Services page lists it in its category, with its port to edit.
        let catalog = crate::catalog::catalog();
        assert!(catalog.groups.iter().any(|g| g.id == "tools" && g.items.contains(&"echo")));
        let info = catalog.runtimes.iter().find(|r| r.id == "echo").unwrap();
        assert_eq!((info.ports[0].key.as_str(), info.ports[0].label.as_deref(), info.ports[0].default), ("echo.http", Some("Web"), 7000));
    }

    #[test]
    fn local_service_files_load_update_and_hide() {
        let _list = manifest::lock_extras();
        let dir = std::env::temp_dir().join(format!("lr-local-services-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let put = |folder: &str, text: &str| {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
            std::fs::write(dir.join(folder).join("service.yaml"), text).unwrap();
        };
        let local = ECHO.replace("id: echo", "id: echo-local");
        put("echo-local", &local);
        put("elsewhere", &ECHO.replace("id: echo", "id: echo-elsewhere"));
        put("broken", "schema: 1\nid: broken\n");
        let problems = manifest::load_local(&dir);
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems.iter().any(|p| p.contains("doesn't match its folder")));
        assert!(ServiceKind::from_id("echo-elsewhere").is_none());
        let kind = ServiceKind::from_id("echo-local").unwrap();

        // Adding the same id again updates that service in place.
        let i = manifest::register(manifest::parse(&local.replace("name: Echo", "name: Echo 2"), false).unwrap()).unwrap();
        assert_eq!(ServiceKind::Plugin(i), kind);
        assert_eq!(kind.label(), "Echo 2");
        // Removing hides it everywhere; adding it back reuses its index.
        manifest::unregister("echo-local");
        assert!(ServiceKind::from_id("echo-local").is_none() && Runtime::from_id("echo-local").is_none());
        assert!(!crate::catalog::catalog().runtimes.iter().any(|r| r.id == "echo-local"));
        assert_eq!(manifest::register(manifest::parse(&local, false).unwrap()).unwrap(), i);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_service_file_review_says_what_it_does() {
        let r = manifest::parse(ECHO, false).unwrap().review();
        assert_eq!(r.downloads.as_deref(), Some("GitHub releases of someone/echo"));
        assert_eq!(r.checksum.as_deref(), Some("The SHA-256 GitHub reports for each file"));
        assert_eq!(r.program.as_deref(), Some("{{home}}/echo{{exe}}"));
        assert_eq!(r.args, vec!["--port", "{{port.http}}"]);
        assert_eq!(r.ports, vec![("Web".to_string(), 7000)]);
    }

    #[test]
    fn a_manifest_only_service_cant_take_a_built_in_id() {
        let m = manifest::parse(&ECHO.replace("id: echo", "id: redis"), false).unwrap();
        assert!(manifest::register(m).unwrap_err().to_string().contains("already has a service"));
    }

    #[test]
    fn restart_budget_allows_three_then_stops() {
        let mut b = Budget::default();
        assert_eq!(b.take(0), Some(1));
        assert_eq!(b.take(MIN), Some(2));
        assert_eq!(b.take(2 * MIN), Some(3));
        assert_eq!(b.take(3 * MIN), None);
        // Being refused doesn't extend the window.
        assert_eq!(b.since, 0);
    }

    #[test]
    fn restart_budget_refills_after_the_window() {
        let mut b = Budget::default();
        for t in 0..3 {
            b.take(t * MIN);
        }
        assert_eq!(b.take(4 * MIN), None);
        assert_eq!(b.take(6 * MIN), Some(1));
    }

    #[test]
    fn restart_budget_window_starts_at_the_first_crash() {
        // A service that ran for an hour before crashing gets a fresh window.
        let mut b = Budget::default();
        assert_eq!(b.take(60 * MIN), Some(1));
        assert_eq!(b.since, 60 * MIN);
    }

    #[test]
    fn slow_services_have_a_real_check() {
        // A bare TCP connect answers before a JVM service is ready; only RabbitMQ (no
        // HTTP on its AMQP port) is allowed that.
        for kind in ServiceKind::all().into_iter().filter(|k| k.slow()) {
            assert!(matches!(kind.manifest().check_kind(), Check::Http(..)) || kind == ServiceKind::Rabbitmq, "{kind:?}");
        }
    }

    #[test]
    fn a_copy_installed_elsewhere_offers_only_its_own_files() {
        let settings = Settings::default();
        let layout = Layout::new(std::env::temp_dir().join("lr-external-files"));
        let kind = ServiceKind::Ollama;
        let files = menu_files(kind, &settings, &layout);
        if uses_external(kind, &settings, &layout) {
            // Never LampRabit's own folder or log: only the Ollama app's, when they exist.
            assert!(files.iter().all(|f| !f.path.starts_with(layout.root()) && f.path.exists()), "{files:?}");
        } else {
            assert_eq!(files.iter().map(|f| f.role).collect::<Vec<_>>(), ["folder", "log"]);
        }
        // Its paths render on every platform (no placeholder this platform lacks).
        let m = kind.manifest();
        let x = m.external.as_ref().unwrap();
        let ctx = manifest::Ctx::any(m, &settings, &layout);
        assert!(!ctx.args(&x.config).unwrap().is_empty());
        ctx.args(&x.log).unwrap();
    }

    #[test]
    fn every_service_menu_comes_from_its_manifest() {
        let settings = Settings::default();
        let layout = Layout::new(std::env::temp_dir().join("lr-menu-files"));
        // Built-in ones: another test adds and removes local service files meanwhile.
        for kind in ServiceKind::all().into_iter().filter(|k| !matches!(k, ServiceKind::Plugin(_)) && k.manifest().external.is_none()) {
            let files = menu_files(kind, &settings, &layout);
            let m = kind.manifest();
            // Its config files as the manifest lists them (or its one config), then its log.
            let configs = files.iter().filter(|f| f.role != "log").count();
            assert_eq!(configs, m.config_files.len().max(1), "{kind:?}");
            assert_eq!(files.last().map(|f| f.role), Some("log"), "{kind:?}");
        }
        let postgres = menu_files(ServiceKind::Postgres, &settings, &layout);
        assert!(postgres.iter().any(|f| f.label == "pg_hba.conf (who may connect)"));
        let mailpit = menu_files(ServiceKind::Mailpit, &settings, &layout);
        assert_eq!(mailpit[0].role, "folder");
    }
}
