//! Apple/AMLL TTML to the component's existing line-level timeline.
use super::*;

fn time(value: &str) -> Option<f64> {
    let value = value.trim();
    let seconds = if let Some(ms) = value.strip_suffix("ms") {
        ms.parse::<f64>().ok()? / 1000.
    } else if let Some(seconds) = value.strip_suffix('s') {
        seconds.parse().ok()?
    } else {
        let parts = value.split(':').collect::<Vec<_>>();
        match parts.as_slice() {
            [seconds] => seconds.parse().ok()?,
            [minutes, seconds] => {
                minutes.parse::<f64>().ok()? * 60. + seconds.parse::<f64>().ok()?
            }
            [hours, minutes, seconds] => {
                hours.parse::<f64>().ok()? * 3600.
                    + minutes.parse::<f64>().ok()? * 60.
                    + seconds.parse::<f64>().ok()?
            }
            _ => return None,
        }
    };
    (seconds.is_finite() && (0. ..=90000.).contains(&seconds)).then_some(seconds)
}

pub(super) fn parse(xml: &str, source: Source) -> Result<Sheet> {
    ensure!(xml.len() <= 2_097_152, "TTML 内容过大");
    let doc = roxmltree::Document::parse(xml)?;
    let mut lines = Vec::new();
    // Apple puts translated text in the head, referring to itunes:key on body lines.
    let translations = doc
        .descendants()
        .filter(|node| {
            node.has_tag_name("text")
                && node.ancestors().any(|parent| {
                    parent.has_tag_name("translations") || parent.has_tag_name("translation")
                })
        })
        .filter_map(|node| {
            Some((
                node.attribute("for")?,
                node.descendants()
                    .filter(|n| n.is_text())
                    .filter_map(|n| n.text())
                    .collect::<String>(),
            ))
        })
        .collect::<BTreeMap<_, _>>();
    for p in doc
        .descendants()
        .filter(|node| {
            node.has_tag_name("p") && node.ancestors().any(|parent| parent.has_tag_name("body"))
        })
        .take(2000)
    {
        let begin = p.attribute("begin").and_then(time).or_else(|| {
            p.descendants()
                .find_map(|node| node.attribute("begin").and_then(time))
        });
        let mut main = String::new();
        let mut translated = String::new();
        for node in p.descendants() {
            if !(node.is_text() || node.has_tag_name("br")) {
                continue;
            }
            let role = node.ancestors().take_while(|n| *n != p).find_map(|n| {
                n.attributes()
                    .find(|a| a.name() == "role")
                    .map(|a| a.value())
            });
            let text = if node.has_tag_name("br") {
                " "
            } else {
                node.text().unwrap_or("")
            };
            match role {
                Some("x-roman" | "x-bg") => {}
                Some("x-translation") => translated.push_str(text),
                _ => main.push_str(text),
            }
        }
        let main = main.split_whitespace().collect::<Vec<_>>().join(" ");
        if main.is_empty() {
            continue;
        }
        if translated.trim().is_empty() {
            if let Some(text) = p
                .attributes()
                .find(|a| a.name() == "key")
                .and_then(|key| translations.get(key.value()))
            {
                translated = text.clone();
            }
        }
        let translated = translated.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut text = main
            .chars()
            .filter(|c| !c.is_control())
            .take(512)
            .collect::<String>();
        if !translated.is_empty() && translated != main {
            text.push('\n');
            text.extend(translated.chars().filter(|c| !c.is_control()).take(512));
        }
        lines.push(Line { time: begin, text });
    }
    ensure!(!lines.is_empty(), "TTML 没有歌词行");
    let synced = lines.iter().all(|line| line.time.is_some());
    if synced {
        lines.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap());
    } else {
        for line in &mut lines {
            line.time = None;
        }
    }
    Ok(Sheet {
        source,
        kind: if synced { Kind::Synced } else { Kind::Plain },
        lines,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_words_translations_entities_and_time_formats() {
        let sheet = parse(r#"<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttm="http://www.w3.org/ns/ttml#metadata" xmlns:i="urn:apple"><head><translations><text for="L1">第一句译文</text></translations></head><body><div>
        <p begin="00:01.250" i:key="L1"><span begin="1250ms">Hello</span> <span>world &amp; friends</span></p>
        <p begin="2.5s"><span>第二句</span><span ttm:role="x-translation">Translation</span><span ttm:role="x-roman">romanized</span></p>
        <p begin="00:00:04.000">下一句<br/>继续</p></div></body></tt>"#, Source::AppleMusic).unwrap();
        assert_eq!(sheet.kind, Kind::Synced);
        assert_eq!(
            sheet.lines[0],
            Line {
                time: Some(1.25),
                text: "Hello world & friends\n第一句译文".into()
            }
        );
        assert_eq!(sheet.lines[1].text, "第二句\nTranslation");
        assert_eq!(sheet.lines[2].time, Some(4.));
        assert_eq!(sheet.lines[2].text, "下一句 继续");
        assert!(parse("<tt><body>", Source::Amll).is_err());
        assert!(time("NaNs").is_none());
        assert!(time("-1s").is_none());
    }
    #[test]
    fn untimed_lines_remain_plain() {
        let sheet = parse(
            "<tt><body><p>原创示例</p><p begin='1s'>第二句</p></body></tt>",
            Source::Amll,
        )
        .unwrap();
        assert_eq!(sheet.kind, Kind::Plain);
        assert!(sheet.lines.iter().all(|line| line.time.is_none()));
    }
}
