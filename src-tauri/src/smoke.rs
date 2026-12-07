//! `lamprabit --smoke-test <folder> <runtime>…`: installs each runtime (with the versions
//! its needs call for) into a throwaway LampRabit folder, then puts every service through
//! the real supervisor: start, a healthy answer, a second start that must not spawn a
//! second process, stop, and a free port afterwards. One service is also killed to check
//! that "Restart after a crash" brings it back and that Stop then keeps it stopped. With PHP
//! and a web server, a project with extra domains and processes is checked through the
//! web server too. CI runs this on Windows, Linux and macOS (.github/workflows/smoke.yml).
//!
//! It never reads or writes the user's settings: the folder holds its own settings.toml,
//! and every port is moved up by `PORT_SHIFT` so nothing clashes with what the machine
//! runs and nothing needs administrator rights (ports below 1024, the hosts file).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::{
    AppState,
    catalog::{self, Action},
    config::Settings,
    error::{Error, Result},
    layout::Layout,
    runtimes::{self, Release, Runtime},
    services::{ServiceKind, ServiceState},
    templates::DbEngine,
};

const PORT_SHIFT: u64 = 20_000;

pub struct Options {
    pub root: PathBuf,
    pub runtimes: Vec<Runtime>,
}

/// The smoke test's arguments, when the app was started with `--smoke-test`.
pub fn options() -> Option<std::result::Result<Options, String>> {
    let args: Vec<String> = std::env::args().collect();
    let at = args.iter().position(|a| a == "--smoke-test")?;
    let Some(root) = args.get(at + 1).filter(|a| !a.starts_with("--")) else {
        return Some(Err("usage: --smoke-test <empty folder> <runtime id>…".into()));
    };
    let mut runtimes = Vec::new();
    let mut rest = args[at + 2..].iter();
    while let Some(id) = rest.next() {
        // `--service <file>`: a service that isn't built in (`lamprabit service try`).
        if id == "--service" {
            let Some(file) = rest.next() else { return Some(Err("--service needs a service file".into())) };
            let added = std::fs::read_to_string(file).map_err(Error::from).and_then(|text| crate::manifest::parse(&text, false)).and_then(crate::manifest::register);
            match added {
                Ok(i) => runtimes.push(Runtime::Plugin(i)),
                Err(e) => return Some(Err(format!("{file}: {e}"))),
            }
            continue;
        }
        match Runtime::from_id(id) {
            Some(r) => runtimes.push(r),
            None => return Some(Err(format!("unknown runtime \"{id}\""))),
        }
    }
    Some(Ok(Options { root: PathBuf::from(root), runtimes }))
}

/// Settings for the throwaway folder: no hosts file, no update checks, every port shifted,
/// and the web servers that are being tested enabled (the first one primary).
pub fn settings(options: &Options) -> Settings {
    let mut settings = Settings { root_dir: options.root.clone(), manage_hosts: false, check_updates: false, close_to_tray: false, ..Settings::default() };
    settings.auto_restart.clear();
    let mut ports = serde_json::to_value(&settings.ports).unwrap_or_default();
    if let Some(map) = ports.as_object_mut() {
        for value in map.values_mut() {
            if let Some(n) = value.as_u64().filter(|n| n + PORT_SHIFT < 65_000) {
                *value = (n + PORT_SHIFT).into();
            }
        }
    }
    if let Ok(shifted) = serde_json::from_value(ports) {
        settings.ports = shifted;
    }
    for port in settings.ports.services.values_mut() {
        if u64::from(*port) + PORT_SHIFT < 65_000 {
            *port += PORT_SHIFT as u16;
        }
    }
    let servers: Vec<_> = options.runtimes.iter().filter_map(|r| ServiceKind::all().into_iter().find(|k| k.id() == r.id())).filter_map(|k| k.web_server()).collect();
    if !servers.is_empty() {
        settings.web_servers = servers;
    }
    settings
}

#[derive(Debug, Serialize)]
struct Step {
    name: String,
    /// "ok", "skipped" (not available on this platform) or "failed".
    result: &'static str,
    detail: String,
    seconds: f64,
}

struct Report {
    steps: Vec<Step>,
    path: PathBuf,
}

impl Report {
    fn add(&mut self, name: String, started: Instant, outcome: std::result::Result<String, Outcome>) {
        let (result, detail) = match outcome {
            Ok(detail) => ("ok", detail),
            Err(Outcome::Skipped(why)) => ("skipped", why),
            Err(Outcome::Failed(why)) => ("failed", why),
        };
        // stdout for the CI log as it goes; the JSON file for the summary.
        println!("{:<8} {name}: {detail}", result.to_uppercase());
        self.steps.push(Step { name, result, detail, seconds: started.elapsed().as_secs_f64() });
        let _ = std::fs::write(&self.path, serde_json::to_string_pretty(&self.steps).unwrap_or_default());
    }

    fn failed(&self) -> bool {
        self.steps.iter().any(|s| s.result == "failed")
    }
}

enum Outcome {
    Skipped(String),
    Failed(String),
}

impl Outcome {
    fn text(&self) -> String {
        match self {
            Outcome::Skipped(t) | Outcome::Failed(t) => t.clone(),
        }
    }
}

impl From<Error> for Outcome {
    fn from(e: Error) -> Self {
        Outcome::Failed(e.to_string())
    }
}

/// Runs everything and returns the process exit code: 0 when nothing failed.
/// `lamprabit status/services/projects/doctor/logs` and an MCP tool call, against the app's
/// control channel; a request with the wrong token must be refused.
async fn command_line(app: &AppHandle, with_project: bool) -> std::result::Result<String, Outcome> {
    use serde_json::json;
    let fail = |e: crate::error::Error| Outcome::Failed(e.to_string());
    let endpoint = crate::control::reach(false).await.map_err(fail)?;
    let status = crate::control::call(&endpoint, "status", json!({})).await.map_err(fail)?;
    if !status["version"].is_string() {
        return Err(Outcome::Failed(format!("status had no version: {status}")));
    }
    let services = crate::control::call(&endpoint, "services", json!({})).await.map_err(fail)?;
    let projects = crate::control::call(&endpoint, "projects", json!({})).await.map_err(fail)?;
    let logs = crate::control::call(&endpoint, "logs", json!({"lines": 5})).await.map_err(fail)?;
    if !services.is_array() || !projects.is_array() || !logs.is_array() {
        return Err(Outcome::Failed("services, projects or logs didn't answer with a list".into()));
    }
    let mut notes = vec![format!("{} services, {} projects", services.as_array().map_or(0, Vec::len), projects.as_array().map_or(0, Vec::len))];
    // `lamprabit files`: LampRabit's own settings and the hosts file are always listed.
    let files = crate::control::call(&endpoint, "files", json!({})).await.map_err(fail)?;
    let labels: Vec<&str> = files.as_array().into_iter().flatten().filter_map(|f| f["label"].as_str()).collect();
    if !labels.contains(&"settings.toml") || !labels.contains(&"hosts") {
        return Err(Outcome::Failed(format!("files didn't list settings.toml and hosts: {labels:?}")));
    }
    notes.push(format!("{} config files", labels.len()));
    let restarted = crate::control::call(&endpoint, "restart_running", json!({})).await.map_err(fail)?;
    if !restarted.is_array() {
        return Err(Outcome::Failed(format!("restart_running didn't answer with a list: {restarted}")));
    }
    // PHP's extensions, when PHP is one of the runtimes under test.
    // The extension manager only handles LampRabit's Windows builds; elsewhere it has to
    // say so rather than list nothing.
    if labels.contains(&"php.ini") && !cfg!(windows) {
        match crate::control::call(&endpoint, "php.extensions", json!({})).await {
            Err(e) if e.to_string().contains("Windows") => notes.push("PHP extensions: Windows only, says why".into()),
            other => return Err(Outcome::Failed(format!("php.extensions outside Windows should say it's Windows only: {other:?}"))),
        }
    } else if labels.contains(&"php.ini") {
        let ext = crate::control::call(&endpoint, "php.extensions", json!({})).await.map_err(fail)?;
        let count = ext["extensions"].as_array().map_or(0, Vec::len);
        if count == 0 {
            return Err(Outcome::Failed(format!("php.extensions listed nothing: {ext}")));
        }
        notes.push(format!("PHP {} has {count} extensions", ext["version"].as_str().unwrap_or("?")));
    }
    if let (true, Some(name)) = (with_project, projects.as_array().and_then(|p| p.first()).and_then(|p| p["name"].as_str())) {
        let issues = crate::control::call(&endpoint, "doctor", json!({"name": name})).await.map_err(fail)?;
        notes.push(format!("doctor on {name}: {} issues", issues.as_array().map_or(0, Vec::len)));
    }
    for tool in ["list_services", "list_config_files"] {
        let mcp = crate::mcp::answer(false, &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": {}}})).await;
        if mcp.as_ref().is_none_or(|m| m["result"]["isError"] == true) {
            return Err(Outcome::Failed(format!("the MCP tool {tool} failed: {mcp:?}")));
        }
    }
    // `lamprabit logs --follow`: a line written now reaches a client that follows (the app
    // sends lines in batches, the client gets them one by one).
    let marker = format!("smoke follow check {}", std::process::id());
    let (want, follower_endpoint) = (marker.clone(), endpoint.clone());
    let follower = tokio::spawn(async move {
        let mut seen = false;
        let _ = crate::control::follow(&follower_endpoint, |line| {
            seen = line["line"].as_str().is_some_and(|l| l.contains(&want));
            !seen
        })
        .await;
        seen
    });
    tokio::time::sleep(Duration::from_millis(300)).await;
    crate::logs::system(app, crate::logs::Level::Info, marker);
    match tokio::time::timeout(Duration::from_secs(5), follower).await {
        Ok(Ok(true)) => notes.push("logs --follow streams".into()),
        _ => return Err(Outcome::Failed("logs --follow didn't receive a new line within 5 seconds".into())),
    }
    let wrong = crate::control::Endpoint { token: "wrong".into(), ..endpoint.clone() };
    if crate::control::call(&wrong, "status", json!({})).await.is_ok() {
        return Err(Outcome::Failed("a request with the wrong token was answered".into()));
    }
    notes.push("MCP answered; a wrong token is refused".into());
    Ok(notes.join(", "))
}

pub async fn run(app: AppHandle, options: Options) -> i32 {
    let mut report = Report { steps: Vec::new(), path: options.root.join("smoke-report.json") };
    let mut installed = Vec::new();
    for &runtime in &options.runtimes {
        let started = Instant::now();
        let mut outcome = install(&app, runtime).await;
        // Downloads are large and CI networks drop connections now and then; one retry
        // keeps that from failing the run, while a real problem fails twice.
        if matches!(&outcome, Err(Outcome::Failed(e)) if e.contains("network error")) {
            println!("RETRY    install {}: {}", runtime.id(), outcome.as_ref().err().map(Outcome::text).unwrap_or_default());
            outcome = install(&app, runtime).await;
        }
        if outcome.is_ok() {
            installed.push(runtime);
        }
        report.add(format!("install {}", runtime.id()), started, outcome);
    }

    // A runtime that didn't install has already failed (or been skipped) above.
    let kinds: Vec<ServiceKind> = ServiceKind::all().into_iter().filter(|k| installed.iter().any(|r| r.id() == k.id())).collect();
    for &kind in &kinds {
        let started = Instant::now();
        let outcome = lifecycle(&app, kind).await;
        report.add(format!("service {}", kind.id()), started, outcome);
    }
    // Backups come back: a row written, backed up, dropped, restored and read again.
    for (kind, engine) in [(ServiceKind::Mariadb, DbEngine::Mariadb), (ServiceKind::Mysql, DbEngine::Mysql), (ServiceKind::Postgres, DbEngine::Postgres)] {
        if kinds.contains(&kind) {
            let started = Instant::now();
            let outcome = backup_round_trip(&app, kind, engine).await;
            let _ = crate::stop_service(app.clone(), app.state::<AppState>(), kind).await;
            report.add(format!("backup and restore ({})", kind.id()), started, outcome);
        }
    }
    // The crash check on a quick, light service, when one was tested.
    let light = [ServiceKind::Redis, ServiceKind::Memcached, ServiceKind::Mailpit, ServiceKind::Meilisearch];
    if let Some(&kind) = light.iter().find(|k| kinds.contains(k)) {
        let started = Instant::now();
        let outcome = crash_restart(&app, kind).await;
        report.add(format!("restart after a crash ({})", kind.id()), started, outcome);
    }

    // A project's extra domains and processes, through the primary web server.
    let state = app.state::<AppState>();
    let primary = ServiceKind::for_server(state.snapshot().await.0.primary_server());
    if installed.contains(&Runtime::Php) && kinds.contains(&primary) {
        let started = Instant::now();
        let outcome = project(&app, primary).await;
        report.add("project domains and processes".into(), started, outcome);
        state.apps.stop_all().await;
    }

    // Services connected to a project and disconnected again (phase 29).
    let bindable: Vec<ServiceKind> = [ServiceKind::Redis, ServiceKind::Rustfs, ServiceKind::Minio, ServiceKind::Rabbitmq].into_iter().filter(|k| kinds.contains(k)).collect();
    if !bindable.is_empty() {
        let started = Instant::now();
        let outcome = service_binding(&app, &bindable).await;
        for &kind in &bindable {
            let _ = crate::stop_service(app.clone(), app.state::<AppState>(), kind).await;
        }
        report.add("services connected to a project".into(), started, outcome);
    }

    // The command line and MCP, through the control channel as `lamprabit` uses it.
    let started = Instant::now();
    let outcome = command_line(&app, installed.contains(&Runtime::Php)).await;
    report.add("command line and MCP".into(), started, outcome);

    app.state::<AppState>().supervisor.shutdown().await;
    let count = |result: &str| report.steps.iter().filter(|s| s.result == result).count();
    let (ok, skipped, failed) = (count("ok"), count("skipped"), count("failed"));
    println!("smoke test: {ok} ok, {skipped} skipped, {failed} failed ({})", report.path.display());
    if report.failed() { 1 } else { 0 }
}

/// Installs the release a user would get (LTS when there is one, else the newest) after
/// meeting its needs the way the install dialog does.
async fn install(app: &AppHandle, runtime: Runtime) -> std::result::Result<String, Outcome> {
    let state = app.state::<AppState>();
    let unavailable = catalog::catalog().runtimes.into_iter().find(|r| r.id == runtime.id()).and_then(|r| r.unavailable);
    if let Some(why) = unavailable {
        return Err(Outcome::Skipped(why.to_string()));
    }
    // LampRabit's own builds publish from main, after a pull request's smoke test: a runtime
    // whose builds aren't published yet (MariaDB for macOS, before its first merge) is
    // skipped, not failed, or the pull request that adds it could never pass.
    let releases = match runtimes::available(&state.http, runtime, true).await {
        Err(e) if e.to_string().contains(" builds of ") && e.to_string().ends_with(" yet") => return Err(Outcome::Skipped(format!("{e} (LampRabit's builds publish from main)"))),
        other => other?,
    };
    // Python 3.13 for the same reason the requirements prefer it: pgAdmin's wheels.
    let preferred = |r: &&Release| if runtime == Runtime::Python { r.version.starts_with("3.13.") } else { r.label.as_deref() == Some("LTS") };
    let release = releases.iter().find(preferred).or(releases.first()).cloned().ok_or_else(|| Outcome::Skipped("no download for this platform".into()))?;
    let (settings, layout) = state.snapshot().await;
    let mut notes = Vec::new();
    let mut needs = catalog::requirements(app, &state.http, &settings, &layout, runtime, Some(release.version.clone())).await?;
    // Node.js comes through NVM, which a runner may not have (macOS Intel, 2026-12-03: n8n).
    if needs.iter().any(|n| n.runtime == "node" && matches!(n.action, Action::Unavailable { .. })) && crate::node::status(app).await.manager.is_none() {
        crate::node::install_nvm(app, &state.http, &layout).await?;
        notes.push("installed NVM".to_string());
        needs = catalog::requirements(app, &state.http, &settings, &layout, runtime, Some(release.version.clone())).await?;
    }
    for need in needs {
        match need.action {
            Action::Ready { version } => notes.push(format!("{} {version} in use", need.label)),
            Action::Activate { version } => {
                activate(app, need.runtime, &version).await?;
                notes.push(format!("switched to {} {version}", need.label));
            }
            Action::Install { release } => {
                install_release(app, &release).await?;
                notes.push(format!("installed {} {}", need.label, release.version));
            }
            Action::InstallNode { version } => {
                crate::node::install_version(app, &version).await?;
                crate::node::use_version(app, &version).await?;
                notes.push(format!("installed Node.js {version}"));
            }
            Action::UseNode { version } => {
                crate::node::use_version(app, &version).await?;
                notes.push(format!("using Node.js {version}"));
            }
            Action::Unavailable { reason } => return Err(Outcome::Failed(format!("{} {}: {reason}", need.label, need.range))),
        }
    }
    install_release(app, &release).await?;
    let mut detail = release.version.clone();
    if !notes.is_empty() {
        detail.push_str(&format!(" ({})", notes.join(", ")));
    }
    Ok(detail)
}

async fn install_release(app: &AppHandle, release: &Release) -> Result<()> {
    crate::install_runtime(app.clone(), app.state::<AppState>(), release.clone()).await?;
    activate(app, release.runtime.id(), &release.version).await
}

async fn activate(app: &AppHandle, runtime: &str, version: &str) -> Result<()> {
    let runtime = Runtime::from_id(runtime).ok_or_else(|| Error::msg(format!("unknown runtime {runtime}")))?;
    crate::set_active_version(app.clone(), app.state::<AppState>(), runtime, version.to_string()).await
}

async fn info(app: &AppHandle, kind: ServiceKind) -> (Settings, Layout, Option<crate::services::ServiceInfo>) {
    let state = app.state::<AppState>();
    let (settings, layout) = state.snapshot().await;
    let info = state.supervisor.list(&settings, &layout).await.into_iter().find(|s| s.kind == kind);
    (settings, layout, info)
}

/// Why a service isn't up: what the supervisor recorded (else `error`) and its log.
async fn why(app: &AppHandle, kind: ServiceKind, what: &str, error: Option<String>) -> Outcome {
    let (_, layout, info) = info(app, kind).await;
    let mut text = what.to_string();
    match (info.as_ref().and_then(|i| i.problem.as_ref()), error) {
        (Some(p), _) => text.push_str(&format!(": {} {}", p.title.trim_end_matches('.'), p.detail)),
        (None, Some(e)) => text.push_str(&format!(": {e}")),
        (None, None) => {}
    }
    let tail = crate::diagnose::tail(&layout.logs().join(format!("{}-output.log", kind.id())), 1500);
    if !tail.trim().is_empty() {
        text.push_str(&format!("\n--- {}-output.log ---\n{}", kind.id(), tail.trim()));
    }
    Outcome::Failed(text)
}

/// Waits for Running with a healthy probe; slow services get their whole start-up time.
async fn wait_healthy(app: &AppHandle, kind: ServiceKind) -> std::result::Result<u32, Outcome> {
    let state = app.state::<AppState>();
    let deadline = Instant::now() + Duration::from_secs(150);
    while Instant::now() < deadline {
        let (settings, _, info) = info(app, kind).await;
        match info.as_ref().map(|i| i.state) {
            Some(ServiceState::Running) => {
                if kind.probe_now(&settings, &state.http).await {
                    return Ok(info.and_then(|i| i.pid).unwrap_or_default());
                }
            }
            Some(ServiceState::Starting) => {}
            _ => return Err(why(app, kind, "stopped while starting", None).await),
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    Err(why(app, kind, "didn't answer within 150 s", None).await)
}

async fn lifecycle(app: &AppHandle, kind: ServiceKind) -> std::result::Result<String, Outcome> {
    let state = app.state::<AppState>();
    if let Err(e) = crate::start_service(app.clone(), app.state::<AppState>(), kind).await {
        return Err(why(app, kind, "start failed", Some(e.to_string())).await);
    }
    let pid = wait_healthy(app, kind).await?;
    let took = format!("healthy (PID {pid})");

    // Start all, a profile and a second click all call start again: nothing new may spawn.
    let (settings, layout) = state.snapshot().await;
    state.supervisor.start(app, kind, &settings, &layout).await?;
    tokio::time::sleep(Duration::from_secs(1)).await;
    let (_, _, again) = info(app, kind).await;
    if again.as_ref().and_then(|i| i.pid) != Some(pid) {
        return Err(Outcome::Failed(format!("a second start replaced PID {pid} with {:?}", again.and_then(|i| i.pid))));
    }

    crate::stop_service(app.clone(), app.state::<AppState>(), kind).await?;
    if state.supervisor.is_running(kind).await {
        return Err(Outcome::Failed("still running after Stop".into()));
    }
    let port = kind.port_of(&settings);
    // Sockets can linger for a moment after the process is gone.
    let deadline = Instant::now() + Duration::from_secs(10);
    while !crate::services::port_free(port) && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    if !crate::services::port_free(port) {
        return Err(Outcome::Failed(format!("port {port} is still taken after Stop")));
    }
    Ok(format!("{took}, second start ignored, stopped, port {port} free"))
}

/// A database's backup brings its data back: a table with a row, backed up and dropped,
/// then restored and read again, through the same code as the Backups panel.
async fn backup_round_trip(app: &AppHandle, kind: ServiceKind, engine: DbEngine) -> std::result::Result<String, Outcome> {
    if let Err(e) = crate::start_service(app.clone(), app.state::<AppState>(), kind).await {
        return Err(why(app, kind, "start failed", Some(e.to_string())).await);
    }
    wait_healthy(app, kind).await?;
    let (settings, layout) = app.state::<AppState>().snapshot().await;
    let db = "lr_smoke_backup";
    sql(&settings, &layout, engine, None, &format!("CREATE DATABASE {db}")).await?;
    sql(&settings, &layout, engine, Some(db), "CREATE TABLE kept (x INT); INSERT INTO kept VALUES (42);").await?;
    let backup = crate::backups::create(&settings, &layout, engine, db).await?;
    sql(&settings, &layout, engine, None, &format!("DROP DATABASE {db}")).await?;
    crate::backups::restore(&settings, &layout, engine, &backup.path, db).await?;
    let back = sql(&settings, &layout, engine, Some(db), "SELECT x FROM kept").await?;
    if !back.lines().any(|l| l.trim() == "42") {
        return Err(Outcome::Failed(format!("the restored table reads {back:?}, not 42")));
    }
    let _ = std::fs::remove_file(&backup.path);
    Ok(format!("{} bytes, restored", backup.size))
}

/// Runs SQL against LampRabit's server of that engine with its own client, as root.
async fn sql(settings: &Settings, layout: &Layout, engine: DbEngine, db: Option<&str>, statement: &str) -> Result<String> {
    let (program, mut args) = match engine {
        DbEngine::Mariadb | DbEngine::Mysql => {
            let family = if engine == DbEngine::Mariadb { crate::config::Database::Mariadb } else { crate::config::Database::Mysql };
            let cnf = crate::configs::write_client_config(settings, layout, family)?;
            (crate::configs::database_client(settings, layout, family)?, vec![format!("--defaults-extra-file={}", cnf.display()), "-N".into(), "-e".into(), statement.into()])
        }
        _ => {
            let version = settings.versions.get("postgres").ok_or_else(|| Error::msg("PostgreSQL isn't installed"))?;
            let psql = layout.bin("postgres", version).join("bin").join(crate::layout::exe("psql"));
            let port = settings.ports.service("postgres.postgres").to_string();
            (psql, vec!["-h".into(), "127.0.0.1".into(), "-p".into(), port, "-U".into(), "postgres".into(), "-d".into(), db.unwrap_or("postgres").into(), "-tAc".into(), statement.into()])
        }
    };
    if let (Some(db), DbEngine::Mariadb | DbEngine::Mysql) = (db, engine) {
        args.push(db.into());
    }
    let mut cmd = tokio::process::Command::new(&program);
    cmd.args(&args);
    crate::procgroup::prepare(&mut cmd);
    let out = cmd.output().await.map_err(|e| Error::msg(format!("{}: {e}", program.display())))?;
    if !out.status.success() {
        return Err(Error::msg(format!("{statement}: {}", String::from_utf8_lossy(&out.stderr).trim())));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// What a domain answers through the web server's HTTP port.
async fn fetch(app: &AppHandle, port: u16, host: &str) -> String {
    let client = &app.state::<AppState>().http;
    match client.get(format!("http://127.0.0.1:{port}/")).header("Host", host).send().await {
        Ok(r) => r.text().await.unwrap_or_default(),
        Err(e) => format!("(no answer: {e})"),
    }
}

/// A project with extra domains and processes: admin.<project> serves a folder, api.<project>
/// goes to a process (PHP's built-in server), a worker runs without a port, and a process
/// that always exits has to give up after a few restarts.
/// A cloned project whose .env.example names Redis, S3 and AMQP variables: each service is
/// connected the way the Overview's Connect does it (started, its bucket or virtual host
/// made, the lines written), a Python project's processes get those lines, and Disconnect
/// puts .env back exactly as it was.
async fn service_binding(app: &AppHandle, kinds: &[ServiceKind]) -> std::result::Result<String, Outcome> {
    let state = app.state::<AppState>();
    let name = "smoke-bind";
    let (_, layout) = state.snapshot().await;
    let dir = layout.www().join(name);
    std::fs::create_dir_all(&dir).map_err(Error::from)?;
    // requirements.txt makes it a Python project without a framework, so only the names
    // count and nothing is installed into it.
    std::fs::write(dir.join("requirements.txt"), "requests\n").map_err(Error::from)?;
    let example = "APP_NAME=smoke\nREDIS_URL=\n# AWS_BUCKET=\nAMQP_URL=\n";
    std::fs::write(dir.join(".env.example"), example).map_err(Error::from)?;
    let mut done = Vec::new();
    for &kind in kinds {
        let id = kind.id().to_string();
        let lines = crate::bind_project_service(app.clone(), state.clone(), name.into(), id.clone()).await.map_err(|e| Outcome::Failed(format!("connecting {id}: {e}")))?;
        let env = std::fs::read_to_string(dir.join(".env")).map_err(Error::from)?;
        for line in &lines {
            if !env.lines().any(|l| l == line) {
                return Err(Outcome::Failed(format!("{id}: .env lacks {line}:\n{env}")));
            }
        }
        match kind {
            ServiceKind::Rabbitmq => {
                let (settings, _) = state.snapshot().await;
                let port = settings.ports.service("rabbitmq.management");
                let vhost = crate::binding::bucket_name(name);
                let r = state.http.get(format!("http://127.0.0.1:{port}/api/vhosts/{vhost}")).basic_auth("guest", Some("guest")).send().await.map_err(|e| Outcome::Failed(e.to_string()))?;
                if !r.status().is_success() {
                    return Err(Outcome::Failed(format!("RabbitMQ has no virtual host {vhost}: {}", r.status())));
                }
                done.push(format!("rabbitmq: vhost {vhost}"));
            }
            ServiceKind::Rustfs | ServiceKind::Minio => done.push(format!("{id}: bucket {}", crate::binding::bucket_name(name))),
            _ => done.push(format!("{id}: {} line(s)", lines.len())),
        }
        let passed = crate::binding::process_env(&dir);
        if let Some(line) = lines.first().and_then(|l| l.split_once('=')).filter(|(k, v)| !passed.iter().any(|(pk, pv)| pk == k && pv == v)) {
            return Err(Outcome::Failed(format!("a Python project's processes don't get {}={}", line.0, line.1)));
        }
        let kept = crate::unbind_project_service(app.clone(), state.clone(), name.into(), id.clone()).await.map_err(|e| Outcome::Failed(format!("disconnecting {id}: {e}")))?;
        let back = std::fs::read_to_string(dir.join(".env")).map_err(Error::from)?;
        if !kept.is_empty() || back != example {
            return Err(Outcome::Failed(format!("disconnecting {id} left .env as\n{back}(kept {kept:?})")));
        }
    }
    Ok(format!("{}; .env back as it was after each", done.join(", ")))
}

async fn project(app: &AppHandle, web: ServiceKind) -> std::result::Result<String, Outcome> {
    let state = app.state::<AppState>();
    let name = "smoke-site";
    let (settings, layout) = state.snapshot().await;
    let dir = layout.www().join(name);
    let write = |rel: &str, text: &str| -> Result<()> {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap_or(&dir))?;
        Ok(std::fs::write(path, text)?)
    };
    write("index.php", "<?php echo 'main-' . 'ok';")?;
    write("admin/index.html", "admin-ok")?;
    write("api/index.php", "<?php echo 'api-' . 'ok';")?;
    // Script files rather than `php -r "…"`: quoting through cmd.exe and the php shim
    // differs per OS, and a project's commands rarely look like that anyway.
    write("worker.php", "<?php sleep(3600);")?;
    write("flaky.php", "<?php exit(3);")?;
    let tld = &settings.tld;
    let api_port = crate::apps::free_port(&settings);
    let process = |name: &str, command: &str, port: Option<u16>, restart| crate::config::ProjectProcess {
        name: name.into(),
        command: command.into(),
        port,
        restart,
        with_app: false,
        ..Default::default()
    };
    let processes = vec![
        // Runs in api/ through its folder setting, not -t.
        crate::config::ProjectProcess { cwd: "api".into(), ..process("api", "php -S 127.0.0.1:{port}", Some(api_port), crate::config::RestartPolicy::OnFailure) },
        process("worker", "php worker.php", None, crate::config::RestartPolicy::OnFailure),
        process("flaky", "php flaky.php", None, crate::config::RestartPolicy::OnFailure),
    ];
    crate::set_site_processes(app.clone(), app.state::<AppState>(), name.into(), processes).await?;
    let domains = vec![
        crate::config::ExtraDomain { host: format!("admin.{name}.{tld}"), target: crate::config::DomainTarget::Files { root: "admin".into() } },
        crate::config::ExtraDomain { host: format!("api.{name}.{tld}"), target: crate::config::DomainTarget::Process { name: "api".into() } },
    ];
    // Checked like the app checks them: only subdomains of the project's own domain.
    for host in [format!("{name}.{tld}"), format!("other-thing.{tld}")] {
        let wrong = vec![crate::config::ExtraDomain { host: host.clone(), target: crate::config::DomainTarget::Main }];
        if crate::set_site_domains(app.clone(), app.state::<AppState>(), name.into(), wrong).await.is_ok() {
            return Err(Outcome::Failed(format!("{host} was accepted, but only subdomains of {name}.{tld} should be")));
        }
    }
    crate::set_site_domains(app.clone(), app.state::<AppState>(), name.into(), domains).await?;

    if !state.supervisor.is_running(web).await {
        crate::start_service(app.clone(), app.state::<AppState>(), web).await?;
    }
    wait_healthy(app, web).await?;
    let (settings, layout) = state.snapshot().await;
    for process in ["api", "worker", "flaky"] {
        state.apps.start_process(app, &settings, &layout, name, process).await?;
    }
    let http = settings.server_ports(settings.primary_server()).0;
    let checks = [(format!("{name}.{tld}"), "main-ok"), (format!("admin.{name}.{tld}"), "admin-ok"), (format!("api.{name}.{tld}"), "api-ok")];
    // The api process and the restarted server need a moment.
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut answers = Vec::new();
    loop {
        answers.clear();
        for (host, want) in &checks {
            let got = fetch(app, http, host).await;
            answers.push((host.clone(), *want, got));
        }
        if answers.iter().all(|(_, want, got)| got.contains(want)) || Instant::now() > deadline {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    if let Some((host, want, got)) = answers.iter().find(|(_, want, got)| !got.contains(want)) {
        return Err(Outcome::Failed(format!("{host} should answer \"{want}\", got: {}", got.chars().take(300).collect::<String>())));
    }

    // The main domain pointed by hand at the api process, then back to automatic.
    let main_host = format!("{name}.{tld}");
    let api_target = crate::config::DomainTarget::Process { name: "api".into() };
    crate::set_site_main(app.clone(), app.state::<AppState>(), name.into(), Some(api_target)).await?;
    let mut got = String::new();
    for _ in 0..20 {
        got = fetch(app, http, &main_host).await;
        if got.contains("api-ok") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    if !got.contains("api-ok") {
        return Err(Outcome::Failed(format!("{main_host}, pointed at the api process, answered: {}", got.chars().take(200).collect::<String>())));
    }
    crate::set_site_main(app.clone(), app.state::<AppState>(), name.into(), None).await?;
    for _ in 0..20 {
        got = fetch(app, http, &main_host).await;
        if got.contains("main-ok") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    if !got.contains("main-ok") {
        return Err(Outcome::Failed(format!("{main_host}, back on automatic, answered: {}", got.chars().take(200).collect::<String>())));
    }

    let worker = state.apps.status(&crate::apps::process_key(name, "worker")).await;
    if worker.state != "running" {
        return Err(Outcome::Failed(format!("the worker (no port) is {}, not running", worker.state)));
    }
    // flaky exits at once: restarted a few times (2 s apart), then left stopped.
    let key = crate::apps::process_key(name, "flaky");
    let deadline = Instant::now() + Duration::from_secs(40);
    let mut gave_up = false;
    while Instant::now() < deadline && !gave_up {
        tokio::time::sleep(Duration::from_secs(1)).await;
        gave_up = state.apps.logs(&layout, &key).await.iter().any(|l| l.contains("isn't restarted again"));
    }
    if !gave_up {
        return Err(Outcome::Failed("the process that always exits wasn't given up on after a few restarts".into()));
    }
    let restarts = state.apps.logs(&layout, &key).await.iter().filter(|l| l.contains("restarting it")).count();
    crate::processes_all(app.clone(), app.state::<AppState>(), name.into(), false).await?;
    Ok(format!("3 domains answer through {}, the main one follows a hand-picked process and back, worker running, flaky restarted {restarts} times then left stopped", web.label()))
}

/// Kills the service behind the supervisor's back and expects the restart Settings asks
/// for; then stops it and expects it to stay stopped.
async fn crash_restart(app: &AppHandle, kind: ServiceKind) -> std::result::Result<String, Outcome> {
    let state = app.state::<AppState>();
    state.update_settings(|s| {
        s.auto_restart.insert(kind.id().to_string());
    })
    .await?;
    crate::start_service(app.clone(), app.state::<AppState>(), kind).await?;
    let pid = wait_healthy(app, kind).await?;

    let mut system = sysinfo::System::new();
    system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[sysinfo::Pid::from_u32(pid)]), true);
    let killed = system.process(sysinfo::Pid::from_u32(pid)).is_some_and(|p| p.kill());
    if !killed {
        return Err(Outcome::Failed(format!("couldn't kill PID {pid} to simulate a crash")));
    }
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut restarted = None;
    while Instant::now() < deadline && restarted.is_none() {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let (_, _, info) = info(app, kind).await;
        restarted = info.filter(|i| i.state == ServiceState::Running).and_then(|i| i.pid).filter(|&p| p != pid);
    }
    let Some(new_pid) = restarted else {
        return Err(why(app, kind, "wasn't restarted within 30 s of the crash", None).await);
    };
    wait_healthy(app, kind).await?;

    crate::stop_service(app.clone(), app.state::<AppState>(), kind).await?;
    // Longer than the restart loop's pause: a restart that ignored Stop would show by now.
    tokio::time::sleep(Duration::from_secs(4)).await;
    if state.supervisor.is_running(kind).await {
        return Err(Outcome::Failed("came back after Stop".into()));
    }
    Ok(format!("PID {pid} killed, restarted as {new_pid}, stayed stopped after Stop"))
}
