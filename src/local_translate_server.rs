use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::{Child, Command};

use crate::mkvtoolnix::executable_name;

const HEALTH_CHECK_TIMEOUT: Duration = Duration::from_secs(2);
const STARTUP_TIMEOUT: Duration = Duration::from_secs(120);
// Downloading a new language model needs a much longer allowance than a
// plain startup — model archives can be tens to hundreds of MB.
const DOWNLOAD_STARTUP_TIMEOUT: Duration = Duration::from_secs(600);
const POLL_INTERVAL: Duration = Duration::from_millis(1500);
const PROGRESS_INTERVAL: Duration = Duration::from_secs(10);

/// Handle for a LibreTranslate process sbtr spawned itself. Killing it on
/// drop keeps a one-shot subtitle translation from leaving a server behind.
pub struct ManagedServer {
    child: Child,
    // Flipped once the server is ready so the log forwarders stop printing
    // LibreTranslate's per-sentence translation debug output — useful during
    // startup, just noise once actual translation requests start.
    quiet_after_startup: Arc<AtomicBool>,
}

impl Drop for ManagedServer {
    fn drop(&mut self) {
        let _ = self.child.start_kill();
    }
}

impl ManagedServer {
    /// Stops the server and waits for the process to fully exit, so the port
    /// is guaranteed free before a caller starts a replacement (e.g. to
    /// reload with a different `--load-only` language set). Plain `drop`
    /// only requests the kill without waiting, which would race a following
    /// `ensure_running` call.
    pub async fn shutdown(mut self) {
        let _ = self.child.start_kill();
        let _ = self.child.wait().await;
    }
}

async fn is_healthy(client: &reqwest::Client, api_url: &str) -> bool {
    client
        .get(format!("{}/languages", api_url.trim_end_matches('/')))
        .timeout(HEALTH_CHECK_TIMEOUT)
        .send()
        .await
        .map(|response| response.status().is_success())
        .unwrap_or(false)
}

fn resolve_portable_exe(custom_path: Option<&str>) -> Option<PathBuf> {
    if let Some(path) = custom_path {
        let candidate = PathBuf::from(path);
        if candidate.is_file() {
            return Some(candidate);
        }
        let candidate = candidate.join(executable_name("libretranslate"));
        return candidate.is_file().then_some(candidate);
    }

    let default_path = std::env::current_exe()
        .ok()?
        .parent()?
        .join("libretranslate")
        .join(executable_name("libretranslate"));

    default_path.is_file().then_some(default_path)
}

/// The per-user data directory language models are stored under by default
/// (`<this>/sbtr/libtranslate_packages`): `%APPDATA%` on Windows, otherwise
/// `$XDG_DATA_HOME` or `$HOME/.local/share`.
fn user_data_dir() -> Option<PathBuf> {
    if cfg!(target_os = "windows") {
        return std::env::var_os("APPDATA").map(PathBuf::from);
    }

    match std::env::var_os("XDG_DATA_HOME") {
        Some(dir) => Some(PathBuf::from(dir)),
        None => std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")),
    }
}

/// Where downloaded language models are stored/read when the user hasn't
/// overridden it with `--libreTranslatePackagesDir`. If the build shipped
/// pre-bundled models right next to `exe` (`buildLibtranslate.sh --langs
/// ...`), that folder is reused so the pre-bundle is actually found;
/// otherwise models go to a per-user data directory instead of next to the
/// executable, so they survive replacing/upgrading the portable build and
/// can be shared across multiple sbtr installs.
fn default_packages_dir(exe: &Path) -> PathBuf {
    if let Some(bundled) = exe.parent().map(|dir| dir.join("packages")) {
        let has_content = std::fs::read_dir(&bundled)
            .map(|mut entries| entries.next().is_some())
            .unwrap_or(false);
        if has_content {
            return bundled;
        }
    }

    user_data_dir()
        .map(|dir| dir.join("sbtr").join("libtranslate_packages"))
        .unwrap_or_else(|| {
            exe.parent()
                .map(|dir| dir.join("packages"))
                .unwrap_or_else(|| PathBuf::from("packages"))
        })
}

/// Streams a child process's output stream to stdout, one line at a time,
/// until `quiet` is flipped — after which lines are drained silently so the
/// pipe never fills up and blocks the child.
fn forward_output<R>(stream: R, quiet: Arc<AtomicBool>)
where
    R: AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut lines = BufReader::new(stream).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if !quiet.load(Ordering::Relaxed) {
                println!("[libretranslate] {line}");
            }
        }
    });
}

/// Ensures a LibreTranslate instance is reachable at `api_url`. If one is
/// already running there (the user's own, or left over from another sbtr
/// process), it's reused as-is. Otherwise sbtr spawns the portable build
/// shipped next to its own executable (or at `portable_path`, if given) and
/// waits for it to come up. The returned handle must be kept alive for as
/// long as translation is needed; dropping it stops the spawned server.
///
/// `force_update_models` passes `--update-models` through to LibreTranslate,
/// which makes it check its package index and download any of `langs` that
/// aren't installed yet (e.g. the user picked a language not in the
/// pre-bundled set). This requires internet access and is slower than a
/// plain start, so callers should only set it when a language is actually
/// missing — not passing it at all is what keeps a pure en/pt startup fast
/// (see buildLibtranslate.sh).
///
/// `packages_dir`, if given, overrides where downloaded language models are
/// stored/read from. Left unset, sbtr picks its own default (see
/// `default_packages_dir`) and passes it explicitly via the
/// `ARGOS_PACKAGES_DIR` env var — the frozen exe's own default (a `packages`
/// folder next to itself, see `portable_main.py`) only applies via
/// `setdefault`, so this always wins.
pub async fn ensure_running(
    client: &reqwest::Client,
    api_url: &str,
    port: u16,
    portable_path: Option<&str>,
    packages_dir: Option<&str>,
    langs: &str,
    force_update_models: bool,
) -> Result<Option<ManagedServer>, Box<dyn std::error::Error>> {
    if is_healthy(client, api_url).await {
        return Ok(None);
    }

    let exe = resolve_portable_exe(portable_path).ok_or(
        "No LibreTranslate server found and no bundled portable server was found either. \
         Extract the sbtr release bundle so the 'libretranslate' folder sits next to the \
         sbtr executable, or pass --libreTranslateApi/--libreTranslatePath explicitly.",
    )?;

    if force_update_models {
        println!(
            "Starting local translation server ({}, downloading missing language model(s) for: {langs})...",
            exe.display()
        );
    } else {
        println!(
            "Starting local translation server ({}, languages: {langs})...",
            exe.display()
        );
    }

    let mut command = Command::new(&exe);
    command
        .args(["--host", "127.0.0.1", "--port", &port.to_string()])
        .args(["--load-only", langs]);

    if force_update_models {
        command.arg("--update-models");
    }

    let packages_dir: PathBuf = match packages_dir {
        Some(dir) => PathBuf::from(dir),
        None => default_packages_dir(&exe),
    };

    if let Err(e) = std::fs::create_dir_all(&packages_dir) {
        eprintln!(
            "Warning: could not create language models directory {}: {e}",
            packages_dir.display()
        );
    }

    println!("Storing/reading language models at: {}", packages_dir.display());
    command.env("ARGOS_PACKAGES_DIR", &packages_dir);

    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;

    let quiet_after_startup = Arc::new(AtomicBool::new(false));
    forward_output(child.stdout.take().unwrap(), quiet_after_startup.clone());
    forward_output(child.stderr.take().unwrap(), quiet_after_startup.clone());

    let mut server = ManagedServer {
        child,
        quiet_after_startup,
    };
    let start = Instant::now();
    let deadline = start
        + if force_update_models {
            DOWNLOAD_STARTUP_TIMEOUT
        } else {
            STARTUP_TIMEOUT
        };
    let mut next_progress_at = start + PROGRESS_INTERVAL;

    while Instant::now() < deadline {
        if is_healthy(client, api_url).await {
            println!("Local translation server is ready.");
            server.quiet_after_startup.store(true, Ordering::Relaxed);
            return Ok(Some(server));
        }
        if let Some(status) = server.child.try_wait()? {
            return Err(format!("Local translation server exited early with {status}").into());
        }
        if Instant::now() >= next_progress_at {
            println!(
                "Still waiting for the local translation server to become ready ({}s elapsed)...",
                start.elapsed().as_secs()
            );
            next_progress_at += PROGRESS_INTERVAL;
        }
        tokio::time::sleep(POLL_INTERVAL).await;
    }

    Err("Timed out waiting for the local translation server to start.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Requires a build produced by `./buildLibtranslate.sh` at dist/libretranslate.
    // Run manually with: cargo test -- --ignored spawns_and_serves_translation --nocapture
    #[tokio::test]
    #[ignore]
    async fn spawns_and_serves_translation() {
        let client = reqwest::Client::new();
        let api_url = "http://127.0.0.1:5099";
        let portable_path = concat!(env!("CARGO_MANIFEST_DIR"), "/dist/libretranslate");

        let server = ensure_running(
            &client,
            api_url,
            5099,
            Some(portable_path),
            None,
            "en,pt",
            false,
        )
        .await
        .expect("server should start");
        assert!(server.is_some());

        let response = client
            .get(format!("{api_url}/languages"))
            .send()
            .await
            .expect("request should succeed");
        assert!(response.status().is_success());
    }
}
