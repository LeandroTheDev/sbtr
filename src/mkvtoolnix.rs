use std::path::{Path, PathBuf};
use std::process::Command;

pub fn resolve_mkvmerge_path(custom_path: Option<&str>) -> Option<PathBuf> {
    resolve_binary("mkvmerge", custom_path)
}

pub fn resolve_mkvextract_path(custom_path: Option<&str>) -> Option<PathBuf> {
    resolve_binary("mkvextract", custom_path)
}

fn resolve_binary(binary: &str, custom_path: Option<&str>) -> Option<PathBuf> {
    if let Some(base_path) = custom_path {
        let full_path = Path::new(base_path).join(executable_name(binary));
        if full_path.exists() {
            return Some(full_path);
        }
    }

    if Command::new(binary)
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        return Some(PathBuf::from(binary));
    }

    #[cfg(target_os = "windows")]
    {
        let default_path = Path::new(r"C:\Program Files\MKVToolNix").join(executable_name(binary));

        if default_path.exists() {
            return Some(default_path);
        }
    }

    bundled_path(binary)
}

/// Falls back to the portable MKVToolNix build shipped in the release
/// bundle's `mkvtoolnix/` folder, next to the sbtr executable (see
/// buildMkvtoolnix.sh). Lets an average user run sbtr with no MKVToolNix
/// install of their own.
fn bundled_path(binary: &str) -> Option<PathBuf> {
    let candidate = std::env::current_exe()
        .ok()?
        .parent()?
        .join("mkvtoolnix")
        .join(executable_name(binary));

    candidate.exists().then_some(candidate)
}

pub(crate) fn executable_name(binary: &str) -> String {
    #[cfg(target_os = "windows")]
    {
        format!("{}.exe", binary)
    }

    #[cfg(not(target_os = "windows"))]
    {
        binary.to_string()
    }
}
