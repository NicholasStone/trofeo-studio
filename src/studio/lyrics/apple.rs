//! Read Music's existing CFNetwork cache, without opening Music or using credentials.
use super::*;

#[derive(Deserialize)]
struct Response {
    data: Vec<Song>,
}
#[derive(Deserialize)]
struct Song {
    attributes: Attributes,
    relationships: Option<Relationships>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Attributes {
    name: String,
    artist_name: String,
    duration_in_millis: Option<f64>,
}
#[derive(Deserialize)]
struct Relationships {
    #[serde(rename = "syllable-lyrics")]
    lyrics: Option<Lyrics>,
}
#[derive(Deserialize)]
struct Lyrics {
    data: Vec<Lyric>,
}
#[derive(Deserialize)]
struct Lyric {
    attributes: LyricAttributes,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LyricAttributes {
    ttml_localizations: Localizations,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Localizations {
    Text(String),
    Map(BTreeMap<String, String>),
}

fn from_response(bytes: &[u8], track: &Track) -> Option<Sheet> {
    let response: Response = serde_json::from_slice(bytes).ok()?;
    for song in response.data {
        if !track.matches(
            &song.attributes.name,
            &song.attributes.artist_name,
            song.attributes.duration_in_millis.map(|ms| ms / 1000.),
        ) {
            continue;
        }
        let Some(lyrics) = song.relationships.and_then(|r| r.lyrics) else {
            continue;
        };
        for lyric in lyrics.data {
            let values = match lyric.attributes.ttml_localizations {
                Localizations::Text(text) if text.trim_start().starts_with('<') => {
                    BTreeMap::from([(String::new(), text)])
                }
                Localizations::Text(text) => serde_json::from_str(&text).ok()?,
                Localizations::Map(values) => values,
            };
            // Original text first; a separately cached Chinese localization can add a translation.
            let mut sheets = values
                .into_iter()
                .filter(|(locale, _)| !locale.contains("Latn"))
                .filter_map(|(locale, xml)| {
                    ttml::parse(&xml, Source::AppleMusic)
                        .ok()
                        .map(|sheet| (locale, sheet))
                })
                .collect::<Vec<_>>();
            sheets.sort_by_key(|(locale, _)| locale.starts_with("zh"));
            if sheets.is_empty() {
                continue;
            }
            let (_, mut sheet) = sheets.remove(0);
            if let Some((_, translation)) =
                sheets.iter().find(|(locale, _)| locale.starts_with("zh"))
            {
                for line in &mut sheet.lines {
                    if line.text.contains('\n') {
                        continue;
                    }
                    if let Some(translated) = translation.lines.iter().find(|t| {
                        line.time
                            .zip(t.time)
                            .is_some_and(|(a, b)| (a - b).abs() <= 0.1)
                    }) {
                        if translated.text != line.text {
                            line.text.push('\n');
                            line.text.extend(translated.text.chars().take(512));
                        }
                    }
                }
            }
            return Some(sheet);
        }
    }
    None
}

#[cfg(target_os = "macos")]
pub(super) fn lookup(track: &Track) -> Option<Sheet> {
    let root = PathBuf::from(std::env::var_os("HOME")?).join("Library/Caches/com.apple.Music");
    from_cache(&root, track)
}
#[cfg(not(target_os = "macos"))]
pub(super) fn lookup(_: &Track) -> Option<Sheet> {
    None
}

#[cfg(any(target_os = "macos", test))]
fn from_cache(root: &Path, track: &Track) -> Option<Sheet> {
    let data = root.join("fsCachedData");
    let mut files = Vec::new();
    let valid_name =
        |name: &str| name.len() == 36 && name.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-');
    if root.join("Cache.db").is_file() {
        // hex avoids sqlite's ambiguous BLOB/filename output. No journal or DB writes.
        let query = "SELECT d.isDataOnFS,hex(d.receiver_data) FROM cfurl_cache_response r JOIN cfurl_cache_receiver_data d USING(entry_ID) WHERE r.request_key LIKE '%syllable-lyrics%' AND length(d.receiver_data)<=2097152 ORDER BY r.time_stamp DESC LIMIT 160";
        if let Ok(mut child) = Command::new("/usr/bin/sqlite3")
            .args(["-readonly", "-separator", "\t"])
            .arg(root.join("Cache.db"))
            .arg(query)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            let mut bytes = Vec::new();
            let read = child
                .stdout
                .take()
                .unwrap()
                .take(8_388_609)
                .read_to_end(&mut bytes);
            if read.is_err() || bytes.len() > 8_388_608 {
                let _ = child.kill();
            }
            let good = child.wait().is_ok_and(|status| status.success());
            if good && read.is_ok() && bytes.len() <= 8_388_608 {
                for row in String::from_utf8_lossy(&bytes).lines() {
                    let Some((on_disk, hex)) = row.split_once('\t') else {
                        continue;
                    };
                    let Some(payload) = hex
                        .as_bytes()
                        .chunks(2)
                        .map(|pair| {
                            std::str::from_utf8(pair)
                                .ok()
                                .and_then(|v| u8::from_str_radix(v, 16).ok())
                        })
                        .collect::<Option<Vec<_>>>()
                    else {
                        continue;
                    };
                    if on_disk == "0" {
                        if let Some(sheet) = from_response(&payload, track) {
                            return Some(sheet);
                        }
                    } else if on_disk == "1" {
                        if let Ok(name) = String::from_utf8(payload) {
                            if valid_name(&name) {
                                files.push(data.join(name));
                            }
                        }
                    }
                }
            }
        }
    }
    // Music can leave valid recent responses out of its index after an update.
    if let Ok(entries) = fs::read_dir(&data) {
        let mut recent = entries
            .flatten()
            .filter(|entry| entry.file_name().to_str().is_some_and(valid_name))
            .collect::<Vec<_>>();
        recent.sort_by_key(|entry| {
            std::cmp::Reverse(entry.metadata().and_then(|m| m.modified()).ok())
        });
        for entry in recent.into_iter().take(160) {
            if !files.contains(&entry.path()) {
                files.push(entry.path());
            }
        }
    }
    for file in files {
        if !fs::metadata(&file)
            .ok()
            .is_some_and(|m| m.is_file() && m.len() <= 2_097_152)
        {
            continue;
        }
        if let Some(sheet) = fs::read(file)
            .ok()
            .and_then(|bytes| from_response(&bytes, track))
        {
            return Some(sheet);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "read-only probe of Music's actual cache, no network or USB access"]
    fn real_music_cache_format() {
        let root =
            PathBuf::from(std::env::var_os("HOME").unwrap()).join("Library/Caches/com.apple.Music");
        for entry in fs::read_dir(root.join("fsCachedData")).unwrap().flatten() {
            if !entry
                .metadata()
                .is_ok_and(|m| m.is_file() && m.len() <= 2_097_152)
            {
                continue;
            }
            let Some(response) = fs::read(entry.path())
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Response>(&bytes).ok())
            else {
                continue;
            };
            for song in response.data {
                if !song
                    .relationships
                    .as_ref()
                    .and_then(|r| r.lyrics.as_ref())
                    .is_some_and(|l| !l.data.is_empty())
                {
                    continue;
                }
                let track = Track {
                    title: song.attributes.name,
                    artist: song.attributes.artist_name,
                    album: String::new(),
                    duration: song
                        .attributes
                        .duration_in_millis
                        .map(|ms| (ms / 1000.).round() as u32),
                };
                if let Some(sheet) = from_cache(&root, &track) {
                    assert_eq!(sheet.source, Source::AppleMusic);
                    assert_eq!(sheet.kind, Kind::Synced);
                    println!(
                        "Actual Music cache: {} timed lines; metadata and lyric text omitted",
                        sheet.lines.len()
                    );
                    return;
                }
            }
        }
        panic!("No readable matched timed lyrics in the actual Music cache");
    }
    #[test]
    fn unindexed_cache_is_read_only_matched_and_translated() {
        let dir = std::env::temp_dir().join(format!("trofeo-apple-{}", rand::random::<u64>()));
        fs::create_dir_all(dir.join("fsCachedData")).unwrap();
        let track = Track {
            title: "示例曲".into(),
            artist: "示例歌手".into(),
            album: String::new(),
            duration: Some(60),
        };
        let response = json!({"data":[{"attributes":{"name":"示例曲","artistName":"示例歌手","durationInMillis":60000},"relationships":{"syllable-lyrics":{"data":[{"attributes":{"ttmlLocalizations":{"en":"<tt><body><p begin='1s'>Original example</p></body></tt>","zh-Hans":"<tt><body><p begin='1s'>原创译文</p></body></tt>"}}}]}}}]});
        let file = dir.join("fsCachedData/00000000-0000-0000-0000-000000000001");
        let bytes = serde_json::to_vec(&response).unwrap();
        fs::write(&file, &bytes).unwrap();
        let sheet = from_cache(&dir, &track).unwrap();
        assert_eq!(sheet.source, Source::AppleMusic);
        assert_eq!(sheet.lines[0].text, "Original example\n原创译文");
        assert_eq!(fs::read(&file).unwrap(), bytes);
        #[cfg(target_os = "macos")]
        {
            // Force the indexed inline-BLOB path; no filesystem fallback remains.
            fs::remove_file(&file).unwrap();
            let hex = bytes
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>();
            let sql = format!("CREATE TABLE cfurl_cache_response(entry_ID INTEGER,request_key TEXT,time_stamp INTEGER); CREATE TABLE cfurl_cache_receiver_data(entry_ID INTEGER,isDataOnFS INTEGER,receiver_data BLOB); INSERT INTO cfurl_cache_response VALUES(1,'syllable-lyrics',1); INSERT INTO cfurl_cache_receiver_data VALUES(1,0,X'{hex}');");
            let db = dir.join("Cache.db");
            assert!(Command::new("/usr/bin/sqlite3")
                .arg(&db)
                .arg(sql)
                .status()
                .unwrap()
                .success());
            let before = fs::read(&db).unwrap();
            assert_eq!(from_cache(&dir, &track).unwrap().lines, sheet.lines);
            assert_eq!(fs::read(&db).unwrap(), before);
            assert!(!dir.join("Cache.db-journal").exists());
        }
        let wrong = Track {
            duration: Some(25),
            ..track
        };
        assert!(from_cache(&dir, &wrong).is_none());
        fs::remove_dir_all(dir).unwrap();
    }
}
