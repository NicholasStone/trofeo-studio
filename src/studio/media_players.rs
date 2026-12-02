//! Local player allowlist and sources actually observed in system media sessions.
use super::now_playing::Snapshot;
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    sync::{Arc, Mutex, OnceLock},
};

#[derive(Deserialize)]
struct Player {
    id: String,
    name: String,
    aliases: Vec<String>,
    prefixes: Vec<String>,
}
fn builtins() -> &'static [Player] {
    static PLAYERS: OnceLock<Vec<Player>> = OnceLock::new();
    PLAYERS.get_or_init(|| {
        serde_json::from_str(include_str!("../../studio-assets/media-players.json"))
            .expect("bundled media players")
    })
}
pub(super) fn identity(raw: &str) -> (String, String) {
    let id = raw.to_ascii_lowercase();
    if let Some(player) = builtins().iter().find(|p| {
        p.id == id
            || p.aliases.contains(&id)
            || p.prefixes.iter().any(|prefix| id.starts_with(prefix))
    }) {
        return (
            player.id.clone(),
            if player.id == "apple-music" {
                "Apple Music".into()
            } else {
                player.name.clone()
            },
        );
    }
    let name = if id.contains("chrome") {
        "Chrome"
    } else if id.contains("safari") {
        "Safari"
    } else if id.contains("firefox") {
        "Firefox"
    } else if id.contains("microsoftedge") || id == "msedge.exe" {
        "Microsoft Edge"
    } else {
        raw
    };
    (id, name.into())
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Players {
    pub allowed: BTreeSet<String>,
    history: BTreeMap<String, String>,
}
impl Default for Players {
    fn default() -> Self {
        Self {
            allowed: builtins().iter().map(|p| p.id.clone()).collect(),
            history: BTreeMap::new(),
        }
    }
}
impl Players {
    pub fn load(dir: &Path) -> Self {
        fs::read(dir.join("media-players.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok())
            .filter(|players| {
                players.allowed.iter().all(|id| {
                    builtins().iter().any(|p| p.id == *id) || players.history.contains_key(id)
                })
            })
            .unwrap_or_default()
    }
    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir)?;
        let temporary = dir.join(format!("media-players-{}.tmp", rand::random::<u64>()));
        fs::write(&temporary, serde_json::to_vec_pretty(self)?)?;
        fs::rename(temporary, dir.join("media-players.json"))?;
        Ok(())
    }
    pub fn update(&mut self, allowed: BTreeSet<String>, dir: &Path) -> Result<()> {
        ensure!(
            allowed
                .iter()
                .all(|id| builtins().iter().any(|p| p.id == *id) || self.history.contains_key(id)),
            "只能添加内置播放器或系统曾经播放过的来源"
        );
        let next = Self {
            allowed,
            history: self.history.clone(),
        };
        next.save(dir)?;
        *self = next;
        Ok(())
    }
    pub fn observe(&mut self, snapshot: &Snapshot, dir: &Path) {
        if !snapshot.player_id.is_empty()
            && !snapshot.title.is_empty()
            && matches!(snapshot.state.as_str(), "playing" | "paused")
            && self.history.get(&snapshot.player_id) != Some(&snapshot.player)
        {
            self.history
                .insert(snapshot.player_id.clone(), snapshot.player.clone());
            let _ = self.save(dir);
        }
    }
    pub fn filter(&self, snapshot: Snapshot) -> Snapshot {
        if matches!(snapshot.state.as_str(), "playing" | "paused")
            && !self.allowed.contains(&snapshot.player_id)
        {
            let mut filtered = Snapshot::idle();
            filtered.state = "filtered".into();
            filtered.message = "在播放器属性的允许名单中添加此来源".into();
            filtered
        } else {
            snapshot
        }
    }
    pub fn view(&self) -> Value {
        let mut sources: Vec<Value> = builtins().iter().map(|p| json!({"id":p.id,"name":p.name,"built_in":true,"seen":self.history.contains_key(&p.id),"allowed":self.allowed.contains(&p.id)})).collect();
        sources.extend(self.history.iter().filter(|(id,_)| !builtins().iter().any(|p| p.id == **id)).map(|(id,name)| json!({"id":id,"name":name,"built_in":false,"seen":true,"allowed":self.allowed.contains(id)})));
        json!({"allowed":self.allowed,"sources":sources})
    }
}
/// Called by native background adapters before exposing the latest media snapshot.
pub(super) fn publish(
    snapshot: Snapshot,
    state: &Arc<Mutex<Snapshot>>,
    players: &Arc<Mutex<Players>>,
    dir: &Path,
) {
    players.lock().unwrap().observe(&snapshot, dir);
    *state.lock().unwrap() = snapshot;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_players_use_stable_ids_and_do_not_admit_browsers_or_similar_names() {
        let players = Players::default();
        for raw in [
            "com.netease.163music",
            "com.apple.Music",
            "com.spotify.client",
            "SpotifyAB.SpotifyMusic_abcd!Spotify",
            "com.tencent.QQMusic",
            "org.videolan.vlc",
            "com.colliderli.iina",
            "mpv",
        ] {
            let snapshot = super::super::now_playing::from_system_payload(
                &json!({"bundleIdentifier":raw,"title":"Track","playing":true}),
            );
            assert!(players.allowed.contains(&snapshot.player_id), "{raw}");
            assert_eq!(players.filter(snapshot).title, "Track");
        }
        for raw in [
            "com.google.Chrome",
            "com.apple.Safari",
            "org.mozilla.firefox",
            "com.microsoft.edgemac",
            "com.example.spotify-browser",
        ] {
            let snapshot = super::super::now_playing::from_system_payload(
                &json!({"bundleIdentifier":raw,"title":"Video","artist":"Site","album":"Page","durationMicros":100000000,"elapsedTimeMicros":2000000,"playing":true}),
            );
            let filtered = players.filter(snapshot);
            assert_eq!(filtered.state, "filtered", "{raw}");
            assert!(
                filtered.title.is_empty()
                    && filtered.artist.is_empty()
                    && filtered.album.is_empty()
                    && filtered.cover.is_empty()
                    && filtered.player.is_empty()
            );
            assert!(filtered.position.is_none() && filtered.duration.is_none());
        }
        assert_eq!(
            players.filter(Snapshot::unavailable("error")).state,
            "unavailable"
        );
    }
    #[test]
    fn real_observation_is_saved_without_tracks_and_can_be_added_removed_and_reloaded() {
        let dir = std::env::temp_dir().join(format!("trofeo-players-{}", rand::random::<u64>()));
        let mut players = Players::default();
        let browser = super::super::now_playing::from_system_payload(
            &json!({"bundleIdentifier":"com.google.Chrome.helper","parentApplicationBundleIdentifier":"com.google.Chrome","title":"Private title","artist":"Private artist","album":"Private album","playing":false}),
        );
        assert_eq!(browser.player_id, "com.google.chrome");
        let snapshot = Arc::new(Mutex::new(Snapshot::idle()));
        let shared = Arc::new(Mutex::new(players.clone()));
        publish(browser.clone(), &snapshot, &shared, &dir);
        players = shared.lock().unwrap().clone();
        let history = players.view();
        let source = history["sources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == "com.google.chrome")
            .unwrap();
        assert_eq!(source["name"], "Chrome");
        assert_eq!(source["allowed"], false);
        assert_eq!(source["seen"], true);
        assert_eq!(snapshot.lock().unwrap().title, browser.title);
        let bytes = fs::read(dir.join("media-players.json")).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("Private"));
        players.observe(&browser, &dir);
        assert_eq!(fs::read(dir.join("media-players.json")).unwrap(), bytes);
        let mut allowed = players.allowed.clone();
        allowed.insert(browser.player_id.clone());
        players.update(allowed, &dir).unwrap();
        assert_eq!(
            Players::load(&dir).filter(browser.clone()).title,
            "Private title"
        );
        let before = fs::read(dir.join("media-players.json")).unwrap();
        assert!(players
            .update(BTreeSet::from(["never-seen".into()]), &dir)
            .is_err());
        assert_eq!(fs::read(dir.join("media-players.json")).unwrap(), before);
        players.update(BTreeSet::new(), &dir).unwrap();
        assert_eq!(Players::load(&dir).filter(browser).state, "filtered");
        assert_eq!(
            Players::load(&dir).view()["sources"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|p| p["id"] == "com.google.chrome")
                .count(),
            1
        );
        fs::remove_dir_all(&dir).unwrap();
    }
}
