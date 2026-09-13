mod cli;
mod local_translate_server;
mod mkvtoolnix;
mod subtitle;
mod subtitle_format;
mod translate;

use std::collections::HashSet;
use std::io::{self, Write};
use std::path::Path;

use local_translate_server::ensure_running;
use mkvtoolnix::{resolve_mkvextract_path, resolve_mkvmerge_path};
use subtitle::{select_and_extract_subtitle, ExtractedSubtitle, SubtitleSelector};
use translate::{fetch_languages, translate_file, LanguageInfo};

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

        if !is_glob || Path::new(pattern).exists() {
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

/// Prompts the user to pick a language: either the index of an already-loaded
/// one from `languages`, or any other plausible-looking code (e.g. "fr",
/// "zh") that isn't loaded yet — the caller downloads it before translating.
/// Re-prompts on input that matches neither shape.
fn prompt_for_language(languages: &[LanguageInfo], prompt: &str) -> String {
    loop {
        print!("{prompt}");
        io::stdout().flush().ok();

        let mut input = String::new();
        if io::stdin().read_line(&mut input).is_err() {
            continue;
        }

        let selection = input.trim();

        if let Ok(index) = selection.parse::<usize>() {
            match languages.get(index) {
                Some(lang) => return lang.code.clone(),
                None => {
                    eprintln!("Index out of range.");
                    continue;
                }
            }
        }

        let code = selection.to_lowercase();
        let looks_like_a_language_code = (2..=5).contains(&code.len())
            && code.chars().all(|c| c.is_ascii_alphabetic() || c == '-');

        if looks_like_a_language_code {
            return code;
        }

        eprintln!(
            "Invalid selection. Enter a number from the list above, or a language code \
            like \"fr\" or \"zh\"."
        );
    }
}

/// Resolves the source/target translation languages. Values given via
/// --sourceLang/--targetLang are used as-is; anything missing is filled in
/// by asking the user interactively. `languages` (what the translation
/// server currently has loaded) is shown as a menu, but the user can also
/// type a code that isn't in it — the caller is responsible for downloading
/// that language before translating.
fn resolve_languages(
    languages: &[LanguageInfo],
    source_lang: Option<String>,
    target_lang: Option<String>,
) -> (String, String) {
    if let (Some(source), Some(target)) = (&source_lang, &target_lang) {
        return (source.clone(), target.clone());
    }

    println!("\nLanguages currently loaded:\n");
    for (index, lang) in languages.iter().enumerate() {
        println!("{}: {} ({})", index, lang.name, lang.code);
    }
    println!(
        "\nAny other language code (e.g. \"fr\", \"zh\") also works — it will be \
        downloaded automatically if it isn't loaded yet."
    );

    let source = match source_lang {
        Some(source) => source,
        None => prompt_for_language(languages, "\nSelect the source language (index or code): "),
    };

    let target = match target_lang {
        Some(target) => target,
        None => prompt_for_language(languages, "Select the target language (index or code): "),
    };

    (source, target)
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
    let (api_url, mut managed_server) = match &args.libretranslate_api {
        Some(url) => (url.clone(), None),
        None => {
            let url = format!("http://127.0.0.1:{DEFAULT_LOCAL_PORT}");
            let managed = ensure_running(
                &client,
                &url,
                DEFAULT_LOCAL_PORT,
                args.libretranslate_path.as_deref(),
                args.libretranslate_packages_dir.as_deref(),
                &args.libretranslate_langs,
                false,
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

    let loaded_languages = fetch_languages(&client, &api_url).await?;
    let (source_lang, target_lang) =
        resolve_languages(&loaded_languages, args.source_lang, args.target_lang);

    let is_loaded = |code: &str| {
        loaded_languages
            .iter()
            .any(|l| l.code.eq_ignore_ascii_case(code))
    };

    if !is_loaded(&source_lang) || !is_loaded(&target_lang) {
        match managed_server.take() {
            Some(server) => {
                println!(
                    "\n\"{source_lang}\"/\"{target_lang}\" isn't loaded yet — downloading the \
                    missing language model(s) now (requires internet, this can take a while)..."
                );
                server.shutdown().await;

                let langs_to_load =
                    format!("{},{source_lang},{target_lang}", args.libretranslate_langs);
                managed_server = ensure_running(
                    &client,
                    &api_url,
                    DEFAULT_LOCAL_PORT,
                    args.libretranslate_path.as_deref(),
                    args.libretranslate_packages_dir.as_deref(),
                    &langs_to_load,
                    true,
                )
                .await?;
            }
            None => {
                eprintln!(
                    "Error: the translation server at {api_url} does not have \"{source_lang}\" \
                    and/or \"{target_lang}\" loaded, and sbtr isn't managing that server itself, \
                    so it can't download the missing model(s). Load them on that server yourself, \
                    or drop --libreTranslateApi so sbtr can manage a local server that downloads \
                    on demand."
                );
                std::process::exit(1);
            }
        }
    }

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
                    &source_lang,
                    &target_lang,
                )
                .await?;
                println!("Translation complete: wrote {output_path}");
            }
            None => {
                eprintln!("No subtitle was extracted for {video_path}.");
            }
        }
    }

    // Kept alive until here so a managed server survives for the whole
    // batch; dropping it now stops the process it spawned, if any.
    drop(managed_server);

    Ok(())
}
