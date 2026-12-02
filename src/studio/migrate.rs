//! Upgrade editable legacy drafts; frozen playback bundles are never passed here.
use super::{
    model::{rewrite, Scene},
    project::Bundle,
};
use anyhow::Result;
fn stock_matches(source: &str, original: &str) -> bool {
    if source.trim() == original.trim() {
        return true;
    }
    // v0.2/v0.3 shipped the same stock scripts before default-binding metadata.
    let mut legacy = original.to_string();
    for key in [
        "system.cpu.usage_percent",
        "system.cpu.cores",
        "system.memory.percent",
        "system.memory.used_gb",
        "system.memory.total_gb",
        "clock.time",
        "clock.date",
        "clock.seconds",
        "agents.kimi.status",
        "agents.kimi.detail",
        "agents.kimi.stats",
    ] {
        legacy = legacy.replace(&format!("default_binding=\"{key}\","), "");
    }
    source.trim() == legacy.trim()
}
pub fn upgrade(bundle: &mut Bundle) -> Result<bool> {
    let mut changed = upgrade_grid(bundle)?;
    let fresh = Bundle::zen();
    let mut media_upgraded = false;
    let mut lyrics_upgraded = false;
    let mut agent_upgraded = changed
        && bundle
            .scripts
            .values()
            .any(|s| s.trim() == fresh.scripts["agent.lua"].trim());
    for source in bundle.scripts.values_mut() {
        for (file, old) in [
            ("clock.lua", include_str!("../../studio-templates/legacy-v0.10.10/components/clock.lua")),
            ("weather.lua", include_str!("../../studio-templates/legacy-v0.10.10/components/weather.lua")),
            ("lyrics.lua", include_str!("../../studio-templates/legacy-v0.10.10/components/lyrics.lua")),
            ("analog.lua", include_str!("../../studio-templates/legacy-v0.10.10/components/analog.lua")),
        ] {
            if source.trim() == old.trim() { *source = fresh.scripts[file].clone(); changed = true; }
        }

        for (file, old) in [
            (
                "now_playing.lua",
                include_str!("../../studio-templates/legacy-v0.10.8/components/now_playing.lua"),
            ),
            (
                "weather.lua",
                include_str!("../../studio-templates/legacy-v0.10.8/components/weather.lua"),
            ),
        ] {
            if source.trim() == old.trim() {
                *source = fresh.scripts[file].clone();
                changed = true;
            }
        }

        if source.trim()
            == include_str!("../../studio-templates/legacy-v0.10.2/components/agent.lua").trim()
        {
            *source = fresh.scripts["agent.lua"].clone();
            changed = true;
        }
        if source.trim()
            == include_str!("../../studio-templates/legacy-v0.10-lyrics/components/lyrics.lua")
                .trim()
        {
            *source = fresh.scripts["lyrics.lua"].clone();
            changed = true;
            lyrics_upgraded = true;
        }
        for (file, original) in [
            (
                "cpu.lua",
                include_str!("../../studio-templates/legacy-v0.10/components/cpu.lua"),
            ),
            (
                "agent.lua",
                include_str!("../../studio-templates/legacy-v0.10/components/agent.lua"),
            ),
            (
                "weather.lua",
                include_str!("../../studio-templates/legacy-v0.10/components/weather.lua"),
            ),
            (
                "spectrum.lua",
                include_str!("../../studio-templates/legacy-v0.10/components/spectrum.lua"),
            ),
            (
                "calendar.lua",
                include_str!("../../studio-templates/legacy-v0.10/components/calendar.lua"),
            ),
            (
                "clock.lua",
                include_str!("../../studio-templates/legacy-v0.10/components/clock.lua"),
            ),
            (
                "now_playing.lua",
                include_str!("../../studio-templates/legacy-v0.10/components/now_playing.lua"),
            ),
            (
                "memory.lua",
                include_str!("../../studio-templates/legacy-v0.10/components/memory.lua"),
            ),
            (
                "analog.lua",
                include_str!("../../studio-templates/legacy-v0.10/components/analog.lua"),
            ),
            (
                "agent.lua",
                include_str!(
                    "../../studio-templates/legacy-v0.10-readability/components/agent.lua"
                ),
            ),
            (
                "cpu.lua",
                include_str!("../../studio-templates/legacy-v0.10-readability/components/cpu.lua"),
            ),
            (
                "memory.lua",
                include_str!(
                    "../../studio-templates/legacy-v0.10-readability/components/memory.lua"
                ),
            ),
            (
                "spectrum.lua",
                include_str!(
                    "../../studio-templates/legacy-v0.10-readability/components/spectrum.lua"
                ),
            ),
            (
                "weather.lua",
                include_str!(
                    "../../studio-templates/legacy-v0.10-readability/components/weather.lua"
                ),
            ),
            (
                "now_playing.lua",
                include_str!(
                    "../../studio-templates/legacy-v0.10-readability/components/now_playing.lua"
                ),
            ),
        ] {
            if source.trim() == original.trim() {
                *source = fresh.scripts[file].clone();
                changed = true;
            }
        }

        if stock_matches(
            source,
            include_str!("../../studio-templates/legacy-v0.8/components/weather.lua"),
        ) {
            *source = fresh.scripts["weather.lua"].clone();
            changed = true;
        }
        if stock_matches(
            source,
            include_str!("../../studio-templates/legacy-v0.7.1/components/agent.lua"),
        ) {
            *source = fresh.scripts["agent.lua"].clone();
            agent_upgraded = true;
            changed = true;
        }
        for (file, original) in [
            (
                "cpu.lua",
                include_str!("../../studio-templates/legacy-v0.5.1/components/cpu.lua"),
            ),
            (
                "memory.lua",
                include_str!("../../studio-templates/legacy-v0.5.1/components/memory.lua"),
            ),
            (
                "clock.lua",
                include_str!("../../studio-templates/legacy-v0.5.1/components/clock.lua"),
            ),
        ] {
            if stock_matches(source, original) {
                *source = fresh.scripts[file].clone();
                changed = true;
            }
        }
        if [
            include_str!("../../studio-templates/legacy-v0.5/components/now_playing.lua"),
            include_str!("../../studio-templates/legacy-v0.5.1/components/now_playing.lua"),
        ]
        .iter()
        .any(|old| source.trim() == old.trim())
        {
            *source = fresh.scripts["now_playing.lua"].clone();
            changed = true;
            media_upgraded = true;
        }
    }
    if bundle.scripts.len() < 64 {
        if let Ok(metadata) = super::lua::descriptors(bundle) {
            for (id, builtin) in [
                ("media.now_playing", "now_playing.lua"),
                ("media.lyrics", "lyrics.lua"),
                ("weather.current", "weather.lua"),
                ("calendar.month", "calendar.lua"),
                ("clock.analog", "analog.lua"),
            ] {
                if !metadata.contains_key(id) && bundle.scripts.len() < 64 {
                    let mut file = builtin.to_string();
                    let mut suffix = 1;
                    while bundle.scripts.contains_key(&file) {
                        file = format!("trofeo-{}-{suffix}.lua", builtin.trim_end_matches(".lua"));
                        suffix += 1;
                    }
                    bundle.scripts.insert(file, fresh.scripts[builtin].clone());
                    changed = true;
                    media_upgraded |= id == "media.now_playing";
                }
            }
        }
    }
    if media_upgraded || agent_upgraded || lyrics_upgraded {
        if let Ok(mut doc) = bundle.source.parse::<toml_edit::DocumentMut>() {
            if let Some(components) = doc
                .get_mut("components")
                .and_then(toml_edit::Item::as_array_of_tables_mut)
            {
                for component in components.iter_mut() {
                    if lyrics_upgraded
                        && component.get("component").and_then(toml_edit::Item::as_str)
                            == Some("media.lyrics")
                    {
                        if let Some(props) = component
                            .get_mut("props")
                            .and_then(toml_edit::Item::as_table_like_mut)
                        {
                            for key in ["context_lines", "show_title", "show_source"] {
                                props.remove(key);
                            }
                        }
                        let background = component
                            .get("background")
                            .and_then(toml_edit::Item::as_str)
                            .filter(|color| super::model::color(color).is_ok())
                            .map(|color| format!("{}88", &color[..7]))
                            .unwrap_or_else(|| "#12121788".into());
                        component["background"] = toml_edit::value(background);
                    }
                    if agent_upgraded
                        && component.get("component").and_then(toml_edit::Item::as_str)
                            == Some("agent.card")
                    {
                        let status = component
                            .get("bindings")
                            .and_then(|b| b.get("status"))
                            .and_then(toml_edit::Item::as_str)
                            .unwrap_or("");
                        let provider = if matches!(status, "agents.kimi.status" | "@default") {
                            "Kimi"
                        } else if status == "processes.chatgpt.status" {
                            "自动"
                        } else {
                            "按数据绑定"
                        };
                        if let Some(props) = component
                            .entry("props")
                            .or_insert(toml_edit::Item::Table(toml_edit::Table::new()))
                            .as_table_mut()
                        {
                            props
                                .entry("provider")
                                .or_insert(toml_edit::value(provider));
                        }
                        if let Some(bindings) = component
                            .entry("bindings")
                            .or_insert(toml_edit::Item::Table(toml_edit::Table::new()))
                            .as_table_mut()
                        {
                            bindings
                                .entry("agents")
                                .or_insert(toml_edit::value("@default"));
                        }
                    }
                    if component.get("component").and_then(toml_edit::Item::as_str)
                        == Some("media.now_playing")
                    {
                        let bindings = component
                            .entry("bindings")
                            .or_insert(toml_edit::Item::Table(toml_edit::Table::new()));
                        if let Some(table) = bindings.as_table_mut() {
                            table.entry("cover").or_insert(toml_edit::value("@default"));
                        }
                    }
                }
            }
            bundle.source = doc.to_string();
        }
    }
    Ok(changed)
}
fn upgrade_grid(bundle: &mut Bundle) -> Result<bool> {
    let doc: toml::Value = match toml::from_str(&bundle.source) {
        Ok(v) => v,
        Err(_) => return Ok(false),
    };
    if doc.get("canvas").and_then(|c| c.get("grid")).is_some() {
        return Ok(false);
    }
    let mut scene = match Scene::parse(&bundle.source) {
        Ok(s) => s,
        Err(_) => return Ok(false),
    };
    scene.canvas.grid.enabled = true;
    scene.snap_to_grid();
    bundle.source = rewrite(&bundle.source, &scene)?;
    let fresh = Bundle::zen();
    for (file, original) in [
        (
            "cpu.lua",
            include_str!("../../studio-templates/legacy-v0.1/components/cpu.lua"),
        ),
        (
            "memory.lua",
            include_str!("../../studio-templates/legacy-v0.1/components/memory.lua"),
        ),
        (
            "clock.lua",
            include_str!("../../studio-templates/legacy-v0.1/components/clock.lua"),
        ),
        (
            "agent.lua",
            include_str!("../../studio-templates/legacy-v0.1/components/agent.lua"),
        ),
        (
            "spectrum.lua",
            include_str!("../../studio-templates/legacy-v0.1/components/spectrum.lua"),
        ),
        (
            "text.lua",
            include_str!("../../studio-templates/legacy-v0.1/components/text.lua"),
        ),
        (
            "image.lua",
            include_str!("../../studio-templates/legacy-v0.1/components/image.lua"),
        ),
    ] {
        if bundle.scripts.get(file).map(|s| s.trim()) == Some(original.trim()) {
            bundle
                .scripts
                .insert(file.into(), fresh.scripts[file].clone());
        }
    }
    Ok(true)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn media_weather_v0_10_8_upgrade_only_stock_scripts_and_preserve_layout() {
        let mut bundle = Bundle::zen();
        let source = bundle.source.clone();
        bundle.scripts.insert(
            "now_playing.lua".into(),
            include_str!("../../studio-templates/legacy-v0.10.8/components/now_playing.lua").into(),
        );
        bundle.scripts.insert(
            "weather.lua".into(),
            include_str!("../../studio-templates/legacy-v0.10.8/components/weather.lua").into(),
        );
        let before = bundle.scripts.clone();
        assert!(upgrade(&mut bundle).unwrap());
        assert_eq!(bundle.source, source);
        for (name, script) in &before {
            if name != "weather.lua" && name != "now_playing.lua" {
                assert_eq!(&bundle.scripts[name], script);
            }
        }
        assert_eq!(
            bundle.scripts["weather.lua"],
            Bundle::zen().scripts["weather.lua"]
        );
        assert_eq!(
            bundle.scripts["now_playing.lua"],
            Bundle::zen().scripts["now_playing.lua"]
        );
        let custom = format!("-- custom\n{}", before["weather.lua"]);
        bundle.scripts.insert("weather.lua".into(), custom.clone());
        upgrade(&mut bundle).unwrap();
        assert_eq!(bundle.scripts["weather.lua"], custom);
    }
    use std::collections::BTreeMap;
    #[test]
    fn component_interior_upgrade_preserves_custom_spectrum_and_scene() {
        let fresh = Bundle::zen();
        let mut b = fresh.clone();
        for (file, source) in [
            (
                "agent.lua",
                include_str!(
                    "../../studio-templates/legacy-v0.10-readability/components/agent.lua"
                ),
            ),
            (
                "cpu.lua",
                include_str!("../../studio-templates/legacy-v0.10-readability/components/cpu.lua"),
            ),
            (
                "memory.lua",
                include_str!(
                    "../../studio-templates/legacy-v0.10-readability/components/memory.lua"
                ),
            ),
            (
                "weather.lua",
                include_str!(
                    "../../studio-templates/legacy-v0.10-readability/components/weather.lua"
                ),
            ),
            (
                "now_playing.lua",
                include_str!(
                    "../../studio-templates/legacy-v0.10-readability/components/now_playing.lua"
                ),
            ),
        ] {
            b.scripts.insert(file.into(), source.into());
        }
        let custom =
            include_str!("../../studio-templates/legacy-v0.10-readability/components/spectrum.lua")
                .replace(" properties=", " animated=true, properties=")
                .replace("large=96", "large=128");
        b.scripts.insert("spectrum.lua".into(), custom.clone());
        let source = b.source.clone();
        assert!(upgrade(&mut b).unwrap());
        assert_eq!(b.source, source);
        for file in [
            "agent.lua",
            "cpu.lua",
            "memory.lua",
            "weather.lua",
            "now_playing.lua",
        ] {
            assert_eq!(b.scripts[file], fresh.scripts[file]);
        }
        assert_eq!(b.scripts["spectrum.lua"], custom);
        assert!(!upgrade(&mut b).unwrap());
    }
    #[test]
    fn hook_hint_upgrade_changes_only_stock_agent_script() {
        let mut bundle = Bundle::zen();
        let source = bundle.source.clone();
        let old = include_str!("../../studio-templates/legacy-v0.10.2/components/agent.lua");
        bundle.scripts.insert("agent.lua".into(), old.into());
        let mut expected = bundle.scripts.clone();
        expected.insert(
            "agent.lua".into(),
            Bundle::zen().scripts["agent.lua"].clone(),
        );
        assert!(upgrade(&mut bundle).unwrap());
        assert_eq!(bundle.source, source);
        assert_eq!(bundle.scripts, expected);
        assert!(!upgrade(&mut bundle).unwrap());
        let custom = format!("-- custom\n{old}");
        bundle.scripts.insert("agent.lua".into(), custom.clone());
        assert!(!upgrade(&mut bundle).unwrap());
        assert_eq!(bundle.scripts["agent.lua"], custom);
    }
    #[test]
    fn lyrics_scroll_upgrade_preserves_other_widgets_and_custom_scripts() {
        let mut bundle = Bundle::zen();
        let mut scene = Scene::parse(&bundle.source).unwrap();
        let other = scene.components.clone();
        let mut lyrics = scene.components[0].clone();
        lyrics.id = "lyrics".into();
        lyrics.component = "media.lyrics".into();
        lyrics.props = std::collections::BTreeMap::from([
            ("show_title".into(), serde_json::json!(true)),
            ("show_source".into(), serde_json::json!(true)),
            ("context_lines".into(), serde_json::json!(2)),
            ("font_size".into(), serde_json::json!(28)),
        ]);
        lyrics.bindings.clear();
        lyrics.background = Some("#12345600".into());
        scene.components.push(lyrics.clone());
        bundle.source = toml::to_string(&scene).unwrap();
        let old = include_str!("../../studio-templates/legacy-v0.10-lyrics/components/lyrics.lua");
        bundle.scripts.insert("lyrics.lua".into(), old.into());
        assert!(upgrade(&mut bundle).unwrap());
        let updated = Scene::parse(&bundle.source).unwrap();
        assert_eq!(
            serde_json::to_value(&updated.components[..other.len()]).unwrap(),
            serde_json::to_value(&other).unwrap()
        );
        let updated = updated.components.last().unwrap();
        assert_eq!(
            (updated.x, updated.y, updated.width, updated.height),
            (lyrics.x, lyrics.y, lyrics.width, lyrics.height)
        );
        assert_eq!(updated.background.as_deref(), Some("#12345688"));
        assert_eq!(updated.props["font_size"], 28);
        assert!(
            !updated.props.contains_key("show_title")
                && !updated.props.contains_key("context_lines")
        );
        assert!(!upgrade(&mut bundle).unwrap());
        let custom = format!("-- custom\n{old}");
        bundle.scripts.insert("lyrics.lua".into(), custom.clone());
        assert!(!upgrade(&mut bundle).unwrap());
        assert_eq!(bundle.scripts["lyrics.lua"], custom);
    }
    #[test]
    fn readability_upgrade_replaces_only_stock_scripts_and_keeps_the_scene() {
        let mut b = Bundle::zen();
        let source = b.source.clone();
        b.scripts.insert(
            "weather.lua".into(),
            include_str!("../../studio-templates/legacy-v0.10/components/weather.lua").into(),
        );
        let custom = format!(
            "-- user customized\n{}",
            include_str!("../../studio-templates/legacy-v0.10/components/cpu.lua")
        );
        b.scripts.insert("cpu.lua".into(), custom.clone());
        assert!(upgrade(&mut b).unwrap());
        assert_eq!(b.source, source);
        assert_eq!(b.scripts["cpu.lua"], custom);
        assert_eq!(
            b.scripts["weather.lua"],
            Bundle::zen().scripts["weather.lua"]
        );
        assert!(!upgrade(&mut b).unwrap());
    }
    #[test]
    fn agent_upgrade_preserves_geometry_bindings_and_custom_scripts() {
        let mut bundle = Bundle::zen();
        let mut scene = Scene::parse(&bundle.source).unwrap();
        for c in scene
            .components
            .iter_mut()
            .filter(|c| c.component == "agent.card")
        {
            c.props.remove("provider");
            c.bindings.remove("agents");
        }
        bundle.source = rewrite(&bundle.source, &scene).unwrap();
        bundle.scripts.insert(
            "agent.lua".into(),
            include_str!("../../studio-templates/legacy-v0.7.1/components/agent.lua").into(),
        );
        let before = scene
            .components
            .iter()
            .map(|c| (c.id.clone(), c.x, c.y, c.width, c.height))
            .collect::<Vec<_>>();
        assert!(upgrade(&mut bundle).unwrap());
        let after = Scene::parse(&bundle.source).unwrap();
        assert_eq!(
            before,
            after
                .components
                .iter()
                .map(|c| (c.id.clone(), c.x, c.y, c.width, c.height))
                .collect::<Vec<_>>()
        );
        let kimi = after
            .components
            .iter()
            .find(|c| c.id == "kimi-main")
            .unwrap();
        assert_eq!(kimi.props["provider"], "Kimi");
        assert_eq!(kimi.bindings["agents"], "@default");
        assert_eq!(kimi.bindings["status"], "agents.kimi.status");
        assert!(!upgrade(&mut bundle).unwrap());
        let custom = "-- custom\n".to_string()
            + include_str!("../../studio-templates/legacy-v0.7.1/components/agent.lua");
        let mut bundle = Bundle::zen();
        bundle.scripts.insert("agent.lua".into(), custom.clone());
        assert!(!upgrade(&mut bundle).unwrap());
        assert_eq!(bundle.scripts["agent.lua"], custom);
    }
    #[test]
    fn recognizes_older_stock_gauges_and_clock_without_default_binding_metadata() {
        let mut bundle = Bundle::zen();
        for (file, original) in [
            (
                "cpu.lua",
                include_str!("../../studio-templates/legacy-v0.5.1/components/cpu.lua"),
            ),
            (
                "memory.lua",
                include_str!("../../studio-templates/legacy-v0.5.1/components/memory.lua"),
            ),
            (
                "clock.lua",
                include_str!("../../studio-templates/legacy-v0.5.1/components/clock.lua"),
            ),
        ] {
            let mut old = original.to_string();
            for input in super::super::data::sources().as_array().unwrap() {
                old = old.replace(
                    &format!("default_binding=\"{}\",", input["key"].as_str().unwrap()),
                    "",
                );
            }
            assert!(stock_matches(&old, original));
            assert!(!stock_matches(
                &format!("-- user customization\n{old}"),
                original
            ));
            bundle.scripts.insert(file.into(), old);
        }
        let layout = bundle.source.clone();
        assert!(upgrade(&mut bundle).unwrap());
        assert_eq!(bundle.source, layout);
        let meta = super::super::lua::descriptors(&bundle).unwrap();
        assert_eq!(meta["clock.card"].properties["inline"].default, false);
        assert_eq!(meta["cpu.card"].properties["auto_color"].default, true);
    }
    #[test]
    fn upgrades_stock_gauges_and_adds_cover_binding_without_moving_widgets() {
        let mut b = Bundle::zen();
        for (file, old) in [
            (
                "cpu.lua",
                include_str!("../../studio-templates/legacy-v0.5.1/components/cpu.lua"),
            ),
            (
                "memory.lua",
                include_str!("../../studio-templates/legacy-v0.5.1/components/memory.lua"),
            ),
            (
                "now_playing.lua",
                include_str!("../../studio-templates/legacy-v0.5.1/components/now_playing.lua"),
            ),
        ] {
            b.scripts.insert(file.into(), old.into());
        }
        let mut scene = Scene::parse(&b.source).unwrap();
        let mut media = scene.components[0].clone();
        media.component = "media.now_playing".into();
        media.props.clear();
        media.bindings = BTreeMap::from([("title".into(), "@default".into())]);
        scene.components = vec![media];
        b.source = toml::to_string(&scene).unwrap();
        assert!(upgrade(&mut b).unwrap());
        let after = Scene::parse(&b.source).unwrap();
        let mut expected = scene.clone();
        expected.components[0]
            .bindings
            .insert("cover".into(), "@default".into());
        assert_eq!(
            toml::to_string(&after).unwrap(),
            toml::to_string(&expected).unwrap()
        );
        let vm = super::super::lua::SceneVm::new(&b).unwrap();
        assert_eq!(
            vm.metadata["cpu.card"].properties["auto_color"].default,
            true
        );
        assert!(!upgrade(&mut b).unwrap());
    }
    #[test]
    fn upgrades_only_unmodified_v05_media_scripts_and_preserves_the_layout() {
        let mut b = Bundle::zen();
        let original =
            include_str!("../../studio-templates/legacy-v0.5/components/now_playing.lua");
        b.scripts.insert("now_playing.lua".into(), original.into());
        let layout = b.source.clone();
        assert!(upgrade(&mut b).unwrap());
        assert_eq!(b.source, layout);
        assert_eq!(
            b.scripts["now_playing.lua"],
            Bundle::zen().scripts["now_playing.lua"]
        );
        assert!(!upgrade(&mut b).unwrap());
        b.scripts
            .insert("now_playing.lua".into(), format!("-- custom\n{original}"));
        assert!(!upgrade(&mut b).unwrap());
        assert!(b.scripts["now_playing.lua"].starts_with("-- custom"));
    }
    #[test]
    fn adds_media_component_to_existing_projects_without_replacing_custom_lua() {
        let mut b = Bundle::zen();
        b.scripts.remove("now_playing.lua");
        let custom="return {api_version=1,id='custom.media',name='Custom',render=function(c) return {} end}";
        b.scripts.insert("now_playing.lua".into(), custom.into());
        let source = b.source.clone();
        let cpu = b.scripts["cpu.lua"].clone();
        assert!(upgrade(&mut b).unwrap());
        assert_eq!(b.source, source);
        assert_eq!(b.scripts["now_playing.lua"], custom);
        assert_eq!(b.scripts["cpu.lua"], cpu);
        assert!(super::super::lua::descriptors(&b)
            .unwrap()
            .contains_key("media.now_playing"));
        assert!(!upgrade(&mut b).unwrap());
    }
    #[test]
    fn legacy_conversion_preserves_custom_scripts_and_is_idempotent() {
        let mut b = Bundle::zen();
        b.source = include_str!("../../studio-templates/legacy-v0.8/project.toml").into();
        b.source = b
            .source
            .replace("[canvas.grid]\nenabled = true\nsize = 20\n\n", "")
            .replace("x = 20", "x = 23");
        b.scripts
            .insert("cpu.lua".into(), "-- custom script".into());
        assert!(upgrade(&mut b).unwrap());
        assert_eq!(b.scripts["cpu.lua"], "-- custom script");
        let s = Scene::parse(&b.source).unwrap();
        assert_eq!(s.components[0].x, 20.);
        assert!(!upgrade(&mut b).unwrap());
    }
}
