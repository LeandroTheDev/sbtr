use serde::{Deserialize, Serialize};

#[derive(Serialize)]
struct TranslateRequest<'a> {
    q: &'a str,
    source: &'a str,
    target: &'a str,
    format: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    api_key: Option<&'a str>,
}

#[derive(Deserialize)]
struct TranslateResponse {
    #[serde(rename = "translatedText")]
    translated_text: String,
}

pub async fn translate_file(
    api_url: &str,
    api_key: Option<&str>,
    input_path: &str,
    output_path: &str,
    source_lang: &str,
    target_lang: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let content = std::fs::read_to_string(input_path)?;

    let client = reqwest::Client::new();

    let request = TranslateRequest {
        q: &content,
        source: source_lang,
        target: target_lang,
        format: "text",
        api_key,
    };

    let endpoint = format!("{}/translate", api_url.trim_end_matches('/'));

    let response = client
        .post(endpoint)
        .json(&request)
        .send()
        .await?
        .json::<TranslateResponse>()
        .await?;

    std::fs::write(output_path, response.translated_text)?;

    Ok(())
}
