//! Services a project uses besides its database: Redis, Mailpit, S3 storage (RustFS,
//! MinIO), search… Each service's manifest says how a project connects (`binding:`): the
//! variable names apps use for it, and what each framework's project gets. A new project is
//! offered the services with an adapter for its framework; a cloned or existing one also those
//! whose variables its .env or .env.example names. Binding writes the lines into the
//! project's .env (and makes its bucket); the command in cmd/projects.rs starts the service,
//! turns on PHP extensions and adds packages around it.

use std::path::{Path, PathBuf};

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{
    config::{BoundLine, ServiceBinding, Settings},
    error::{Error, Result},
    layout::Layout,
    manifest::{self, Adapter, Binding, Ctx, Kind, Manifest},
};

/// A framework as manifests name it: "Next.js" is nextjs, "Spring Boot" springboot.
pub fn framework_key(name: &str) -> String {
    name.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase()
}

/// A framework's adapter: by its name ("Spring Boot"), or by a template's id with its last
/// parts dropped until one matches (`spring-boot-gradle` is `spring-boot`, springboot).
fn adapter_for<'a>(b: &'a Binding, framework: &str) -> Option<&'a Adapter> {
    let mut name = framework;
    loop {
        if let Some(a) = b.frameworks.get(&framework_key(name)) {
            return Some(a);
        }
        name = name.rsplit_once('-')?.0;
    }
}

/// An S3 bucket name for a project: lowercase letters, digits and dashes, 3 to 63 long.
pub fn bucket_name(project: &str) -> String {
    let mut name: String = project.to_ascii_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    while name.contains("--") {
        name = name.replace("--", "-");
    }
    let name = name.trim_matches('-');
    let name = if name.len() < 3 { format!("lr-{name}") } else { name.to_string() };
    name.chars().take(63).collect::<String>().trim_end_matches('-').to_string()
}

/// One service a project can use, as shown where it's offered.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub service: String,
    pub name: String,
    pub role: String,
    pub role_label: String,
    pub installed: bool,
    /// Why it can't run here, when it can't.
    pub unavailable: Option<String>,
    /// Its lines are already in the project's file with LampRabit's values.
    pub bound: bool,
    /// The project's .env or .env.example names its variables.
    pub named: bool,
    /// The file the lines go in, relative to the project.
    pub file: String,
    /// What binding writes (for a new project: what its framework gets beyond the names
    /// its .env will have).
    pub lines: Vec<(String, String)>,
    /// Packages added with it ("composer: laravel/scout"), and PHP extensions turned on.
    pub packages: Vec<String>,
    pub php_extensions: Vec<String>,
    /// Connected from LampRabit, so Disconnect can put the lines back.
    pub connected: bool,
    /// Code for the project's own files, shown to copy (never written).
    pub snippet: Option<SnippetOut>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct SnippetOut {
    pub file: String,
    pub text: String,
}

/// Variable names a .env-style text sets or leaves commented out (`# REDIS_HOST=`).
pub fn names(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| {
            let bare = l.trim_start().trim_start_matches('#').trim_start();
            let bare = bare.strip_prefix("export ").unwrap_or(bare);
            let (k, _) = bare.split_once('=')?;
            let k = k.trim();
            (!k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).then(|| k.to_string())
        })
        .collect()
}

/// A line's variable name, whether it's set or commented out.
fn key_of(line: &str) -> Option<&str> {
    let bare = line.trim_start().trim_start_matches('#').trim_start();
    let bare = bare.strip_prefix("export ").unwrap_or(bare);
    bare.split_once('=').map(|(k, _)| k.trim())
}

/// A variable's value in a .env-style text, quotes taken off.
fn value_of(text: &str, key: &str) -> Option<String> {
    text.lines().rev().find_map(|l| {
        let l = l.trim_start();
        let l = l.strip_prefix("export ").unwrap_or(l);
        let (k, v) = l.split_once('=')?;
        (k.trim() == key).then(|| v.trim().trim_matches('"').trim_matches('\'').to_string())
    })
}

/// The project's .env files read together: what it sets and what its example names.
fn env_texts(dir: &Path) -> String {
    [".env", ".env.local", ".env.example", ".env.dist", ".env.sample"].iter().filter_map(|f| std::fs::read_to_string(dir.join(f)).ok()).collect::<Vec<_>>().join("\n")
}

/// The services that bind to projects (LampRabit's own, then any added from a file).
fn bindable() -> Vec<&'static Manifest> {
    manifest::built_ins().iter().chain(manifest::extras()).filter(|m| m.kind == Kind::Service && m.binding.is_some()).collect()
}

fn context<'a>(m: &'a Manifest, settings: &'a Settings, layout: &'a Layout, project: &str) -> Ctx<'a> {
    let mut ctx = Ctx::any(m, settings, layout);
    ctx.set("project", bucket_name(project));
    ctx
}

fn render(m: &Manifest, settings: &Settings, layout: &Layout, project: &str, pairs: impl Iterator<Item = (String, String)>) -> Result<Vec<(String, String)>> {
    let ctx = context(m, settings, layout, project);
    let mut out: Vec<(String, String)> = Vec::new();
    for (k, v) in pairs {
        let v = ctx.render(&v)?;
        match out.iter_mut().find(|(o, _)| *o == k) {
            Some(slot) => slot.1 = v,
            None => out.push((k, v)),
        }
    }
    Ok(out)
}

/// The file, lines, adapter, and whether the project's files named the service's variables.
type Plan = (String, Vec<(String, String)>, Adapter, bool);

/// What binding does: the file's path, its lines, the adapter and the manifest.
type Prepared = (PathBuf, Vec<(String, String)>, Adapter, &'static Manifest);

/// What one service gives a project: its file, lines and adapter, or None when the
/// project's framework has no adapter and its files name none of the service's variables.
fn plan(m: &Manifest, settings: &Settings, layout: &Layout, project: &str, framework: Option<&str>, dir: Option<&Path>) -> Result<Option<Plan>> {
    let Some(b) = &m.binding else { return Ok(None) };
    let adapter = framework.and_then(|f| adapter_for(b, f)).cloned();
    let present = dir.map(|d| names(&env_texts(d))).unwrap_or_default();
    let named: Vec<(String, String)> = b.keys.iter().filter(|(k, _)| present.contains(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
    if adapter.is_none() && named.is_empty() {
        return Ok(None);
    }
    let adapter = adapter.unwrap_or_default();
    let lines = render(m, settings, layout, project, named.iter().cloned().chain(adapter.env.iter().map(|(k, v)| (k.clone(), v.clone()))))?;
    let file = adapter.file.clone().unwrap_or_else(|| ".env".to_string());
    Ok(Some((file, lines, adapter, !named.is_empty())))
}

/// The services a project can use. `dir` is None for a project that doesn't exist yet (New
/// Project): then only its framework's adapters count.
pub fn offers(settings: &Settings, layout: &Layout, project: &str, framework: Option<&str>, dir: Option<&Path>) -> Vec<Offer> {
    let mut out = Vec::new();
    for m in bindable() {
        let Ok(Some((file, lines, adapter, named))) = plan(m, settings, layout, project, framework, dir) else { continue };
        let b = m.binding.as_ref().expect("bindable");
        let current = dir.and_then(|d| std::fs::read_to_string(d.join(&file)).ok());
        let connected = recorded(settings, project, &m.id).is_some();
        // A service with nothing to write (WordPress's snippets) counts once it's connected.
        let bound = if lines.is_empty() { connected } else { current.as_deref().is_some_and(|t| lines.iter().all(|(k, v)| value_of(t, k).as_deref() == Some(v.as_str()))) };
        let packages = adapter
            .composer
            .iter()
            .map(|p| format!("composer: {p}"))
            .chain(adapter.npm.iter().map(|p| format!("npm: {p}")))
            .chain(adapter.pip.iter().map(|p| format!("pip: {p}")))
            .collect();
        let snippet = adapter.snippet.as_ref().and_then(|sn| Some(SnippetOut { file: sn.file.clone(), text: context(m, settings, layout, project).render(&sn.text).ok()? }));
        out.push(Offer {
            service: m.id.clone(),
            name: m.name.clone(),
            role: b.role.clone(),
            role_label: b.label.clone(),
            installed: settings.versions.get(&m.id).is_some(),
            unavailable: m.unavailable_here().map(str::to_string),
            bound,
            named,
            file,
            lines,
            packages,
            php_extensions: adapter.php_extensions.clone(),
            connected,
            snippet,
        });
    }
    out
}

/// What binding `service` to the project does: the file and lines to write, the adapter
/// (extensions, packages) and the manifest.
pub fn prepare(settings: &Settings, layout: &Layout, project: &str, framework: Option<&str>, dir: &Path, service: &str) -> Result<Prepared> {
    let m = bindable().into_iter().find(|m| m.id == service).ok_or_else(|| Error::msg(format!("{service} isn't a service a project can be connected to.")))?;
    let (file, lines, adapter, _) = plan(m, settings, layout, project, framework, Some(dir))?.ok_or_else(|| Error::msg(format!("{project} doesn't show how it would use {}: its framework has no settings for it here, and its .env doesn't name its variables.", m.name)))?;
    Ok((dir.join(file), lines, adapter, m))
}

/// What LampRabit recorded when it connected `service` to the project.
pub fn recorded<'a>(settings: &'a Settings, project: &str, service: &str) -> Option<&'a ServiceBinding> {
    settings.sites.get(project)?.bindings.iter().find(|b| b.service == service)
}

/// Writes the lines, starting a missing .env from .env.example (a fresh clone has none).
/// Returns each line as it was before (after that copy), for Disconnect.
pub fn write(dir: &Path, file: &Path, lines: &[(String, String)]) -> Result<Vec<BoundLine>> {
    if !file.exists() && file.file_name().is_some_and(|n| n == ".env") {
        for example in [".env.example", ".env.dist", ".env.sample"] {
            if dir.join(example).is_file() {
                std::fs::copy(dir.join(example), file)?;
                break;
            }
        }
    }
    if lines.is_empty() {
        return Ok(Vec::new());
    }
    let before = std::fs::read_to_string(file).unwrap_or_default();
    // set_env changes the first line naming the key, set or commented out: that's the one.
    let bound = lines.iter().map(|(k, v)| BoundLine { key: k.clone(), value: v.clone(), previous: before.lines().find(|l| key_of(l) == Some(k)).map(str::to_string) }).collect();
    crate::projects::set_env(file, lines)?;
    Ok(bound)
}

/// The record after connecting again: a line recorded before keeps its first "before", so
/// Disconnect goes back to the project's own value, not to LampRabit's earlier one.
pub fn merge(old: Option<&ServiceBinding>, service: &str, file: &str, new: Vec<BoundLine>) -> ServiceBinding {
    let lines = new
        .into_iter()
        .map(|mut l| {
            if let Some(o) = old.filter(|o| o.file == file).and_then(|o| o.lines.iter().find(|o| o.key == l.key)) {
                l.previous = o.previous.clone();
            }
            l
        })
        .collect();
    ServiceBinding { service: service.to_string(), file: file.to_string(), lines }
}

/// Puts back what connecting changed: each line that still has LampRabit's value gets its
/// old text again (or goes, if the file didn't have it). Lines changed since are kept, and
/// their names returned.
pub fn unwrite(dir: &Path, record: &ServiceBinding) -> Result<Vec<String>> {
    let file = dir.join(&record.file);
    let Ok(text) = std::fs::read_to_string(&file) else { return Ok(Vec::new()) };
    let mut lines: Vec<Option<String>> = text.lines().map(|l| Some(l.to_string())).collect();
    let mut kept = Vec::new();
    for b in &record.lines {
        let at = lines.iter().position(|l| l.as_deref().is_some_and(|l| key_of(l) == Some(&b.key)));
        let ours = at.and_then(|i| lines[i].as_deref()).is_some_and(|l| !l.trim_start().starts_with('#') && value_of(l, &b.key).as_deref() == Some(b.value.as_str()));
        match (at, ours) {
            (Some(i), true) => lines[i] = b.previous.clone(),
            (Some(_), false) => kept.push(b.key.clone()),
            (None, _) => {}
        }
    }
    let out: Vec<String> = lines.into_iter().flatten().collect();
    std::fs::write(&file, if out.is_empty() { String::new() } else { out.join("\n") + "\n" })?;
    Ok(kept)
}

/// The project's .env, for the processes LampRabit starts when the project's framework
/// doesn't read it itself (Django, Flask, FastAPI, Spring Boot): that's where Connect puts
/// their lines. PHP and Node frameworks read .env on their own, some again on every change,
/// so a copy in their environment would hide later edits.
pub fn process_env(dir: &Path) -> Vec<(String, String)> {
    use crate::sites::Language;
    if !matches!(crate::sites::language(dir), Language::Python | Language::Java) {
        return Vec::new();
    }
    let Ok(text) = std::fs::read_to_string(dir.join(".env")) else { return Vec::new() };
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| {
            let k = key_of(l)?;
            (!k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).then(|| (k.to_string(), value_of(l, k).unwrap_or_default()))
        })
        .collect()
}

// ---- S3 buckets ---------------------------------------------------------------------------

fn sha256_hex(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// HMAC-SHA256 (RFC 2104), which AWS's request signing is built from.
fn hmac(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let pad = |byte: u8| block.iter().map(|b| b ^ byte).collect::<Vec<u8>>();
    let inner = Sha256::new().chain_update(pad(0x36)).chain_update(data).finalize();
    Sha256::new().chain_update(pad(0x5c)).chain_update(inner).finalize().into()
}

/// The Authorization header for an S3 request with an empty body (AWS Signature Version 4).
#[allow(clippy::too_many_arguments)]
fn sign(method: &str, host: &str, path: &str, query: &str, access: &str, secret: &str, region: &str, amz_date: &str) -> String {
    let day = &amz_date[..8];
    let empty = sha256_hex(b"");
    let canonical = format!("{method}\n{path}\n{query}\nhost:{host}\nx-amz-content-sha256:{empty}\nx-amz-date:{amz_date}\n\nhost;x-amz-content-sha256;x-amz-date\n{empty}");
    let scope = format!("{day}/{region}/s3/aws4_request");
    let to_sign = format!("AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}", sha256_hex(canonical.as_bytes()));
    let key = [day, region, "s3", "aws4_request"].iter().fold(format!("AWS4{secret}").into_bytes(), |k, part| hmac(&k, part.as_bytes()).to_vec());
    let signature = hex(&hmac(&key, to_sign.as_bytes()));
    format!("AWS4-HMAC-SHA256 Credential={access}/{scope}, SignedHeaders=host;x-amz-content-sha256;x-amz-date, Signature={signature}")
}

/// Makes the project's bucket on a local S3 service; one that's already there is fine. The
/// service may still be starting, so it's asked a few times.
pub async fn create_bucket(client: &reqwest::Client, port: u16, access: &str, secret: &str, region: &str, bucket: &str) -> Result<()> {
    let host = format!("127.0.0.1:{port}");
    let path = format!("/{bucket}");
    let mut last = String::new();
    for attempt in 0..20 {
        if attempt > 0 {
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }
        let now = time::OffsetDateTime::now_utc();
        let amz_date = format!("{:04}{:02}{:02}T{:02}{:02}{:02}Z", now.year(), u8::from(now.month()), now.day(), now.hour(), now.minute(), now.second());
        let request = client
            .put(format!("http://{host}{path}"))
            .header("x-amz-date", &amz_date)
            .header("x-amz-content-sha256", sha256_hex(b""))
            .header("Authorization", sign("PUT", &host, &path, "", access, secret, region, &amz_date));
        match request.send().await {
            Ok(r) if r.status().is_success() => return Ok(()),
            Ok(r) => {
                let status = r.status();
                let body = r.text().await.unwrap_or_default();
                if body.contains("BucketAlreadyOwnedByYou") || body.contains("BucketAlreadyExists") {
                    return Ok(());
                }
                last = format!("{status}: {}", body.chars().take(300).collect::<String>());
                // An answer that isn't "not ready yet" won't change by asking again.
                if status.is_client_error() && status.as_u16() != 404 {
                    break;
                }
            }
            Err(e) => last = e.to_string(),
        }
    }
    Err(Error::msg(format!("Couldn't make the bucket {bucket} on port {port}: {last}")))
}

// ---- RabbitMQ virtual hosts --------------------------------------------------------------

/// Makes the project's virtual host through RabbitMQ's management API and lets `user` use
/// it; one that's already there is fine. The management plugin answers a while after the
/// broker starts, so it's asked for up to half a minute.
pub async fn create_vhost(client: &reqwest::Client, port: u16, user: &str, password: &str, vhost: &str) -> Result<()> {
    let base = format!("http://127.0.0.1:{port}/api");
    let mut last = String::new();
    for attempt in 0..60 {
        if attempt > 0 {
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }
        match client.put(format!("{base}/vhosts/{vhost}")).basic_auth(user, Some(password)).json(&serde_json::json!({})).send().await {
            Ok(r) if r.status().is_success() => {
                let r = client
                    .put(format!("{base}/permissions/{vhost}/{user}"))
                    .basic_auth(user, Some(password))
                    .json(&serde_json::json!({"configure": ".*", "write": ".*", "read": ".*"}))
                    .send()
                    .await
                    .map_err(|e| Error::msg(e.to_string()))?;
                if r.status().is_success() {
                    return Ok(());
                }
                last = format!("{}: {}", r.status(), r.text().await.unwrap_or_default());
                break;
            }
            Ok(r) => {
                let status = r.status();
                last = format!("{status}: {}", r.text().await.unwrap_or_default().chars().take(300).collect::<String>());
                if status.as_u16() == 401 {
                    break;
                }
            }
            Err(e) => last = e.to_string(),
        }
    }
    Err(Error::msg(format!("Couldn't make the virtual host {vhost} on RabbitMQ's management port {port}: {last}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_buckets_and_frameworks() {
        assert_eq!(bucket_name("My_Shop"), "my-shop");
        assert_eq!(bucket_name("a"), "lr-a");
        assert_eq!(bucket_name("--x__y--"), "x-y");
        assert_eq!(framework_key("Next.js"), "nextjs");
        assert_eq!(framework_key("Spring Boot"), "springboot");
    }

    #[test]
    fn reads_env_names_and_values() {
        let text = "APP_NAME=Shop\n# REDIS_HOST=127.0.0.1\nexport AWS_BUCKET=\"files\"\nnot a line\n";
        assert_eq!(names(text), ["APP_NAME", "REDIS_HOST", "AWS_BUCKET"]);
        assert_eq!(value_of(text, "AWS_BUCKET").as_deref(), Some("files"));
        assert_eq!(value_of(text, "REDIS_HOST"), None, "a commented line isn't a value");
    }

    #[test]
    fn hmac_and_signing_match_published_vectors() {
        // RFC 4231, test case 2.
        assert_eq!(hex(&hmac(b"Jefe", b"what do ya want for nothing?")), "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
        // A long key is hashed first (RFC 4231, test case 6).
        assert_eq!(hex(&hmac(&[0xaa; 131], b"Test Using Larger Than Block-Size Key - Hash Key First")), "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54");
        let auth = sign("PUT", "127.0.0.1:9000", "/shop", "", "lamprabit", "lamprabit-secret", "us-east-1", "20261127T101500Z");
        assert!(auth.starts_with("AWS4-HMAC-SHA256 Credential=lamprabit/20261127/us-east-1/s3/aws4_request, SignedHeaders=host;x-amz-content-sha256;x-amz-date, Signature="));
        assert_eq!(auth.rsplit('=').next().unwrap().len(), 64);
        // AWS's own example (Signature Version 4, "GET Bucket Lifecycle"): the same request,
        // keys and time give the signature its documentation prints.
        let aws = sign("GET", "examplebucket.s3.amazonaws.com", "/", "lifecycle=", "AKIAIOSFODNN7EXAMPLE", "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY", "us-east-1", "20130524T000000Z");
        assert!(aws.ends_with("Signature=fea454ca298b7da1c68078a5d1bdbfbbe0d65c699e0f91ac7a200a0136783543"), "{aws}");
    }

    #[test]
    fn offers_follow_the_framework_and_the_files() {
        let _list = manifest::lock_extras();
        let settings = Settings::default();
        let layout = Layout::new(std::env::temp_dir().join("lamprabit-binding-test"));
        // A new Laravel project: its framework's adapters.
        let laravel: Vec<String> = offers(&settings, &layout, "shop", Some("Laravel"), None).into_iter().map(|o| o.service).collect();
        for s in ["redis", "mailpit", "rustfs", "minio", "meilisearch"] {
            assert!(laravel.contains(&s.to_string()), "{s} missing from {laravel:?}");
        }
        // A cloned project without a known framework: only what its .env.example names.
        let dir = std::env::temp_dir().join(format!("lamprabit-binding-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(".env.example"), "REDIS_URL=\nSMTP_HOST=\n").unwrap();
        let found = offers(&settings, &layout, "shop", None, Some(&dir));
        let redis = found.iter().find(|o| o.service == "redis").expect("redis");
        assert!(redis.named && !redis.bound);
        assert_eq!(redis.lines, [("REDIS_URL".to_string(), format!("redis://127.0.0.1:{}", settings.ports.service("redis.redis")))]);
        assert!(!found.iter().any(|o| o.service == "rustfs"), "nothing names S3");
        // Writing starts .env from the example and fills the lines; then it counts as bound.
        let (file, lines, _, _) = prepare(&settings, &layout, "shop", None, &dir, "redis").unwrap();
        write(&dir, &file, &lines).unwrap();
        assert!(offers(&settings, &layout, "shop", None, Some(&dir)).iter().find(|o| o.service == "redis").unwrap().bound);
        std::fs::remove_dir_all(&dir).ok();
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lamprabit-binding-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn disconnect_puts_every_line_back() {
        let dir = scratch("undo");
        let env = dir.join(".env");
        let original = "APP_NAME=Shop\nREDIS_HOST=10.0.0.5\n# REDIS_PORT=6380\nCACHE_STORE=file\n";
        std::fs::write(&env, original).unwrap();
        let written = write(&dir, &env, &pairs(&[("REDIS_HOST", "127.0.0.1"), ("REDIS_PORT", "6379"), ("REDIS_URL", "redis://127.0.0.1:6379")])).unwrap();
        let record = merge(None, "redis", ".env", written);
        let now = std::fs::read_to_string(&env).unwrap();
        assert!(now.contains("REDIS_HOST=127.0.0.1") && now.contains("\nREDIS_PORT=6379") && now.contains("REDIS_URL=redis://127.0.0.1:6379"), "{now}");
        assert!(unwrite(&dir, &record).unwrap().is_empty());
        assert_eq!(std::fs::read_to_string(&env).unwrap(), original, "the commented line comes back commented, the new one goes");

        // A value changed after connecting is the user's now: it stays, and is named.
        let written = write(&dir, &env, &pairs(&[("REDIS_HOST", "127.0.0.1"), ("CACHE_STORE", "redis")])).unwrap();
        let record = merge(None, "redis", ".env", written);
        crate::projects::set_env(&env, &pairs(&[("CACHE_STORE", "database")])).unwrap();
        assert_eq!(unwrite(&dir, &record).unwrap(), ["CACHE_STORE"]);
        let now = std::fs::read_to_string(&env).unwrap();
        assert!(now.contains("REDIS_HOST=10.0.0.5") && now.contains("CACHE_STORE=database"), "{now}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn connecting_twice_remembers_the_first_value() {
        let dir = scratch("twice");
        let env = dir.join(".env");
        std::fs::write(&env, "MAIL_HOST=smtp.example.com\n").unwrap();
        let first = merge(None, "mailpit", ".env", write(&dir, &env, &pairs(&[("MAIL_HOST", "127.0.0.1")])).unwrap());
        let again = merge(Some(&first), "mailpit", ".env", write(&dir, &env, &pairs(&[("MAIL_HOST", "127.0.0.1")])).unwrap());
        assert_eq!(again.lines[0].previous.as_deref(), Some("MAIL_HOST=smtp.example.com"));
        unwrite(&dir, &again).unwrap();
        assert_eq!(std::fs::read_to_string(&env).unwrap(), "MAIL_HOST=smtp.example.com\n");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn templates_python_spring_and_wordpress_get_their_adapters() {
        let _list = manifest::lock_extras();
        let settings = Settings::default();
        let layout = Layout::new(std::env::temp_dir().join("lamprabit-binding-test"));
        let ids = |framework: &str| offers(&settings, &layout, "My Shop", Some(framework), None).into_iter().map(|o| o.service).collect::<Vec<_>>();
        for template in ["spring-boot", "spring-boot-gradle", "Spring Boot"] {
            let list = ids(template);
            for s in ["redis", "mailpit", "rustfs", "rabbitmq"] {
                assert!(list.contains(&s.to_string()), "{template}: {s} missing from {list:?}");
            }
        }
        for template in ["django", "flask", "fastapi"] {
            assert!(["redis", "mailpit", "minio", "meilisearch", "rabbitmq"].iter().all(|s| ids(template).contains(&s.to_string())), "{template}: {:?}", ids(template));
        }
        let django = offers(&settings, &layout, "My Shop", Some("Django"), None);
        let redis = django.iter().find(|o| o.service == "redis").unwrap();
        let snippet = redis.snippet.as_ref().expect("Django's CACHES");
        assert_eq!(snippet.file, "settings.py");
        assert!(snippet.text.contains(&format!("redis://127.0.0.1:{}", settings.ports.service("redis.redis"))) && snippet.text.contains("\"KEY_PREFIX\": \"my-shop\""), "{}", snippet.text);
        assert!(redis.packages.contains(&"pip: redis".to_string()));
        let rabbit = offers(&settings, &layout, "My Shop", Some("Spring Boot"), None).into_iter().find(|o| o.service == "rabbitmq").unwrap();
        assert!(rabbit.lines.contains(&("SPRING_RABBITMQ_VIRTUAL_HOST".to_string(), "my-shop".to_string())), "{:?}", rabbit.lines);
        // WordPress: nothing to write, only wp-config.php's constants to copy.
        let wp = offers(&settings, &layout, "blog", Some("WordPress"), None).into_iter().find(|o| o.service == "redis").unwrap();
        assert!(wp.lines.is_empty() && !wp.bound && wp.snippet.as_ref().is_some_and(|s| s.file == "wp-config.php" && s.text.contains("WP_REDIS_PORT")));
        assert!(!ids("WordPress").contains(&"mailpit".to_string()), "PHP's mail() goes to Mailpit already");
        // Laravel's keys are kept apart from other Laravel projects on the same Redis.
        let laravel = offers(&settings, &layout, "My Shop", Some("Laravel"), None).into_iter().find(|o| o.service == "redis").unwrap();
        assert!(laravel.lines.contains(&("REDIS_PREFIX".to_string(), "my-shop_database_".to_string())), "{:?}", laravel.lines);
    }

    #[test]
    fn python_and_java_projects_get_their_env_in_the_process() {
        let dir = scratch("procenv");
        std::fs::write(dir.join(".env"), "REDIS_URL=\"redis://127.0.0.1:6379\"\n# EMAIL_HOST=x\nexport DEBUG=1\n").unwrap();
        assert!(process_env(&dir).is_empty(), "not a Python or Java project");
        std::fs::write(dir.join("manage.py"), "").unwrap();
        assert_eq!(process_env(&dir), pairs(&[("REDIS_URL", "redis://127.0.0.1:6379"), ("DEBUG", "1")]));
        std::fs::remove_dir_all(&dir).ok();
    }
}
