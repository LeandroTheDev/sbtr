use std::env;

pub struct CliArgs {
    pub video_path: String,
    pub mkvtoolnix_path: Option<String>,
    pub libretranslate_api: Option<String>,
    pub libretranslate_key: Option<String>, // NOVO
    pub libretranslate_path: Option<String>,
    pub libretranslate_langs: String,
}

pub fn parse_args() -> CliArgs {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        eprintln!(
            "Usage: program <video_path> \
            [--mkvtoolnixPath <path>] \
            [--libreTranslateApi <url>] \
            [--libreTranslateKey <key>] \
            [--libreTranslatePath <path to portable libretranslate>] \
            [--libreTranslateLangs <comma-separated language codes>]"
        );
        std::process::exit(1);
    }

    let video_path = args[1].clone();

    let mut mkvtoolnix_path = None;
    let mut libretranslate_api = None;
    let mut libretranslate_key = None;

    if let Some(index) = args.iter().position(|arg| arg == "--mkvtoolnixPath") {
        if let Some(path) = args.get(index + 1) {
            mkvtoolnix_path = Some(path.clone());
        }
    }

    if let Some(index) = args.iter().position(|arg| arg == "--libreTranslateApi") {
        if let Some(url) = args.get(index + 1) {
            libretranslate_api = Some(url.clone());
        }
    }

    if let Some(index) = args.iter().position(|arg| arg == "--libreTranslateKey") {
        if let Some(key) = args.get(index + 1) {
            libretranslate_key = Some(key.clone());
        }
    }

    let mut libretranslate_path = None;
    if let Some(index) = args.iter().position(|arg| arg == "--libreTranslatePath") {
        if let Some(path) = args.get(index + 1) {
            libretranslate_path = Some(path.clone());
        }
    }

    let mut libretranslate_langs = "en,pt".to_string();
    if let Some(index) = args.iter().position(|arg| arg == "--libreTranslateLangs") {
        if let Some(langs) = args.get(index + 1) {
            libretranslate_langs = langs.clone();
        }
    }

    if let Some(api) = &libretranslate_api {
        let normalized = api.trim_end_matches('/');

        if normalized == "https://libretranslate.com" && libretranslate_key.is_none() {
            eprintln!(
                "Error: --libreTranslateKey is required when using https://libretranslate.com/"
            );
            std::process::exit(1);
        }
    }

    CliArgs {
        video_path,
        mkvtoolnix_path,
        libretranslate_api,
        libretranslate_key,
        libretranslate_path,
        libretranslate_langs,
    }
}
