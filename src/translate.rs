use serde::{Deserialize, Serialize};

use crate::subtitle_format::{self, SubtitleFormat};

#[derive(Serialize)]
struct TranslateRequest<'a> {
    q: &'a [String],
    source: &'a str,
    target: &'a str,
    format: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    api_key: Option<&'a str>,
}

#[derive(Deserialize)]
struct TranslateResponse {
    #[serde(rename = "translatedText")]
    translated_text: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct LanguageInfo {
    pub code: String,
    pub name: String,
}

/// Queries the translation server for the languages it currently has loaded
/// (via `--libreTranslateLangs`/`--load-only`), used to drive the
/// interactive source/target language prompt when neither is given on the
/// command line.
pub async fn fetch_languages(
    client: &reqwest::Client,
    api_url: &str,
) -> Result<Vec<LanguageInfo>, Box<dyn std::error::Error>> {
    let endpoint = format!("{}/languages", api_url.trim_end_matches('/'));
    let response = client.get(endpoint).send().await?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!("Translation server returned {status}: {body}").into());
    }

    Ok(response.json::<Vec<LanguageInfo>>().await?)
}

// A single request translating the whole file gives no visibility into how
// far along it is until it's done. Translating one line per request lets
// sbtr report progress (line count + the subtitle timestamp reached) as
// each one finishes — the per-request overhead is negligible next to the
// time the model itself takes to translate a line.
const CHUNK_SIZE: usize = 1;

async fn translate_texts(
    api_url: &str,
    api_key: Option<&str>,
    texts: &[String],
    source_lang: &str,
    target_lang: &str,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    if texts.is_empty() {
        return Ok(Vec::new());
    }

    let client = reqwest::Client::new();
    let request = TranslateRequest {
        q: texts,
        source: source_lang,
        target: target_lang,
        format: "text",
        api_key,
    };

    let endpoint = format!("{}/translate", api_url.trim_end_matches('/'));
    let response = client.post(endpoint).json(&request).send().await?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!("Translation server returned {status}: {body}").into());
    }

    Ok(response.json::<TranslateResponse>().await?.translated_text)
}

/// Translates a subtitle file's dialogue text while leaving everything else
/// (indices, timestamps, ASS style/field metadata) untouched. `codec_id` is
/// the MKV track codec (e.g. "S_TEXT/UTF8", "S_TEXT/ASS") used to pick the
/// right parser — the file's `.srt` extension doesn't reflect its actual
/// format, since mkvextract preserves the native subtitle format regardless
/// of the output filename given to it.
pub async fn translate_file(
    api_url: &str,
    api_key: Option<&str>,
    input_path: &str,
    output_path: &str,
    codec_id: &str,
    source_lang: &str,
    target_lang: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let content = std::fs::read_to_string(input_path)?;
    let format = SubtitleFormat::from_codec_id(codec_id);
    let parsed = subtitle_format::parse(&content, format);

    let total = parsed.texts.len();
    let mut translated_texts = Vec::with_capacity(total);

    for chunk in parsed.texts.chunks(CHUNK_SIZE) {
        let mut chunk_translated =
            translate_texts(api_url, api_key, chunk, source_lang, target_lang).await?;
        translated_texts.append(&mut chunk_translated);

        let done = translated_texts.len();
        let timestamp = parsed.times.get(done - 1).map(String::as_str).unwrap_or("?");
        println!("Translated {done}/{total} lines (at {timestamp})...");
    }

    std::fs::write(output_path, subtitle_format::render(&parsed, &translated_texts))?;

    Ok(())
}
