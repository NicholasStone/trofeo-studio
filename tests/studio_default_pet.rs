#![cfg(feature = "studio")]
use serde_json::json;
use std::collections::BTreeMap;
use trofeo_lcd::studio::{
    lua::{descriptors, SceneVm},
    model::{GridMode, Scene},
    pet::{self, WorkDir, BUILTIN_PREFIX, BUILTIN_SELECTION, CLIPS},
    project::Bundle,
    render::Renderer,
};

fn pet_bundle() -> Bundle {
    let mut b = Bundle::zen();
    let mut s = Scene::parse(&b.source).unwrap();
    s.canvas.grid.mode = GridMode::Pixel;
    s.canvas.grid.enabled = false;
    let mut c = s.components[0].clone();
    c.component = "pet.dsh".into();
    c.props.clear();
    c.bindings = BTreeMap::from([("state".into(), "@default".into()), ("needs_attention".into(), "@default".into())]);
    c.x = 0.; c.y = 0.; c.width = 320.; c.height = 180.; c.background = None;
    s.components = vec![c];
    b.source = toml::to_string_pretty(&s).unwrap();
    b
}

#[test]
fn bundled_motion_clips_are_complete_rgba_and_attributed() {
    let m = pet::builtin_manifest();
    assert_eq!(m.id, "dsh");
    assert_eq!(m.clips.len(), m.groups.values().map(Vec::len).sum::<usize>());
    assert!(!m.clips.contains_key("thinking_deep"));
    assert!(pet::builtin_asset("pets/@builtin/dsh/thinking_deep/000.png").is_none());
    assert_eq!(m.license, pet::LICENSE);
    assert_eq!(m.authors, pet::AUTHORS);
    assert_eq!(m.source_repository, pet::REPOSITORY);
    assert_eq!(m.license_url, "https://creativecommons.org/licenses/by-nc-sa/4.0/");
    assert!(m.non_commercial && m.share_alike && m.changes.contains("RGBA"));
    assert_eq!(pet::builtin_asset("pets/@builtin/dsh/NOTICE.txt").unwrap(), pet::NOTICE.as_bytes());
    let mut count = 0; let mut total = 0;
    for (action, clip) in &m.clips {
        if let Some((_, name)) = CLIPS.iter().find(|(key, _)| *key == action) {
            assert_eq!(&clip.name, name);
            assert_eq!(clip.fps, 12);
        }
        for i in 0..clip.frames {
            let key = format!("pets/@builtin/dsh/{action}/{i:03}.png");
            let bytes = pet::builtin_asset(&key).unwrap();
            let im = image::load_from_memory(bytes).unwrap();
            assert_eq!(im.color(), image::ColorType::Rgba8, "{key}");
            let im = im.to_rgba8();
            assert_eq!(im.dimensions(), (320, 180));
            assert!(im.pixels().any(|p| p[3] == 0), "{key}");
            assert!(im.pixels().any(|p| p[3] > 0 && p[3] < 255), "{key}");
            assert!(im.pixels().any(|p| p[3] == 255), "{key}");
            count += 1; total += bytes.len();
        }
        assert!(pet::builtin_asset(&format!("pets/@builtin/dsh/{action}/{:03}.png", clip.frames)).is_none());
    }
    assert_eq!(count, m.clips.values().map(|c| c.frames).sum::<u32>());
    assert!(total < pet::MAX_BUILTIN_PACK_BYTES);
    let b = Bundle::zen();
    assert!(b.assets.is_empty());
    b.validate_size().unwrap();
    assert!(b.export().unwrap().len() < 100_000);
    // Retain the original project byte budget.
    let mut over = b;
    for i in 0..4 { over.assets.insert(format!("large-{i}"), vec![0; 11 * 1024 * 1024]); }
    assert!(over.validate_size().is_err());
}

#[test]
fn new_and_legacy_components_render_default_without_rewriting_projects() {
    let mut b = pet_bundle();
    for legacy in [false, true] {
        if legacy {
            let source = b.scripts["pet.lua"].replace("label=\"宠物素材\",default=\"dsh\"", "label=\"宠物素材\",default=\"\"");
            b.scripts.insert("pet.lua".into(), source);
        }
        let before = b.export().unwrap();
        assert_eq!(descriptors(&b).unwrap()["pet.dsh"].properties["pet"].default, "dsh");
        let vm = SceneVm::new(&b).unwrap();
        assert_eq!(vm.widgets[0].instance.props["pet"], "dsh");
        let nodes = vm.widgets[0].nodes(&BTreeMap::new(), 0., 0.).unwrap();
        assert!(nodes[0]["asset"].as_str().unwrap().starts_with(BUILTIN_PREFIX));
        let mut renderer = Renderer::new().unwrap();
        let out = renderer.render(&vm, &b, &BTreeMap::new(), 0., 0.).unwrap();
        assert!(out.errors.is_empty());
        let bg = out.pixmap.pixel(0, 0).unwrap();
        assert!((10..140).any(|y| (30..290).any(|x| out.pixmap.pixel(x,y).unwrap() != bg)));
        let data = BTreeMap::from([("agents.dsh.state".into(), json!("running"))]);
        for i in 0..30 {
            assert!(renderer.render(&vm, &b, &data, i as f64 / 6., 1./6.).unwrap().errors.is_empty());
            assert!(renderer.image_cache_bytes() <= 8 * 320 * 180 * 4);
        }
        assert_eq!(b.export().unwrap(), before);
        // Explicit empty selection on an existing instance is preserved.
        let mut s = Scene::parse(&b.source).unwrap();
        s.components[0].props.insert("pet".into(), json!(""));
        let mut old = b.clone(); old.source = toml::to_string_pretty(&s).unwrap();
        assert_eq!(SceneVm::new(&old).unwrap().widgets[0].instance.props["pet"], "");
    }
}

#[test]
fn user_dsh_priority_fixed_builtin_and_snapshot_roundtrip() {
    let mut b = pet_bundle();
    let m = pet::legacy_builtin_manifest();
    for (action, clip) in &m.clips {
        for i in 0..clip.frames {
            let key = m.frame(action, i);
            let builtin = key.replacen("pets/dsh/", "pets/@builtin/dsh-v0171/", 1);
            b.assets.insert(key, pet::builtin_asset(&builtin).unwrap().to_vec());
        }
    }
    b.assets.insert("pets/dsh/manifest.json".into(), serde_json::to_vec(m).unwrap());
    b.assets.insert("pets/dsh/NOTICE.txt".into(), pet::NOTICE.as_bytes().to_vec());
    let manifests = pet::manifests(&b).unwrap();
    assert_eq!(pet::resolve("dsh", &manifests).unwrap().id, "dsh");
    assert_eq!(pet::resolve(BUILTIN_SELECTION, &manifests).unwrap().id, "@builtin/dsh");
    assert_eq!(pet::catalog(&b)["dsh"]["origin"], "project");
    assert_eq!(pet::catalog(&b)[BUILTIN_SELECTION]["origin"], "builtin");
    // Deliberately collide with the reserved image path. Embedded bytes must win.
    b.assets.insert("pets/@builtin/dsh/idle/000.png".into(), b"not a png".to_vec());
    let mut tinted = image::load_from_memory(&b.assets["pets/dsh/idle/000.png"]).unwrap().to_rgba8();
    for pixel in tinted.pixels_mut() { pixel[0] = 255; pixel[1] = 0; pixel[2] = 0; }
    let mut bytes = std::io::Cursor::new(Vec::new());
    tinted.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    b.assets.insert("pets/dsh/idle/000.png".into(), bytes.into_inner());
    let original_assets = b.assets.clone();
    let mut user_pixels = None;
    for (selection, prefix) in [("dsh", "pets/dsh/"), (BUILTIN_SELECTION, "pets/@builtin/dsh/")] {
        let mut s = Scene::parse(&b.source).unwrap();
        s.components[0].props.insert("pet".into(), json!(selection));
        b.source = toml::to_string_pretty(&s).unwrap();
        let work = WorkDir::new().unwrap();
        b.save_snapshot(&work.0.join("applied.zip")).unwrap();
        let restored = Bundle::from_snapshot(&work.0.join("applied.zip")).unwrap();
        assert!(b.same_project(&restored));
        let vm = SceneVm::new(&restored).unwrap();
        assert!(vm.widgets[0].nodes(&BTreeMap::new(),0.,0.).unwrap()[0]["asset"].as_str().unwrap().starts_with(prefix));
        let out = Renderer::new().unwrap().render(&vm, &restored, &BTreeMap::new(),0.,0.).unwrap();
        assert!(out.errors.is_empty());
        if let Some(pixels) = &user_pixels { assert_ne!(out.pixmap.data(), pixels); }
        else { user_pixels = Some(out.pixmap.data().to_vec()); }
        assert_eq!(b.assets, original_assets);
    }
}
