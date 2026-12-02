//! Anonymous lyric endpoints. Each service owns its own Retry-After deadline.
use super::*;
use base64::Engine;

pub(super) struct Client {
    qq: Instant,
    kugou: Instant,
    amll: Instant,
    lrclib: Instant,
}
impl Default for Client {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            qq: now,
            kugou: now,
            amll: now,
            lrclib: now,
        }
    }
}
impl Client {
    pub(super) fn lookup(&mut self, track: &Track) -> Result<Sheet> {
        first_available(
            [Source::Qq, Source::Kugou, Source::Lrclib]
                .into_iter()
                .map(|source| match source {
                    Source::Qq => self.qq(track),
                    Source::Kugou => self.kugou(track),
                    _ => super::lrclib(track, &mut self.lrclib),
                }),
        )
    }
    fn qq(&mut self, track: &Track) -> Result<Sheet> {
        let (status, bytes) = request(
            &format!(
                "https://c.y.qq.com/soso/fcgi-bin/client_search_cp?w={}&format=json&p=1&n=10",
                encode(&format!("{} {}", track.title, track.artist))
            ),
            "https://y.qq.com/",
            &mut self.qq,
        )?;
        ensure!(status == 200, "QQ 搜索不可用");
        let reply: QqSearch = serde_json::from_slice(&bytes)?;
        ensure!(reply.code == 0, "QQ 搜索不可用");
        let Some(song) = reply
            .data
            .context("QQ 搜索缺少数据")?
            .song
            .list
            .into_iter()
            .filter(|song| song.matches(track))
            .min_by_key(|song| {
                !track.album.trim().is_empty()
                    && normalized(&song.albumname) != normalized(&track.album)
            })
        else {
            return Ok(Sheet::empty(Kind::NotFound));
        };
        // Exact matched platform ID, never a fuzzy title lookup in the TTML database.
        if let Ok(Some(sheet)) = self.amll("qq-lyrics", &song.songmid) {
            return Ok(sheet);
        }
        let (status, bytes) = request(&format!(
            "https://c.y.qq.com/lyric/fcgi-bin/fcg_query_lyric_new.fcg?songmid={}&g_tk=5381&format=json&nobase64=1",
            encode(&song.songmid)), "https://y.qq.com/portal/player.html", &mut self.qq)?;
        ensure!(status == 200, "QQ 歌词不可用");
        let reply: QqLyrics = serde_json::from_slice(&bytes)?;
        ensure!(reply.code == 0, "QQ 歌词不可用");
        Ok(lrc(&reply.lyric, &reply.trans, Source::Qq))
    }
    fn kugou(&mut self, track: &Track) -> Result<Sheet> {
        let (status, bytes) = request(
            &format!(
                "https://lyrics.kugou.com/search?keyword={}&duration={}&client=pc&ver=1&man=yes",
                encode(&format!("{} {}", track.title, track.artist)),
                track.duration.unwrap_or(0) as u64 * 1000
            ),
            "https://www.kugou.com/",
            &mut self.kugou,
        )?;
        ensure!(status == 200, "酷狗搜索不可用");
        let reply: KugouSearch = serde_json::from_slice(&bytes)?;
        ensure!(reply.status == 200, "酷狗搜索不可用");
        let Some(song) = reply
            .candidates
            .into_iter()
            .find(|song| track.matches(&song.song, &song.singer, Some(song.duration / 1000.)))
        else {
            return Ok(Sheet::empty(Kind::NotFound));
        };
        let (status, bytes) = request(&format!(
            "https://lyrics.kugou.com/download?id={}&accesskey={}&fmt=lrc&charset=utf8&client=pc&ver=1",
            encode(&song.id), encode(&song.accesskey)), "https://www.kugou.com/", &mut self.kugou)?;
        ensure!(status == 200, "酷狗歌词不可用");
        let reply: KugouLyrics = serde_json::from_slice(&bytes)?;
        ensure!(reply.status == 200, "酷狗歌词不可用");
        let bytes = base64::engine::general_purpose::STANDARD.decode(reply.content)?;
        let text = String::from_utf8(bytes)?;
        Ok(lrc(&text, "", Source::Kugou))
    }
    fn amll(&mut self, folder: &str, id: &str) -> Result<Option<Sheet>> {
        ensure!(
            !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric()),
            "无效歌曲 ID"
        );
        let (status, bytes) = request(&format!(
            "https://raw.githubusercontent.com/amll-dev/amll-ttml-db/refs/heads/main/{folder}/{id}.ttml"),
            "https://github.com/amll-dev/amll-ttml-db", &mut self.amll)?;
        if status == 404 {
            return Ok(None);
        }
        ensure!(status == 200, "AMLL 歌词不可用");
        ttml::parse(std::str::from_utf8(&bytes)?, Source::Amll).map(Some)
    }
}

fn first_available(results: impl IntoIterator<Item = Result<Sheet>>) -> Result<Sheet> {
    let mut plain = None;
    let mut failed = false;
    for result in results {
        match result {
            Ok(sheet) if matches!(sheet.kind, Kind::Synced | Kind::Instrumental) => {
                return Ok(sheet)
            }
            Ok(sheet) if sheet.kind == Kind::Plain && plain.is_none() => plain = Some(sheet),
            Ok(_) => {}
            Err(_) => failed = true,
        }
    }
    if let Some(sheet) = plain {
        return Ok(sheet);
    }
    ensure!(!failed, "歌词源暂不可用");
    Ok(Sheet::empty(Kind::NotFound))
}
fn lrc(text: &str, translation: &str, source: Source) -> Sheet {
    if text.len() > 131072 || translation.len() > 131072 {
        return Sheet::empty(Kind::NotFound);
    }
    // Numeric/named XML entities occur in QQ's otherwise plain-text LRC fields.
    let decode = |text: &str| {
        let mut out = String::new();
        let mut rest = text;
        while let Some((before, after)) = rest.split_once('&') {
            out.push_str(before);
            let entity = after.split_once(';').filter(|(name, _)| name.len() <= 12);
            let decoded = entity.and_then(|(name, _)| match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => name
                    .strip_prefix("#x")
                    .and_then(|n| u32::from_str_radix(n, 16).ok())
                    .or_else(|| name.strip_prefix('#').and_then(|n| n.parse().ok()))
                    .and_then(char::from_u32),
            });
            if let Some(c) = decoded {
                out.push(c);
                rest = entity.unwrap().1;
            } else {
                out.push('&');
                rest = after;
            }
        }
        out.push_str(rest);
        out
    };
    let text = decode(text);
    let translation = decode(translation);
    let lines = parse_lrc(&format!("{text}\n{translation}"));
    if lines.iter().any(|line| !line.text.is_empty()) {
        Sheet {
            source,
            kind: Kind::Synced,
            lines,
        }
    } else {
        Sheet::empty(Kind::NotFound)
    }
}

#[derive(Deserialize)]
struct QqSearch {
    code: i32,
    data: Option<QqData>,
}
#[derive(Deserialize)]
struct QqData {
    song: QqSongs,
}
#[derive(Deserialize)]
struct QqSongs {
    list: Vec<QqSong>,
}
#[derive(Deserialize)]
struct QqSong {
    songmid: String,
    songname: String,
    albumname: String,
    interval: f64,
    singer: Vec<Singer>,
}
#[derive(Deserialize)]
struct Singer {
    name: String,
}
impl QqSong {
    fn matches(&self, track: &Track) -> bool {
        track.matches(
            &self.songname,
            &self
                .singer
                .iter()
                .map(|s| s.name.as_str())
                .collect::<Vec<_>>()
                .join("/"),
            Some(self.interval),
        )
    }
}
#[derive(Deserialize)]
struct QqLyrics {
    code: i32,
    #[serde(default)]
    lyric: String,
    #[serde(default)]
    trans: String,
}
#[derive(Deserialize)]
struct KugouSearch {
    status: i32,
    #[serde(default)]
    candidates: Vec<KugouSong>,
}
#[derive(Deserialize)]
struct KugouSong {
    id: String,
    accesskey: String,
    song: String,
    singer: String,
    duration: f64,
}
#[derive(Deserialize)]
struct KugouLyrics {
    status: i32,
    content: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fallback_continues_after_failure_and_prefers_timing_over_plain() {
        let plain = Sheet {
            source: Source::Lrclib,
            kind: Kind::Plain,
            lines: vec![Line {
                time: None,
                text: "示例".into(),
            }],
        };
        let synced = lrc(
            "[00:01]原创 &amp; 示例&#33;",
            "[00:01]Translation",
            Source::Qq,
        );
        let sheet = first_available([
            Err(anyhow::anyhow!("offline")),
            Ok(plain.clone()),
            Ok(synced),
        ])
        .unwrap();
        assert_eq!(sheet.source, Source::Qq);
        assert_eq!(sheet.lines[0].text, "原创 & 示例!\nTranslation");
        assert_eq!(first_available([Ok(plain)]).unwrap().kind, Kind::Plain);
        assert!(first_available([
            Err(anyhow::anyhow!("offline")),
            Ok(Sheet::empty(Kind::NotFound))
        ])
        .is_err());
    }
    #[test]
    fn platform_candidates_reject_clips_covers_and_wrong_versions() {
        let track = Track {
            title: "示例歌".into(),
            artist: "原唱 / 合唱".into(),
            album: "专辑".into(),
            duration: Some(200),
        };
        let mut song: QqSong = serde_json::from_value(json!({"songmid":"abc123","songname":"示例歌","albumname":"专辑","interval":200,"singer":[{"name":"原唱"}]})).unwrap();
        assert!(song.matches(&track));
        song.interval = 30.;
        assert!(!song.matches(&track));
        song.interval = 200.;
        song.singer[0].name = "翻唱".into();
        assert!(!song.matches(&track));
        song.singer[0].name = "原唱".into();
        song.songname = "示例歌 (Live)".into();
        assert!(!song.matches(&track));
        assert!(!track.matches("示例歌", "原唱", None));
    }
    #[test]
    #[ignore = "explicit network probe with public fixtures, no player or USB access"]
    fn public_endpoints() {
        let mut client = Client::default();
        let qq = Track {
            title: "晴天".into(),
            artist: "周杰伦".into(),
            album: String::new(),
            duration: None,
        };
        let sheet = client.qq(&qq).unwrap();
        assert_eq!(sheet.kind, Kind::Synced);
        assert!(matches!(sheet.source, Source::Qq | Source::Amll));
        let kg = Track {
            title: "海阔天空".into(),
            artist: "Beyond".into(),
            album: String::new(),
            duration: Some(205),
        };
        let sheet = client.kugou(&kg).unwrap();
        assert_eq!(sheet.kind, Kind::Synced);
        assert!(sheet.lines.len() > 20);
        let sheet = client.amll("qq-lyrics", "0000Dso20pNy35").unwrap().unwrap();
        assert_eq!(sheet.source, Source::Amll);
        assert_eq!(sheet.kind, Kind::Synced);
    }
}
