/// Splits a subtitle file into its non-translatable structure (indices,
/// timestamps, ASS field metadata) and the translatable dialogue text, so
/// only the latter is ever sent to the translation API. Sending the whole
/// file as free-form text — as sbtr originally did — lets the translation
/// model reflow/mangle timestamps and ASS field separators, corrupting the
/// file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubtitleFormat {
    Srt,
    Ass,
}

impl SubtitleFormat {
    pub fn from_codec_id(codec_id: &str) -> Self {
        if codec_id.eq_ignore_ascii_case("S_TEXT/ASS") || codec_id.eq_ignore_ascii_case("S_TEXT/SSA")
        {
            SubtitleFormat::Ass
        } else {
            SubtitleFormat::Srt
        }
    }
}

pub struct ParsedSubtitle {
    format: SubtitleFormat,
    // SRT: one "index\ntiming" header per cue, parallel to `texts`.
    srt_headers: Vec<String>,
    // ASS: every line of the file verbatim; dialogue lines record their
    // index into this vector plus everything on the line before the Text
    // field, so it can be reattached after translation.
    ass_lines: Vec<String>,
    ass_dialogue: Vec<(usize, String)>,
    pub texts: Vec<String>,
    /// Start timestamp per entry in `texts`, parallel to it — lets callers
    /// report translation progress against the point in the subtitle
    /// they're at, since a batch translation call gives no progress of its
    /// own.
    pub times: Vec<String>,
}

pub fn parse(content: &str, format: SubtitleFormat) -> ParsedSubtitle {
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    match format {
        SubtitleFormat::Srt => parse_srt(content),
        SubtitleFormat::Ass => parse_ass(content),
    }
}

pub fn render(parsed: &ParsedSubtitle, translated: &[String]) -> String {
    match parsed.format {
        SubtitleFormat::Srt => render_srt(parsed, translated),
        SubtitleFormat::Ass => render_ass(parsed, translated),
    }
}

fn parse_srt(content: &str) -> ParsedSubtitle {
    let normalized = content.replace("\r\n", "\n");
    let mut headers = Vec::new();
    let mut texts = Vec::new();
    let mut times = Vec::new();

    for block in normalized.split("\n\n") {
        let block = block.trim();
        if block.is_empty() {
            continue;
        }

        let mut lines = block.lines();
        let (Some(index), Some(timing)) = (lines.next(), lines.next()) else {
            continue;
        };

        headers.push(format!("{index}\n{timing}"));
        times.push(timing.split("-->").next().unwrap_or(timing).trim().to_string());
        texts.push(lines.collect::<Vec<_>>().join(" "));
    }

    ParsedSubtitle {
        format: SubtitleFormat::Srt,
        srt_headers: headers,
        ass_lines: Vec::new(),
        ass_dialogue: Vec::new(),
        texts,
        times,
    }
}

fn render_srt(parsed: &ParsedSubtitle, translated: &[String]) -> String {
    let mut out = String::new();
    for (i, header) in parsed.srt_headers.iter().enumerate() {
        if i > 0 {
            out.push_str("\r\n\r\n");
        }
        out.push_str(header);
        out.push_str("\r\n");
        out.push_str(translated.get(i).map(String::as_str).unwrap_or(""));
    }
    out.push_str("\r\n");
    out
}

// Standard [Events] field order when a file has no (or a malformed) Format
// line to derive it from.
const DEFAULT_ASS_FIELD_COUNT: usize = 10;

fn parse_ass(content: &str) -> ParsedSubtitle {
    let lines: Vec<String> = content.lines().map(str::to_string).collect();
    let mut dialogue = Vec::new();
    let mut texts = Vec::new();
    let mut times = Vec::new();
    let mut in_events = false;
    let mut field_count = DEFAULT_ASS_FIELD_COUNT;
    // Layer=0, Start=1 in the standard field order; overridden below if a
    // Format line names "Start" at a different position.
    let mut start_field_index = 1;

    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim();

        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_events = trimmed.eq_ignore_ascii_case("[events]");
            continue;
        }

        if !in_events {
            continue;
        }

        if let Some(rest) = strip_prefix_ci(trimmed, "format:") {
            // Text is always the last field regardless of custom ordering,
            // since it's the only one allowed to contain commas — so the
            // count is all we need, not the position of "Text" by name.
            let fields: Vec<&str> = rest.split(',').map(str::trim).collect();
            field_count = fields.len().max(1);
            start_field_index = fields
                .iter()
                .position(|f| f.eq_ignore_ascii_case("start"))
                .unwrap_or(1);
            continue;
        }

        if let Some(rest) = strip_prefix_ci(trimmed, "dialogue:") {
            let parts: Vec<&str> = rest.splitn(field_count, ',').collect();
            if parts.len() == field_count {
                let text = parts[field_count - 1];
                let mut prefix = trimmed[..trimmed.len() - rest.len()].to_string();
                prefix.push_str(&parts[..field_count - 1].join(","));
                if field_count > 1 {
                    prefix.push(',');
                }
                dialogue.push((i, prefix));
                texts.push(text.to_string());
                times.push(parts.get(start_field_index).copied().unwrap_or("?").to_string());
            }
        }
    }

    ParsedSubtitle {
        format: SubtitleFormat::Ass,
        srt_headers: Vec::new(),
        ass_lines: lines,
        ass_dialogue: dialogue,
        texts,
        times,
    }
}

fn render_ass(parsed: &ParsedSubtitle, translated: &[String]) -> String {
    let mut lines = parsed.ass_lines.clone();
    for (i, (line_index, prefix)) in parsed.ass_dialogue.iter().enumerate() {
        let text = translated.get(i).map(String::as_str).unwrap_or("");
        lines[*line_index] = format!("{prefix}{text}");
    }
    lines.join("\n")
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    if s.len() >= prefix.len() && s[..prefix.len()].eq_ignore_ascii_case(prefix) {
        Some(s[prefix.len()..].trim_start())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srt_round_trip_keeps_timestamps_intact() {
        let content = "1\r\n00:00:01,000 --> 00:00:03,000\r\nHello there.\r\n\r\n2\r\n00:00:04,000 --> 00:00:06,000\r\nSecond line.\r\n";
        let parsed = parse(content, SubtitleFormat::Srt);
        assert_eq!(parsed.texts, vec!["Hello there.", "Second line."]);

        let rendered = render(&parsed, &["Olá.".to_string(), "Segunda linha.".to_string()]);
        assert!(rendered.contains("00:00:01,000 --> 00:00:03,000"));
        assert!(rendered.contains("Olá."));
        assert!(rendered.contains("00:00:04,000 --> 00:00:06,000"));
        assert!(rendered.contains("Segunda linha."));
    }

    #[test]
    fn ass_dialogue_extracts_only_text_field() {
        let content = "[Script Info]\n\
             ScriptType: v4.00+\n\n\
             [Events]\n\
             Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n\
             Dialogue: 0,0:02:05.11,0:02:07.11,Default,Officer,0,0,0,,This is DST Team Four!\n";

        let parsed = parse(content, SubtitleFormat::Ass);
        assert_eq!(parsed.texts, vec!["This is DST Team Four!"]);

        let rendered = render(&parsed, &["Esta é a equipa DST quatro!".to_string()]);
        assert!(rendered.contains(
            "Dialogue: 0,0:02:05.11,0:02:07.11,Default,Officer,0,0,0,,Esta é a equipa DST quatro!"
        ));
        assert!(rendered.contains("ScriptType: v4.00+"));
    }

    #[test]
    fn ass_text_field_may_contain_commas() {
        let content = "[Events]\n\
             Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n\
             Dialogue: 0,0:00:00.00,0:00:01.00,Default,,0,0,0,,Wait, no, stop!\n";

        let parsed = parse(content, SubtitleFormat::Ass);
        assert_eq!(parsed.texts, vec!["Wait, no, stop!"]);
    }
}
