//! Offline palettes shared by the editor and LCD project rendering.
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::{path::Path, sync::OnceLock};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ComponentRoles {
    pub secondary: String,
    pub surface: String,
    pub border: String,
    pub radius: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Palette {
    pub id: String,
    pub name: String,
    pub appearance: String,
    pub background: String,
    pub foreground: String,
    pub accent: String,
    pub card: String,
    pub muted: String,
    pub track: String,
    pub yellow: String,
    pub red: String,
    pub green: String,
    pub gradient: Vec<String>,
    pub palette: Vec<String>,
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roles: Option<ComponentRoles>,
}
pub fn palettes() -> &'static [Palette] {
    static VALUE: OnceLock<Vec<Palette>> = OnceLock::new();
    VALUE.get_or_init(|| {
        serde_json::from_str(include_str!("../../studio-assets/themes/palettes.json"))
            .expect("bundled palettes")
    })
}
pub fn palette(id: &str) -> Option<&'static Palette> {
    palettes().iter().find(|p| p.id == id)
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[default]
    Macos,
    Metro,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub palette: String,
    #[serde(default)]
    pub style: Style,
}
impl Selection {
    pub fn validate(&self) -> Result<()> {
        ensure!(palette(&self.palette).is_some(), "Unknown project palette");
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UiSettings {
    pub appearance: Appearance,
    pub light_palette: String,
    pub dark_palette: String,
}
impl Default for UiSettings {
    fn default() -> Self {
        Self {
            appearance: Appearance::System,
            light_palette: "macos-light".into(),
            dark_palette: "macos-dark".into(),
        }
    }
}
impl UiSettings {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            palette(&self.light_palette).is_some_and(|p| p.appearance == "light"),
            "Light UI needs a light palette"
        );
        ensure!(
            palette(&self.dark_palette).is_some_and(|p| p.appearance == "dark"),
            "Dark UI needs a dark palette"
        );
        Ok(())
    }
    pub fn load(dir: &Path) -> Self {
        std::fs::read(dir.join("ui.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Self>(&b).ok())
            .filter(|v| v.validate().is_ok())
            .unwrap_or_default()
    }
    pub fn save(&self, dir: &Path) -> Result<()> {
        let path = dir.join("ui.json");
        let tmp = dir.join("ui.json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, path)?;
        Ok(())
    }
}
/// Semantic roles in stock Lua drawings; arbitrary user color choices retain their value.
pub fn remap_color(value: &str, p: &Palette) -> String {
    let color = match value.to_ascii_uppercase().as_str() {
        "#121217" => &p.card,
        "#E8E8EC" | "#CBD4E0" | "#B4C5DA" => &p.foreground,
        "#8A8A96" | "#666674" | "#6F7D90" | "#64748B" | "#6E6E78" | "#B8B8C2" | "#A8A8B4" => {
            &p.muted
        }
        "#24242C" | "#24242D" | "#252B38" | "#2A303B" | "#1C2330" => &p.track,
        "#7AC6FF" | "#B9E8FF" | "#C7D8EE" => &p.accent,
        "#E7B95C" | "#F4BC58" | "#D9BA79" | "#FFD56A" => &p.yellow,
        "#F2767A" | "#FF6B72" | "#FF786E" => &p.red,
        "#72D9A0" => &p.green,
        _ => return value.to_string(),
    };
    color.clone()
}
fn luminance(c: &[u8]) -> f64 {
    c.iter()
        .take(3)
        .zip([0.2126, 0.7152, 0.0722])
        .map(|(v, w)| {
            let s = *v as f64 / 255.;
            w * if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        })
        .sum()
}
fn contrast_color(value: &str, surface: &str) -> String {
    let c = super::model::color(value).unwrap();
    let bg = super::model::color(surface).unwrap();
    let l = luminance(&bg);
    let target = if l > 0.179 { 0 } else { 255 };
    for step in 0..=10 {
        let mixed = [0, 1, 2].map(|i| ((c[i] as u16 * (10 - step) + target * step) / 10) as u8);
        let fg = luminance(&mixed);
        let contrast = (fg.max(l) + 0.05) / (fg.min(l) + 0.05);
        if contrast >= 4.5 {
            return format!("#{:02x}{:02x}{:02x}", mixed[0], mixed[1], mixed[2]);
        }
    }
    unreachable!("Black or white reaches 4.5:1")
}
pub fn widget_palette(selection: &Selection) -> Palette {
    let mut p = palette(&selection.palette).unwrap().clone();
    let mix = |base: &str, ink: &str, amount: u16| {
        let base = super::model::color(base).unwrap();
        let ink = super::model::color(ink).unwrap();
        let c = [0, 1, 2].map(|i| (base[i] as u16 * (100 - amount) + ink[i] as u16 * amount) / 100);
        format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
    };
    let surface = mix(&p.card, &p.accent, 12);
    for color in [
        &mut p.foreground,
        &mut p.muted,
        &mut p.accent,
        &mut p.yellow,
        &mut p.red,
        &mut p.green,
    ] {
        *color = contrast_color(color, &surface);
    }
    p.roles = Some(ComponentRoles {
        secondary: contrast_color(&p.palette[6], &surface),
        border: mix(&p.card, &p.accent, 26),
        surface,
        radius: if selection.style == Style::Macos {
            8.
        } else {
            0.
        },
    });
    if selection.style == Style::Metro {
        p.gradient = vec![p.accent.clone(), p.accent.clone()];
    }
    p
}
pub fn style_nodes(nodes: &mut [serde_json::Value], p: &Palette) {
    for n in nodes {
        if n["type"] == "ring" && n.get("track_color").is_none() {
            n["track_color"] = serde_json::json!(p.track);
        }
        if n["type"] == "text" && n.get("color").is_none() {
            n["color"] = serde_json::json!(p.foreground);
        }
        for key in ["fill", "color", "stroke", "track_color"] {
            if let Some(value) = n[key].as_str() {
                let value = remap_color(value, p);
                n[key] = serde_json::json!(value);
            }
        }
        if matches!(n["type"].as_str(), Some("ring" | "rect"))
            && (n["color"] == p.accent || n["fill"] == p.accent)
        {
            n["gradient"] = serde_json::json!(p.gradient);
        }
        if let Some(children) = n
            .get_mut("children")
            .and_then(serde_json::Value::as_array_mut)
        {
            style_nodes(children, p);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn component_interiors_receive_theme_roles_and_default_tracks_without_overwriting_custom_colors(
    ) {
        for style in [Style::Macos, Style::Metro] {
            let p = widget_palette(&Selection {
                palette: "macos-light".into(),
                style,
            });
            let roles = p.roles.as_ref().unwrap();
            assert_ne!(roles.surface, p.card);
            assert_ne!(roles.secondary, p.accent);
            assert_eq!(roles.radius, if style == Style::Macos { 8. } else { 0. });
            let mut nodes = vec![
                serde_json::json!({"type":"ring","color":"#7AC6FF"}),
                serde_json::json!({"type":"text","text":"value"}),
                serde_json::json!({"type":"ring","color":"#123456","track_color":"#314159"}),
            ];
            style_nodes(&mut nodes, &p);
            assert_eq!(nodes[0]["track_color"], p.track);
            assert_eq!(nodes[1]["color"], p.foreground);
            assert_eq!(nodes[2]["color"], "#123456");
            assert_eq!(nodes[2]["track_color"], "#314159");
        }
        assert!(palettes().iter().all(|p| p.roles.is_none()));
    }
    #[test]
    fn palettes_and_ui_selection_have_valid_offline_values() {
        assert_eq!(palettes().len(), 16);
        let mut ids = std::collections::HashSet::new();
        for p in palettes() {
            assert!(ids.insert(&p.id));
            assert_eq!(p.palette.len(), 16);
            for c in [
                &p.background,
                &p.foreground,
                &p.accent,
                &p.card,
                &p.muted,
                &p.track,
                &p.yellow,
                &p.red,
                &p.green,
            ]
            .into_iter()
            .chain(p.palette.iter())
            .chain(p.gradient.iter())
            {
                super::super::model::color(c).unwrap();
            }
        }
        assert_eq!(palette("dracula").unwrap().background, "#282a36");
        assert_eq!(palette("rose-pine").unwrap().background, "#191724");
        let dir = std::env::temp_dir().join(format!("trofeo-ui-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        let ui = UiSettings {
            appearance: Appearance::Light,
            light_palette: "catppuccin-latte".into(),
            ..Default::default()
        };
        ui.save(&dir).unwrap();
        assert_eq!(UiSettings::load(&dir).light_palette, "catppuccin-latte");
        std::fs::remove_dir_all(&dir).unwrap();
        for p in palettes() {
            let tiles = widget_palette(&Selection {
                palette: p.id.clone(),
                style: Style::Metro,
            });
            assert_eq!(tiles.card, p.card);
            let bg = luminance(&super::super::model::color(&tiles.card).unwrap());
            for color in [
                &tiles.foreground,
                &tiles.muted,
                &tiles.accent,
                &tiles.yellow,
                &tiles.red,
                &tiles.green,
            ] {
                let fg = luminance(&super::super::model::color(color).unwrap());
                assert!(
                    (fg.max(bg) + 0.05) / (fg.min(bg) + 0.05) >= 4.5,
                    "{} {color}",
                    p.id
                );
            }
        }
        UiSettings::default().validate().unwrap();
        let mut ui = UiSettings::default();
        ui.light_palette = "dracula".into();
        assert!(ui.validate().is_err());
        assert!(serde_json::from_str::<UiSettings>(r#"{"appearance":"invalid"}"#).is_err());
    }
}
