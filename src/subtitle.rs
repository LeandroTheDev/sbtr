use serde::Deserialize;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

#[derive(Debug, Deserialize)]
struct MkvInfo {
    tracks: Vec<Track>,
}

#[derive(Debug, Deserialize)]
struct Track {
    id: u32,
    #[serde(rename = "type")]
    track_type: String,
    properties: TrackProperties,
}

#[derive(Debug, Deserialize)]
struct TrackProperties {
    language: Option<String>,
    codec_id: Option<String>,
}

pub struct ExtractedSubtitle {
    pub path: String,
    pub codec_id: String,
}

/// How to pick a subtitle track when a video has more than one. `Index` and
/// `Lang` let batch runs (multiple videos in one invocation) skip the
/// interactive prompt entirely.
pub enum SubtitleSelector<'a> {
    Index(usize),
    Lang(&'a str),
    Interactive,
}

pub fn select_and_extract_subtitle(
    mkvmerge_path: &Path,
    mkvextract_path: &Path,
    video_path: &str,
    selector: &SubtitleSelector,
) -> Option<ExtractedSubtitle> {
    let video_absolute = match fs::canonicalize(video_path) {
        Ok(path) => path,
        Err(_) => {
            let attempted = Path::new(video_path)
                .canonicalize()
                .unwrap_or_else(|_| Path::new(video_path).to_path_buf());

            eprintln!("Error: Video file not found.");
            eprintln!("Attempted path: {}", attempted.display());
            return None;
        }
    };

    println!("Video absolute path: {}", video_absolute.display());
    println!("Using mkvmerge at: {}", mkvmerge_path.display());

    println!(
        "Executing command: \"{}\" -J \"{}\"",
        mkvmerge_path.display(),
        video_absolute.display()
    );

    let output = match Command::new(mkvmerge_path)
        .arg("-J")
        .arg(&video_absolute)
        .output()
    {
        Ok(o) => o,
        Err(e) => {
            eprintln!("Error: Failed to execute mkvmerge.");
            eprintln!("Reason: {}", e);
            return None;
        }
    };

    if !output.status.success() {
        eprintln!("mkvmerge returned error.");
        eprintln!("Exit status: {}", output.status);
        eprintln!("STDERR:\n{}", String::from_utf8_lossy(&output.stderr));
        return None;
    }

    let parsed: MkvInfo = match serde_json::from_slice(&output.stdout) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Error: Failed to parse mkvmerge JSON output.");
            eprintln!("Reason: {}", e);
            return None;
        }
    };

    let subtitles: Vec<&Track> = parsed
        .tracks
        .iter()
        .filter(|t| t.track_type == "subtitles")
        .collect();

    if subtitles.is_empty() {
        println!("No subtitle tracks found.");
        return None;
    }

    println!("\nAvailable subtitle tracks:\n");

    for (index, track) in subtitles.iter().enumerate() {
        println!(
            "{}: Track ID {} | Language: {} | Codec: {}",
            index,
            track.id,
            track.properties.language.as_deref().unwrap_or("unknown"),
            track.properties.codec_id.as_deref().unwrap_or("unknown")
        );
    }

    let selected_track: &&Track = match selector {
        SubtitleSelector::Index(index) => match subtitles.get(*index) {
            Some(t) => t,
            None => {
                eprintln!(
                    "Error: --subtitleIndex {index} is out of range for \"{video_path}\" \
                    ({} subtitle track(s) found).",
                    subtitles.len()
                );
                return None;
            }
        },
        SubtitleSelector::Lang(lang) => {
            match subtitles.iter().find(|t| {
                t.properties
                    .language
                    .as_deref()
                    .is_some_and(|l| l.eq_ignore_ascii_case(lang))
            }) {
                Some(t) => t,
                None => {
                    eprintln!(
                        "Error: no subtitle track with language \"{lang}\" found in \"{video_path}\"."
                    );
                    return None;
                }
            }
        }
        SubtitleSelector::Interactive => {
            if subtitles.len() == 1 {
                &subtitles[0]
            } else {
            print!("\nSelect subtitle index to translate: ");
            io::stdout().flush().ok()?;

            let mut input = String::new();
            io::stdin().read_line(&mut input).ok()?;

            let selected_index: usize = match input.trim().parse() {
                Ok(i) => i,
                Err(_) => {
                    eprintln!("Invalid selection.");
                    return None;
                }
            };

            match subtitles.get(selected_index) {
                Some(t) => t,
                None => {
                    eprintln!("Selection out of range.");
                    return None;
                }
            }
            }
        }
    };

    let output_file = format!("subtitle_{}.srt", selected_track.id);
    let extract_arg = format!("{}:{}", selected_track.id, output_file);

    println!(
        "Executing command: \"{}\" tracks \"{}\" \"{}\"",
        mkvextract_path.display(),
        video_absolute.display(),
        extract_arg
    );

    let status = Command::new(mkvextract_path)
        .arg("tracks")
        .arg(&video_absolute)
        .arg(&extract_arg)
        .status()
        .ok()?;

    if !status.success() {
        eprintln!("Failed to extract subtitle.");
        eprintln!("Exit status: {}", status);
        return None;
    }

    println!("Subtitle extracted successfully: {}", output_file);

    Some(ExtractedSubtitle {
        path: output_file,
        codec_id: selected_track
            .properties
            .codec_id
            .clone()
            .unwrap_or_default(),
    })
}
