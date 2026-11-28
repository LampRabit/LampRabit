//! Runtime catalog (what can be downloaded) and installer (download, verify, extract).

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;

use crate::{
    error::{Error, Result},
    layout::{Layout, exe},
};

/// Serialized as its id (`"php"`, or a non-built-in manifest's id).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Runtime {
    Apache,
    Nginx,
    Php,
    Mariadb,
    /// Developer tools: a mail catcher and two database web UIs.
    Mailpit,
    Adminer,
    Phpmyadmin,
    /// Public tunnels for sharing sites.
    Ngrok,
    Cloudflared,
    /// Redis with redis-cli: LampRabit's builds on Linux and macOS, the community
    /// redis-windows build (Redis compiled with MSYS2) on Windows.
    Redis,
    /// PHP's package manager, a single `composer.phar` run by the active PHP.
    Composer,
    /// Oracle MySQL, next to MariaDB on its own port.
    Mysql,
    /// Web interface for Redis, served like phpMyAdmin.
    Phpredisadmin,
    /// Memcached: LampRabit's builds on Linux and macOS, nono303's Cygwin build
    /// (repackaged by LampRabit's CI) on Windows.
    Memcached,
    /// Caddy, a single binary from its GitHub releases.
    Caddy,
    /// Java (Eclipse Temurin JDKs from Adoptium), for Java projects and the services that
    /// run on it (Tomcat, Neo4j, OpenSearch).
    Java,
    /// Apache Tomcat, the servlet container for Java web apps; runs on the active Java.
    Tomcat,
    /// FrankenPHP: Caddy with PHP built in, from its GitHub releases.
    Frankenphp,
    /// PostgreSQL, from theseus-rs/postgresql-binaries (built from source for every OS).
    Postgres,
    /// Python, from astral-sh/python-build-standalone (relocatable builds, what uv uses).
    Python,
    /// Web interface for PostgreSQL, served like phpMyAdmin (a maintained fork that runs
    /// on PHP 8; the original stopped at PHP 7).
    Phppgadmin,
    /// pgAdmin 4, PostgreSQL's own admin tool: a Python web app in its own virtual
    /// environment on the active Python.
    Pgadmin,
    /// MongoDB Community Server, from MongoDB's own downloads.
    Mongodb,
    /// MongoDB's shell, from its GitHub releases.
    Mongosh,
    /// MongoDB Database Tools (mongodump, mongorestore…), for backups.
    Mongotools,
    /// MongoDB Compass, MongoDB's desktop app for browsing data.
    Compass,
    /// The sqlite3 command-line shell from sqlite.org (PHP has SQLite built in).
    Sqlite,
    /// ClickHouse, a single binary (Linux and macOS only).
    Clickhouse,
    /// Neo4j Community, a graph database on the active Java.
    Neo4j,
    /// Meilisearch, a search engine (single binary).
    Meilisearch,
    /// Typesense, a search engine (Linux and macOS only).
    Typesense,
    /// RustFS, S3-compatible object storage.
    Rustfs,
    /// Ollama, for running language models locally.
    Ollama,
    /// MinIO's last release, built from source by LampRabit's CI (the project is archived).
    Minio,
    /// Elasticsearch, with its bundled Java.
    Elasticsearch,
    /// OpenSearch, with its bundled Java (no macOS build).
    Opensearch,
    /// n8n, an npm package installed into its own folder and run on NVM's Node.
    N8n,
    /// RabbitMQ, on Erlang.
    Rabbitmq,
    /// Erlang/OTP for RabbitMQ: official builds on Windows only.
    Erlang,
    /// Go, from go.dev.
    Go,
    /// Apache Maven, Java's build tool, on the active Java.
    Maven,
    /// Gradle, Java's other build tool, on the active Java.
    Gradle,
    /// Rust through rustup, with its homes inside LampRabit's folder.
    Rust,
    /// Git for the Git tab and the terminal when the computer has none: MinGit, Git for
    /// Windows' official portable build. Linux and macOS use the system's Git.
    Git,
    /// Bun, a JavaScript runtime and package manager (single binary from its GitHub releases).
    Bun,
    /// Deno, a JavaScript and TypeScript runtime with its own package manager.
    Deno,
    /// uv, Astral's Python package and project manager (single binary).
    Uv,
    /// conda through Miniforge (conda-forge's installer), installed into its own folder.
    Conda,
    /// The runtime of a service that exists only as a manifest: an index into
    /// `manifest::extras()`, the same as its `ServiceKind::Plugin`.
    Plugin(u16),
}

impl Serialize for Runtime {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(self.id())
    }
}

impl<'de> Deserialize<'de> for Runtime {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let id = String::deserialize(d)?;
        Self::from_id(&id).ok_or_else(|| serde::de::Error::custom(format!("unknown runtime \"{id}\"")))
    }
}

impl Runtime {
    pub const BUILT_IN: [Runtime; 48] = [
        Runtime::Apache,
        Runtime::Nginx,
        Runtime::Php,
        Runtime::Mariadb,
        Runtime::Mailpit,
        Runtime::Adminer,
        Runtime::Phpmyadmin,
        Runtime::Ngrok,
        Runtime::Cloudflared,
        Runtime::Redis,
        Runtime::Composer,
        Runtime::Mysql,
        Runtime::Phpredisadmin,
        Runtime::Memcached,
        Runtime::Caddy,
        Runtime::Java,
        Runtime::Tomcat,
        Runtime::Frankenphp,
        Runtime::Postgres,
        Runtime::Python,
        Runtime::Phppgadmin,
        Runtime::Pgadmin,
        Runtime::Mongodb,
        Runtime::Mongosh,
        Runtime::Mongotools,
        Runtime::Compass,
        Runtime::Sqlite,
        Runtime::Clickhouse,
        Runtime::Neo4j,
        Runtime::Meilisearch,
        Runtime::Typesense,
        Runtime::Rustfs,
        Runtime::Ollama,
        Runtime::Minio,
        Runtime::Elasticsearch,
        Runtime::Opensearch,
        Runtime::N8n,
        Runtime::Rabbitmq,
        Runtime::Erlang,
        Runtime::Go,
        Runtime::Rust,
        Runtime::Maven,
        Runtime::Gradle,
        Runtime::Git,
        Runtime::Bun,
        Runtime::Deno,
        Runtime::Uv,
        Runtime::Conda,
    ];

    /// The built-in runtimes, then those of non-built-in manifests.
    pub fn all() -> Vec<Self> {
        let mut all = Self::BUILT_IN.to_vec();
        all.extend(crate::manifest::extra_indexes().into_iter().map(Self::Plugin));
        all
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::all().into_iter().find(|r| r.id() == id)
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Apache => "apache",
            Self::Nginx => "nginx",
            Self::Php => "php",
            Self::Mariadb => "mariadb",
            Self::Mailpit => "mailpit",
            Self::Adminer => "adminer",
            Self::Phpmyadmin => "phpmyadmin",
            Self::Ngrok => "ngrok",
            Self::Cloudflared => "cloudflared",
            Self::Redis => "redis",
            Self::Composer => "composer",
            Self::Mysql => "mysql",
            Self::Phpredisadmin => "phpredisadmin",
            Self::Memcached => "memcached",
            Self::Caddy => "caddy",
            Self::Java => "java",
            Self::Tomcat => "tomcat",
            Self::Frankenphp => "frankenphp",
            Self::Postgres => "postgres",
            Self::Python => "python",
            Self::Phppgadmin => "phppgadmin",
            Self::Pgadmin => "pgadmin",
            Self::Mongodb => "mongodb",
            Self::Mongosh => "mongosh",
            Self::Mongotools => "mongotools",
            Self::Compass => "compass",
            Self::Sqlite => "sqlite",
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
            Self::Erlang => "erlang",
            Self::Go => "go",
            Self::Rust => "rust",
            Self::Maven => "maven",
            Self::Gradle => "gradle",
            Self::Git => "git",
            Self::Bun => "bun",
            Self::Deno => "deno",
            Self::Uv => "uv",
            Self::Conda => "conda",
            Self::Plugin(i) => &crate::manifest::extra(i).id,
        }
    }

    /// File that must exist inside an installed version's directory.
    pub fn marker(self) -> PathBuf {
        // A service's comes from its manifest's `binary`.
        if let Some(m) = crate::manifest::get(self.id()) {
            return m.marker();
        }
        match self {
            Self::Php if cfg!(windows) => PathBuf::from(exe("php")),
            Self::Php => PathBuf::from("php-fpm"),
            Self::Ngrok => PathBuf::from(exe("ngrok")),
            // Services: from their manifest, above.
            _ => PathBuf::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Archive {
    Zip,
    TarGz,
    TarXz,
    /// Zstandard-compressed tar (Ollama on Linux).
    TarZst,
    /// A single file, saved as the runtime's marker file.
    File,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub runtime: Runtime,
    pub version: String,
    pub url: String,
    pub sha256: Option<String>,
    /// For publishers that only give SHA-512.
    #[serde(default)]
    pub sha512: Option<String>,
    /// MySQL only publishes MD5: it catches corrupt downloads, HTTPS covers the rest.
    #[serde(default)]
    pub md5: Option<String>,
    /// SQLite publishes SHA3-256.
    #[serde(default)]
    pub sha3_256: Option<String>,
    pub archive: Archive,
    /// Short note shown next to the version, e.g. "LTS".
    pub label: Option<String>,
}

pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("lampRabit/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .build()
        .expect("http client")
}

fn unsupported(what: &str) -> Error {
    Error::msg(format!("{what} downloads are not available for this OS yet"))
}

/// How many times a download that broke off is picked up again before it fails.
const MAX_RESUMES: u64 = 4;

fn http(e: reqwest::Error) -> Error {
    Error::msg(format!("network error: {e}"))
}

/// A version's release line: "8.4" for "8.4.27".
fn line(v: &str) -> String {
    v.split('.').take(2).collect::<Vec<_>>().join(".")
}

use crate::version::numbers as version_key;

/// How long a downloaded catalog is used before it's fetched again.
const CATALOG_TTL: Duration = Duration::from_secs(6 * 60 * 60);

fn catalog_file(runtime: Runtime) -> Option<PathBuf> {
    Some(dirs::cache_dir()?.join("LampRabit").join("catalogs").join(format!("{}-{}.json", runtime.id(), std::env::consts::OS)))
}

/// The versions available for a runtime. Catalogs are kept on disk for a few hours: most
/// come from GitHub's API, which allows few anonymous requests an hour, and browsing the
/// Services page would otherwise use them up. `fresh` (the refresh button) fetches anew; a
/// failed fetch falls back to the last catalog, however old.
pub async fn available(client: &reqwest::Client, runtime: Runtime, fresh: bool) -> Result<Vec<Release>> {
    let file = catalog_file(runtime);
    let cached = file.as_ref().and_then(|f| {
        let age = std::fs::metadata(f).ok()?.modified().ok()?.elapsed().unwrap_or_default();
        let releases: Vec<Release> = serde_json::from_slice(&std::fs::read(f).ok()?).ok()?;
        Some((age, releases))
    });
    if let Some((age, releases)) = &cached
        && !fresh && *age < CATALOG_TTL && !releases.is_empty() {
            return Ok(releases.clone());
        }
    match fetch_available(client, runtime).await {
        Ok(releases) => {
            if let (Some(f), Ok(json)) = (&file, serde_json::to_vec(&releases)) {
                let _ = std::fs::create_dir_all(f.parent().unwrap_or(f));
                let _ = std::fs::write(f, json);
            }
            Ok(releases)
        }
        Err(e) => match cached {
            Some((_, releases)) if !releases.is_empty() => Ok(releases),
            _ if e.to_string().contains("rate limit") => Err(Error::msg(
                "GitHub's limit for downloads lists was reached (60 an hour without an account). Try again within the hour, or set a GITHUB_TOKEN environment variable and restart LampRabit.",
            )),
            _ => Err(e),
        },
    }
}

async fn fetch_available(client: &reqwest::Client, runtime: Runtime) -> Result<Vec<Release>> {
    let mut releases = match runtime {
        // Services whose manifest says where their releases are (src-tauri/services/).
        _ if crate::manifest::get(runtime.id()).is_some() => manifest_releases(client, runtime).await?,
        Runtime::Php => php_releases(client).await?,
        Runtime::Ngrok => ngrok_releases(),
        _ => return Err(unsupported(runtime.id())),
    };
    releases.sort_by_key(|r| std::cmp::Reverse(version_key(&r.version)));
    Ok(releases)
}

/// Where LampRabit's own builds are published: Apache, Nginx, PHP, Redis and Memcached for
/// Linux and macOS, and Memcached for Windows (see build/linux/ and
/// .github/workflows/binaries.yml).
/// `LAMPRABIT_BINARIES_URL` points elsewhere, for testing new builds or a mirror.
const LINUX_BUILDS: &str = "https://github.com/LampRabit/LampRabit/releases/download/binaries/";

/// LampRabit's builds of one runtime for this OS and CPU, from the published manifest.
async fn own_builds(client: &reqwest::Client, runtime: Runtime) -> Result<Vec<Release>> {
    let base = std::env::var("LAMPRABIT_BINARIES_URL").unwrap_or_else(|_| LINUX_BUILDS.to_string());
    let base = format!("{}/", base.trim_end_matches('/'));
    let manifest: Value = client
        .get(format!("{base}manifest.json"))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| Error::msg(format!("Couldn't load the list of LampRabit's builds: {e}")))?
        .json()
        .await
        .map_err(http)?;
    let releases: Vec<Release> = manifest["releases"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["runtime"] == runtime.id() && e["os"] == std::env::consts::OS && e["arch"] == std::env::consts::ARCH)
        .filter_map(|e| {
            Some(Release {
                runtime,
                version: e["version"].as_str()?.to_string(),
                url: format!("{base}{}", e["file"].as_str()?),
                sha256: Some(e["sha256"].as_str()?.to_string()),
                sha512: None,
                md5: None,
                sha3_256: None,
                archive: Archive::TarGz,
                label: e["label"].as_str().map(str::to_string),
            })
        })
        .collect();
    if releases.is_empty() {
        return Err(Error::msg(format!(
            "There are no {} builds of {} for {} yet",
            std::env::consts::OS,
            runtime.id(),
            std::env::consts::ARCH
        )));
    }
    // Only the newest patch release of each line, like the Windows catalogs.
    let mut newest: Vec<Release> = Vec::new();
    for r in releases {
        match newest.iter_mut().find(|n| line(&n.version) == line(&r.version)) {
            Some(n) if version_key(&r.version) > version_key(&n.version) => *n = r,
            Some(_) => {}
            None => newest.push(r),
        }
    }
    Ok(newest)
}

/// windows.php.net lists the newest patch release of every branch, with checksums.
async fn php_releases(client: &reqwest::Client) -> Result<Vec<Release>> {
    if !cfg!(windows) {
        return own_builds(client, Runtime::Php).await;
    }
    const BASE: &str = "https://windows.php.net/downloads/releases/";
    let json: Value = client
        .get(format!("{BASE}releases.json"))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(http)?
        .json()
        .await
        .map_err(http)?;

    let mut out = Vec::new();
    for branch in json.as_object().into_iter().flat_map(|o| o.values()) {
        let Some(version) = branch["version"].as_str() else { continue };
        // Older branches are end-of-life and have known incompatibilities with current Apache builds.
        if version_key(version) < vec![8, 1] {
            continue;
        }
        // Thread-safe x64 build, required by mod_php.
        let Some(build) = branch
            .as_object()
            .and_then(|o| o.iter().find(|(k, _)| k.starts_with("ts-") && k.ends_with("-x64")))
            .map(|(_, v)| v)
        else {
            continue;
        };
        let Some(path) = build["zip"]["path"].as_str() else { continue };
        out.push(Release {
            runtime: Runtime::Php,
            version: version.to_string(),
            url: format!("{BASE}{path}"),
            sha256: build["zip"]["sha256"].as_str().map(str::to_string),
            sha512: None,
            md5: None,
            sha3_256: None,
            archive: Archive::Zip,
            // "8.4.27-1": the same PHP release rebuilt by windows.php.net (newer libraries).
            label: version.split_once('-').map(|(base, _)| format!("Rebuild of {base}")),
        });
    }
    Ok(out)
}

async fn get_json(client: &reqwest::Client, url: &str) -> Result<Value> {
    let mut request = client.get(url);
    // GitHub's API wants its own media type (other hosts, npm's registry for one, refuse
    // it), and allows 60 anonymous requests an hour; a token raises that to 5000.
    if url.starts_with("https://api.github.com/") {
        request = request.header("Accept", "application/vnd.github+json");
        if let Some(token) = ["GITHUB_TOKEN", "GH_TOKEN"].iter().find_map(|v| std::env::var(v).ok().filter(|t| !t.is_empty())) {
            request = request.bearer_auth(token);
        }
    }
    request
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(http)?
        .json()
        .await
        .map_err(http)
}

/// A service's releases from its manifest's source for this platform (GitHub releases or
/// tags, npm, LampRabit's own builds), with published checksum files fetched. A release
/// whose checksum can't be had is left out: nothing is installed unchecked.
async fn manifest_releases(client: &reqwest::Client, runtime: Runtime) -> Result<Vec<Release>> {
    use crate::manifest;
    let m = manifest::get(runtime.id()).ok_or_else(|| unsupported(runtime.id()))?;
    if let Some(why) = m.unavailable_here() {
        return Err(Error::msg(why.to_string()));
    }
    let src = m.source.here().ok_or_else(|| manifest::no_download(m))?;
    if src.lamprabit {
        return own_builds(client, runtime).await;
    }
    let found = if src.json.is_some() || src.page.is_some() {
        crate::sources::releases(client, m, src).await?
    } else {
        let url = manifest::catalog_url(src).ok_or_else(|| manifest::no_download(m))?;
        manifest::select(m, src, &get_json(client, &url).await?)?
    };
    let mut out: Vec<Release> = Vec::new();
    let mut missing = None;
    for found in found {
        // Entries for a version already found are its fallback files.
        if out.iter().any(|r| r.version == found.version) {
            continue;
        }
        let (mut sha256, mut sha512, mut md5) = (found.sha256, found.sha512, found.md5);
        if let Some((kind, file)) = &found.checksum_file {
            let Some(hash) = published_hash(client, file, *kind).await else {
                missing = Some(file.clone());
                continue;
            };
            match kind {
                manifest::Hash::Sha256 => sha256 = Some(hash),
                manifest::Hash::Sha512 => sha512 = Some(hash),
                manifest::Hash::Md5 => md5 = Some(hash),
            }
        }
        out.push(Release { runtime, version: found.version, url: found.url, sha256, sha512, md5, sha3_256: found.sha3_256, archive: found.archive, label: found.label });
    }
    match (out.is_empty(), missing) {
        (true, Some(file)) => Err(Error::msg(format!("Couldn't get {}'s published checksum ({file}), so LampRabit won't install it. Try again later.", m.name))),
        _ => Ok(out),
    }
}

/// A checksum file published next to an archive: "<hash>  <file>", a bare hash, or a
/// listing with the hash on a line of its own (Apache Lounge's .txt).
async fn published_hash(client: &reqwest::Client, url: &str, kind: crate::manifest::Hash) -> Option<String> {
    let r = client.get(url).send().await.ok()?.error_for_status().ok()?;
    crate::sources::find_hash(&r.text().await.ok()?, kind)
}

/// RUSTUP_HOME and CARGO_HOME for a LampRabit Rust: inside its own folder.
pub fn rust_env(layout: &Layout, version: &str) -> Vec<(String, String)> {
    let home = layout.bin("rust", version);
    vec![
        ("RUSTUP_HOME".into(), home.join("rustup").to_string_lossy().into_owned()),
        ("CARGO_HOME".into(), home.join("cargo").to_string_lossy().into_owned()),
    ]
}

/// Whether Visual Studio's C++ Build Tools (the MSVC linker) are installed, by asking
/// vswhere, which every Visual Studio installer puts in a fixed place. Rust's MSVC toolchain
/// needs them; without them LampRabit's Rust falls back to the GNU toolchain, which can't link
/// Windows' APIs the way most web frameworks need (the user's choice, 2026-11-28).
pub fn msvc_build_tools() -> bool {
    if !cfg!(windows) {
        return false;
    }
    let Some(base) = std::env::var_os("ProgramFiles(x86)") else { return false };
    let vswhere = PathBuf::from(base).join("Microsoft Visual Studio").join("Installer").join("vswhere.exe");
    if !vswhere.exists() {
        return false;
    }
    // The compiler for this machine's architecture: an ARM PC's Rust needs the ARM64 tools.
    let component = if cfg!(target_arch = "aarch64") { "Microsoft.VisualStudio.Component.VC.Tools.ARM64" } else { "Microsoft.VisualStudio.Component.VC.Tools.x86.x64" };
    let mut cmd = std::process::Command::new(vswhere);
    cmd.args(["-latest", "-products", "*", "-requires", component, "-property", "installationPath"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(crate::procgroup::CREATE_NO_WINDOW);
    }
    cmd.output().is_ok_and(|o| o.status.success() && !String::from_utf8_lossy(&o.stdout).trim().is_empty())
}

/// What to tell someone whose Rust project failed to link Windows' APIs with the GNU
/// toolchain ("error calling dlltool"): the fix is the Build Tools, then Rust again.
pub const RUST_GNU_HINT: &str = "This project needs Visual Studio's C++ Build Tools to link on Windows (LampRabit's Rust uses the GNU toolchain without them, which can't link Windows' APIs the way most web frameworks need). Install them from https://visualstudio.microsoft.com/visual-cpp-build-tools/ (\"Desktop development with C++\"), then restart LampRabit: its Rust switches to the MSVC toolchain.";

/// Windows: switches an installed Rust to the MSVC toolchain once the Build Tools are there
/// (a Rust installed without them, or by 0.6.0, has the GNU one). Returns whether it did.
pub async fn rust_to_msvc(layout: &Layout, version: &str) -> Result<bool> {
    if !cfg!(windows) || !msvc_build_tools() {
        return Ok(false);
    }
    let home = layout.bin("rust", version);
    let host = if cfg!(target_arch = "aarch64") { "aarch64-pc-windows-msvc" } else { "x86_64-pc-windows-msvc" };
    let toolchain = format!("{version}-{host}");
    let rustup = home.join("cargo").join("bin").join(exe("rustup"));
    let run = |args: Vec<String>| {
        let mut cmd = tokio::process::Command::new(&rustup);
        cmd.args(args).current_dir(&home).envs(rust_env(layout, version)).stdin(std::process::Stdio::null());
        crate::procgroup::prepare(&mut cmd);
        cmd.output()
    };
    // Already: `rustup default` names the toolchain in use.
    let current = run(vec!["default".into()]).await?;
    if String::from_utf8_lossy(&current.stdout).contains(host) {
        return Ok(false);
    }
    for args in [vec!["toolchain".into(), "install".into(), toolchain.clone(), "--profile".into(), "minimal".into()], vec!["default".into(), toolchain.clone()], vec!["set".into(), "default-host".into(), host.into()]] {
        let out = run(args).await?;
        if !out.status.success() {
            return Err(Error::msg(format!("rustup couldn't switch to {toolchain}: {}", crate::error::last_line(&out.stderr).unwrap_or_default())));
        }
    }
    Ok(true)
}

/// NVM's Node for n8n: its default version, which must meet n8n's minimum major.
pub fn n8n_node(minimum: u32) -> Result<PathBuf> {
    let (version, bin) = crate::node::for_project(None, Path::new("."))
        .map_err(|_| Error::msg("n8n runs on Node.js: install Node.js 24 or newer on the Services page (Languages → Node.js) first."))?;
    let major: u32 = version.trim_start_matches('v').split('.').next().and_then(|m| m.parse().ok()).unwrap_or(0);
    if major < minimum {
        return Err(Error::msg(format!("n8n needs Node.js {minimum} or newer, and NVM's default is {version}. Install a newer Node.js on the Services page and make it the default.")));
    }
    Ok(bin)
}

/// Where uv keeps the Pythons it downloads: inside LampRabit's folder (bin/ is removed on
/// uninstall and moved with the folder), not the user's ~/.local/share/uv.
pub fn uv_env(layout: &Layout) -> Vec<(String, String)> {
    vec![("UV_PYTHON_INSTALL_DIR".into(), layout.root().join("bin").join("uv-python").to_string_lossy().into_owned())]
}

/// The conda program of an installed Miniforge.
pub fn conda_program(home: &Path) -> PathBuf {
    if cfg!(windows) { home.join("conda").join("Scripts").join("conda.exe") } else { home.join("conda").join("bin").join("conda") }
}

/// The executable of an installed Compass: the app bundle on macOS, otherwise the file
/// next to resources/ named after Compass.
pub fn compass_program(home: &Path) -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        return Some(home.join("MongoDB Compass.app")).filter(|p| p.exists());
    }
    std::fs::read_dir(home).ok()?.flatten().map(|e| e.path()).find(|p| {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_lowercase();
        p.is_file() && name.contains("compass") && (if cfg!(windows) { name.ends_with(".exe") && !name.contains("update") } else { !name.contains('.') })
    })
}

/// ngrok publishes a "v3 stable" download per platform, without a version number in the
/// URL or a checksum, so this download relies on HTTPS.
fn ngrok_releases() -> Vec<Release> {
    let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { "amd64" };
    let (os, ext, archive) = match std::env::consts::OS {
        "windows" => ("windows", "zip", Archive::Zip),
        "macos" => ("darwin", "zip", Archive::Zip),
        _ => ("linux", "tgz", Archive::TarGz),
    };
    vec![Release {
        runtime: Runtime::Ngrok,
        version: "3-stable".into(),
        url: format!("https://bin.equinox.io/c/bNyj1mQVY4c/ngrok-v3-stable-{os}-{arch}.{ext}"),
        sha256: None,
        sha512: None,
        md5: None,
        sha3_256: None,
        archive,
        label: Some("Stable channel".into()),
    }]
}

/// phpRedisAdmin talks to Redis through Predis, normally installed by Composer. LampRabit
/// adds the exact version its composer.json asks for, with a two-line autoloader, so
/// neither Composer nor PHP is needed to install it.
pub async fn add_predis(client: &reqwest::Client, layout: &Layout, version: &str) -> Result<()> {
    let home = layout.bin("phpredisadmin", version);
    let target = home.join("vendor").join("predis").join("predis");
    if target.join("autoload.php").exists() {
        return Ok(());
    }
    let composer: Value = serde_json::from_str(&std::fs::read_to_string(home.join("composer.json"))?)
        .map_err(|e| Error::msg(format!("phpRedisAdmin's composer.json: {e}")))?;
    let predis = composer["require"]["predis/predis"].as_str().unwrap_or("v2.4.1").trim_start_matches(['^', '~', '=']);
    let tag = if predis.starts_with('v') { predis.to_string() } else { format!("v{predis}") };
    let bytes = client
        .get(format!("https://github.com/predis/predis/archive/refs/tags/{tag}.zip"))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(http)?
        .bytes()
        .await
        .map_err(http)?;
    let scratch = layout.tmp().join(format!("predis-{tag}.extract"));
    let _ = std::fs::remove_dir_all(&scratch);
    zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .and_then(|mut z| z.extract(&scratch))
        .map_err(|e| Error::msg(format!("could not extract Predis: {e}")))?;
    let root = find_root(&scratch, Path::new("autoload.php"), 2).ok_or_else(|| Error::msg("the Predis archive has no autoload.php"))?;
    std::fs::create_dir_all(target.parent().unwrap())?;
    std::fs::rename(root, &target)?;
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::write(home.join("vendor").join("autoload.php"), "<?php\n// Written by LampRabit in place of Composer's autoloader.\nrequire __DIR__ . '/predis/predis/autoload.php';\n")?;
    Ok(())
}

/// Composer used to live directly in `bin/composer/composer.phar`; moves it into a
/// version folder like every other runtime. The version is read from the phar itself.
pub fn migrate_flat_composer(layout: &Layout) {
    let dir = layout.root().join("bin").join("composer");
    let flat = dir.join("composer.phar");
    let Ok(bytes) = std::fs::read(&flat) else { return };
    let text = String::from_utf8_lossy(&bytes);
    let version = text
        .split("const VERSION = '")
        .nth(1)
        .and_then(|s| s.split('\'').next())
        .filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-'));
    if let Some(v) = version {
        let dest = dir.join(v);
        if std::fs::create_dir_all(&dest).is_ok() && !dest.join("composer.phar").exists() {
            let _ = std::fs::rename(&flat, dest.join("composer.phar"));
        }
    }
    // Unreadable or a duplicate: a fresh copy is installed the next time it's needed.
    let _ = std::fs::remove_file(&flat);
}

/// LampRabit 0.1 ran Microsoft Garnet as Redis, with a private .NET runtime and (on
/// Windows) a separate redis-cli. Real Redis replaced it everywhere, so those folders are
/// deleted; Garnet's versions have no redis-server and already count as not installed.
/// Returns whether Garnet was found, so the user can be told to install Redis again.
pub fn remove_garnet(layout: &Layout) -> bool {
    let bin = layout.root().join("bin");
    let garnet: Vec<PathBuf> = std::fs::read_dir(bin.join("redis"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join(exe("GarnetServer")).exists() && !p.join(Runtime::Redis.marker()).exists())
        .collect();
    for dir in &garnet {
        let _ = std::fs::remove_dir_all(dir);
    }
    for old in ["dotnet", "rediscli"] {
        let _ = std::fs::remove_dir_all(bin.join(old));
    }
    !garnet.is_empty()
}

pub fn installed(layout: &Layout, runtime: Runtime) -> Vec<String> {
    let dir = layout.root().join("bin").join(runtime.id());
    let mut versions: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join(runtime.marker()).exists())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| !name.starts_with('.'))
        .collect();
    versions.sort_by_key(|v| std::cmp::Reverse(version_key(v)));
    versions
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallProgress {
    pub runtime: Runtime,
    pub version: String,
    pub stage: &'static str,
    pub downloaded: u64,
    pub total: Option<u64>,
}

/// Runtimes whose install continues after the download (npm, pip, rustup, Predis): the
/// installer reports "setup" rather than "done", and the app reports done when it ends.
pub fn has_setup(runtime: Runtime) -> bool {
    matches!(runtime, Runtime::Phpredisadmin) || crate::manifest::get(runtime.id()).is_some_and(|m| m.install.is_some())
}

/// Downloads `url` into `path`, hashing as it goes: (bytes, [SHA-256, SHA-512, MD5,
/// SHA3-256] in hex). `progress` gets the bytes so far and the size, when known. A
/// connection that drops partway ("error decoding response body", issue #24) is picked up
/// where it stopped with a Range request, waiting `pause` longer each time; a server that
/// ignores ranges sends the whole file again, which starts over.
async fn fetch(client: &reqwest::Client, url: &str, path: &Path, name: &str, pause: Duration, mut progress: impl FnMut(u64, Option<u64>)) -> Result<(u64, [String; 4])> {
    use tokio::io::AsyncSeekExt;
    let mut response = client.get(url).send().await.and_then(|r| r.error_for_status()).map_err(http)?;
    let total = response.content_length();
    let mut file = tokio::fs::File::create(path).await?;
    let mut hashers = (Sha256::new(), sha2::Sha512::new(), md5::Md5::new(), sha3::Sha3_256::new());
    let mut downloaded = 0u64;
    let mut last_emit = Instant::now();
    progress(0, total);
    let mut retries = 0;
    loop {
        let mut stream = response.bytes_stream();
        let mut broke = None;
        while let Some(chunk) = stream.next().await {
            let chunk = match chunk {
                Ok(c) => c,
                Err(e) => {
                    broke = Some(e);
                    break;
                }
            };
            hashers.0.update(&chunk);
            hashers.1.update(&chunk);
            hashers.2.update(&chunk);
            hashers.3.update(&chunk);
            file.write_all(&chunk).await?;
            downloaded += chunk.len() as u64;
            if last_emit.elapsed() > Duration::from_millis(150) {
                progress(downloaded, total);
                last_emit = Instant::now();
            }
        }
        let Some(e) = broke else { break };
        // Asking for the rest can fail too while the connection is down: each try waits longer.
        let again = loop {
            retries += 1;
            if retries > MAX_RESUMES {
                return Err(Error::msg(format!("The download of {name} kept being interrupted ({e}). Check your connection (or proxy) and try again.")));
            }
            tokio::time::sleep(pause * retries as u32).await;
            if let Ok(r) = client.get(url).header(reqwest::header::RANGE, format!("bytes={downloaded}-")).send().await.and_then(|r| r.error_for_status()) {
                break r;
            }
        };
        if again.status() != reqwest::StatusCode::PARTIAL_CONTENT {
            file.set_len(0).await?;
            file.seek(std::io::SeekFrom::Start(0)).await?;
            hashers = (Sha256::new(), sha2::Sha512::new(), md5::Md5::new(), sha3::Sha3_256::new());
            downloaded = 0;
        }
        response = again;
    }
    file.flush().await?;
    let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    Ok((downloaded, [hex(&hashers.0.finalize()), hex(&hashers.1.finalize()), hex(&hashers.2.finalize()), hex(&hashers.3.finalize())]))
}

pub async fn install(app: &AppHandle, client: &reqwest::Client, layout: &Layout, release: &Release) -> Result<()> {
    let runtime = release.runtime;
    let dest = layout.bin(runtime.id(), &release.version);
    if dest.join(runtime.marker()).exists() {
        return Ok(());
    }
    let progress = |stage, downloaded, total| {
        let _ = app.emit(
            "install-progress",
            InstallProgress { runtime, version: release.version.clone(), stage, downloaded, total },
        );
    };

    std::fs::create_dir_all(layout.tmp())?;
    let name = format!("{}-{}", runtime.id(), release.version);
    let archive_path = layout.tmp().join(format!("{name}.download"));
    let extract_dir = layout.tmp().join(format!("{name}.extract"));

    let result = async {
        let mut total = None;
        let (downloaded, digests) = fetch(client, &release.url, &archive_path, &name, Duration::from_secs(2), |downloaded, size| {
            total = size;
            progress("downloading", downloaded, size);
        })
        .await?;

        progress("verifying", downloaded, total);
        let checks = [(&release.sha256, &digests[0]), (&release.sha512, &digests[1]), (&release.md5, &digests[2]), (&release.sha3_256, &digests[3])];
        for (expected, actual) in checks {
            if let Some(expected) = expected
                && !actual.eq_ignore_ascii_case(expected) {
                    let head = std::fs::read(&archive_path).map(|b| b.into_iter().take(512).collect::<Vec<u8>>()).unwrap_or_default();
                    let page = String::from_utf8_lossy(&head).to_ascii_lowercase();
                    if page.contains("<html") || page.contains("<!doctype") {
                        return Err(Error::msg(format!("{name}: the server sent a web page instead of the file (it may block automated downloads, or be updating it). Try again in a few minutes.")));
                    }
                    return Err(Error::msg(format!("checksum mismatch for {name}: the download doesn't match its published checksum (the file may have been replaced upstream moments ago). Try again in a few minutes.")));
                }
        }

        progress("extracting", downloaded, total);
        // A single file with install steps keeps the name they expect (`source.save_as`).
        let save_as = crate::manifest::get(runtime.id()).and_then(|m| m.source.here()).and_then(|s| s.save_as.as_ref()).map(|n| PathBuf::from(n.replace("{version}", &release.version)));
        let (archive_path, extract_dir, dest, marker, kind) =
            (archive_path.clone(), extract_dir.clone(), dest.clone(), save_as.unwrap_or_else(|| runtime.marker()), release.archive);
        tokio::task::spawn_blocking(move || extract_into(&archive_path, kind, &extract_dir, &dest, &marker))
            .await
            .map_err(|e| Error::msg(e.to_string()))??;
        progress(if has_setup(runtime) { "setup" } else { "done" }, downloaded, total);
        Ok(())
    }
    .await;

    let _ = std::fs::remove_file(&archive_path);
    let _ = std::fs::remove_dir_all(&extract_dir);
    if result.is_err() {
        progress("error", 0, None);
    }
    result
}

fn extract_into(archive: &Path, kind: Archive, scratch: &Path, dest: &Path, marker: &Path) -> Result<()> {
    if scratch.exists() {
        std::fs::remove_dir_all(scratch)?;
    }
    if let Archive::File = kind {
        let target = dest.join(marker);
        std::fs::create_dir_all(target.parent().unwrap_or(dest))?;
        std::fs::copy(archive, &target)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755))?;
        }
        return Ok(());
    }
    let file = std::fs::File::open(archive)?;
    match kind {
        Archive::File => unreachable!(),
        Archive::Zip => zip::ZipArchive::new(file)
            .and_then(|mut z| z.extract(scratch))
            .map_err(|e| Error::msg(format!("could not extract archive: {e}")))?,
        Archive::TarGz => tar::Archive::new(flate2::read::GzDecoder::new(file)).unpack(scratch)?,
        Archive::TarZst => {
            let decoder = ruzstd::decoding::StreamingDecoder::new(std::io::BufReader::new(file))
                .map_err(|e| Error::msg(format!("could not decompress archive: {e}")))?;
            tar::Archive::new(decoder).unpack(scratch)?
        }
        Archive::TarXz => {
            // Through a file rather than memory: unpacked, MySQL's archive is several hundred MB.
            let tar_path = scratch.with_extension("tar");
            let result = (|| {
                let mut out = std::io::BufWriter::new(std::fs::File::create(&tar_path)?);
                lzma_rs::xz_decompress(&mut std::io::BufReader::new(file), &mut out)
                    .map_err(|e| Error::msg(format!("could not decompress archive: {e}")))?;
                std::io::Write::flush(&mut out)?;
                drop(out);
                tar::Archive::new(std::fs::File::open(&tar_path)?).unpack(scratch)?;
                Ok::<_, Error>(())
            })();
            let _ = std::fs::remove_file(&tar_path);
            result?
        }
    }

    // Archives wrap their content differently (Apache24/, mariadb-x.y-winx64/, or nothing);
    // the runtime root is whichever directory contains the marker file. macOS JDKs are the
    // deepest: jdk-21.0.5+11/Contents/Home/bin/java.
    let root = find_root(scratch, marker, 3)
        .ok_or_else(|| Error::msg(format!("archive does not contain {}", marker.display())))?;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if dest.exists() {
        std::fs::remove_dir_all(dest)?;
    }
    std::fs::rename(root, dest)?;
    // macOS marks what a quarantined app downloads, and Gatekeeper then blocks each binary
    // on first run ("can't be opened"). The download was checksum-checked, so the mark goes.
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("xattr").args(["-dr", "com.apple.quarantine"]).arg(dest).status();
    }
    Ok(())
}

fn find_root(dir: &Path, marker: &Path, depth: u32) -> Option<PathBuf> {
    if dir.join(marker).exists() {
        return Some(dir.to_path_buf());
    }
    if depth == 0 {
        return None;
    }
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.path().is_dir())
        .find_map(|e| find_root(&e.path(), marker, depth - 1))
}

pub fn remove(layout: &Layout, runtime: Runtime, version: &str) -> Result<()> {
    let dir = layout.bin(runtime.id(), version);
    if !dir.starts_with(layout.root().join("bin")) || version.contains("..") {
        return Err(Error::msg("invalid version"));
    }
    // Rename first: Windows refuses while any file inside is in use, so a version is
    // either removed completely or left untouched, never half-deleted.
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let trash = dir.with_file_name(format!(".removing-{version}-{stamp}"));
    std::fs::rename(&dir, &trash).map_err(|e| {
        if e.kind() == std::io::ErrorKind::PermissionDenied || e.raw_os_error() == Some(32) {
            Error::msg(format!(
                "{} {version} is still in use by a running program. Stop the services using it (or close any terminal running it) and try again.",
                runtime.id()
            ))
        } else {
            Error::from(e)
        }
    })?;
    if std::fs::remove_dir_all(&trash).is_err() {
        // Already out of the way and invisible to LampRabit; cleaned up on a later start.
        eprintln!("could not finish deleting {}", trash.display());
    }
    Ok(())
}

/// Deletes leftovers of removals that couldn't finish (see `remove`).
pub fn clean_removed(layout: &Layout) {
    let Ok(runtimes) = std::fs::read_dir(layout.root().join("bin")) else { return };
    for runtime in runtimes.flatten() {
        let Ok(entries) = std::fs::read_dir(runtime.path()) else { continue };
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with(".removing-") {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateNotice {
    pub runtime: Runtime,
    pub installed: String,
    pub release: Release,
}

/// Newer patch releases for installed versions: same "major.minor" line (for example
/// PHP 8.4.27 → 8.4.30), never a jump to a new minor that could change behaviour.
pub async fn updates(client: &reqwest::Client, layout: &Layout) -> Vec<UpdateNotice> {
    let checks = [Runtime::Apache, Runtime::Nginx, Runtime::Php, Runtime::Mariadb, Runtime::Mailpit, Runtime::Adminer, Runtime::Phpmyadmin, Runtime::Redis, Runtime::Composer, Runtime::Mysql, Runtime::Phpredisadmin, Runtime::Memcached, Runtime::Caddy, Runtime::Java, Runtime::Tomcat, Runtime::Frankenphp, Runtime::Postgres, Runtime::Python, Runtime::Phppgadmin, Runtime::Pgadmin, Runtime::Mongodb, Runtime::Mongosh, Runtime::Mongotools, Runtime::Compass, Runtime::Sqlite, Runtime::Clickhouse, Runtime::Neo4j, Runtime::Meilisearch, Runtime::Typesense, Runtime::Rustfs, Runtime::Ollama, Runtime::Minio, Runtime::Elasticsearch, Runtime::Opensearch, Runtime::N8n, Runtime::Rabbitmq, Runtime::Erlang, Runtime::Go, Runtime::Maven, Runtime::Gradle, Runtime::Git, Runtime::Bun, Runtime::Deno, Runtime::Uv, Runtime::Conda]
        .into_iter()
        .map(|runtime| async move {
            let installed = installed(layout, runtime);
            if installed.is_empty() {
                return Vec::new();
            }
            let Ok(catalog) = available(client, runtime, false).await else { return Vec::new() };
            let mut out = Vec::new();
            for have in &installed {
                if let Some(newer) = catalog.iter().find(|r| {
                    line(&r.version) == line(have) && version_key(&r.version) > version_key(have) && !installed.contains(&r.version)
                }) {
                    out.push(UpdateNotice { runtime, installed: have.clone(), release: newer.clone() });
                }
            }
            out
        });
    futures_util::future::join_all(checks).await.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A server that sends half the file, then drops the connection; the next request gets
    /// the rest (206) when `ranges`, or the whole file again (200) when not.
    fn flaky_server(body: Vec<u8>, ranges: bool) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file.zip", listener.local_addr().unwrap());
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for (n, stream) in listener.incoming().enumerate() {
                let mut stream = stream.unwrap();
                let mut request = [0u8; 4096];
                let len = stream.read(&mut request).unwrap_or(0);
                let request = String::from_utf8_lossy(&request[..len]).to_string();
                let range = request.lines().find_map(|l| l.strip_prefix("range: bytes=").or_else(|| l.strip_prefix("Range: bytes="))).and_then(|r| r.trim_end_matches('-').parse::<usize>().ok());
                log.lock().unwrap().push(range.map_or("full".to_string(), |r| format!("from {r}")));
                if n == 0 {
                    // Promises the whole file, sends half, hangs up.
                    let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\n\r\n", body.len());
                    let _ = stream.write_all(&body[..body.len() / 2]);
                    continue;
                }
                match range.filter(|_| ranges) {
                    Some(from) => {
                        let _ = write!(stream, "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {from}-{}/{}\r\n\r\n", body.len() - from, body.len() - 1, body.len());
                        let _ = stream.write_all(&body[from..]);
                    }
                    None => {
                        let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len());
                        let _ = stream.write_all(&body);
                    }
                }
            }
        });
        (url, seen)
    }

    // Issue #24: large downloads failed with "error decoding response body" when the
    // connection dropped partway.
    #[tokio::test]
    async fn an_interrupted_download_picks_up_where_it_stopped() {
        let body: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        let want = { let mut h = Sha256::new(); h.update(&body); h.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>() };
        let dir = std::env::temp_dir().join(format!("lr-fetch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for ranges in [true, false] {
            let (url, seen) = flaky_server(body.clone(), ranges);
            let path = dir.join(format!("file-{ranges}.zip"));
            let (bytes, digests) = fetch(&client(), &url, &path, "test", Duration::from_millis(10), |_, _| {}).await.unwrap();
            assert_eq!(bytes, body.len() as u64);
            assert_eq!(std::fs::read(&path).unwrap(), body, "the file on disk is the whole file (ranges: {ranges})");
            assert_eq!(digests[0], want, "the hash covers the whole file once (ranges: {ranges})");
            let seen = seen.lock().unwrap().clone();
            assert_eq!(seen[0], "full");
            assert!(if ranges { seen[1].starts_with("from ") } else { seen.len() == 2 }, "{seen:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Every manifest source, against the real GitHub and npm APIs: catches asset names
    /// that don't exist. `cargo test --lib live_manifest_catalogs -- --ignored --nocapture`
    /// (set GITHUB_TOKEN: it makes ~20 API calls).
    #[tokio::test]
    #[ignore]
    async fn live_manifest_catalogs() {
        let client = client();
        let mut failed = Vec::new();
        for m in crate::manifest::built_ins().iter().filter(|m| m.source.here().is_some_and(|s| !s.lamprabit)) {
            let Some(runtime) = Runtime::from_id(&m.id) else { continue };
            match manifest_releases(&client, runtime).await {
                Ok(list) => println!("{:<14} {}", m.id, list.iter().map(|r| format!("{} [{}{}]", r.version, if r.sha256.is_some() { "sha256" } else if r.sha512.is_some() { "sha512" } else if r.md5.is_some() { "md5" } else if r.sha3_256.is_some() { "sha3" } else { "unchecked" }, r.label.as_ref().map(|l| format!(", {l}")).unwrap_or_default())).collect::<Vec<_>>().join("  ")),
                Err(e) if m.unavailable_here().is_some() => println!("{:<14} unavailable here: {e}", m.id),
                Err(e) => failed.push(format!("{}: {e}", m.id)),
            }
        }
        assert!(failed.is_empty(), "{failed:#?}");
    }

}
