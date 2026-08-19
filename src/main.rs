mod cli;
mod local_translate_server;
mod mkvtoolnix;
mod subtitle;
mod subtitle_format;
mod translate;

use local_translate_server::ensure_running;
use mkvtoolnix::{resolve_mkvextract_path, resolve_mkvmerge_path};
use subtitle::{select_and_extract_subtitle, ExtractedSubtitle};
use translate::translate_file;

const DEFAULT_LOCAL_PORT: u16 = 5000;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: cli::CliArgs = cli::parse_args();

    let mkvextract: std::path::PathBuf =
        resolve_mkvextract_path(args.mkvtoolnix_path.as_deref()).expect("mkvextract not found");

    let mkvmerge: std::path::PathBuf =
        resolve_mkvmerge_path(args.mkvtoolnix_path.as_deref()).expect("mkvmerge not found");

    let video_path: String = args.video_path;

    let subtitle: Option<ExtractedSubtitle> =
        select_and_extract_subtitle(&mkvmerge, &mkvextract, &video_path);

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

    match subtitle {
        Some(ExtractedSubtitle { path, codec_id }) => {
            println!("Translating {path} (this can take a while for long files)...");
            translate_file(
                &api_url,
                args.libretranslate_key.as_deref(),
                &path,
                "translated.srt",
                &codec_id,
                "en",
                "pt",
            )
            .await?;
            println!("Translation complete: wrote translated.srt");
        }
        None => {
            eprintln!("No subtitle was extracted.");
        }
    }

    Ok(())
}
