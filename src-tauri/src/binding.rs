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
    config::Settings,
    error::{Error, Result},
    layout::Layout,
    manifest::{self, Adapter, Ctx, Kind, Manifest},
};

/// A framework as manifests name it: "Next.js" is nextjs, "Spring Boot" springboot.
pub fn framework_key(name: &str) -> String {
    name.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase()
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

fn render(m: &Manifest, settings: &Settings, layout: &Layout, project: &str, pairs: impl Iterator<Item = (String, String)>) -> Result<Vec<(String, String)>> {
    let mut ctx = Ctx::any(m, settings, layout);
    ctx.set("project", bucket_name(project));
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
    let adapter = framework.and_then(|f| b.frameworks.get(&framework_key(f))).cloned();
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
        let bound = !lines.is_empty() && current.as_deref().is_some_and(|t| lines.iter().all(|(k, v)| value_of(t, k).as_deref() == Some(v.as_str())));
        let packages = adapter.composer.iter().map(|p| format!("composer: {p}")).chain(adapter.npm.iter().map(|p| format!("npm: {p}"))).collect();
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

/// Writes the lines, starting a missing .env from .env.example (a fresh clone has none).
pub fn write(dir: &Path, file: &Path, lines: &[(String, String)]) -> Result<()> {
    if !file.exists() && file.file_name().is_some_and(|n| n == ".env") {
        for example in [".env.example", ".env.dist", ".env.sample"] {
            if dir.join(example).is_file() {
                std::fs::copy(dir.join(example), file)?;
                break;
            }
        }
    }
    crate::projects::set_env(file, lines)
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
}
