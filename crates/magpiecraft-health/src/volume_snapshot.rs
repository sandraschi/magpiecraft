//! Persisted free-space samples per drive letter so the dashboard can show growth.

use crate::HealthError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

use crate::smart::VolumeInfo;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VolumeSnapshotFile {
    pub volumes: HashMap<String, VolumeSnapshotEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VolumeSnapshotEntry {
    pub free_bytes: u64,
    pub recorded_unix: u64,
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn load(path: &Path) -> VolumeSnapshotFile {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save(path: &Path, snap: &VolumeSnapshotFile) -> Result<(), HealthError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| HealthError::io(parent, e))?;
    }
    let text = serde_json::to_string_pretty(snap)
        .map_err(|e| HealthError::Manifest(format!("snapshot serialize: {e}")))?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).map_err(|e| HealthError::io(&tmp, e))?;
    std::fs::rename(&tmp, path).map_err(|e| HealthError::io(path, e))?;
    Ok(())
}

/// Human notes when free space dropped since the last saved snapshot.
pub fn growth_notes(volumes: &[VolumeInfo], prev: &VolumeSnapshotFile) -> Vec<String> {
    let now = unix_now();
    let mut out = Vec::new();
    for vol in volumes {
        let letter = vol.letter.trim().to_ascii_uppercase();
        if letter.is_empty() {
            continue;
        }
        let Some(free) = vol.free_bytes else { continue };
        let Some(old) = prev.volumes.get(&letter) else {
            continue;
        };
        if free >= old.free_bytes {
            continue;
        }
        let used = old.free_bytes.saturating_sub(free);
        if used < 500_000_000 {
            continue;
        }
        let days = now.saturating_sub(old.recorded_unix) / 86_400;
        let label = if vol.label.is_empty() {
            format!("{letter}:")
        } else {
            format!("{} ({letter}:)", vol.label)
        };
        let when = if days == 0 {
            "since the last drive check".to_string()
        } else if days == 1 {
            "since yesterday".to_string()
        } else {
            format!("over the last {days} days")
        };
        out.push(format!(
            "volume {label} used {:.1} GB {when} ({:.1} GB free now)",
            used as f64 / 1_000_000_000.0,
            free as f64 / 1_000_000_000.0
        ));
    }
    out.sort();
    out
}

pub fn refresh(snap: &mut VolumeSnapshotFile, volumes: &[VolumeInfo]) {
    let now = unix_now();
    for vol in volumes {
        let letter = vol.letter.trim().to_ascii_uppercase();
        if letter.is_empty() {
            continue;
        }
        let Some(free) = vol.free_bytes else { continue };
        snap.volumes.insert(
            letter,
            VolumeSnapshotEntry {
                free_bytes: free,
                recorded_unix: now,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn growth_notes_fire_when_free_space_shrinks() {
        let prev = VolumeSnapshotFile {
            volumes: HashMap::from([(
                "E".to_string(),
                VolumeSnapshotEntry {
                    free_bytes: 20_000_000_000,
                    recorded_unix: unix_now().saturating_sub(86_400),
                },
            )]),
        };
        let volumes = vec![VolumeInfo {
            letter: "E".to_string(),
            label: "Anime".to_string(),
            size_bytes: Some(5_000_000_000_000),
            free_bytes: Some(8_000_000_000),
            disk: Some("2".to_string()),
        }];
        let notes = growth_notes(&volumes, &prev);
        assert_eq!(notes.len(), 1);
        assert!(notes[0].contains("used"));
        assert!(notes[0].contains("Anime"));
    }
}
