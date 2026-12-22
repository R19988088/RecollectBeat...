//! `fumens/<song>/song.json` manifest (package format 1).
//!
//! The manifest is the metadata half of the community-style song package documented in
//! `docs/chart-format.md` §2.6:
//!
//! ```text
//! fumens/<song title>/
//! song.json
//! cover.png
//! audio.ogg
//! notes_basic.json
//! notes_medium.json
//! notes_hard.json
//! notes_special.json
//! notes_white_hard.json
//! ```
//!
//! This crate deliberately does not touch the file system: the game/import layer lists the
//! directory, reads `song.json`, calls [`SongManifest::from_json`], and then loads each declared
//! `notes_*.json` with [`Chart::from_json`](crate::Chart::from_json).

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

mod validate;

/// Package format version written by the viewer's exporter.
pub const PACKAGE_FORMAT: u32 = 1;

/// One difficulty slot. The serialized key is the arcade convention `b/m/h/s/w`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Difficulty {
    #[serde(rename = "b")]
    Basic,
    #[serde(rename = "m")]
    Medium,
    #[serde(rename = "h")]
    Hard,
    #[serde(rename = "s")]
    Special,
    #[serde(rename = "w")]
    WhiteHard,
}

impl Difficulty {
    pub const ALL: [Difficulty; 5] = [
        Difficulty::Basic,
        Difficulty::Medium,
        Difficulty::Hard,
        Difficulty::Special,
        Difficulty::WhiteHard,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Difficulty::Basic => "b",
            Difficulty::Medium => "m",
            Difficulty::Hard => "h",
            Difficulty::Special => "s",
            Difficulty::WhiteHard => "w",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Difficulty::Basic => "BASIC",
            Difficulty::Medium => "MEDIUM",
            Difficulty::Hard => "HARD",
            Difficulty::Special => "SPECIAL",
            Difficulty::WhiteHard => "WHITE HARD",
        }
    }

    /// The canonical chart filename inside the package.
    pub fn file_name(self) -> &'static str {
        match self {
            Difficulty::Basic => "notes_basic.json",
            Difficulty::Medium => "notes_medium.json",
            Difficulty::Hard => "notes_hard.json",
            Difficulty::Special => "notes_special.json",
            Difficulty::WhiteHard => "notes_white_hard.json",
        }
    }
}

/// Parsed `song.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SongManifest {
    pub format: u32,
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub artist: String,
    /// Package generation number (arcade taxonomy index, e.g. 6 = 悠久のリフレシア).
    /// Browsing/filtering no longer uses it — the unified `tags` list carries the
    /// generation name — but the client still reads it for the skill-record bucket.
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub levels: BTreeMap<Difficulty, Option<u8>>,
    /// Optional per-chart skill coefficient.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub skill_coefficients: BTreeMap<Difficulty, u16>,
    #[serde(default)]
    pub type4: BTreeMap<Difficulty, bool>,
    /// Difficulty -> chart filename. At least one entry is required.
    pub charts: BTreeMap<Difficulty, String>,
    #[serde(default)]
    pub cover: Option<String>,
    #[serde(default)]
    pub audio: Option<String>,
    /// Song BPM (the HARD chart's startbpm), fractional on the arcade. Files can be
    /// reread, so this is metadata for browsing, never gameplay input.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bpm: Option<f64>,
    /// Selection-screen audition start, in seconds into `audio` (the arcade plays a
    /// fixed-length 10 s cut from here; the exporter derives it by aligning the arcade's
    /// separate `_pre` clip against the main audio). `None` means no audition point is
    /// recorded and the client plays from the head of `audio`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview_start: Option<f64>,
    /// Unified browsing tags (generation names, genres, and free-form labels in one
    /// list, e.g. `悠久のリフレシア`, `动画`, `动画导入`). This replaces the retired
    /// `version_name`/`genre` fields: the client surfaces whatever tags the library
    /// actually contains — there is no fixed vocabulary.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Audio alignment: the audio position (ms into `audio`) that chart time 0 corresponds to.
    /// ReflecBeat `.rb` charts are authored on a timeline that starts 1500 ms into the audio
    /// (the original client starts the audio 1.5 s before chart time 0), so `.rb`-converted
    /// packages carry `1500` here. Absent or 0 means chart time 0 is the first audio sample.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_lead_ms: Option<i32>,
}

impl SongManifest {
    /// Parse and validate a `song.json` document.
    pub fn from_json(text: &str) -> Result<SongManifest, String> {
        let manifest: SongManifest =
            serde_json::from_str(text).map_err(|error| format!("invalid song.json: {error}"))?;
        let problems = manifest.validate();
        if problems.is_empty() {
            Ok(manifest)
        } else {
            Err(format!(
                "song.json validation failed:\n{}",
                problems.join("\n")
            ))
        }
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// Chart filename for a difficulty, if the package has it.
    pub fn chart_file(&self, difficulty: Difficulty) -> Option<&str> {
        self.charts.get(&difficulty).map(String::as_str)
    }
}

impl fmt::Display for Difficulty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
        "format": 1,
        "id": "1k01",
        "title": "カラフルミニッツ",
        "artist": "Qrispy Joybox feat.mao",
        "version": 1,
        "levels": {"b": 2, "m": 7, "h": 9, "w": 10},
        "type4": {"b": false, "m": false, "h": false, "w": true},
        "charts": {
            "b": "notes_basic.json",
            "m": "notes_medium.json",
            "h": "notes_hard.json",
            "w": "notes_white_hard.json"
        },
        "cover": "cover.png",
        "audio": "audio.ogg",
        "bpm": 148.28,
        "preview_start": 55.258,
        "tags": ["REFLEC BEAT", "原创", "动画导入"]
    }"#;

    #[test]
    fn parses_the_package_manifest() {
        let manifest = SongManifest::from_json(SAMPLE).unwrap();
        assert_eq!(manifest.format, PACKAGE_FORMAT);
        assert_eq!(
            manifest.chart_file(Difficulty::Hard),
            Some("notes_hard.json")
        );
        assert_eq!(manifest.charts.len(), 4);
        assert_eq!(manifest.levels[&Difficulty::WhiteHard], Some(10));
        assert!(manifest.type4[&Difficulty::WhiteHard]);
        assert_eq!(manifest.cover.as_deref(), Some("cover.png"));
        assert_eq!(manifest.audio.as_deref(), Some("audio.ogg"));
        assert_eq!(manifest.bpm, Some(148.28));
        assert_eq!(manifest.preview_start, Some(55.258));
        assert_eq!(manifest.tags, ["REFLEC BEAT", "原创", "动画导入"]);
        let serialized = manifest.to_json().unwrap();
        assert!(!serialized.contains("\"genre\""));
        assert!(!serialized.contains("\"version_name\""));
        assert_eq!(Difficulty::Special.file_name(), "notes_special.json");
    }

    #[test]
    fn rejects_traversal_and_wrong_file_names() {
        let mut manifest: SongManifest = serde_json::from_str(SAMPLE).unwrap();
        manifest
            .charts
            .insert(Difficulty::Hard, "../../notes_hard.json".to_owned());
        let problems = manifest.validate();
        assert!(problems
            .iter()
            .any(|problem| problem.contains("plain file name")));

        manifest
            .charts
            .insert(Difficulty::Hard, "hard.json".to_owned());
        let problems = manifest.validate();
        assert!(problems
            .iter()
            .any(|problem| problem.contains("must be notes_hard.json")));

        manifest.charts.remove(&Difficulty::Hard);
        let problems = manifest.validate();
        assert!(problems.iter().any(|problem| problem.contains("levels.h")));
        assert!(problems.iter().any(|problem| problem.contains("type4.h")));
    }

    #[test]
    fn rejects_empty_packages_and_unsafe_assets() {
        let mut manifest: SongManifest = serde_json::from_str(SAMPLE).unwrap();
        manifest.format = 2;
        manifest.charts.clear();
        manifest.levels.clear();
        manifest.type4.clear();
        manifest.cover = Some("../cover.png".to_owned());
        manifest.audio = Some("/tmp/audio.ogg".to_owned());
        manifest.bpm = Some(f64::NAN);
        manifest.preview_start = Some(-1.0);
        manifest.tags = vec!["".to_owned(), "x".to_owned(), "x".to_owned()];
        let problems = manifest.validate();
        assert!(problems
            .iter()
            .any(|problem| problem.contains("package format 2")));
        assert!(problems
            .iter()
            .any(|problem| problem.contains("at least one")));
        assert!(problems.iter().any(|problem| problem.contains("cover")));
        assert!(problems.iter().any(|problem| problem.contains("audio")));
        assert!(problems.iter().any(|problem| problem.contains("preview")));
        assert!(problems
            .iter()
            .any(|problem| problem.contains("tags must not contain empty")));
        assert!(problems
            .iter()
            .any(|problem| problem.contains("tags must not contain duplicates")));
        assert!(problems.iter().any(|problem| problem.contains("bpm")));
    }

    #[test]
    fn older_packages_without_preview_or_tags_still_parse() {
        let stripped = SAMPLE.replace(
            ",\n        \"preview_start\": 55.258,\n        \"tags\": [\"REFLEC BEAT\", \"原创\", \"动画导入\"]",
            "",
        );
        let manifest = SongManifest::from_json(&stripped).unwrap();
        assert_eq!(manifest.preview_start, None);
        assert!(manifest.tags.is_empty());
        let serialized = manifest.to_json().unwrap();
        assert!(!serialized.contains("\"preview_start\""));
        assert!(!serialized.contains("\"tags\""));
    }
}
