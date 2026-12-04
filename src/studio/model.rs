use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub schema_version: u32,
    pub name: String,
    pub canvas: Canvas,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<super::theme::Selection>,
    #[serde(default)]
    pub render: RenderSettings,
    #[serde(default)]
    pub components: Vec<Instance>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    pub background: String,
    #[serde(default)]
    pub rotation: u16,
    #[serde(default)]
    pub grid: Grid,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Grid {
    pub mode: GridMode,
    pub columns: u32,
    pub rows: u32,
    pub enabled: bool,
    pub size: u32,
    pub gap: u32,
    pub fit: bool,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum GridMode {
    #[default]
    Pixel,
    Logical,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CellRect {
    pub col: u32,
    pub row: u32,
    pub columns: u32,
    pub rows: u32,
}
impl Default for Grid {
    fn default() -> Self {
        Self {
            mode: GridMode::Pixel,
            columns: 24,
            rows: 6,
            enabled: false,
            size: 20,
            gap: 0,
            fit: false,
        }
    }
}
impl Grid {
    fn valid_for(&self, width: u32, height: u32) -> bool {
        if self.mode == GridMode::Logical {
            self.enabled
                && self.gap <= 64
                && self.columns > 0
                && self.rows > 0
                && (width as f64 - self.gap as f64) / self.columns as f64 - self.gap as f64 >= 8.
                && (height as f64 - self.gap as f64) / self.rows as f64 - self.gap as f64 >= 8.
        } else {
            (8..=256).contains(&self.size) && self.gap <= 64 && self.size <= width.min(height)
        }
    }
    fn axis(&self, limit: u32, horizontal: bool) -> GridAxis {
        let gap = self.gap as f64;
        let nominal = (self.size + self.gap) as f64;
        let count = if self.mode == GridMode::Logical {
            (if horizontal { self.columns } else { self.rows }) as f64
        } else if self.fit {
            ((limit as f64 + gap) / nominal)
                .round()
                .clamp(1., ((limit as f64 + gap) / (8. + gap)).floor())
        } else {
            ((limit as f64 + gap) / nominal).floor()
        };
        GridAxis {
            count,
            gap,
            offset: if self.mode == GridMode::Logical {
                gap
            } else {
                0.
            },
            pitch: if self.mode == GridMode::Logical {
                (limit as f64 - gap) / count
            } else if self.fit {
                (limit as f64 + gap) / count
            } else {
                nominal
            },
        }
    }
}
struct GridAxis {
    count: f64,
    gap: f64,
    offset: f64,
    pitch: f64,
}
impl GridAxis {
    fn edge(&self, index: f64) -> f64 {
        self.offset + (index * self.pitch).round()
    }
    fn snap(&self, position: f32, length: f32) -> (f32, f32) {
        let cells = ((length as f64 + self.gap) / self.pitch)
            .round()
            .clamp(1., self.count);
        let start = ((position as f64 - self.offset) / self.pitch)
            .round()
            .clamp(0., self.count - cells);
        let x = self.edge(start);
        (x as f32, (self.edge(start + cells) - self.gap - x) as f32)
    }
    fn aligned(&self, position: f32, length: f32) -> bool {
        if !position.is_finite() || !length.is_finite() || length < 8. {
            return false;
        }
        let start = ((position as f64 - self.offset) / self.pitch).round();
        let cells = ((length as f64 + self.gap) / self.pitch).round();
        start >= 0.
            && cells >= 1.
            && start + cells <= self.count
            && (position as f64 - self.edge(start)).abs() < 0.001
            && (position as f64 + length as f64 - (self.edge(start + cells) - self.gap)).abs()
                < 0.001
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum SizeVariant {
    Nano,
    Mini,
    Normal,
    Large,
}
impl SizeVariant {
    pub fn infer(width: f32, height: f32) -> Self {
        if width < 120. || height < 60. {
            Self::Nano
        } else if width < 240. || height < 120. {
            Self::Mini
        } else if width < 400. || height < 240. {
            Self::Normal
        } else {
            Self::Large
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SizePreset {
    pub width: u32,
    pub height: u32,
}
pub fn default_sizes() -> BTreeMap<SizeVariant, SizePreset> {
    [
        (SizeVariant::Nano, 80, 40),
        (SizeVariant::Mini, 160, 80),
        (SizeVariant::Normal, 320, 160),
        (SizeVariant::Large, 480, 320),
    ]
    .into_iter()
    .map(|(v, width, height)| (v, SizePreset { width, height }))
    .collect()
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RenderSettings {
    pub active_fps: u32,
    pub idle_fps: u32,
    pub jpeg_quality: u8,
}
impl Default for RenderSettings {
    fn default() -> Self {
        Self {
            active_fps: 12,
            idle_fps: 2,
            jpeg_quality: 88,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Instance {
    pub id: String,
    pub component: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cell: Option<CellRect>,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default)]
    pub width: f32,
    #[serde(default)]
    pub height: f32,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<SizeVariant>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(default = "one")]
    pub opacity: f32,
    #[serde(default = "yes")]
    pub show_border: bool,
    #[serde(default)]
    pub frosted_glass: bool,
    /// Pixel radii in CSS order: top-left, top-right, bottom-right, bottom-left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_radii: Option<[f32; 4]>,
    #[serde(default)]
    pub props: BTreeMap<String, Value>,
    #[serde(default)]
    pub bindings: BTreeMap<String, String>,
}
fn one() -> f32 {
    1.
}
fn yes() -> bool {
    true
}

impl Scene {
    pub fn parse(text: &str) -> Result<Self> {
        let mut s: Self = toml::from_str(text)?;
        if s.canvas.grid.mode == GridMode::Logical {
            ensure!(
                s.canvas.grid.valid_for(s.canvas.width, s.canvas.height),
                "Invalid logical grid"
            );
            let x = s.canvas.grid.axis(s.canvas.width, true);
            let y = s.canvas.grid.axis(s.canvas.height, false);
            for c in &mut s.components {
                let r = c
                    .cell
                    .as_ref()
                    .context("Logical component requires cell coordinates")?;
                ensure!(
                    r.columns > 0
                        && r.rows > 0
                        && r.col as u64 + r.columns as u64 <= s.canvas.grid.columns as u64
                        && r.row as u64 + r.rows as u64 <= s.canvas.grid.rows as u64,
                    "Cell outside logical grid"
                );
                c.x = x.edge(r.col as f64) as f32;
                c.y = y.edge(r.row as f64) as f32;
                c.width = (x.edge((r.col + r.columns) as f64) - x.gap) as f32 - c.x;
                c.height = (y.edge((r.row + r.rows) as f64) - y.gap) as f32 - c.y;
            }
        }
        s.validate()?;
        Ok(s)
    }
    /// Canonical geometry at the visual editor boundary. Overlap is intentional.
    pub fn snap_to_grid(&mut self) {
        let grid = &self.canvas.grid;
        if !grid.enabled || !grid.valid_for(self.canvas.width, self.canvas.height) {
            return;
        }
        let x = grid.axis(self.canvas.width, true);
        let y = grid.axis(self.canvas.height, false);
        for c in &mut self.components {
            if ![c.x, c.y, c.width, c.height].iter().all(|v| v.is_finite()) {
                continue;
            }
            (c.x, c.width) = x.snap(c.x, c.width);
            (c.y, c.height) = y.snap(c.y, c.height);
            c.cell = if grid.mode == GridMode::Logical {
                Some(CellRect {
                    col: ((c.x as f64 - x.offset) / x.pitch).round() as u32,
                    row: ((c.y as f64 - y.offset) / y.pitch).round() as u32,
                    columns: ((c.width as f64 + x.gap) / x.pitch).round() as u32,
                    rows: ((c.height as f64 + y.gap) / y.pitch).round() as u32,
                })
            } else {
                None
            };
        }
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.schema_version == 1,
            "Unsupported schema_version {}",
            self.schema_version
        );
        ensure!(
            !self.name.trim().is_empty() && self.name.len() <= 256,
            "Invalid project name"
        );
        ensure!(
            (64..=4096).contains(&self.canvas.width) && (64..=4096).contains(&self.canvas.height),
            "Canvas dimensions must be 64..4096"
        );
        ensure!(
            self.canvas.width as u64 * self.canvas.height as u64 <= 8_000_000,
            "Canvas too large"
        );
        ensure!(
            [0, 90, 180, 270].contains(&self.canvas.rotation),
            "Rotation must be 0, 90, 180 or 270"
        );
        if let Some(theme) = &self.theme {
            theme.validate()?;
        }
        color(&self.canvas.background)?;
        ensure!(
            self.canvas
                .grid
                .valid_for(self.canvas.width, self.canvas.height),
            "Grid cell size must be 8..256 and fit the canvas; gap must be 0..64"
        );
        ensure!(
            (1..=30).contains(&self.render.active_fps) && (1..=10).contains(&self.render.idle_fps),
            "Invalid frame rate"
        );
        ensure!(
            (20..=100).contains(&self.render.jpeg_quality),
            "JPEG quality must be 20..100"
        );
        ensure!(
            self.components.len() <= 64,
            "At most 64 components per scene"
        );
        let mut ids = HashSet::new();
        for c in &self.components {
            ensure!(
                valid_id(&c.id) && valid_id(&c.component),
                "Invalid component ID"
            );
            ensure!(
                c.opacity.is_finite() && (0. ..=1.).contains(&c.opacity),
                "Opacity must be 0..1"
            );
            if let Some(radii) = c.corner_radii {
                ensure!(
                    radii
                        .iter()
                        .all(|r| r.is_finite() && (0. ..=4096.).contains(r)),
                    "Corner radii must be 0..4096 pixels"
                );
            }
            if let Some(bg) = &c.background {
                color(bg)?;
            }
            if self.canvas.grid.enabled {
                ensure!(
                    self.canvas
                        .grid
                        .axis(self.canvas.width, true)
                        .aligned(c.x, c.width)
                        && self
                            .canvas
                            .grid
                            .axis(self.canvas.height, false)
                            .aligned(c.y, c.height),
                    "Component {} must align to {}px cells with {}px gaps",
                    c.id,
                    self.canvas.grid.size,
                    self.canvas.grid.gap
                );
                ensure!(
                    c.x >= 0.
                        && c.y >= 0.
                        && c.x + c.width <= self.canvas.width as f32
                        && c.y + c.height <= self.canvas.height as f32,
                    "Component {} extends beyond canvas",
                    c.id
                );
            }
            ensure!(ids.insert(&c.id), "Duplicate instance ID: {}", c.id);
            ensure!(
                [c.x, c.y, c.width, c.height].iter().all(|n| n.is_finite()),
                "Non-finite geometry"
            );
            ensure!(
                c.width >= 8. && c.height >= 8. && c.width <= 4096. && c.height <= 4096.,
                "Invalid instance size: {}",
                c.id
            );
            ensure!(
                c.x.abs() <= 8192. && c.y.abs() <= 8192.,
                "Instance outside allowed coordinate range"
            );
        }
        Ok(())
    }
}
pub fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 96
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
        && s != "."
        && s != ".."
}
pub fn color(s: &str) -> Result<[u8; 4]> {
    let t = s.strip_prefix('#').unwrap_or("");
    if !matches!(t.len(), 6 | 8) || !t.is_ascii() {
        bail!("Invalid color: {s}")
    }
    let mut c = [0, 0, 0, 255];
    for (i, dst) in c.iter_mut().enumerate().take(t.len() / 2) {
        *dst = u8::from_str_radix(&t[i * 2..i * 2 + 2], 16)?;
    }
    Ok(c)
}
pub fn rewrite(source: &str, scene: &Scene) -> Result<String> {
    scene.validate()?;
    use toml_edit::{value, ArrayOfTables, DocumentMut, Table};
    let mut doc = source.parse::<DocumentMut>()?;
    doc["name"] = value(&scene.name);
    if let Some(theme) = &scene.theme {
        doc["theme"]["palette"] = value(&theme.palette);
        doc["theme"]["style"] = value(if theme.style == super::theme::Style::Macos {
            "macos"
        } else {
            "metro"
        });
    } else {
        doc.remove("theme");
    }
    doc["canvas"]["width"] = value(scene.canvas.width as i64);
    doc["canvas"]["height"] = value(scene.canvas.height as i64);
    doc["canvas"]["background"] = value(&scene.canvas.background);
    doc["canvas"]["rotation"] = value(scene.canvas.rotation as i64);
    doc["canvas"]["grid"]["mode"] = value(if scene.canvas.grid.mode == GridMode::Logical {
        "logical"
    } else {
        "pixel"
    });
    doc["canvas"]["grid"]["columns"] = value(scene.canvas.grid.columns as i64);
    doc["canvas"]["grid"]["rows"] = value(scene.canvas.grid.rows as i64);
    doc["canvas"]["grid"]["enabled"] = value(scene.canvas.grid.enabled);
    doc["canvas"]["grid"]["size"] = value(scene.canvas.grid.size as i64);
    doc["canvas"]["grid"]["gap"] = value(scene.canvas.grid.gap as i64);
    doc["canvas"]["grid"]["fit"] = value(scene.canvas.grid.fit);
    let old = doc
        .get("components")
        .and_then(|v| v.as_array_of_tables())
        .cloned()
        .unwrap_or_default();
    let mut out = ArrayOfTables::new();
    for c in &scene.components {
        let mut t = old
            .iter()
            .find(|t| t.get("id").and_then(|v| v.as_str()) == Some(c.id.as_str()))
            .cloned()
            .unwrap_or_else(Table::new);
        for (k, v) in [
            ("id", value(&c.id)),
            ("component", value(&c.component)),
            ("x", value(c.x as f64)),
            ("y", value(c.y as f64)),
            ("width", value(c.width as f64)),
            ("height", value(c.height as f64)),
            ("visible", value(c.visible)),
            ("locked", value(c.locked)),
        ] {
            t[k] = v;
        }
        if scene.canvas.grid.mode == GridMode::Logical {
            let r = c
                .cell
                .as_ref()
                .context("Logical component requires cell coordinates")?;
            for key in ["x", "y", "width", "height"] {
                t.remove(key);
            }
            let mut cell = Table::new();
            for (key, v) in [
                ("col", r.col),
                ("row", r.row),
                ("columns", r.columns),
                ("rows", r.rows),
            ] {
                cell[key] = value(v as i64);
            }
            t["cell"] = toml_edit::Item::Table(cell);
        } else {
            t.remove("cell");
        }
        t["opacity"] = value(c.opacity as f64);
        if c.frosted_glass { t["frosted_glass"] = value(true); } else { t.remove("frosted_glass"); }
        if c.show_border {
            t.remove("show_border");
        } else {
            t["show_border"] = value(false);
        }
        if let Some(radii) = c.corner_radii {
            let mut values = toml_edit::Array::new();
            for radius in radii {
                values.push(radius as f64);
            }
            t["corner_radii"] = value(values);
        } else {
            t.remove("corner_radii");
        }
        if let Some(v) = c.variant {
            t["variant"] = value(serde_json::to_value(v)?.as_str().unwrap());
        } else {
            t.remove("variant");
        }
        if let Some(bg) = &c.background {
            t["background"] = value(bg);
        } else {
            t.remove("background");
        }
        let mut props = t
            .get("props")
            .and_then(|v| v.as_table())
            .cloned()
            .unwrap_or_else(Table::new);
        props.retain(|k, _| c.props.contains_key(k));
        for (k, v) in &c.props {
            props[k] = match v {
                Value::String(s) => value(s),
                Value::Bool(b) => value(*b),
                Value::Number(n) => {
                    if let Some(i) = n.as_i64() {
                        value(i)
                    } else {
                        value(n.as_f64().unwrap_or_default())
                    }
                }
                _ => bail!("Only scalar properties are supported"),
            };
        }
        t["props"] = toml_edit::Item::Table(props);
        let mut bindings = Table::new();
        for (k, v) in &c.bindings {
            bindings[k] = value(v);
        }
        t["bindings"] = toml_edit::Item::Table(bindings);
        out.push(t);
    }
    doc["components"] = toml_edit::Item::ArrayOfTables(out);
    Ok(doc.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logical_cells_roundtrip_without_pixels_and_reject_invalid_spans() {
        let original = include_str!("../../studio-templates/zen/project.toml");
        let mut s = Scene::parse(original).unwrap();
        assert_eq!(s.canvas.grid.mode, GridMode::Logical);
        s.components[0].x = 1919.;
        s.components[0].y = 461.;
        s.components[0].width = 80.;
        s.components[0].height = 77.;
        s.snap_to_grid();
        s.validate().unwrap();
        assert_eq!(
            s.components[0].cell,
            Some(CellRect {
                col: 23,
                row: 5,
                columns: 1,
                rows: 1
            })
        );
        let out = rewrite(original, &s).unwrap();
        assert!(!out
            .lines()
            .any(|l| l.starts_with("x = ") || l.starts_with("y = ")));
        let again = Scene::parse(&out).unwrap();
        assert_eq!(again.components[0].x + again.components[0].width, 1912.);
        assert_eq!(again.components[0].y + again.components[0].height, 454.);
        for (cols, rows) in [(48, 12), (24, 6), (12, 3), (6, 24)] {
            s.canvas.grid.columns = cols;
            s.canvas.grid.rows = rows;
            if cols == 6 {
                s.canvas.width = 462;
                s.canvas.height = 1920;
            }
            s.snap_to_grid();
            s.validate().unwrap();
            Scene::parse(&rewrite(original, &s).unwrap()).unwrap();
        }
        assert!(Scene::parse(&out.replace("columns = 1\n", "columns = 999\n")).is_err());
        s.canvas.rotation = 45;
        assert!(s.validate().is_err());
    }
    #[test]
    fn logical_gutters_match_screen_margins_and_preserve_cells() {
        let mut s = Scene::parse(include_str!("../../studio-templates/zen/project.toml")).unwrap();
        s.components.truncate(4);
        for (width, height, columns, rows) in [
            (1920, 462, 48, 12),
            (1920, 462, 24, 6),
            (1920, 462, 12, 3),
            (462, 1920, 12, 48),
        ] {
            s.canvas.width = width;
            s.canvas.height = height;
            s.canvas.grid.columns = columns;
            s.canvas.grid.rows = rows;
            s.canvas.grid.gap = 8;
            for (c, (col, row)) in
                s.components
                    .iter_mut()
                    .zip([(0, 0), (1, 0), (0, 1), (columns - 1, rows - 1)])
            {
                c.cell = Some(CellRect {
                    col,
                    row,
                    columns: 1,
                    rows: 1,
                });
            }
            s = Scene::parse(&toml::to_string(&s).unwrap()).unwrap();
            let c = &s.components;
            assert_eq!((c[0].x, c[0].y), (8., 8.));
            assert_eq!(c[1].x - c[0].x - c[0].width, 8.);
            assert_eq!(c[2].y - c[0].y - c[0].height, 8.);
            assert_eq!(c[3].x + c[3].width, width as f32 - 8.);
            assert_eq!(c[3].y + c[3].height, height as f32 - 8.);
            let before = serde_json::to_value(&s.components).unwrap();
            s.snap_to_grid();
            assert_eq!(serde_json::to_value(&s.components).unwrap(), before);
            let source = rewrite("schema_version = 1\n", &s).unwrap();
            let again = Scene::parse(&source).unwrap();
            assert_eq!(serde_json::to_value(&again.components).unwrap(), before);
        }
        s.canvas.grid.gap = 0;
        s = Scene::parse(&toml::to_string(&s).unwrap()).unwrap();
        assert_eq!((s.components[0].x, s.components[0].y), (0., 0.));
        assert_eq!(s.components[3].x + s.components[3].width, 462.);
    }
    #[test]
    fn rejects_duplicate_ids_and_nonfinite_geometry() {
        let mut s = Scene::parse(include_str!(
            "../../studio-templates/legacy-v0.8/project.toml"
        ))
        .unwrap();
        s.components.push(s.components[0].clone());
        assert!(s.validate().is_err());
        s.components.pop();
        s.components[0].x = f32::NAN;
        assert!(s.validate().is_err());
    }
    #[test]
    fn frosted_glass_layout_rewrite_and_legacy_defaults_roundtrip() {
        let source=include_str!("../../studio-templates/legacy-v0.8/project.toml");
        let mut s=Scene::parse(source).unwrap();assert!(!s.components[0].frosted_glass);
        s.components[0].frosted_glass=true;
        let written=rewrite(source,&s).unwrap();assert!(Scene::parse(&written).unwrap().components[0].frosted_glass);
        s.components[0].frosted_glass=false;
        let written=rewrite(&written,&s).unwrap();assert!(!written.contains("frosted_glass"));
    }
    #[test]
    fn component_corner_radii_validate_persist_and_restore_theme_default() {
        let source = include_str!("../../studio-templates/legacy-v0.8/project.toml");
        let mut scene = Scene::parse(source).unwrap();
        assert_eq!(scene.components[0].corner_radii, None);
        let radii = [3., 7., 11., 17.];
        scene.components[0].corner_radii = Some(radii);
        let written = rewrite(source, &scene).unwrap();
        assert_eq!(
            Scene::parse(&written).unwrap().components[0].corner_radii,
            Some(radii)
        );
        scene.components[0].corner_radii = None;
        let restored = rewrite(&written, &scene).unwrap();
        assert!(!restored.contains("corner_radii"));
        assert_eq!(
            Scene::parse(&restored).unwrap().components[0].corner_radii,
            None
        );
        for radius in [-1., 4097., f32::NAN, f32::INFINITY] {
            scene.components[0].corner_radii = Some([radius; 4]);
            assert!(scene.validate().is_err());
        }
        scene.components[0].corner_radii = Some([0., 4096., 1.5, 20.]);
        scene.validate().unwrap();
        let mut value = serde_json::to_value(&scene).unwrap();
        value["components"][0]["corner_radii"] = serde_json::json!([1, 2, 3]);
        assert!(serde_json::from_value::<Scene>(value).is_err());
    }
    #[test]
    fn grid_clamps_partial_rows_and_roundtrips_common_styles() {
        let mut s = Scene::parse(include_str!(
            "../../studio-templates/legacy-v0.8/project.toml"
        ))
        .unwrap();
        let c = &mut s.components[0];
        c.x = 1909.;
        c.y = 451.;
        c.width = 73.;
        c.height = 39.;
        c.background = Some("#12345600".into());
        c.opacity = 0.35;
        assert!(c.show_border);
        c.show_border = false;
        c.variant = Some(SizeVariant::Nano);
        assert!(s.validate().is_err());
        s.snap_to_grid();
        s.validate().unwrap();
        let c = &s.components[0];
        assert_eq!((c.x, c.y, c.width, c.height), (1840., 420., 80., 40.));
        let out = Scene::parse(
            &rewrite(
                include_str!("../../studio-templates/legacy-v0.8/project.toml"),
                &s,
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(out.components[0].background.as_deref(), Some("#12345600"));
        assert_eq!(out.components[0].opacity, 0.35);
        assert!(!out.components[0].show_border);
        let mut shown = out.clone();
        shown.components[0].show_border = true;
        let rewritten = rewrite(
            &rewrite(
                include_str!("../../studio-templates/legacy-v0.8/project.toml"),
                &s,
            )
            .unwrap(),
            &shown,
        )
        .unwrap();
        assert!(!rewritten.contains("show_border"));
        assert!(Scene::parse(&rewritten).unwrap().components[0].show_border);
        s.components[0].opacity = 1.1;
        assert!(s.validate().is_err());
    }
    #[test]
    fn gutters_custom_sizes_and_old_zero_gap_roundtrip() {
        let original = include_str!("../../studio-templates/legacy-v0.8/project.toml");
        let mut s = Scene::parse(original).unwrap();
        assert_eq!(s.canvas.grid.gap, 0);
        s.canvas.grid.size = 80;
        s.canvas.grid.gap = 12;
        let c = &mut s.components[0];
        c.x = 1830.;
        c.y = 440.;
        c.width = 500.;
        c.height = 100.;
        assert!(s.validate().is_err());
        s.snap_to_grid();
        s.validate().unwrap();
        let c = &s.components[0];
        assert_eq!((c.x, c.y, c.width, c.height), (1380., 368., 540., 80.));
        let out = rewrite(original, &s).unwrap();
        let out = Scene::parse(&out).unwrap();
        assert_eq!(out.canvas.grid.gap, 12);
        assert_eq!(out.canvas.grid.size, 80);
        for size in [8, 20, 37, 80, 160, 256] {
            for gap in [0, 6, 64] {
                s.canvas.grid.size = size;
                s.canvas.grid.gap = gap;
                s.snap_to_grid();
                s.validate().unwrap();
                let prior = serde_json::to_value(&s).unwrap();
                s.snap_to_grid();
                assert_eq!(serde_json::to_value(&s).unwrap(), prior);
            }
        }
        for (size, gap) in [(0, 0), (257, 0), (20, 65), (u32::MAX, u32::MAX)] {
            s.canvas.grid.size = size;
            s.canvas.grid.gap = gap;
            s.snap_to_grid();
            assert!(s.validate().is_err());
        }
    }
    #[test]
    fn fitted_grid_uses_the_last_pixel_with_integer_geometry() {
        let original = include_str!("../../studio-templates/legacy-v0.8/project.toml");
        let mut s = Scene::parse(original).unwrap();
        assert!(!s.canvas.grid.fit);
        s.canvas.grid.size = 80;
        s.canvas.grid.fit = true;
        s.components.truncate(1);
        let c = &mut s.components[0];
        c.x = 1919.;
        c.y = 461.;
        c.width = 80.;
        c.height = 80.;
        s.snap_to_grid();
        s.validate().unwrap();
        let c = &s.components[0];
        assert_eq!((c.x, c.y, c.width, c.height), (1840., 385., 80., 77.));
        assert_eq!(c.y + c.height, 462.);
        assert_eq!(c.x + c.width, 1920.);
        let out = Scene::parse(&rewrite(original, &s).unwrap()).unwrap();
        assert!(out.canvas.grid.fit);
        for size in [8, 20, 37, 40, 80, 160, 256] {
            for gap in [0, 6, 8, 64] {
                s.canvas.grid.size = size;
                s.canvas.grid.gap = gap;
                let c = &mut s.components[0];
                c.x = 0.;
                c.y = 0.;
                c.width = 1920.;
                c.height = 462.;
                s.snap_to_grid();
                s.validate().unwrap();
                assert_eq!(s.components[0].width, 1920.);
                assert_eq!(s.components[0].height, 462.);
                let c = &mut s.components[0];
                c.x = 1919.;
                c.y = 461.;
                c.width = 8.;
                c.height = 8.;
                s.snap_to_grid();
                s.validate().unwrap();
                let before = serde_json::to_value(&s).unwrap();
                s.snap_to_grid();
                assert_eq!(serde_json::to_value(&s).unwrap(), before);
                let c = &s.components[0];
                assert_eq!(c.x + c.width, 1920.);
                assert_eq!(c.y + c.height, 462.);
            }
        }
    }
    #[test]
    fn colors_are_strict() {
        assert_eq!(color("#11223380").unwrap(), [17, 34, 51, 128]);
        assert!(color("#🦀000").is_err());
    }
}
