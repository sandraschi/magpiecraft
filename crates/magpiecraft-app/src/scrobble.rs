//! Optional Last.fm scrobbling for in-app audio playback.
//!
//! API key and shared secret come from `LASTFM_API_KEY` and `LASTFM_API_SECRET`
//! (or `LASTFM_SHARED_SECRET`). The session key and username live in settings.

use magpiecraft_core::{Catalog, ItemView};
use std::collections::BTreeMap;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const ENDPOINT: &str = "https://ws.audioscrobbler.com/2.0/";

pub fn api_credentials() -> Option<(String, String)> {
    let key = std::env::var("LASTFM_API_KEY").ok()?;
    let secret = std::env::var("LASTFM_API_SECRET")
        .or_else(|_| std::env::var("LASTFM_SHARED_SECRET"))
        .ok()?;
    let key = key.trim();
    let secret = secret.trim();
    if key.is_empty() || secret.is_empty() {
        return None;
    }
    Some((key.to_string(), secret.to_string()))
}

#[derive(Clone, Debug)]
pub struct TrackMeta {
    pub artist: String,
    pub track: String,
    pub album: Option<String>,
}

pub fn meta_from_item(item: &ItemView, catalog: &Catalog) -> TrackMeta {
    let mut artist = None::<String>;
    let mut track = None::<String>;
    let mut album = None::<String>;
    for (k, v) in catalog.item_external_metadata(&item.key) {
        let key = k.to_ascii_lowercase();
        let val = v.trim();
        if val.is_empty() {
            continue;
        }
        match key.as_str() {
            "artist" | "album artist" | "albumartist" => artist = Some(val.to_string()),
            "track" | "title" | "name" => track = Some(val.to_string()),
            "album" => album = Some(val.to_string()),
            _ => {}
        }
    }
    if track.is_none() {
        if let Some((a, t)) = item.title.split_once(" - ") {
            if artist.is_none() {
                artist = Some(a.trim().to_string());
            }
            track = Some(t.trim().to_string());
        } else {
            track = Some(item.title.clone());
        }
    }
    TrackMeta {
        artist: artist.unwrap_or_else(|| "Unknown Artist".to_string()),
        track: track.unwrap_or_else(|| item.title.clone()),
        album,
    }
}

#[derive(Clone)]
pub struct ActiveScrobble {
    pub meta: TrackMeta,
    pub started_unix: i64,
    pub now_playing_sent: bool,
    pub scrobbled: bool,
}

impl ActiveScrobble {
    pub fn new(meta: TrackMeta) -> Self {
        Self {
            meta,
            started_unix: unix_now(),
            now_playing_sent: false,
            scrobbled: false,
        }
    }
}

pub fn unix_now() -> i64 {
    i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
            .as_secs(),
    )
    .unwrap_or(0)
}

/// Last.fm: half the track or 4 minutes (whichever is sooner); at least 30 seconds played.
pub fn should_scrobble(elapsed: Duration, total: Option<Duration>) -> bool {
    let e = elapsed.as_secs();
    if e < 30 {
        return false;
    }
    match total {
        Some(t) if t > Duration::ZERO => {
            let half = t.as_secs() / 2;
            e >= half.min(240)
        }
        Some(_) | None => e >= 240,
    }
}

pub fn spawn_now_playing(user: &str, session_key: &str, meta: &TrackMeta) {
    let Some((api_key, secret)) = api_credentials() else {
        return;
    };
    let user = user.to_string();
    let session_key = session_key.to_string();
    let meta = meta.clone();
    thread::spawn(move || {
        let mut params = BTreeMap::new();
        params.insert("method", "track.updateNowPlaying".to_string());
        params.insert("api_key", api_key.clone());
        params.insert("sk", session_key);
        params.insert("artist", meta.artist);
        params.insert("track", meta.track);
        if let Some(album) = meta.album {
            params.insert("album", album);
        }
        params.insert("user", user);
        let _ = post_signed(&secret, params);
    });
}

pub fn spawn_scrobble(user: &str, session_key: &str, meta: &TrackMeta, timestamp: i64) {
    let Some((api_key, secret)) = api_credentials() else {
        return;
    };
    let user = user.to_string();
    let session_key = session_key.to_string();
    let meta = meta.clone();
    thread::spawn(move || {
        let mut params = BTreeMap::new();
        params.insert("method", "track.scrobble".to_string());
        params.insert("api_key", api_key);
        params.insert("sk", session_key);
        params.insert("artist[0]", meta.artist);
        params.insert("track[0]", meta.track);
        if let Some(album) = meta.album {
            params.insert("album[0]", album);
        }
        params.insert("timestamp[0]", timestamp.to_string());
        params.insert("user", user);
        let _ = post_signed(&secret, params);
    });
}

fn post_signed(secret: &str, mut params: BTreeMap<&str, String>) -> Result<(), String> {
    let sig = sign(&params, secret);
    params.insert("api_sig", sig);
    params.insert("format", "json".to_string());
    let pairs: Vec<(String, String)> = params
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
    let form: Vec<(&str, &str)> = pairs
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    ureq::post(ENDPOINT)
        .send_form(&form)
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn sign(params: &BTreeMap<&str, String>, secret: &str) -> String {
    let mut keys: Vec<&str> = params.keys().copied().collect();
    keys.sort_unstable();
    let mut s = String::new();
    for k in keys {
        if k == "format" || k == "api_sig" {
            continue;
        }
        s.push_str(k);
        s.push_str(&params[k]);
    }
    s.push_str(secret);
    format!("{:x}", md5::compute(s.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::{should_scrobble, unix_now};
    use std::time::Duration;

    #[test]
    fn scrobble_threshold_follows_lastfm_rules() {
        assert!(!should_scrobble(
            Duration::from_secs(20),
            Some(Duration::from_secs(200))
        ));
        assert!(should_scrobble(
            Duration::from_secs(120),
            Some(Duration::from_secs(200))
        ));
        assert!(should_scrobble(Duration::from_secs(240), None));
        assert!(unix_now() > 0);
    }
}
