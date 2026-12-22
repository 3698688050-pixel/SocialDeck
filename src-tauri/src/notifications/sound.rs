//! Tiered notification sound settings and safe audio import validation.
//!
//! Priority order: per-source > per-workspace > global default.
//! Audio file names and notification titles are never logged.

use crate::storage;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

pub const MAX_AUDIO_BYTES: u64 = 5 * 1024 * 1024; // 5 MiB

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SoundRule {
    pub sound_id: Option<String>,
    pub volume: u8,
    pub muted: bool,
}

impl Default for SoundRule {
    fn default() -> Self {
        Self {
            sound_id: None,
            volume: 80,
            muted: false,
        }
    }
}

impl SoundRule {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.volume > 100 {
            return Err("invalid_volume");
        }
        if let Some(id) = &self.sound_id {
            if !valid_sound_id(id) {
                return Err("invalid_sound_id");
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SoundSettings {
    pub global: SoundRule,
    pub workspace: HashMap<String, SoundRule>,
    pub sources: HashMap<String, SoundRule>,
}

impl SoundSettings {
    pub fn validate(&self) -> Result<(), &'static str> {
        self.global.validate()?;
        for rule in self.workspace.values() {
            rule.validate()?;
        }
        for (source, rule) in &self.sources {
            if !matches!(
                source.as_str(),
                "mail" | "application" | "whatsapp" | "x" | "instagram" | "telegram"
            ) {
                return Err("invalid_sound_source");
            }
            rule.validate()?;
        }
        Ok(())
    }

    /// Resolves effective sound rule: source > workspace > global.
    pub fn resolve(&self, workspace_id: &str, source: &str) -> SoundRule {
        let mut effective = self.global.clone();
        if let Some(ws_rule) = self.workspace.get(workspace_id) {
            if ws_rule.sound_id.is_some() {
                effective.sound_id = ws_rule.sound_id.clone();
            }
            effective.volume = ws_rule.volume;
            effective.muted = ws_rule.muted;
        }
        if let Some(src_rule) = self.sources.get(source) {
            if src_rule.sound_id.is_some() {
                effective.sound_id = src_rule.sound_id.clone();
            }
            effective.volume = src_rule.volume;
            effective.muted = src_rule.muted;
        }
        effective
    }
}

/// Only allow simple opaque ASCII identifiers (no path separators or traversal).
pub fn valid_sound_id(id: &str) -> bool {
    id == "system"
        || (!id.is_empty()
            && id.len() <= 80
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            && !id.contains(".."))
}

/// Checks file extension, byte size limit, and magic header bytes (WAV or MP3).
pub fn validate_audio_bytes(file_name: &str, bytes: &[u8]) -> Result<&'static str, &'static str> {
    if file_name.is_empty() || file_name.contains(['/', '\\', '\0']) || file_name.contains("..") {
        return Err("invalid_audio_path");
    }
    let size = bytes.len() as u64;
    if size == 0 || size > MAX_AUDIO_BYTES {
        return Err("invalid_audio_size");
    }
    let lower = file_name.to_ascii_lowercase();
    if lower.ends_with(".wav") {
        // Require canonical RIFF/WAVE header (>=44 bytes) with a fmt chunk.
        let is_wav = bytes.len() >= 44
            && &bytes[0..4] == b"RIFF"
            && &bytes[8..12] == b"WAVE"
            && bytes[12..].windows(4).any(|w| w == b"fmt ");
        return if is_wav {
            Ok("wav")
        } else {
            Err("invalid_audio_format")
        };
    }
    if lower.ends_with(".mp3") {
        // ID3v2 header (10 bytes, synchsafe size bytes) or valid MPEG audio frame header
        // rejecting reserved version (01), reserved layer (00), invalid bitrate (1111) and sample rate (11).
        let is_id3 = bytes.len() >= 10
            && &bytes[0..3] == b"ID3"
            && bytes[3] < 0xFF
            && bytes[4] < 0xFF
            && (bytes[6] & 0x80) == 0
            && (bytes[7] & 0x80) == 0
            && (bytes[8] & 0x80) == 0
            && (bytes[9] & 0x80) == 0;
        let is_mpeg_frame = bytes.len() >= 4
            && bytes[0] == 0xFF
            && (bytes[1] & 0xE0) == 0xE0
            && (bytes[1] & 0x18) != 0x08
            && (bytes[1] & 0x06) != 0x00
            && (bytes[2] & 0xF0) != 0xF0
            && (bytes[2] & 0x0C) != 0x0C;
        return if is_id3 || is_mpeg_frame {
            Ok("mp3")
        } else {
            Err("invalid_audio_format")
        };
    }
    Err("unsupported_audio_extension")
}

/// Safely imports a validated audio clip into `<root>/sounds/<uuid>.<ext>`.
/// Verifies `<root>/sounds` against reparse points/junctions and creates a brand new file.
pub fn import_audio(
    root: &Path,
    file_name: &str,
    bytes: &[u8],
) -> Result<(String, PathBuf), &'static str> {
    if !root.is_absolute() {
        return Err("invalid_audio_path");
    }
    let ext = validate_audio_bytes(file_name, bytes)?;
    let sounds_dir = storage::verified_dir(root, &["sounds"]).map_err(|_| "invalid_audio_path")?;
    let sound_id = format!("{}.{ext}", uuid::Uuid::new_v4());
    let dest = sounds_dir.path.join(&sound_id);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&dest)
        .map_err(|_| "audio_io_failed")?;
    file.write_all(bytes).map_err(|_| "audio_io_failed")?;
    file.sync_all().map_err(|_| "audio_io_failed")?;
    Ok((sound_id, dest))
}

/// Reads a previously imported audio clip by validated opaque sound_id.
pub fn read_audio(root: &Path, sound_id: &str) -> Result<(&'static str, Vec<u8>), &'static str> {
    if sound_id == "system" || !valid_sound_id(sound_id) {
        return Err("invalid_sound_id");
    }
    let mime = if sound_id.ends_with(".wav") {
        "audio/wav"
    } else if sound_id.ends_with(".mp3") {
        "audio/mpeg"
    } else {
        return Err("unsupported_audio_extension");
    };
    let sounds_dir = storage::verified_dir(root, &["sounds"]).map_err(|_| "invalid_audio_path")?;
    let path = sounds_dir.path.join(sound_id);
    storage::check_regular_file(&path).map_err(|_| "invalid_audio_path")?;
    let meta = fs::symlink_metadata(&path).map_err(|_| "audio_io_failed")?;
    if meta.len() == 0 || meta.len() > MAX_AUDIO_BYTES {
        return Err("invalid_audio_size");
    }
    let bytes = fs::read(&path).map_err(|_| "audio_io_failed")?;
    validate_audio_bytes(sound_id, &bytes)?;
    Ok((mime, bytes))
}

pub fn load_settings(db: &Connection) -> Result<SoundSettings, ()> {
    let row: Option<String> = db
        .query_row("SELECT settings FROM sound_settings WHERE id=1", [], |r| {
            r.get(0)
        })
        .optional()
        .map_err(|_| ())?;
    let Some(raw) = row else {
        return Ok(SoundSettings::default());
    };
    let parsed: SoundSettings = serde_json::from_str(&raw).map_err(|_| ())?;
    parsed.validate().map_err(|_| ())?;
    Ok(parsed)
}

pub fn save_settings(db: &Connection, settings: &SoundSettings) -> Result<(), &'static str> {
    settings.validate()?;
    let raw = serde_json::to_string(settings).map_err(|_| "audio_io_failed")?;
    db.execute(
        "INSERT INTO sound_settings(id,settings) VALUES(1,?) ON CONFLICT(id) DO UPDATE SET settings=excluded.settings",
        params![raw],
    )
    .map_err(|_| "audio_io_failed")?;
    Ok(())
}

pub fn record_imported(
    db: &Connection,
    sound_id: &str,
    ext: &str,
    created_at_ms: i64,
) -> Result<(), &'static str> {
    if !valid_sound_id(sound_id) || !matches!(ext, "wav" | "mp3") {
        return Err("invalid_sound_id");
    }
    db.execute(
        "INSERT OR REPLACE INTO imported_sounds(sound_id,ext,created_at_ms) VALUES(?,?,?)",
        params![sound_id, ext, created_at_ms],
    )
    .map_err(|_| "audio_io_failed")?;
    Ok(())
}

pub fn list_imported(db: &Connection) -> Result<Vec<String>, ()> {
    let mut stmt = db
        .prepare("SELECT sound_id FROM imported_sounds ORDER BY created_at_ms ASC")
        .map_err(|_| ())?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|_| ())?;
    let mut list = Vec::new();
    for row in rows {
        let id = row.map_err(|_| ())?;
        if valid_sound_id(&id) {
            list.push(id);
        }
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_wav() -> Vec<u8> {
        let mut wav = vec![0u8; 44];
        wav[0..4].copy_from_slice(b"RIFF");
        wav[4..8].copy_from_slice(&36u32.to_le_bytes());
        wav[8..12].copy_from_slice(b"WAVE");
        wav[12..16].copy_from_slice(b"fmt ");
        wav
    }

    #[test]
    fn resolves_source_over_workspace_over_global() {
        let mut settings = SoundSettings {
            global: SoundRule {
                sound_id: Some("system".into()),
                volume: 60,
                muted: false,
            },
            ..Default::default()
        };
        settings.workspace.insert(
            "default".into(),
            SoundRule {
                sound_id: Some("ws-chime.wav".into()),
                volume: 75,
                muted: false,
            },
        );
        settings.sources.insert(
            "mail".into(),
            SoundRule {
                sound_id: None,
                volume: 90,
                muted: true,
            },
        );
        assert!(settings.validate().is_ok());

        let other_ws = settings.resolve("other", "x");
        assert_eq!(other_ws.sound_id.as_deref(), Some("system"));
        assert_eq!(other_ws.volume, 60);
        assert!(!other_ws.muted);

        let ws_only = settings.resolve("default", "x");
        assert_eq!(ws_only.sound_id.as_deref(), Some("ws-chime.wav"));
        assert_eq!(ws_only.volume, 75);
        assert!(!ws_only.muted);

        let src = settings.resolve("default", "mail");
        assert_eq!(src.sound_id.as_deref(), Some("ws-chime.wav"));
        assert_eq!(src.volume, 90);
        assert!(src.muted);
    }

    #[test]
    fn rejects_invalid_audio_paths_sizes_and_headers() {
        let wav = valid_wav();
        let mp3 = b"ID3\x04\x00\x00\x00\x00\x00\x00";
        let mpeg_ok = b"\xFF\xFB\x90\x00";
        let mpeg_bad_layer = b"\xFF\xF1\x90\x00"; // reserved layer 00
        assert_eq!(validate_audio_bytes("alert.wav", &wav), Ok("wav"));
        assert_eq!(validate_audio_bytes("ping.mp3", mp3), Ok("mp3"));
        assert_eq!(validate_audio_bytes("frame.mp3", mpeg_ok), Ok("mp3"));
        assert!(validate_audio_bytes("badframe.mp3", mpeg_bad_layer).is_err());
        assert!(validate_audio_bytes("short.wav", b"RIFF\x24\x00\x00\x00WAVEfmt ").is_err());
        assert!(validate_audio_bytes("../alert.wav", &wav).is_err());
        assert!(validate_audio_bytes("sub/alert.wav", &wav).is_err());
        assert!(validate_audio_bytes("bad.exe", &wav).is_err());
        assert!(validate_audio_bytes("fake.wav", b"not-a-wav-file").is_err());
        assert!(validate_audio_bytes("empty.wav", b"").is_err());
        assert!(!valid_sound_id("../evil.wav"));
        assert!(valid_sound_id("system"));
    }

    #[test]
    fn imports_audio_under_isolated_sounds_directory() {
        let root = std::env::temp_dir().join(format!("SocialDeck-sound-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let wav = valid_wav();
        let (id, path) = import_audio(&root, "short.wav", &wav).unwrap();
        assert!(path.starts_with(root.join("sounds")));
        assert!(id.ends_with(".wav"));
        assert_eq!(fs::read(&path).unwrap(), wav);
        let (mime, read_back) = read_audio(&root, &id).unwrap();
        assert_eq!(mime, "audio/wav");
        assert_eq!(read_back, wav);
        let _ = fs::remove_dir_all(&root);
    }
}
