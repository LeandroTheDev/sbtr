mod cli;
mod local_translate_server;
mod mkvtoolnix;
mod subtitle;
mod subtitle_format;
mod translate;

use std::collections::HashSet;
use std::path::Path;

use local_translate_server::ensure_running;
use mkvtoolnix::{resolve_mkvextract_path, resolve_mkvmerge_path};
use subtitle::{select_and_extract_subtitle, ExtractedSubtitle, SubtitleSelector};
use translate::translate_file;

const DEFAULT_LOCAL_PORT: u16 = 5000;

/// Expands each CLI argument into concrete video file paths. Arguments
/// containing glob metacharacters (`*`, `?`, `[`) are resolved against the
/// filesystem — this is what lets `sbtr *.mkv` work on Windows/cmd/PowerShell,
/// where (unlike bash/zsh) the shell never expands `*` itself. Plain
/// arguments without those characters are passed through untouched so a
/// literal single-file invocation keeps working exactly as before.
fn expand_video_paths(patterns: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut paths = Vec::new();

    for pattern in patterns {
        let is_glob = pattern.contains(|c| matches!(c, '*' | '?' | '['));

        if !is_glob {
            if seen.insert(pattern.clone()) {
                paths.push(pattern.clone());
            }
            continue;
        }

        match glob::glob(pattern) {
            Ok(entries) => {
                let mut matched = false;
                for entry in entries {
                    match entry {
                        Ok(path) if path.is_file() => {
                            matched = true;
                            let path_str = path.to_string_lossy().into_owned();
                            if seen.insert(path_str.clone()) {
                                paths.push(path_str);
                            }
                        }
                        Ok(_) => {} // skip directories matched by the pattern
                        Err(e) => {
                            eprintln!("Warning: could not read an entry for pattern \"{pattern}\": {e}");
                        }
                    }
                }
                if !matched {
                    eprintln!("Warning: pattern \"{pattern}\" matched no files.");
                }
            }
            Err(e) => {
                eprintln!("Error: invalid pattern \"{pattern}\": {e}");
            }
        }
    }

    paths
}

fn output_path_for(video_path: &str) -> String {
    let path = Path::new(video_path);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("subtitle");
    let file_name = format!("{stem}.translated.srt");

    match path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        Some(parent) => parent.join(file_name).to_string_lossy().into_owned(),
        None => file_name,
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: cli::CliArgs = cli::parse_args();

    let mkvextract: std::path::PathBuf =
        resolve_mkvextract_path(args.mkvtoolnix_path.as_deref()).expect("mkvextract not found");

    let mkvmerge: std::path::PathBuf =
        resolve_mkvmerge_path(args.mkvtoolnix_path.as_deref()).expect("mkvmerge not found");

    let video_paths = expand_video_paths(&args.video_patterns);

    if video_paths.is_empty() {
        eprintln!("Error: no video files matched the given path(s)/pattern(s).");
        std::process::exit(1);
    }

    let client = reqwest::Client::new();

    // Only manage a local server when the user didn't point sbtr at an
    // explicit API (e.g. the public https://libretranslate.com/) — that
    // case is already handled entirely by translate_file.
    let (api_url, _managed_server) = match &args.libretranslate_api {
        Some(url) => (url.clone(), None),
        None => {
            let url = format!("http://127.0.0.1:{DEFAULT_LOCAL_PORT}");
            let managed = ensure_running(
                &client,
                &url,
                DEFAULT_LOCAL_PORT,
                args.libretranslate_path.as_deref(),
                &args.libretranslate_langs,
            )
            .await?;
            (url, managed)
        }
    };

    let selector = match (args.subtitle_index, &args.subtitle_lang) {
        (Some(index), _) => SubtitleSelector::Index(index),
        (None, Some(lang)) => SubtitleSelector::Lang(lang),
        (None, None) => SubtitleSelector::Interactive,
    };

    let total = video_paths.len();
    for (index, video_path) in video_paths.iter().enumerate() {
        if total > 1 {
            println!("\n[{}/{}] Processing {video_path}", index + 1, total);
        }

        let subtitle: Option<ExtractedSubtitle> =
            select_and_extract_subtitle(&mkvmerge, &mkvextract, video_path, &selector);

        match subtitle {
            Some(ExtractedSubtitle { path, codec_id }) => {
                let output_path = output_path_for(video_path);
                println!("Translating {path} (this can take a while for long files)...");
                translate_file(
                    &api_url,
                    args.libretranslate_key.as_deref(),
                    &path,
                    &output_path,
                    &codec_id,
                    "en",
                    "pt",
                )
                .await?;
                println!("Translation complete: wrote {output_path}");
            }
            None => {
                eprintln!("No subtitle was extracted for {video_path}.");
            }
        }
    }

    Ok(())
}
