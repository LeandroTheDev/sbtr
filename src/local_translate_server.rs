use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use crate::mkvtoolnix::executable_name;

const HEALTH_CHECK_TIMEOUT: Duration = Duration::from_secs(2);
const STARTUP_TIMEOUT: Duration = Duration::from_secs(120);
const POLL_INTERVAL: Duration = Duration::from_millis(1500);

/// Handle for a LibreTranslate process sbtr spawned itself. Killing it on
/// drop keeps a one-shot subtitle translation from leaving a server behind.
pub struct ManagedServer {
    child: Child,
}

impl Drop for ManagedServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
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

/// Ensures a LibreTranslate instance is reachable at `api_url`. If one is
/// already running there (the user's own, or left over from another sbtr
/// process), it's reused as-is. Otherwise sbtr spawns the portable build
/// shipped next to its own executable (or at `portable_path`, if given) and
/// waits for it to come up. The returned handle must be kept alive for as
/// long as translation is needed; dropping it stops the spawned server.
pub async fn ensure_running(
    client: &reqwest::Client,
    api_url: &str,
    port: u16,
    portable_path: Option<&str>,
    langs: &str,
) -> Result<Option<ManagedServer>, Box<dyn std::error::Error>> {
    if is_healthy(client, api_url).await {
        return Ok(None);
    }

    let exe = resolve_portable_exe(portable_path).ok_or(
        "No LibreTranslate server found and no bundled portable server was found either. \
         Extract the sbtr release bundle so the 'libretranslate' folder sits next to the \
         sbtr executable, or pass --libreTranslateApi/--libreTranslatePath explicitly.",
    )?;

    println!("Starting local translation server ({})...", exe.display());

    let child = Command::new(&exe)
        .args(["--host", "127.0.0.1", "--port", &port.to_string()])
        .args(["--load-only", langs])
        .arg("--update-models")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;

    let mut server = ManagedServer { child };
    let deadline = Instant::now() + STARTUP_TIMEOUT;

    while Instant::now() < deadline {
        if is_healthy(client, api_url).await {
            return Ok(Some(server));
        }
        if let Some(status) = server.child.try_wait()? {
            return Err(format!("Local translation server exited early with {status}").into());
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

        let server = ensure_running(&client, api_url, 5099, Some(portable_path), "en,pt")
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
