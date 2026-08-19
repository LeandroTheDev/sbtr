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

    let translated_texts =
        translate_texts(api_url, api_key, &parsed.texts, source_lang, target_lang).await?;

    std::fs::write(output_path, subtitle_format::render(&parsed, &translated_texts))?;

    Ok(())
}
