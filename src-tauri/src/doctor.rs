//! The project doctor: what stands between a project and working, each problem with why it
//! matters and, where LampRabit can, a fix that's previewed before it runs. Checks read
//! what's already known (the project's files, its database's state, the services, the
//! hosts file and certificate state) plus `php -m` for the extensions. Each language gets its
//! own runtime checks: PHP against composer.json, Node against .nvmrc and `engines.node`,
//! Python, Java and Go against their version files, and a dev server that should be running.
//! Nothing is changed here; lib.rs applies a fix by its issue id, after recomputing the issues.

use std::{path::Path, process::Stdio, time::Duration};

use serde::Serialize;
use serde_json::Value;

use crate::{layout::{exe, Layout}, manage, procgroup};

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// The project won't work until it's fixed.
    Error,
    /// It works, but something will go wrong or look wrong.
    Warning,
    /// Worth knowing.
    Info,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    /// Stable for a project's state, so a fix can be asked for by id.
    pub id: String,
    pub severity: Severity,
    pub title: String,
    /// Why it matters, in plain words.
    pub detail: String,
    pub fix: Option<Fix>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fix {
    /// The button: "Use PHP 8.3".
    pub label: String,
    /// What it will do, shown before it runs: "Sets shop's PHP to 8.3 and restarts the web server".
    pub preview: String,
    pub action: FixAction,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FixAction {
    SetPhp { version: String },
    EnableExtension { php: String, name: String },
    RunCommand { label: String, command: String },
    CopyFile { from: String, to: String },
    StartService { service: String },
    CreateDatabase,
    SwitchDatabase { engine: manage::Engine },
    SetEnv { key: String, value: String },
    /// Serves these subdomains of the project too, where its main domain goes.
    AddDomains { hosts: Vec<String> },
    /// Swaps a domain for the project's own in .env's values (project.com → project.test).
    ReplaceEnvDomain { from: String, to: String },
    /// Sends the app the domain asked for (Host) instead of its own address.
    SetKeepHost { keep: bool },
    /// Deletes a dependency folder built for another system, then runs the install command.
    ReinstallDeps { folder: String, command: String },
    ApplySites,
    TrustCa,
    /// Installs a Node version with NVM.
    InstallNode { version: String },
    /// Runs the project's processes on this installed Node version.
    SetNode { version: String },
    /// Starts the project's dev server.
    StartApp,
}

/// A Node project's runtime.
pub struct NodeInput {
    /// Installed Node versions, newest first.
    pub installed: Vec<String>,
    pub nvm: bool,
    /// The version asked for, and where: (spec, "its .nvmrc" / "its settings").
    pub wanted: Option<(String, &'static str)>,
    /// The version it runs on, when that resolves.
    pub version: Option<String>,
    /// package.json's `engines.node`.
    pub engines: Option<String>,
}

/// The runtime of a Python, Java or Go project.
pub struct RuntimeInput {
    pub label: &'static str,
    pub installed: bool,
    /// What its version file asks for, and that file.
    pub request: Option<(String, &'static str)>,
    /// Whether an installed version matches the request.
    pub matched: bool,
    /// The version it runs on instead.
    pub version: Option<String>,
}

/// A project served by its own dev server.
pub struct AppInput {
    /// stopped, starting, running, crashed.
    pub state: &'static str,
    pub exit_code: Option<i32>,
    /// Something listens for the domain anyway (a dev server started in a terminal).
    pub routed: bool,
}

/// What lib.rs knows about a project, for the checks.
pub struct Input<'a> {
    pub name: &'a str,
    pub dir: &'a Path,
    pub layout: &'a Layout,
    /// "php", "node"…
    pub language: &'a str,
    pub framework: Option<&'a str>,
    pub url: &'a str,
    /// Its main domain (shop.test) and its extra domains (admin.shop.test…).
    pub domain: &'a str,
    pub extra_domains: Vec<String>,
    /// Extra domains that go where the main domain goes (the same app).
    pub extra_to_main: Vec<String>,
    /// The domain goes to a port (a dev server or process) rather than files.
    pub proxied: bool,
    /// That app is sent the domain asked for, not its own address.
    pub keep_host: bool,
    pub ssl: bool,
    /// The PHP version the project runs on, and every installed one.
    pub php: Option<&'a str>,
    pub php_installed: Vec<String>,
    pub php_requirement: Option<&'a str>,
    /// (manager, installed, outdated) from the project's facts.
    pub dependencies: Vec<(String, bool, bool)>,
    pub package_manager: &'a str,
    pub database: Option<manage::DbStatus>,
    /// The web server that serves it: its id, label, whether it's installed and running.
    pub server: (&'a str, &'a str, bool, bool),
    pub hosts_ok: bool,
    pub needs_apply: bool,
    pub ca_trusted: Option<bool>,
    /// Some when it's a Git repository: whether Git knows a name and email to commit with.
    pub git_identity: Option<bool>,
    /// Set for Node projects.
    pub node: Option<NodeInput>,
    /// Set for Python, Java and Go projects.
    pub runtime: Option<RuntimeInput>,
    /// Set when the domain is served by the project's own dev server.
    pub app: Option<AppInput>,
}

pub async fn check(input: &Input<'_>) -> Vec<Issue> {
    let mut issues = Vec::new();
    let mut add = |id: &str, severity, title: String, detail: String, fix: Option<Fix>| issues.push(Issue { id: id.to_string(), severity, title, detail, fix });

    // The web server: nothing opens while it's stopped.
    let (server_id, server_label, server_installed, server_running) = input.server;
    if !server_installed {
        add("server-missing", Severity::Error, format!("{server_label} isn't installed"), format!("{} is served by {server_label}. Install it on the Services page.", input.name), None);
    } else if !server_running {
        add(
            "server-stopped",
            Severity::Warning,
            format!("{server_label} is stopped"),
            format!("{} doesn't open until {server_label} runs.", input.url),
            Some(Fix { label: format!("Start {server_label}"), preview: format!("Starts {server_label}."), action: FixAction::StartService { service: server_id.to_string() } }),
        );
    }

    if input.language == "php" {
        php_checks(input, &mut add).await;
    }
    if let Some(node) = &input.node {
        node_checks(node, &mut add);
    }
    if let Some(rt) = &input.runtime {
        runtime_checks(rt, &mut add);
    }
    if let Some(app) = &input.app {
        app_checks(input, app, &mut add);
    }

    // Dependencies: vendor/ or node_modules missing, or older than the lock file.
    for (manager, installed, outdated) in &input.dependencies {
        let command = install_command(manager, input.package_manager);
        let folder = if manager == "composer" { "vendor" } else { "node_modules" };
        if !installed {
            add(
                &format!("deps-missing-{manager}"),
                Severity::Error,
                format!("{} dependencies aren't installed", title_case(manager)),
                format!("There's no {folder}/ folder, so the project can't load its packages."),
                Some(Fix { label: format!("Run {command}"), preview: format!("Runs {command} in the project (its output shows under Commands)."), action: FixAction::RunCommand { label: command.clone(), command } }),
            );
        } else if *outdated {
            add(
                &format!("deps-outdated-{manager}"),
                Severity::Warning,
                format!("{} dependencies are out of date", title_case(manager)),
                format!("The lock file changed since {folder}/ was installed (a pull or a branch switch), so the code may expect packages that aren't there."),
                Some(Fix { label: format!("Run {command}"), preview: format!("Runs {command} in the project (its output shows under Commands)."), action: FixAction::RunCommand { label: command.clone(), command } }),
            );
        }
    }

    // .env: frameworks read their settings from it; the example is the template.
    let has_env = input.dir.join(".env").is_file();
    if !has_env && input.dir.join(".env.example").is_file() {
        add(
            "env-missing",
            Severity::Error,
            ".env is missing".into(),
            "The project reads its settings (database, app URL, keys) from .env, and there's only .env.example.".into(),
            Some(Fix { label: "Create .env from .env.example".into(), preview: "Copies .env.example to .env; nothing is overwritten.".into(), action: FixAction::CopyFile { from: ".env.example".into(), to: ".env".into() } }),
        );
    }

    // The database the config names.
    if let Some(db) = &input.database {
        if !db.installed {
            let fix = db.alternative.as_ref().map(|alt| Fix {
                label: format!("Use {}", alt.label),
                preview: format!("Points the project at {} (port {}) in its config.", alt.label, alt.port),
                action: FixAction::SwitchDatabase { engine: alt.engine },
            });
            add("db-missing", Severity::Error, format!("{} isn't installed", db.label), db.reason.clone().unwrap_or_else(|| format!("The project's database lives on {}.", db.label)), fix);
        } else if !db.running {
            add(
                "db-stopped",
                Severity::Error,
                format!("{} is stopped", db.label),
                format!("The project can't reach its database {} until {} runs.", db.database, db.label),
                db.engine.service().map(|s| Fix { label: format!("Start {}", db.label), preview: format!("Starts {}.", db.label), action: FixAction::StartService { service: s.id().to_string() } }),
            );
        } else if db.exists == Some(false) {
            add(
                "db-not-created",
                Severity::Error,
                format!("The database {} doesn't exist yet", db.database),
                format!("{} is running, but has no database called {}.", db.label, db.database),
                Some(Fix { label: "Create it".into(), preview: format!("Creates the empty database {} in {} (utf8mb4 for MySQL-family servers).", db.database, db.label), action: FixAction::CreateDatabase }),
            );
        }
    }

    // Laravel (Statamic is a Laravel app); framework names are as sites.rs shows them.
    let laravel = input.framework.is_some_and(|f| f.eq_ignore_ascii_case("laravel") || f.eq_ignore_ascii_case("statamic"));
    if laravel {
        laravel_checks(input.dir, input.package_manager, has_env, &mut add);
    }
    // Laravel builds links and redirects from APP_URL.
    if has_env && laravel {
        let env = std::fs::read_to_string(input.dir.join(".env")).unwrap_or_default();
        let app_url = env.lines().find_map(|l| l.strip_prefix("APP_URL=")).map(|v| v.trim().trim_matches('"').trim_end_matches('/').to_string());
        let want = input.url.trim_end_matches('/');
        if let Some(have) = app_url.filter(|h| !h.is_empty() && h != want) {
            add(
                "app-url",
                Severity::Warning,
                "APP_URL doesn't match the site".into(),
                format!("APP_URL is {have}, but the site is {want}: links, redirects and assets may point at the wrong place."),
                Some(Fix { label: format!("Set APP_URL to {want}"), preview: format!("Changes APP_URL in .env to {want}."), action: FixAction::SetEnv { key: "APP_URL".into(), value: want.to_string() } }),
            );
        }
    }
    // Frameworks that can list their routes' domains themselves.
    let symfony = input.framework.is_some_and(|f| f.eq_ignore_ascii_case("symfony"));
    if has_env && (laravel || symfony) {
        let env = std::fs::read_to_string(input.dir.join(".env")).unwrap_or_default();
        framework_domain_checks(input, &env, laravel, &mut add).await;
    }
    // Every language and framework: settings from where the project lived before (WSL, a
    // server, Valet), dependencies built on another system, and apps with several domains.
    if has_env {
        let env = std::fs::read_to_string(input.dir.join(".env")).unwrap_or_default();
        env_domain_checks(input, &env, &mut add);
    }
    other_system_checks(input, &mut add);
    keep_host_check(input, &mut add);

    // The domain: the hosts file and the web server's config follow the projects.
    if !input.hosts_ok {
        add(
            "hosts",
            Severity::Error,
            "The hosts file doesn't list this site".into(),
            format!("{} won't resolve to this computer until the hosts file is updated (your system asks for approval).", input.url),
            Some(Fix { label: "Update the hosts file".into(), preview: "Writes LampRabit's block in the hosts file; your system asks for administrator approval.".into(), action: FixAction::ApplySites }),
        );
    } else if input.needs_apply {
        add(
            "config-stale",
            Severity::Warning,
            "The web server's config is out of date".into(),
            "Projects or domains changed since the web server started; it serves the old list until it reloads.".into(),
            Some(Fix { label: "Apply".into(), preview: "Rewrites the web server's sites and reloads it.".into(), action: FixAction::ApplySites }),
        );
    }
    if input.ssl && input.ca_trusted == Some(false) {
        add(
            "ca-untrusted",
            Severity::Warning,
            "Browsers will warn about this site's certificate".into(),
            "LampRabit's local certificate authority isn't trusted on this computer yet, so https:// shows a security warning.".into(),
            Some(Fix { label: "Trust the certificate".into(), preview: "Adds LampRabit's local certificate authority to your trust store; your system asks to confirm.".into(), action: FixAction::TrustCa }),
        );
    }

    if input.git_identity == Some(false) {
        add("git-identity", Severity::Info, "Git doesn't know who you are".into(), "Commits will fail until Git has a name and email: set them in the Git tab (for this repository only, or globally).".into(), None);
    }

    // A framework's own check and the general one can find the same thing: keep the first.
    let mut seen = std::collections::HashSet::new();
    issues.retain(|i| seen.insert(i.id.clone()));
    issues.sort_by_key(|i| i.severity);
    issues
}

/// PHP version against composer.json, and the extensions it asks for.
async fn php_checks(input: &Input<'_>, add: &mut impl FnMut(&str, Severity, String, String, Option<Fix>)) {
    let Some(php) = input.php else {
        add("php-missing", Severity::Error, "PHP isn't installed".into(), "The project is PHP, and no PHP version is installed. Install one on the Services page.".into(), None);
        return;
    };
    // FrankenPHP runs its own PHP, whatever version the project picks.
    if let Some(req) = input.php_requirement.filter(|_| input.server.0 != "frankenphp")
        && satisfies(php, req) == Some(false) {
            // The newest installed version that fits, if any.
            let mut fitting: Vec<&String> = input.php_installed.iter().filter(|v| satisfies(v, req) == Some(true)).collect();
            fitting.sort_by_key(|v| version_key(v));
            let fix = fitting.last().map(|v| Fix {
                label: format!("Use PHP {v}"),
                preview: format!("Sets {}'s PHP to {v} (other projects keep theirs) and restarts the web server.", input.name),
                action: FixAction::SetPhp { version: v.to_string() },
            });
            let hint = if fix.is_some() { "" } else { " Install a version that does on the Services page." };
            add("php-version", Severity::Error, format!("PHP {php} doesn't match the project"), format!("composer.json asks for PHP {req}.{hint}"), fix);
        }
    let wanted = composer_extensions(input.dir);
    if wanted.is_empty() {
        return;
    }
    let Some(loaded) = php_modules(input.layout, php).await else { return };
    for ext in wanted.iter().filter(|e| !loaded.contains(*e)) {
        add(
            &format!("ext-{ext}"),
            Severity::Error,
            format!("The PHP extension {ext} isn't enabled"),
            format!("composer.json requires ext-{ext}, and PHP {php} doesn't load it."),
            cfg!(windows).then(|| Fix {
                label: format!("Enable {ext}"),
                preview: format!("Turns on {ext} for PHP {php} (downloading it when it isn't bundled) and restarts PHP."),
                action: FixAction::EnableExtension { php: php.to_string(), name: ext.clone() },
            }),
        );
    }
}

/// Node installed, the version the project asks for, and that version against `engines.node`.
fn node_checks(node: &NodeInput, add: &mut impl FnMut(&str, Severity, String, String, Option<Fix>)) {
    // A spec NVM can install by number ("20", "20.11.1"); "lts/*" and names aren't.
    let installable = |spec: &str| node.nvm && spec.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    let install_fix = |spec: &str| {
        installable(spec).then(|| Fix {
            label: format!("Install Node {spec}"),
            preview: format!("Installs Node {spec} with NVM; the project picks it up the next time it starts."),
            action: FixAction::InstallNode { version: spec.to_string() },
        })
    };
    if node.installed.is_empty() {
        let (detail, fix) = match &node.wanted {
            Some((spec, _)) => (format!("The project is Node, and no Node version is installed. It asks for {spec}."), install_fix(spec)),
            None => ("The project is Node, and no Node version is installed. Install one on Services → Node.js.".to_string(), None),
        };
        add("node-missing", Severity::Error, "Node.js isn't installed".into(), detail, fix);
        return;
    }
    if let (Some((spec, source)), None) = (&node.wanted, &node.version) {
        add(
            "node-version-missing",
            Severity::Error,
            format!("Node {spec} isn't installed"),
            format!("{} asks for Node {spec}, so its dev server and commands won't start until it's installed (or another version is picked in its Settings).", title_case(source)),
            install_fix(spec),
        );
        return;
    }
    let (Some(version), Some(engines)) = (&node.version, &node.engines) else { return };
    if satisfies(version, engines) != Some(false) {
        return;
    }
    let fitting = node.installed.iter().find(|v| satisfies(v, engines) == Some(true));
    let hint = if fitting.is_some() { "" } else { " None of the installed versions does: install one on Services → Node.js." };
    add(
        "node-engines",
        Severity::Warning,
        format!("Node {version} doesn't match the project"),
        format!("package.json's engines asks for Node {engines}; packages may refuse to install or behave differently.{hint}"),
        fitting.map(|v| Fix {
            label: format!("Use Node {v}"),
            preview: format!("Runs the project's dev server and commands on Node {v} (saved in its settings; .nvmrc isn't changed)."),
            action: FixAction::SetNode { version: v.clone() },
        }),
    );
}

/// Python, Java and Go: installed at all, and the version the project's file asks for.
fn runtime_checks(rt: &RuntimeInput, add: &mut impl FnMut(&str, Severity, String, String, Option<Fix>)) {
    let label = rt.label;
    if !rt.installed {
        add("runtime-missing", Severity::Error, format!("{label} isn't installed"), format!("The project is {label}, and no {label} version is installed. Install one on the Services page."), None);
        return;
    }
    if let (Some((want, file)), false) = (&rt.request, rt.matched) {
        let runs_on = rt.version.as_deref().map(|v| format!(" It runs on {label} {v} instead.")).unwrap_or_default();
        add("runtime-version", Severity::Warning, format!("{label} {want} isn't installed"), format!("{file} asks for {label} {want}.{runs_on} Install it on the Services page."), None);
    }
}

/// The dev server that serves the domain: crashed, or not started.
fn app_checks(input: &Input<'_>, app: &AppInput, add: &mut impl FnMut(&str, Severity, String, String, Option<Fix>)) {
    if app.routed || matches!(app.state, "running" | "starting") {
        return;
    }
    let start = |label: &str| Some(Fix { label: label.into(), preview: format!("Starts {}'s dev server; its output shows under Commands.", input.name), action: FixAction::StartApp });
    if app.state == "crashed" {
        let code = app.exit_code.map(|c| format!(" (exit code {c})")).unwrap_or_default();
        add("app-crashed", Severity::Error, "The dev server stopped with an error".into(), format!("It exited{code}, so {} shows a \"not running\" page. Its last lines are under Commands.", input.url), start("Start it again"));
    } else {
        // Dev servers never start on their own (they're started by hand, with a profile or at
        // launch), so this is worth knowing rather than a fault.
        add("app-stopped", Severity::Info, "The dev server isn't running".into(), format!("{} shows a \"not running\" page until it starts.", input.url), start("Start the dev server"));
    }
}

/// What a fresh clone of a Laravel app is missing: its encryption key, the built Vite assets,
/// and the public/storage link.
fn laravel_checks(dir: &Path, package_manager: &str, has_env: bool, add: &mut impl FnMut(&str, Severity, String, String, Option<Fix>)) {
    let run = |label: &str, command: &str| Some(Fix { label: label.into(), preview: format!("Runs {command} in the project (its output shows under Commands)."), action: FixAction::RunCommand { label: command.into(), command: command.into() } });
    if has_env {
        let env = std::fs::read_to_string(dir.join(".env")).unwrap_or_default();
        let key = env.lines().find_map(|l| l.trim().strip_prefix("APP_KEY=")).map(|v| v.trim().trim_matches('"').trim_matches('\''));
        if key == Some("") {
            add("app-key", Severity::Error, "APP_KEY is empty".into(), "Laravel can't encrypt sessions or cookies without it, so every page fails with \"No application encryption key has been specified\".".into(), run("Generate a key", "php artisan key:generate"));
        }
    }
    // @vite() reads public/build/manifest.json, or public/hot while `vite` runs.
    let vite = ["vite.config.js", "vite.config.ts", "vite.config.mjs"].iter().any(|f| dir.join(f).is_file());
    let public = dir.join("public");
    if vite && !public.join("build").join("manifest.json").is_file() && !public.join("hot").is_file() {
        let pm = match package_manager {
            "pnpm" | "yarn" | "bun" => package_manager,
            _ => "npm",
        };
        let command = format!("{pm} run build");
        add(
            "vite-manifest",
            Severity::Error,
            "The front-end assets aren't built".into(),
            "There's no public/build/manifest.json and Vite's dev server isn't running, so pages that use @vite fail with \"Vite manifest not found\". Build them, or run the dev script under Commands.".into(),
            Some(Fix { label: format!("Run {command}"), preview: format!("Runs {command} in the project (its output shows under Commands)."), action: FixAction::RunCommand { label: command.clone(), command } }),
        );
    }
    // Uploads saved to the "public" disk are served through public/storage.
    if dir.join("storage").join("app").join("public").is_dir() && std::fs::symlink_metadata(public.join("storage")).is_err() {
        add("storage-link", Severity::Warning, "public/storage isn't linked".into(), "Files saved to the public disk (uploads, avatars) return 404 until public/storage points at storage/app/public.".into(), run("Create the link", "php artisan storage:link"));
    }
}

/// What breaks a Laravel or Symfony app that answers on several domains once it moves here
/// (from WSL, Valet or a server): a Laravel config cache made elsewhere, and routes on
/// domains LampRabit doesn't serve, read from the framework's own route list.
async fn framework_domain_checks(input: &Input<'_>, env: &str, laravel: bool, add: &mut impl FnMut(&str, Severity, String, String, Option<Fix>)) {
    let domain = input.domain;
    let run = |label: &str, command: &str| Some(Fix { label: label.into(), preview: format!("Runs {command} in the project (its output shows under Commands)."), action: FixAction::RunCommand { label: command.into(), command: command.into() } });

    // `php artisan config:cache` freezes .env and config/ into one file, paths included.
    // (Symfony's cache keeps relative paths and rebuilds itself in dev.)
    let cached = input.dir.join("bootstrap").join("cache").join("config.php");
    if let Some(text) = laravel.then(|| std::fs::read_to_string(&cached).ok()).flatten() {
        let norm = |s: &str| s.replace("\\\\", "/").replace('\\', "/").to_ascii_lowercase();
        let here = norm(&input.dir.to_string_lossy());
        if norm(&text).contains(&here) {
            add(
                "config-cached",
                Severity::Warning,
                "Laravel's config is cached".into(),
                "bootstrap/cache/config.php is read instead of .env and config/, so changes to them (and LampRabit's fixes) do nothing until the cache is cleared.".into(),
                run("Clear the caches", "php artisan optimize:clear"),
            );
        } else {
            add(
                "config-cached-elsewhere",
                Severity::Error,
                "Laravel's cached config comes from another computer".into(),
                "bootstrap/cache/config.php was made where the project lived before (WSL, a server), with that computer's paths, database and domains, and Laravel reads it instead of .env.".into(),
                run("Clear the caches", "php artisan optimize:clear"),
            );
        }
        // Domains read from the routes would come from that cache too.
        return;
    }

    let Some(routes) = route_domains(input).await else { return };
    let served = |h: &str| h == domain || input.extra_domains.iter().any(|d| d == h);
    let ours = |h: &str| h.ends_with(&format!(".{domain}"));
    let mut missing: Vec<String> = Vec::new();
    let mut wildcards: Vec<String> = Vec::new();
    let mut foreign: Vec<String> = Vec::new();
    for route in routes {
        // {tenant}.project.test: the part after the parameters.
        let fixed: Vec<&str> = route.split('.').skip_while(|l| l.contains('{')).collect();
        let host = fixed.join(".");
        if host.is_empty() || host == "localhost" || host.parse::<std::net::IpAddr>().is_ok() {
            continue;
        }
        if host != route {
            if host == domain || ours(&host) { wildcards.push(route) } else { foreign.push(host) }
        } else if served(&host) {
        } else if ours(&host) {
            missing.push(host);
        } else {
            foreign.push(host);
        }
    }
    for list in [&mut missing, &mut wildcards, &mut foreign] {
        list.sort();
        list.dedup();
    }

    if !missing.is_empty() {
        let names = missing.join(", ");
        let (title, it) = if missing.len() == 1 { (format!("{names} isn't served"), "it") } else { (format!("{} of the routes' domains aren't served", missing.len()), "they") };
        add(
            "route-domains",
            Severity::Warning,
            title,
            format!("The project's routes answer on {names}, but LampRabit only serves {domain}{}: {it} won't resolve or open.", if input.extra_domains.is_empty() { String::new() } else { format!(" and {}", input.extra_domains.join(", ")) }),
            Some(Fix {
                label: if missing.len() == 1 { format!("Add {names}") } else { format!("Add {} domains", missing.len()) },
                preview: format!("Serves {names} where {domain} goes (the project's files), with hosts entries and certificates, and restarts the web server."),
                action: FixAction::AddDomains { hosts: missing.clone() },
            }),
        );
    }
    if !wildcards.is_empty() {
        add(
            "route-wildcards",
            Severity::Info,
            format!("Routes answer on {}", wildcards.join(", ")),
            format!("The hosts file can't hold a wildcard, so each subdomain you use needs adding under Domains (like acme.{domain})."),
            None,
        );
    }
    // Domains of the place it lived before (admin.project.com): where .env names them, one
    // swap makes them this project's; written in the code, only the code can change.
    let mut hard_coded: Vec<String> = Vec::new();
    let mut bases: Vec<(String, Vec<String>)> = Vec::new();
    for host in foreign {
        match env_base(env, &host) {
            Some(base) => match bases.iter_mut().find(|(b, _)| *b == base) {
                Some((_, hosts)) => hosts.push(host),
                None => bases.push((base, vec![host])),
            },
            None => hard_coded.push(host),
        }
    }
    for (base, hosts) in bases {
        let keys = env_keys_with(env, &base);
        let example = hosts.iter().find(|h| **h != base).map(|h| format!(" ({h} becomes {}{domain})", &h[..h.len() - base.len()])).unwrap_or_default();
        add(
            &format!("foreign-domain-{base}"),
            Severity::Warning,
            format!("The routes answer on {base}, not {domain}"),
            format!("{} {} built from {base} in .env, which this computer doesn't serve. Here the project is {domain}{}.", hosts.join(", "), if hosts.len() == 1 { "is" } else { "are" }, if input.extra_domains.is_empty() { String::new() } else { " and its subdomains".into() }),
            Some(Fix {
                label: format!("Use {domain} in .env"),
                preview: format!("Changes {base} to {domain} in .env's {}{example}. Then add the subdomains the routes use from here.", keys.join(", ")),
                action: FixAction::ReplaceEnvDomain { from: base, to: domain.to_string() },
            }),
        );
    }
    if !hard_coded.is_empty() {
        add(
            "hard-coded-domains",
            Severity::Warning,
            format!("The routes answer on {}", hard_coded.join(", ")),
            format!("{} {} written in the code or config/, and LampRabit serves this project at {domain} and its subdomains. Read the domain from .env (config('app.domain')), so it can be {domain} here and the real one in production.", hard_coded.join(", "), if hard_coded.len() == 1 { "is" } else { "are" }),
            None,
        );
    }
}

/// A .env value, without quotes ("KEY=value", "KEY = \"value\"").
fn env_value(env: &str, key: &str) -> Option<String> {
    env.lines().find_map(|l| {
        let (k, v) = l.trim().split_once('=')?;
        (k.trim() == key).then(|| v.trim().trim_matches('"').trim_matches('\'').to_string())
    })
}

/// The host a .env value names: `https://admin.shop.com:8000/x` and `.shop.com` give
/// admin.shop.com and shop.com; e-mail addresses and plain words give nothing.
fn env_host(value: &str) -> Option<String> {
    let v = value.trim().trim_matches('"').trim_matches('\'');
    let v = v.split_once("://").map_or(v, |(_, rest)| rest);
    let host = v.split(['/', ':', ',', ' ']).next()?.trim_start_matches('.').to_ascii_lowercase();
    let ok = host.contains('.') && !host.contains('@') && host.split('.').all(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
    ok.then_some(host)
}

/// The shortest domain in .env that `host` is, or is a subdomain of: shop.com for
/// admin.shop.com when .env has APP_DOMAIN=shop.com.
pub fn env_base(env: &str, host: &str) -> Option<String> {
    env.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once('=').and_then(|(_, v)| env_host(v)))
        .filter(|v| host == v || host.ends_with(&format!(".{v}")))
        .min_by_key(String::len)
}

/// The .env keys whose values name `domain` (as a host or its parent).
pub fn env_keys_with(env: &str, domain: &str) -> Vec<String> {
    env.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .filter(|(k, v)| !third_party_key(k) && replace_host(v, domain, "x").is_some())
        .map(|(k, _)| k.trim().to_string())
        .collect()
}

/// `value` with the host `from` (on its own or as the end of a longer host) swapped for `to`;
/// None when it doesn't appear. myshop.com and shop.com.au aren't shop.com; an e-mail
/// address keeps its domain.
pub fn replace_host(value: &str, from: &str, to: &str) -> Option<String> {
    let before_ok = |c: Option<char>| c.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '-' || c == '@' || c == '_'));
    let after_ok = |c: Option<char>| c.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == '_'));
    let lower = value.to_ascii_lowercase();
    let mut out = String::new();
    let mut last = 0;
    for (i, _) in lower.match_indices(from) {
        if i < last || !before_ok(lower[..i].chars().last()) || !after_ok(lower[i + from.len()..].chars().next()) {
            continue;
        }
        // www.project.com becomes project.test, which is served; www.project.test isn't.
        let start = if lower[..i].ends_with("www.") && before_ok(lower[..i - 4].chars().last()) && i - 4 >= last { i - 4 } else { i };
        out.push_str(&value[last..start]);
        out.push_str(to);
        last = i + from.len();
    }
    (last > 0).then(|| out + &value[last..])
}

/// The domains Laravel's routes answer on (`Route::domain`), from `php artisan route:list
/// --json` so config() and .env are read as the app reads them. Kept while the routes,
/// config, providers and .env stay the same: the Health panel checks every 15 seconds.
async fn route_domains(input: &Input<'_>) -> Option<Vec<String>> {
    // Laravel: artisan route:list; Symfony: bin/console debug:router.
    let command: &[&str] = if input.dir.join("artisan").is_file() {
        &["artisan", "route:list", "--json"]
    } else if input.dir.join("bin").join("console").is_file() {
        &["bin/console", "debug:router", "--format=json"]
    } else {
        return None;
    };
    if !input.dir.join("vendor").is_dir() {
        return None;
    }
    let php = input.php?;
    let exe = input.layout.bin("php", php).join(exe("php"));
    let ini = input.layout.etc("php").join(php).join("php.ini");
    if !exe.is_file() {
        return None;
    }
    // The newest change among the files that decide the routes.
    fn newest(path: &Path, depth: u8) -> Option<std::time::SystemTime> {
        let meta = std::fs::metadata(path).ok()?;
        let mut best = meta.modified().ok();
        if meta.is_dir() && depth > 0 {
            for entry in std::fs::read_dir(path).ok()?.flatten() {
                best = best.max(newest(&entry.path(), depth - 1));
            }
        }
        best
    }
    let stamp = ["routes", "config", "app/Providers", "app/Controller", "bootstrap", "src/Controller", ".env", ".env.local"].iter().filter_map(|p| newest(&input.dir.join(p), 3)).max();
    let key = (input.dir.to_path_buf(), php.to_string(), stamp);
    if let Some((k, domains)) = ROUTES.lock().ok()?.as_ref().and_then(|m| m.get(input.dir)).cloned()
        && k == key {
            return domains;
        }
    let mut cmd = tokio::process::Command::new(&exe);
    if ini.exists() {
        cmd.arg("-c").arg(&ini);
    }
    // Notices go to stderr, so they can't break the JSON.
    cmd.args(["-d", "display_errors=stderr"]).args(command)
        .current_dir(input.dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    procgroup::prepare(&mut cmd);
    let domains = match tokio::time::timeout(Duration::from_secs(30), cmd.output()).await {
        Ok(Ok(out)) => parse_route_domains(&String::from_utf8_lossy(&out.stdout)),
        _ => None,
    };
    ROUTES.lock().ok()?.get_or_insert_with(Default::default).insert(input.dir.to_path_buf(), (key, domains.clone()));
    domains
}

type RoutesKey = (std::path::PathBuf, String, Option<std::time::SystemTime>);
type RoutesCache = std::collections::HashMap<std::path::PathBuf, (RoutesKey, Option<Vec<String>>)>;
static ROUTES: std::sync::Mutex<Option<RoutesCache>> = std::sync::Mutex::new(None);

/// Each route's domain from the framework's JSON route list, lower-cased, without a port,
/// once each: Laravel's array of routes with `domain`, Symfony's map of routes with `host`
/// ("ANY" for none). Anything printed before the JSON is skipped.
pub fn parse_route_domains(stdout: &str) -> Option<Vec<String>> {
    let start = stdout.find(['[', '{'])?;
    let json: Value = serde_json::from_str(stdout[start..].trim()).ok()?;
    let routes: Vec<&Value> = match &json {
        Value::Array(list) => list.iter().collect(),
        Value::Object(map) => map.values().collect(),
        _ => return None,
    };
    let mut out: Vec<String> = routes
        .into_iter()
        .filter_map(|r| r["domain"].as_str().or_else(|| r["host"].as_str()))
        .filter(|d| !d.eq_ignore_ascii_case("ANY"))
        .map(|d| d.trim().to_ascii_lowercase())
        .map(|d| d.split_once("://").map_or(d.clone(), |(_, h)| h.to_string()))
        .map(|d| d.split(['/', ':']).next().unwrap_or_default().to_string())
        .filter(|d| !d.is_empty())
        .collect();
    out.sort();
    out.dedup();
    Some(out)
}

/// .env keys that set a cookie's domain, in the frameworks that read them.
const COOKIE_KEYS: &[&str] = &["SESSION_DOMAIN", "SESSION_COOKIE_DOMAIN", "COOKIE_DOMAIN", "CSRF_COOKIE_DOMAIN", "AUTH_COOKIE_DOMAIN"];

/// .env keys that name the app's own address, whatever the framework: Laravel, Symfony
/// (DEFAULT_URI), Django (ALLOWED_HOSTS…), Next.js and Auth.js, Vite, Rails and Express apps.
const OWN_KEYS: &[&str] = &[
    "APP_URL", "APP_DOMAIN", "APP_HOST", "BASE_URL", "SITE_URL", "PUBLIC_URL", "DEFAULT_URI", "SERVER_NAME", "NEXTAUTH_URL", "AUTH_URL",
    "NEXT_PUBLIC_APP_URL", "NEXT_PUBLIC_SITE_URL", "VITE_APP_URL", "ALLOWED_HOSTS", "DJANGO_ALLOWED_HOSTS", "CSRF_TRUSTED_ORIGINS", "SANCTUM_STATEFUL_DOMAINS",
];

/// Keys that name another company's service (MAILGUN_DOMAIN, AUTH0_DOMAIN, AWS_…): their
/// domains are real ones, never the project's, and are left alone.
pub fn third_party_key(key: &str) -> bool {
    const NAMES: &[&str] = &[
        "MAIL", "AUTH0", "SHOPIFY", "COGNITO", "OKTA", "SENTRY", "AWS", "S3_", "CDN", "CLOUDFRONT", "FIREBASE", "ALGOLIA", "PUSHER", "STRIPE", "TWILIO", "SES_",
        "POSTMARK", "SENDGRID", "SPACES", "BUNNY", "IMGIX", "AZURE", "GOOGLE", "KEYCLOAK", "CLERK", "SUPABASE", "PAYPAL", "DSN", "SMTP", "REDIS", "DB_", "DATABASE",
    ];
    let key = key.trim().to_ascii_uppercase();
    NAMES.iter().any(|n| key.contains(n))
}

/// Settings brought from where the project lived before, in any framework's .env: a cookie
/// domain browsers refuse here, and the app's own address on another domain.
fn env_domain_checks(input: &Input<'_>, env: &str, add: &mut impl FnMut(&str, Severity, String, String, Option<Fix>)) {
    let domain = input.domain;
    let ours = |h: &str| h == domain || h.ends_with(&format!(".{domain}"));

    // A cookie for .project.com is refused on project.test: no login, no CSRF check passes.
    for key in COOKIE_KEYS {
        let Some(have) = env_value(env, key).filter(|v| !v.is_empty() && v != "null" && v != "None") else { continue };
        let host = have.trim_start_matches('.').to_ascii_lowercase();
        if domain == host || domain.ends_with(&format!(".{host}")) || host == "localhost" {
            continue;
        }
        // Keep a leading dot: it shares the cookie with every subdomain, as it did there.
        let want = if have.starts_with('.') { format!(".{domain}") } else { domain.to_string() };
        add(
            &format!("cookie-domain-{}", key.to_ascii_lowercase()),
            Severity::Error,
            format!("{key} doesn't match the site"),
            format!("{key} is {have}, so browsers refuse the cookie on {domain}: logins don't stick and forms fail their CSRF check (Laravel shows \"419 Page Expired\", Django a 403)."),
            Some(Fix { label: format!("Set {key} to {want}"), preview: format!("Changes {key} in .env to {want}."), action: FixAction::SetEnv { key: key.to_string(), value: want } }),
        );
    }

    // The app's own address: APP_URL=https://project.com, ADMIN_DOMAIN=admin.project.com…
    // Cookie keys have their own issue above; the swap below changes them too.
    let own_key = |k: &str| OWN_KEYS.contains(&k) || (k.ends_with("_DOMAIN") && !COOKIE_KEYS.contains(&k) && !third_party_key(k));
    let mut hosts: Vec<(String, String)> = Vec::new();
    for line in env.lines().filter(|l| !l.trim_start().starts_with('#')) {
        let Some((key, value)) = line.split_once('=') else { continue };
        let key = key.trim().trim_start_matches("export ").trim();
        if !own_key(key) {
            continue;
        }
        for item in value.trim().trim_matches('"').trim_matches('\'').split([',', ' ']) {
            let Some(host) = env_host(item) else { continue };
            let host = host.strip_prefix("www.").unwrap_or(&host).to_string();
            let local = host == "localhost" || host.ends_with(".localhost") || host.parse::<std::net::IpAddr>().is_ok();
            if !local && !ours(&host) {
                hosts.push((host, key.to_string()));
            }
        }
    }
    // One base per family: admin.project.com and staff.project.com are project.com's.
    hosts.sort_by_key(|(h, _)| h.split('.').count());
    let mut bases: Vec<(String, Vec<String>, Vec<String>)> = Vec::new();
    for (host, key) in hosts {
        let found = bases.iter().position(|(b, _, _)| host == *b || host.ends_with(&format!(".{b}")));
        let index = found.or_else(|| {
            // Two subdomains without their parent in .env: their shared parent, if it's a real one.
            let i = bases.iter().position(|(b, _, _)| common_parent(b, &host).is_some())?;
            bases[i].0 = common_parent(&bases[i].0, &host)?;
            Some(i)
        });
        let i = index.unwrap_or_else(|| {
            bases.push((host.clone(), Vec::new(), Vec::new()));
            bases.len() - 1
        });
        if !bases[i].1.contains(&host) {
            bases[i].1.push(host);
        }
        if !bases[i].2.contains(&key) {
            bases[i].2.push(key);
        }
    }
    for (base, names, keys) in bases {
        let changed = env_keys_with(env, &base);
        add(
            &format!("foreign-domain-{base}"),
            Severity::Warning,
            format!("The .env points the app at {base}, not {domain}"),
            format!(
                "{} {} {}, from where the project ran before. Here it's {domain}: links, redirects, cookies and allowed hosts built from {} point somewhere this computer doesn't serve.",
                keys.join(", "),
                if keys.len() == 1 { "names" } else { "name" },
                names.join(", "),
                if keys.len() == 1 { "it" } else { "them" }
            ),
            Some(Fix {
                label: format!("Use {domain} in .env"),
                preview: format!("Changes {base} to {domain} in .env's {} (subdomains keep their names: admin.{base} becomes admin.{domain}). Add the subdomains under Domains afterwards.", changed.join(", ")),
                action: FixAction::ReplaceEnvDomain { from: base, to: domain.to_string() },
            }),
        );
    }
}

/// The parent two hosts share, when it's a real domain (project.com for admin.project.com
/// and staff.project.com; not co.uk or com).
fn common_parent(a: &str, b: &str) -> Option<String> {
    let (a, b): (Vec<&str>, Vec<&str>) = (a.split('.').rev().collect(), b.split('.').rev().collect());
    let shared: Vec<&str> = a.iter().zip(&b).take_while(|(x, y)| x == y).map(|(x, _)| *x).collect();
    let generic = ["co", "com", "net", "org", "gov", "edu", "ac", "or", "ne"];
    if shared.len() < 2 || (shared.len() == 2 && generic.contains(&shared[1])) {
        return None;
    }
    Some(shared.into_iter().rev().collect::<Vec<_>>().join("."))
}

/// This computer's name for its system in package names (esbuild's, Rollup's…).
const fn node_platform() -> &'static str {
    if cfg!(windows) {
        "win32"
    } else if cfg!(target_os = "macos") {
        "darwin"
    } else {
        "linux"
    }
}

/// Dependencies built for another system, as happens when a project moves from WSL (or a
/// Mac) to Windows: node_modules with only Linux builds of esbuild, Rollup, SWC, Tailwind's
/// oxide…, and a Python .venv with Linux's bin/ instead of Windows' Scripts\.
fn other_system_checks(input: &Input<'_>, add: &mut impl FnMut(&str, Severity, String, String, Option<Fix>)) {
    let dir = input.dir;
    let names = |folder: &Path| -> Vec<String> { std::fs::read_dir(folder).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default() };
    let modules = dir.join("node_modules");
    if modules.is_dir() {
        let mut found: Vec<String> = Vec::new();
        for scope in ["@esbuild", "@rollup", "@next", "@tailwindcss", "@parcel", "@swc", "@img", "@biomejs", "@oxc-parser", "@rolldown"] {
            found.extend(names(&modules.join(scope)).into_iter().map(|n| format!("{scope}/{n}")));
        }
        found.extend(names(&modules).into_iter().filter(|n| n.starts_with("lightningcss-")));
        let system = |name: &str| ["win32", "linux", "darwin"].into_iter().find(|p| name.rsplit('/').next().unwrap_or(name).split('-').any(|part| part == *p));
        let builds: Vec<&String> = found.iter().filter(|n| system(n).is_some()).collect();
        if !builds.is_empty() && !builds.iter().any(|n| system(n) == Some(node_platform())) {
            let other = system(builds[0]).unwrap_or_default();
            let other = match other {
                "win32" => "Windows",
                "darwin" => "macOS",
                _ => "Linux (WSL?)",
            };
            let command = install_command("npm", input.package_manager);
            add(
                "deps-other-system-node",
                Severity::Error,
                "node_modules was installed on another system".into(),
                format!("It has {} built for {other} and nothing for this computer, so Vite, esbuild and the other native tools fail (\"installed esbuild for another platform\", \"Cannot find module @rollup/rollup-…\")."
                    , builds[0]),
                Some(Fix { label: format!("Reinstall with {command}"), preview: format!("Deletes node_modules, then runs {command} (its output shows under Commands)."), action: FixAction::ReinstallDeps { folder: "node_modules".into(), command } }),
            );
        }
    }
    for venv in [".venv", "venv"] {
        let path = dir.join(venv);
        let (mine, theirs) = if cfg!(windows) { (path.join("Scripts").join("python.exe"), path.join("bin")) } else { (path.join("bin").join("python"), path.join("Scripts")) };
        if !path.is_dir() || mine.exists() || !theirs.is_dir() {
            continue;
        }
        let python = if cfg!(windows) { format!(r"{venv}\Scripts\python.exe") } else { format!("{venv}/bin/python") };
        let make = if cfg!(windows) { format!("python -m venv {venv}") } else { format!("python3 -m venv {venv}") };
        let command = if dir.join("uv.lock").is_file() {
            "uv sync".to_string()
        } else if dir.join("poetry.lock").is_file() {
            "poetry install".to_string()
        } else if dir.join("requirements.txt").is_file() {
            format!("{make} && {python} -m pip install -r requirements.txt")
        } else {
            make
        };
        add(
            &format!("deps-other-system-{venv}"),
            Severity::Error,
            format!("{venv} was made on another system"),
            format!("It has {} but no {}, so its Python can't run here. A virtual environment only works on the system that made it (usually WSL, for a Windows project).", if cfg!(windows) { "Linux's bin/" } else { r"Windows' Scripts\" }, if cfg!(windows) { r"Scripts\python.exe" } else { "bin/python" }),
            Some(Fix { label: format!("Recreate {venv}"), preview: format!("Deletes {venv}, then runs {command} (its output shows under Commands)."), action: FixAction::ReinstallDeps { folder: venv.into(), command } }),
        );
    }
}

/// An app that answers on several domains but is only ever sent its own address
/// (127.0.0.1:3000) can't tell them apart: the admin domain shows the public site.
fn keep_host_check(input: &Input<'_>, add: &mut impl FnMut(&str, Severity, String, String, Option<Fix>)) {
    if !input.proxied || input.keep_host || input.extra_to_main.is_empty() {
        return;
    }
    let all = format!("{} and {}", input.domain, input.extra_to_main.join(", "));
    add(
        "keep-host",
        Severity::Info,
        "The app can't tell its domains apart".into(),
        format!("{all} go to the same app, which is sent its own address (127.0.0.1) for each, not the domain. If it answers differently per domain (an admin area, tenants, subdomain routing), pass the domain to it."),
        Some(Fix {
            label: "Pass the domain to the app".into(),
            preview: format!("The web server sends {all} to the app as the Host header, and restarts. Vite needs these domains in server.allowedHosts, Django in ALLOWED_HOSTS, Rails in config.hosts."),
            action: FixAction::SetKeepHost { keep: true },
        }),
    );
}

fn install_command(manager: &str, package_manager: &str) -> String {
    if manager == "composer" {
        "composer install".into()
    } else {
        match package_manager {
            "pnpm" => "pnpm install".into(),
            "yarn" => "yarn install".into(),
            "bun" => "bun install".into(),
            _ => "npm install".into(),
        }
    }
}

fn title_case(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// The ext-* packages composer.json requires (not require-dev: production code needs them).
pub fn composer_extensions(dir: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(dir.join("composer.json")) else { return Vec::new() };
    let Ok(json) = serde_json::from_str::<Value>(&text) else { return Vec::new() };
    let mut out: Vec<String> = json["require"].as_object().into_iter().flatten().filter_map(|(k, _)| k.strip_prefix("ext-")).map(|e| e.to_ascii_lowercase()).collect();
    out.sort();
    out.dedup();
    out
}

/// What `php -m` lists, lower-cased (Zend OPcache as "zend opcache" and "opcache").
/// `php -m` per PHP, kept while its program and php.ini stay the same (turning an extension
/// on or off rewrites php.ini). The Health panel checks every 15 seconds; without this,
/// each check started PHP.
type ModulesKey = (std::path::PathBuf, Option<std::time::SystemTime>, Option<std::time::SystemTime>);
type ModulesCache = std::collections::HashMap<String, (ModulesKey, Vec<String>)>;
static MODULES: std::sync::Mutex<Option<ModulesCache>> = std::sync::Mutex::new(None);

async fn php_modules(layout: &Layout, version: &str) -> Option<Vec<String>> {
    let home = layout.bin("php", version);
    let exe = home.join(exe("php"));
    let ini = layout.etc("php").join(version).join("php.ini");
    let modified = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let key: ModulesKey = (exe.clone(), modified(&exe), modified(&ini));
    if let Some((k, mods)) = MODULES.lock().ok()?.get_or_insert_with(Default::default).get(version)
        && *k == key {
            return Some(mods.clone());
        }
    let mods = run_php_m(&exe, &ini).await?;
    MODULES.lock().ok()?.get_or_insert_with(Default::default).insert(version.to_string(), (key, mods.clone()));
    Some(mods)
}

async fn run_php_m(exe: &Path, ini: &Path) -> Option<Vec<String>> {
    let mut cmd = tokio::process::Command::new(exe);
    if ini.exists() {
        cmd.arg("-c").arg(ini);
    }
    cmd.arg("-m").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true);
    procgroup::prepare(&mut cmd);
    let out = tokio::time::timeout(Duration::from_secs(10), cmd.output()).await.ok()?.ok()?;
    let mut mods: Vec<String> = String::from_utf8_lossy(&out.stdout).lines().map(|l| l.trim().to_ascii_lowercase()).filter(|l| !l.is_empty() && !l.starts_with('[')).collect();
    if mods.iter().any(|m| m == "zend opcache") {
        mods.push("opcache".into());
    }
    Some(mods)
}

use crate::version::release as version_key;

/// Whether a version meets a Composer constraint ("^8.2", "~8.1.0", ">=8.1 <8.4",
/// "^8.2 || ^8.3", "8.3.*", "*"); None when the constraint can't be read.
pub fn satisfies(version: &str, constraint: &str) -> Option<bool> {
    let v = pad(&version_key(version));
    let mut any = false;
    for alternative in constraint.split("||").flat_map(|a| a.split('|')) {
        let parts: Vec<&str> = alternative.split([' ', ',']).map(str::trim).filter(|p| !p.is_empty()).collect();
        if parts.is_empty() {
            continue;
        }
        let mut all = true;
        for part in parts {
            all &= one(&v, part)?;
        }
        any |= all;
    }
    Some(any)
}

fn pad(v: &[u64]) -> [u64; 3] {
    [v.first().copied().unwrap_or(0), v.get(1).copied().unwrap_or(0), v.get(2).copied().unwrap_or(0)]
}

fn one(v: &[u64; 3], part: &str) -> Option<bool> {
    if part == "*" {
        return Some(true);
    }
    let (op, rest) = ["^", "~", ">=", "<=", ">", "<", "!=", "==", "="].iter().find_map(|op| part.strip_prefix(op).map(|r| (*op, r))).unwrap_or(("", part));
    let rest = rest.trim().trim_start_matches('v');
    // Wildcards: 8.3.* is >= 8.3.0 and < 8.4.0.
    if rest.contains('*') || rest.contains('x') {
        let fixed: Vec<u64> = rest.split('.').take_while(|p| *p != "*" && *p != "x").map(|p| p.parse().ok()).collect::<Option<_>>()?;
        return Some(fixed.iter().enumerate().all(|(i, n)| v[i] == *n));
    }
    let parsed: Vec<u64> = rest.split(['.', '-']).take(3).map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let given = parsed.len();
    let c = pad(&parsed);
    Some(match op {
        "^" => {
            // Up to the next change of the first non-zero part.
            let upper = if c[0] > 0 { [c[0] + 1, 0, 0] } else if c[1] > 0 { [0, c[1] + 1, 0] } else { [0, 0, c[2] + 1] };
            *v >= c && *v < upper
        }
        "~" => {
            // ~8.1 allows 8.x from 8.1; ~8.1.2 allows 8.1.x from 8.1.2.
            let upper = if given <= 2 { [c[0] + 1, 0, 0] } else { [c[0], c[1] + 1, 0] };
            *v >= c && *v < upper
        }
        ">=" => *v >= c,
        "<=" => *v <= c,
        ">" => *v > c,
        "<" => *v < c,
        "!=" => *v != c,
        // A bare version matches as far as it's written (8.3 is any 8.3.x).
        _ => v.iter().zip(c.iter()).take(given).all(|(a, b)| a == b),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_composer_constraints() {
        assert_eq!(satisfies("8.3.14", "^8.2"), Some(true));
        assert_eq!(satisfies("9.0.0", "^8.2"), Some(false));
        assert_eq!(satisfies("8.1.0", "^8.2"), Some(false));
        assert_eq!(satisfies("8.4.1", ">=8.1 <8.4"), Some(false));
        assert_eq!(satisfies("8.3.9", ">=8.1 <8.4"), Some(true));
        assert_eq!(satisfies("8.3.9", ">=8.1,<8.4"), Some(true));
        assert_eq!(satisfies("8.2.0", "^7.4 || ^8.0"), Some(true));
        assert_eq!(satisfies("8.2.0", "^7.4|^8.0"), Some(true));
        assert_eq!(satisfies("8.2.5", "~8.1"), Some(true));
        assert_eq!(satisfies("8.2.5", "~8.1.0"), Some(false));
        assert_eq!(satisfies("8.3.12", "8.3.*"), Some(true));
        assert_eq!(satisfies("8.4.0", "8.3.*"), Some(false));
        assert_eq!(satisfies("8.3.12", "8.3"), Some(true));
        assert_eq!(satisfies("8.3.12", "*"), Some(true));
        assert_eq!(satisfies("8.3.12", "dev-main"), None);
    }

    #[test]
    fn finds_required_extensions() {
        let dir = std::env::temp_dir().join(format!("lamprabit-doctor-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("composer.json"), r#"{"require":{"php":"^8.2","ext-intl":"*","ext-PDO":"*","laravel/framework":"^11"},"require-dev":{"ext-xdebug":"*"}}"#).unwrap();
        assert_eq!(composer_extensions(&dir), ["intl", "pdo"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn node_issues(node: NodeInput) -> Vec<(String, Option<FixAction>)> {
        let mut out = Vec::new();
        node_checks(&node, &mut |id: &str, _, _, _, fix: Option<Fix>| out.push((id.to_string(), fix.map(|f| f.action))));
        out
    }

    fn node(installed: &[&str], wanted: Option<&str>, version: Option<&str>, engines: Option<&str>) -> NodeInput {
        NodeInput {
            installed: installed.iter().map(|s| s.to_string()).collect(),
            nvm: true,
            wanted: wanted.map(|w| (w.to_string(), "its .nvmrc")),
            version: version.map(str::to_string),
            engines: engines.map(str::to_string),
        }
    }

    #[test]
    fn node_projects() {
        // Nothing installed: offer the .nvmrc version, but not "lts/*", which NVM names differently.
        let issues = node_issues(node(&[], Some("20"), None, None));
        assert!(matches!(&issues[..], [(id, Some(FixAction::InstallNode { version }))] if id == "node-missing" && version == "20"));
        assert!(matches!(&node_issues(node(&[], Some("lts/*"), None, None))[..], [(_, None)]));
        // The .nvmrc version isn't installed.
        let issues = node_issues(node(&["22.11.0"], Some("18"), None, Some(">=18")));
        assert!(matches!(&issues[..], [(id, Some(FixAction::InstallNode { .. }))] if id == "node-version-missing"));
        // engines.node: npm ranges, and the newest installed version that fits.
        let issues = node_issues(node(&["22.11.0", "20.18.0", "18.20.4"], None, Some("22.11.0"), Some("^18.18 || ^20.9")));
        assert!(matches!(&issues[..], [(id, Some(FixAction::SetNode { version }))] if id == "node-engines" && version == "20.18.0"), "{issues:?}");
        assert!(node_issues(node(&["22.11.0"], None, Some("22.11.0"), Some(">=18.0.0"))).is_empty());
        // A range the matcher can't read ("18 - 20") is no claim either way.
        assert!(node_issues(node(&["22.11.0"], None, Some("22.11.0"), Some("18 - 20"))).is_empty());
    }

    #[test]
    fn other_runtimes() {
        let mut out = Vec::new();
        let rt = RuntimeInput { label: "Python", installed: true, request: Some(("3.12".into(), ".python-version")), matched: false, version: Some("3.13.1".into()) };
        runtime_checks(&rt, &mut |id: &str, _, _, detail: String, _| out.push((id.to_string(), detail)));
        assert_eq!(out[0].0, "runtime-version");
        assert!(out[0].1.contains("runs on Python 3.13.1"), "{}", out[0].1);
    }

    #[test]
    fn laravel_clone() {
        let dir = std::env::temp_dir().join(format!("lamprabit-doctor-laravel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("storage/app/public")).unwrap();
        std::fs::create_dir_all(dir.join("public")).unwrap();
        std::fs::write(dir.join(".env"), "APP_NAME=Shop\nAPP_KEY=\nAPP_URL=https://shop.test\n").unwrap();
        std::fs::write(dir.join("vite.config.js"), "export default {}").unwrap();
        let ids = |dir: &Path| {
            let mut out: Vec<(String, Option<String>)> = Vec::new();
            laravel_checks(dir, "pnpm", true, &mut |id: &str, _, _, _, fix: Option<Fix>| out.push((id.to_string(), fix.map(|f| f.label))));
            out
        };
        let want: Vec<(String, Option<String>)> = vec![
            ("app-key".into(), Some("Generate a key".into())),
            ("vite-manifest".into(), Some("Run pnpm run build".into())),
            ("storage-link".into(), Some("Create the link".into())),
        ];
        assert_eq!(ids(&dir), want);
        // A key, Vite's dev server running (public/hot), and the link: nothing to say.
        std::fs::write(dir.join(".env"), "APP_KEY=base64:abc=\n").unwrap();
        std::fs::write(dir.join("public/hot"), "http://localhost:5173").unwrap();
        std::fs::create_dir_all(dir.join("public/storage")).unwrap();
        assert!(ids(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn site_input<'a>(dir: &'a Path, layout: &'a Layout) -> Input<'a> {
        Input {
            name: "shop",
            dir,
            layout,
            language: "php",
            framework: None,
            url: "https://shop.test/",
            domain: "shop.test",
            extra_domains: Vec::new(),
            extra_to_main: Vec::new(),
            proxied: false,
            keep_host: true,
            ssl: true,
            php: None,
            php_installed: Vec::new(),
            php_requirement: None,
            dependencies: Vec::new(),
            package_manager: "npm",
            database: None,
            server: ("apache", "Apache", true, true),
            hosts_ok: true,
            needs_apply: false,
            ca_trusted: Some(true),
            git_identity: None,
            node: None,
            runtime: None,
            app: None,
        }
    }

    fn collect(run: impl FnOnce(&mut dyn FnMut(&str, Severity, String, String, Option<Fix>))) -> Vec<(String, Option<FixAction>, String)> {
        let mut out = Vec::new();
        run(&mut |id: &str, _, _, _, fix: Option<Fix>| out.push((id.to_string(), fix.as_ref().map(|f| f.action.clone()), fix.map(|f| f.preview).unwrap_or_default())));
        out
    }

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("lamprabit-doctor-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    const MOVED_ENV: &str = "APP_URL=https://www.project.com\nADMIN_DOMAIN=admin.project.com\nSTAFF_DOMAIN=staff.project.com\nSESSION_DOMAIN=.project.com\nMAILGUN_DOMAIN=mg.project.com\nMAIL_FROM_ADDRESS=\"hello@project.com\"\nOTHER=https://myproject.com\n";

    #[test]
    fn env_from_another_place_is_found_in_any_framework() {
        let dir = temp("env");
        let layout = Layout::new(&dir);
        let input = site_input(&dir, &layout);
        let found = collect(|mut add| env_domain_checks(&input, MOVED_ENV, &mut add));
        let ids: Vec<&str> = found.iter().map(|(id, _, _)| id.as_str()).collect();
        assert_eq!(ids, ["cookie-domain-session_domain", "foreign-domain-project.com"]);
        assert!(matches!(&found[0].1, Some(FixAction::SetEnv { key, value }) if key == "SESSION_DOMAIN" && value == ".shop.test"));
        assert!(matches!(&found[1].1, Some(FixAction::ReplaceEnvDomain { from, to }) if from == "project.com" && to == "shop.test"));
        // Mailgun's sending domain and the e-mail address are real ones and stay.
        assert!(!found[1].2.contains("MAILGUN_DOMAIN") && found[1].2.contains("ADMIN_DOMAIN"));
        // A local address, or the project's own domains, are fine.
        let fine = collect(|mut add| env_domain_checks(&input, "APP_URL=http://localhost:8000\nADMIN_DOMAIN=admin.shop.test\nSESSION_DOMAIN=null\n", &mut add));
        assert!(fine.is_empty(), "{fine:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn env_domain_swap_keeps_real_domains() {
        let dir = temp("swap");
        std::fs::write(dir.join(".env"), MOVED_ENV.replace('\n', "\r\n")).unwrap();
        let keys = crate::manage::replace_env_domain(&dir, "project.com", "shop.test").unwrap();
        assert_eq!(keys, ["APP_URL", "ADMIN_DOMAIN", "STAFF_DOMAIN", "SESSION_DOMAIN"]);
        let env = std::fs::read_to_string(dir.join(".env")).unwrap();
        assert!(env.contains("APP_URL=https://shop.test\r\n"), "{env}");
        assert!(env.contains("ADMIN_DOMAIN=admin.shop.test\r\n") && env.contains("SESSION_DOMAIN=.shop.test\r\n"));
        assert!(env.contains("MAILGUN_DOMAIN=mg.project.com") && env.contains("hello@project.com") && env.contains("myproject.com"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn subdomains_share_their_parent() {
        assert_eq!(common_parent("admin.project.com", "staff.project.com").as_deref(), Some("project.com"));
        assert_eq!(common_parent("a.one.co.uk", "b.two.co.uk"), None);
        assert_eq!(common_parent("admin.shop.co.uk", "staff.shop.co.uk").as_deref(), Some("shop.co.uk"));
        assert_eq!(replace_host("https://admin.project.com/x", "project.com", "shop.test").as_deref(), Some("https://admin.shop.test/x"));
        assert_eq!(replace_host("project.com.au", "project.com", "shop.test"), None);
    }

    #[test]
    fn reads_route_domains_from_laravel_and_symfony() {
        let laravel = "Deprecated: something\n[{\"domain\":\"admin.shop.test\",\"uri\":\"/\"},{\"domain\":null},{\"domain\":\"{tenant}.shop.test:8000\"},{\"domain\":\"admin.shop.test\"}]";
        assert_eq!(parse_route_domains(laravel).unwrap(), ["admin.shop.test", "{tenant}.shop.test"]);
        let symfony = "{\"home\":{\"path\":\"/\",\"host\":\"ANY\"},\"admin\":{\"path\":\"/\",\"host\":\"admin.project.com\"}}";
        assert_eq!(parse_route_domains(symfony).unwrap(), ["admin.project.com"]);
        assert_eq!(parse_route_domains("Could not open input file: artisan"), None);
    }

    #[test]
    fn finds_dependencies_built_on_another_system() {
        let dir = temp("deps");
        let layout = Layout::new(&dir);
        let other = if node_platform() == "linux" { "darwin" } else { "linux" };
        std::fs::create_dir_all(dir.join("node_modules/@esbuild").join(format!("{other}-x64"))).unwrap();
        std::fs::create_dir_all(dir.join(".venv").join(if cfg!(windows) { "bin" } else { "Scripts" })).unwrap();
        let input = site_input(&dir, &layout);
        let found = collect(|mut add| other_system_checks(&input, &mut add));
        let ids: Vec<&str> = found.iter().map(|(id, _, _)| id.as_str()).collect();
        assert_eq!(ids, ["deps-other-system-node", "deps-other-system-.venv"]);
        assert!(matches!(&found[0].1, Some(FixAction::ReinstallDeps { folder, command }) if folder == "node_modules" && command == "npm install"));
        // With a build for this computer too (an install that covered both), nothing.
        std::fs::create_dir_all(dir.join("node_modules/@esbuild").join(format!("{}-x64", node_platform()))).unwrap();
        std::fs::remove_dir_all(dir.join(".venv")).unwrap();
        assert!(collect(|mut add| other_system_checks(&input, &mut add)).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_app_with_several_domains_is_offered_the_host() {
        let dir = temp("host");
        let layout = Layout::new(&dir);
        let mut input = site_input(&dir, &layout);
        input.proxied = true;
        input.keep_host = false;
        input.extra_to_main = vec!["admin.shop.test".into()];
        let found = collect(|mut add| keep_host_check(&input, &mut add));
        assert!(matches!(found.as_slice(), [(id, Some(FixAction::SetKeepHost { keep: true }), _)] if id == "keep-host"));
        input.keep_host = true;
        assert!(collect(|mut add| keep_host_check(&input, &mut add)).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
