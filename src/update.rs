//! In-app update from GitHub Releases: find the latest release of the repository named in
//! Cargo.toml, download its installer, check it against the published SHA-256, and run it
//! silently. The installer replaces the app in place and starts it again; anything failing
//! before that leaves the installed version untouched.

use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
const INSTALLER_PREFIX: &str = "Petrolium-Setup-";

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub installer_name: String,
    pub installer_url: String,
    pub checksum_url: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    Downloading,
    /// The installer is running; the app should quit so it can be replaced.
    Installing,
    Failed(String),
}

pub struct Updater {
    state: Arc<Mutex<State>>,
}

impl Default for Updater {
    fn default() -> Self {
        Self { state: Arc::new(Mutex::new(State::Idle)) }
    }
}

/// "1.2.10" -> [1, 2, 10]; a leading "v" and anything after "-" or "+" are ignored.
fn numbers(v: &str) -> Vec<u64> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let core = v.split(['-', '+']).next().unwrap_or("");
    core.split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

/// Is `tag` a newer version than `current`?
pub fn is_newer(tag: &str, current: &str) -> bool {
    let (mut a, mut b) = (numbers(tag), numbers(current));
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    a > b
}

/// The release a `releases/latest` redirect points at: ".../releases/tag/v0.3.1" gives
/// version 0.3.1 and the installer and checksum names `scripts/release.ps1` publishes.
pub fn release_at(repo: &str, location: &str) -> Result<Release, String> {
    let tag = location.split("/releases/tag/").nth(1).filter(|t| !t.is_empty()).ok_or("no release has been published yet")?;
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    let installer_name = format!("{INSTALLER_PREFIX}{version}.exe");
    let base = format!("{repo}/releases/download/{tag}");
    Ok(Release {
        installer_url: format!("{base}/{installer_name}"),
        checksum_url: format!("{base}/{installer_name}.sha256"),
        installer_name,
        version,
    })
}

/// First word of a `sha256sum`-style line, lower-cased: "ABC123  file.exe" -> "abc123".
pub fn parse_checksum(text: &str) -> Option<String> {
    let h = text.split_whitespace().next()?.to_ascii_lowercase();
    (h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit())).then_some(h)
}

fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// `follow_redirects: false` also hands back 3xx/4xx replies instead of failing on them.
fn agent(follow_redirects: bool) -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    // Windows' own TLS and certificate store: no bundled crypto library or root list.
    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    let c = ureq::Agent::config_builder().tls_config(tls).user_agent(format!("Petrolium/{CURRENT}"));
    let c = if follow_redirects { c } else { c.max_redirects(0).http_status_as_error(false) };
    c.build().into()
}

fn fetch_text(agent: &ureq::Agent, url: &str) -> Result<String, String> {
    agent.get(url).call().map_err(|e| e.to_string())?.body_mut().read_to_string().map_err(|e| e.to_string())
}

fn latest() -> Result<Option<Release>, String> {
    let repo = REPOSITORY.trim_end_matches('/').trim_end_matches(".git");
    if !repo.starts_with("https://github.com/") {
        return Err("Cargo.toml's repository is not a GitHub address".into());
    }
    // github.com answers ".../releases/latest" with a redirect to the newest release's tag page.
    // Unlike api.github.com this has no hourly limit per address.
    let r = agent(false).get(&format!("{repo}/releases/latest")).call().map_err(|e| format!("could not reach GitHub: {e}"))?;
    let location = match r.status().as_u16() {
        300..=399 => r.headers().get("location").and_then(|l| l.to_str().ok()).unwrap_or("").to_string(),
        404 => return Err("the GitHub repository was not found (is it private?)".into()),
        s => return Err(format!("GitHub answered {s}")),
    };
    let rel = release_at(repo, &location)?;
    Ok(is_newer(&rel.version, CURRENT).then_some(rel))
}

/// Downloads and verifies the installer. Returns its path; nothing is installed yet.
fn download(r: &Release) -> Result<PathBuf, String> {
    let agent = agent(true);
    let expected = parse_checksum(&fetch_text(&agent, &r.checksum_url)?).ok_or("the published checksum is not a SHA-256")?;
    let dir = std::env::temp_dir().join("Petrolium-update");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(&r.installer_name);
    let mut body = agent.get(&r.installer_url).call().map_err(|e| e.to_string())?;
    let mut file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    std::io::copy(&mut body.body_mut().as_reader(), &mut file).map_err(|e| format!("download failed: {e}"))?;
    drop(file);
    let got = sha256_file(&path).map_err(|e| e.to_string())?;
    if got != expected {
        let _ = std::fs::remove_file(&path);
        return Err("the downloaded installer does not match its checksum; nothing was installed".into());
    }
    Ok(path)
}

impl Updater {
    pub fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }

    fn run(&self, on_change: impl Fn() + Send + 'static, job: impl FnOnce() -> State + Send + 'static, busy: State) {
        *self.state.lock().unwrap() = busy;
        let state = self.state.clone();
        std::thread::spawn(move || {
            let s = job();
            *state.lock().unwrap() = s;
            on_change();
        });
    }

    pub fn check(&self, on_change: impl Fn() + Send + 'static) {
        self.run(
            on_change,
            || match latest() {
                Ok(Some(r)) => State::Available(r),
                Ok(None) => State::UpToDate,
                Err(e) => State::Failed(e),
            },
            State::Checking,
        );
    }

    /// Downloads, verifies and starts the installer. When the state becomes `Installing`
    /// the app must quit: the installer waits for it, replaces it and starts the new version.
    pub fn install(&self, r: Release, on_change: impl Fn() + Send + 'static) {
        self.run(
            on_change,
            move || {
                if !cfg!(windows) {
                    return State::Failed(format!("automatic install is Windows-only: download v{} from the Releases page", r.version));
                }
                let path = match download(&r) {
                    Ok(p) => p,
                    Err(e) => return State::Failed(e),
                };
                let started = std::process::Command::new(&path)
                    .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS"])
                    .spawn();
                match started {
                    Ok(_) => State::Installing,
                    Err(e) => State::Failed(format!("could not start the installer: {e}")),
                }
            },
            State::Downloading,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_numerically() {
        assert!(is_newer("v0.2.0", "0.1.9"));
        assert!(is_newer("0.1.10", "0.1.9"));
        assert!(is_newer("1.0", "0.9.9"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.2.0"));
        assert!(!is_newer("v0.1.0-beta", "0.1.0"));
    }

    #[test]
    fn finds_installer_and_its_checksum() {
        let repo = "https://github.com/o/r";
        let r = release_at(repo, "https://github.com/o/r/releases/tag/v0.3.1").unwrap();
        assert_eq!(r.version, "0.3.1");
        assert_eq!(r.installer_url, "https://github.com/o/r/releases/download/v0.3.1/Petrolium-Setup-0.3.1.exe");
        assert_eq!(r.checksum_url, "https://github.com/o/r/releases/download/v0.3.1/Petrolium-Setup-0.3.1.exe.sha256");
        // No releases yet: GitHub redirects to the releases list instead.
        assert!(release_at(repo, "https://github.com/o/r/releases").is_err());
    }

    #[test]
    fn reads_checksum_files() {
        let h = "A".repeat(64);
        assert_eq!(parse_checksum(&format!("{h}  Petrolium-Setup-1.exe\n")), Some("a".repeat(64)));
        assert_eq!(parse_checksum("not-a-hash file"), None);
        assert_eq!(parse_checksum(""), None);
    }

    #[test]
    fn hashes_files() {
        let p = std::env::temp_dir().join("petrolium-hash-test.txt");
        std::fs::write(&p, b"abc").unwrap();
        assert_eq!(sha256_file(&p).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let _ = std::fs::remove_file(p);
    }

    /// Talks to GitHub: `cargo test -- --ignored live_check --nocapture`.
    #[test]
    #[ignore]
    fn live_check() {
        println!("{:?}", latest());
    }
}
