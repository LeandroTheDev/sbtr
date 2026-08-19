use std::env;

pub struct CliArgs {
    pub video_patterns: Vec<String>,
    pub mkvtoolnix_path: Option<String>,
    pub libretranslate_api: Option<String>,
    pub libretranslate_key: Option<String>, // NOVO
    pub libretranslate_path: Option<String>,
    pub libretranslate_packages_dir: Option<String>,
    pub libretranslate_langs: String,
    pub subtitle_index: Option<usize>,
    pub subtitle_lang: Option<String>,
    pub source_lang: Option<String>,
    pub target_lang: Option<String>,
}

const FLAGS_WITH_VALUE: &[&str] = &[
    "--mkvtoolnixPath",
    "--libreTranslateApi",
    "--libreTranslateKey",
    "--libreTranslatePath",
    "--libreTranslatePackagesDir",
    "--libreTranslateLangs",
    "--subtitleIndex",
    "--subtitleLang",
    "--sourceLang",
    "--targetLang",
];

pub fn parse_args() -> CliArgs {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        eprintln!(
            "Usage: program <video_path_or_pattern> [<video_path_or_pattern> ...] \
            [--mkvtoolnixPath <path>] \
            [--libreTranslateApi <url>] \
            [--libreTranslateKey <key>] \
            [--libreTranslatePath <path to portable libretranslate>] \
            [--libreTranslatePackagesDir <path to store downloaded language models>] \
            [--libreTranslateLangs <comma-separated language codes>] \
            [--subtitleIndex <0-based index>] \
            [--subtitleLang <language code, e.g. eng>] \
            [--sourceLang <language code, e.g. en>] \
            [--targetLang <language code, e.g. pt>]\n\
            \n\
            <video_path_or_pattern> also accepts glob patterns, e.g. *.mkv, video?.mkv, \
            [ab]*.mkv or **/*.mkv — this works even on Windows/cmd/PowerShell, where the \
            shell itself does not expand \"*\".\n\
            \n\
            By default, when a video has more than one subtitle track sbtr asks which one \
            to translate interactively. --subtitleIndex picks a fixed track position for \
            every video processed; --subtitleLang picks the first track matching that \
            language tag instead (useful when track order varies between files). If both \
            are given, --subtitleIndex takes precedence.\n\
            \n\
            --sourceLang/--targetLang pick the translation language pair. If either is \
            omitted, sbtr asks interactively which languages to use, listing what the \
            translation server has available."
        );
        std::process::exit(1);
    }

    let mut mkvtoolnix_path = None;
    let mut libretranslate_api = None;
    let mut libretranslate_key = None;
    let mut libretranslate_path = None;
    let mut libretranslate_packages_dir = None;
    let mut libretranslate_langs = "en,pt".to_string();
    let mut subtitle_index = None;
    let mut subtitle_lang = None;
    let mut source_lang = None;
    let mut target_lang = None;

    // Track which argument slots belong to a recognized flag (and its value)
    // so everything left over can be treated as a video path/pattern,
    // regardless of how the shell ordered or expanded them.
    let mut consumed = vec![false; args.len()];
    consumed[0] = true; // program name

    for flag in FLAGS_WITH_VALUE {
        if let Some(index) = args.iter().position(|arg| arg == flag) {
            consumed[index] = true;
            if let Some(value) = args.get(index + 1) {
                consumed[index + 1] = true;
                let value = value.clone();
                match *flag {
                    "--mkvtoolnixPath" => mkvtoolnix_path = Some(value),
                    "--libreTranslateApi" => libretranslate_api = Some(value),
                    "--libreTranslateKey" => libretranslate_key = Some(value),
                    "--libreTranslatePath" => libretranslate_path = Some(value),
                    "--libreTranslatePackagesDir" => libretranslate_packages_dir = Some(value),
                    "--libreTranslateLangs" => libretranslate_langs = value,
                    "--subtitleIndex" => match value.parse::<usize>() {
                        Ok(i) => subtitle_index = Some(i),
                        Err(_) => {
                            eprintln!("Error: --subtitleIndex expects a non-negative integer, got \"{value}\".");
                            std::process::exit(1);
                        }
                    },
                    "--subtitleLang" => subtitle_lang = Some(value),
                    "--sourceLang" => source_lang = Some(value),
                    "--targetLang" => target_lang = Some(value),
                    _ => unreachable!(),
                }
            }
        }
    }

    let video_patterns: Vec<String> = args
        .iter()
        .enumerate()
        .filter(|(index, _)| !consumed[*index])
        .map(|(_, arg)| arg.clone())
        .collect();

    if video_patterns.is_empty() {
        eprintln!("Error: no video path or pattern provided.");
        std::process::exit(1);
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
        video_patterns,
        mkvtoolnix_path,
        libretranslate_api,
        libretranslate_key,
        libretranslate_path,
        libretranslate_packages_dir,
        libretranslate_langs,
        subtitle_index,
        subtitle_lang,
        source_lang,
        target_lang,
    }
}
