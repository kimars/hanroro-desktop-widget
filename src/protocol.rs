use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Session {
    pub source: String,
    pub name: String,
    pub playing: bool,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Media {
    pub sessions: Vec<Session>,
    pub source: String,
    pub source_name: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover: String,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    pub can_play: bool,
    pub can_next: bool,
    pub can_previous: bool,
    pub can_seek: bool,
    pub error: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum MediaCommand {
    Select { source: String },
    Toggle,
    Pause,
    Next,
    Previous,
    Seek { fraction: f64 },
    Stop,
}
pub fn select_source<'a>(
    sessions: &'a [Session],
    current: &str,
    pinned: &str,
    last: &str,
) -> Option<&'a str> {
    if !pinned.is_empty() {
        return sessions
            .iter()
            .find(|s| s.source == pinned)
            .map(|s| s.source.as_str());
    }
    sessions
        .iter()
        .find(|s| s.source == current && s.playing)
        .or_else(|| sessions.iter().find(|s| s.playing))
        .or_else(|| sessions.iter().find(|s| s.source == last))
        .or_else(|| sessions.iter().find(|s| s.source == current))
        .or_else(|| sessions.first())
        .map(|s| s.source.as_str())
}
pub fn provider(source: &str) -> String {
    let s = source.to_lowercase();
    for (key, name) in [
        ("applemusic", "Apple Music"),
        ("appleinc.applemusic", "Apple Music"),
        ("itunes", "Apple Music / iTunes"),
        ("spotify", "Spotify"),
        ("soundcloud", "SoundCloud"),
        ("msedge", "Microsoft Edge"),
        ("chrome", "Google Chrome"),
        ("firefox", "Firefox"),
    ] {
        if s.contains(key) {
            return name.into();
        }
    }
    source
        .split('!')
        .next()
        .unwrap_or(source)
        .trim_end_matches(".exe")
        .into()
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Telemetry {
    pub cpu: f32,
    pub ram: f32,
    pub ram_used: f64,
    pub ram_total: f64,
    pub gpu: Option<f32>,
    pub gpu_used: Option<f64>,
    pub gpu_total: Option<f64>,
    pub levels: Vec<f32>,
    pub error: String,
}
impl Default for Telemetry {
    fn default() -> Self {
        Self {
            cpu: 0.,
            ram: 0.,
            ram_used: 0.,
            ram_total: 0.,
            gpu: None,
            gpu_used: None,
            gpu_total: None,
            levels: vec![0.; 32],
            error: String::new(),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn apple_identifiers() {
        for s in [
            "AppleInc.AppleMusicWin_nzyj5cx40ttqa!App",
            "AppleMusic.exe",
            "iTunes.exe",
        ] {
            assert!(provider(s).starts_with("Apple Music"));
        }
        assert_eq!(provider("Spotify.exe"), "Spotify");
    }
    #[test]
    fn pinned_apple_does_not_control_spotify() {
        let rows = vec![
            Session {
                source: "Spotify.exe".into(),
                playing: true,
                ..Default::default()
            },
            Session {
                source: "AppleMusic.exe".into(),
                playing: false,
                ..Default::default()
            },
        ];
        assert_eq!(
            select_source(&rows, "Spotify.exe", "AppleMusic.exe", "Spotify.exe"),
            Some("AppleMusic.exe")
        );
        assert_eq!(
            select_source(&rows[..1], "Spotify.exe", "AppleMusic.exe", "Spotify.exe"),
            None
        );
    }
    #[test]
    fn source_selection_roundtrip() {
        let x = MediaCommand::Select {
            source: "AppleInc.AppleMusicWin_nzyj5cx40ttqa!App".into(),
        };
        let v = serde_json::to_string(&x).unwrap();
        assert!(
            matches!(serde_json::from_str::<MediaCommand>(&v).unwrap(),MediaCommand::Select{source} if source.contains("AppleMusic"))
        );
    }
}
