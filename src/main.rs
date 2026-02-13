mod cli;
mod mkvtoolnix;
mod subtitle;
mod translate;

use mkvtoolnix::{resolve_mkvextract_path, resolve_mkvmerge_path};
use subtitle::select_and_extract_subtitle;
use translate::translate_file;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: cli::CliArgs = cli::parse_args();

    let mkvextract: std::path::PathBuf =
        resolve_mkvextract_path(args.mkvtoolnix_path.as_deref()).expect("mkvextract not found");

    let mkvmerge: std::path::PathBuf =
        resolve_mkvmerge_path(args.mkvtoolnix_path.as_deref()).expect("mkvmerge not found");

    let video_path: String = args.video_path;

    let subtitle_path: Option<String> =
        select_and_extract_subtitle(&mkvmerge, &mkvextract, &video_path);

    let api_url = args
        .libretranslate_api
        .unwrap_or_else(|| "http://localhost:5000".to_string());

    match subtitle_path {
        Some(path) => {
            translate_file(
                &api_url,
                args.libretranslate_key.as_deref(),
                &path,
                "translated.srt",
                "en",
                "pt",
            )
            .await?;
        }
        None => {
            eprintln!("No subtitle was extracted.");
        }
    }

    Ok(())
}
