use super::{lua::SceneVm, model::color, project::Bundle};
use anyhow::{bail, ensure, Context, Result};
use fontdue::{Font, FontSettings, Metrics};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    sync::{Arc, OnceLock},
};
use tiny_skia::*;

pub struct Renderer {
    font: Font,
    glyphs: HashMap<(char, u32), (Metrics, Vec<u8>)>,
    images: HashMap<String, Pixmap>,
    image_order: VecDeque<String>,
    glass: HashMap<(u64, String), (image::RgbaImage, Pixmap)>,
    glass_revisions: Vec<u64>,
    pub gpu: super::gpu_glass::Glass,
    gpu_glass: HashMap<(u64, String), Pixmap>,
}
/// Keep MiSans for ordinary text; load the bundled fallback only on a missing glyph.
fn font_for(primary: &Font, ch: char) -> &Font {
    if primary.has_glyph(ch) {
        return primary;
    }
    static FALLBACK: OnceLock<Font> = OnceLock::new();
    let fallback = FALLBACK.get_or_init(|| {
        Font::from_bytes(
            include_bytes!("../../studio-assets/fonts/NotoSansSC.ttf") as &[u8],
            FontSettings::default(),
        )
        .expect("bundled Noto Sans SC font")
    });
    if fallback.has_glyph(ch) {
        fallback
    } else {
        primary
    }
}
/// Clockwise physical output rotation. Editor/snapshots retain logical coordinates.
pub fn rotate_output(pm: &Pixmap, degrees: u16) -> Pixmap {
    let (w, h) = (pm.width(), pm.height());
    let (ow, oh) = if degrees == 90 || degrees == 270 {
        (h, w)
    } else {
        (w, h)
    };
    let mut out = Pixmap::new(ow, oh).unwrap();
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = match degrees {
                90 => (h - 1 - y, x),
                180 => (w - 1 - x, h - 1 - y),
                270 => (y, w - 1 - x),
                _ => (x, y),
            };
            let src = ((y * w + x) * 4) as usize;
            let dst = ((dy * ow + dx) * 4) as usize;
            out.data_mut()[dst..dst + 4].copy_from_slice(&pm.data()[src..src + 4]);
        }
    }
    out
}
pub struct Rendered {
    pub pixmap: Pixmap,
    pub errors: Vec<String>,
}
#[derive(Clone, Copy)]
struct Marquee {
    elapsed: f32,
    speed: f32,
    pause: f32,
}
impl Marquee {
    fn offset(self, distance: f32) -> f32 {
        if distance <= 0. {
            return 0.;
        }
        let travel = distance / self.speed;
        let phase = self.elapsed.max(0.).rem_euclid(2. * (travel + self.pause));
        if phase < self.pause {
            0.
        } else if phase < self.pause + travel {
            (phase - self.pause) * self.speed
        } else if phase < 2. * self.pause + travel {
            distance
        } else {
            (distance - (phase - 2. * self.pause - travel) * self.speed).max(0.)
        }
    }
}
impl Renderer {
    pub fn new() -> Result<Self> {
        let font = Font::from_bytes(
            include_bytes!("../../studio-assets/fonts/MiSans-Regular.ttf") as &[u8],
            FontSettings::default(),
        )
        .map_err(|e| anyhow::anyhow!("Font: {e}"))?;
        Ok(Self {
            font,
            glyphs: HashMap::new(),
            images: HashMap::new(),
            image_order: VecDeque::new(),
            glass: HashMap::new(),
            glass_revisions: Vec::new(),
            gpu: super::gpu_glass::Glass::default(),
            gpu_glass: HashMap::new(),
        })
    }
    pub fn image_cache_bytes(&self) -> usize {
        self.images.values().map(|image| image.data().len()).sum()
    }
    pub fn configure_gpu(&mut self, mode: super::acceleration::Gpu) {
        self.gpu.configure(mode);
        // A settings change must not reuse the other backend's idle surface.
        self.gpu_glass.clear();
        self.glass.clear();
    }
    pub fn render(
        &mut self,
        vm: &SceneVm,
        bundle: &Bundle,
        data: &BTreeMap<String, Value>,
        elapsed: f64,
        dt: f64,
    ) -> Result<Rendered> {
        let mut pm = Pixmap::new(vm.scene.canvas.width, vm.scene.canvas.height)
            .context("Pixmap allocation failed")?;
        let c = color(
            vm.scene
                .theme
                .as_ref()
                .map(|t| {
                    super::theme::palette(&t.palette)
                        .unwrap()
                        .background
                        .as_str()
                })
                .unwrap_or(&vm.scene.canvas.background),
        )?;
        pm.fill(Color::from_rgba8(c[0], c[1], c[2], c[3]));
        let mut glass_revision=0;
        if vm.widgets.iter().any(|w| w.instance.frosted_glass && w.instance.visible) {
            use std::hash::{Hash, Hasher};
            let mut revision=std::collections::hash_map::DefaultHasher::new();
            bundle.source.hash(&mut revision); bundle.scripts.hash(&mut revision); bundle.assets.hash(&mut revision);
            glass_revision=revision.finish();
            // The engine alternates editable preview and frozen playback bundles.
            if !self.glass_revisions.contains(&glass_revision) {
                self.glass_revisions.push(glass_revision);
                if self.glass_revisions.len()>2 {self.glass_revisions.remove(0);}
                self.glass.retain(|(revision,_),_|self.glass_revisions.contains(revision));
                self.gpu_glass.retain(|(revision,_),_|self.glass_revisions.contains(revision));
            }
        }
        let freeze_backdrop=dt>=0.8/vm.scene.render.idle_fps as f64 && !vm.animated();
        let mut errors = Vec::new();
        let mut count = 0;
        for widget in &vm.widgets {
            let i = &widget.instance;
            if !i.visible {
                continue;
            }
            let mut layer = Pixmap::new(i.width.ceil() as u32, i.height.ceil() as u32)
                .context("Layer allocation failed")?;
            if let Some(bg) = i
                .background
                .as_ref()
                .or(widget.descriptor.default_background.as_ref())
                .or(widget.theme.as_ref().map(|p| &p.card))
            {
                let mut c = color(bg)?;
                if let Some(p) = &widget.theme {
                    let alpha = c[3];
                    c = color(&p.card)?;
                    c[3] = alpha;
                }
                if i.frosted_glass {
                    let key=(glass_revision,i.id.clone());
                    if !freeze_backdrop || !self.gpu_glass.contains_key(&key) {
                        if let Some(surface)=self.gpu.surface(&pm,&layer,i.x,i.y,c) {
                            self.gpu_glass.insert(key.clone(),surface);
                        } else {
                            self.gpu_glass.remove(&key);
                        }
                    }
                    if let Some(surface)=self.gpu_glass.get(&key) {
                        layer=surface.clone();
                    } else {
                    if !freeze_backdrop || !self.glass.contains_key(&key) {
                        let (sw,sh)=(pm.width().div_ceil(4),pm.height().div_ceil(4));
                        let mut sample=image::RgbaImage::new(sw,sh);
                        // Average each 4×4 block before blurring at one quarter resolution.
                        for y in 0..sh { for x in 0..sw {
                            let mut sum=[0_u32;4]; let mut count=0;
                            for sy in y*4..((y+1)*4).min(pm.height()) { for sx in x*4..((x+1)*4).min(pm.width()) {
                                let offset=((sy*pm.width()+sx)*4) as usize;
                                for (s,v) in sum.iter_mut().zip(&pm.data()[offset..offset+4]) {*s+=*v as u32;} count+=1;
                            }}
                            sample.put_pixel(x,y,image::Rgba(sum.map(|v|(v/count) as u8)));
                        }}
                        if self.glass.get(&key).is_none_or(|(previous,_)|previous!=&sample) {
                            let blurred=image::imageops::blur(&sample,3.);
                            let blurred=Pixmap::from_vec(blurred.into_raw(),IntSize::from_wh(sw,sh).unwrap()).unwrap();
                            self.glass.insert(key.clone(),(sample,blurred));
                        }
                    }
                    let blurred=&self.glass[&key].1;
                    layer.draw_pixmap(0,0,blurred.as_ref(),&PixmapPaint{opacity:c[3] as f32/255.,quality:FilterQuality::Bilinear,..Default::default()},
                        Transform::from_row(pm.width() as f32/blurred.width() as f32,0.,0.,pm.height() as f32/blurred.height() as f32,-i.x,-i.y),None);
                    let mut tint=Paint::default();tint.set_color_rgba8(c[0],c[1],c[2],(c[3] as f32*0.35) as u8);
                    layer.fill_rect(Rect::from_xywh(0.,0.,i.width,i.height).unwrap(),&tint,Transform::identity(),None);
                    }
                } else { layer.fill(Color::from_rgba8(c[0], c[1], c[2], c[3])); }
            }
            let result = (|| -> Result<()> {
                let nodes = widget.nodes(data, elapsed, dt)?;
                self.nodes(&mut layer, &nodes, bundle, 0., 0., 0, &mut count)
            })();
            if let Err(e) = result {
                errors.push(format!("{}: {e:#}", i.id));
                layer.fill(Color::from_rgba8(38, 22, 28, 255));
                self.text(
                    &mut layer,
                    14.,
                    14.,
                    18.,
                    "组件错误 · 查看诊断",
                    [255, 160, 160, 255],
                    i.width - 28.,
                    "left",
                    false,
                    None,
                    None,
                );
            }
            if vm.scene.theme.is_some() || i.corner_radii.is_some() {
                let selection = vm.scene.theme.as_ref();
                let inset = if selection.is_some_and(|s| s.style == super::theme::Style::Metro)
                    && vm.scene.canvas.grid.mode != super::model::GridMode::Logical
                {
                    3.
                } else {
                    0.
                };
                let radius = if selection.is_some_and(|s| s.style == super::theme::Style::Macos) {
                    (i.height * 0.18).min(24.)
                } else {
                    0.
                };
                let width = i.width - 2. * inset;
                let height = i.height - 2. * inset;
                let mut radii = i.corner_radii.unwrap_or([radius; 4]);
                if i.corner_radii.is_some() {
                    // Scale all corners together when adjacent arcs would overlap.
                    let scale = [
                        (radii[0] + radii[1], width),
                        (radii[3] + radii[2], width),
                        (radii[0] + radii[3], height),
                        (radii[1] + radii[2], height),
                    ]
                    .into_iter()
                    .fold(1_f32, |scale, (sum, limit)| {
                        if sum > 0. {
                            scale.min(limit / sum)
                        } else {
                            scale
                        }
                    });
                    radii = radii.map(|r| r * scale);
                }
                let path = rounded(inset, inset, width, height, radii);
                let mut mask =
                    Mask::new(layer.width(), layer.height()).context("Card mask allocation")?;
                mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
                layer.apply_mask(&mask);
                if selection.is_some_and(|s| s.style == super::theme::Style::Macos) && i.show_border
                {
                    let c = color(&widget.theme.as_ref().unwrap().foreground)?;
                    let mut paint = Paint::default();
                    paint.set_color_rgba8(c[0], c[1], c[2], 20);
                    layer.stroke_path(
                        &path,
                        &paint,
                        &Stroke {
                            width: 1.,
                            ..Default::default()
                        },
                        Transform::identity(),
                        None,
                    );
                }
            }
            pm.draw_pixmap(
                i.x.round() as i32,
                i.y.round() as i32,
                layer.as_ref(),
                &PixmapPaint {
                    opacity: i.opacity,
                    ..PixmapPaint::default()
                },
                Transform::identity(),
                None,
            );
        }
        Ok(Rendered { pixmap: pm, errors })
    }
    fn nodes(
        &mut self,
        pm: &mut Pixmap,
        nodes: &[Value],
        bundle: &Bundle,
        ox: f32,
        oy: f32,
        depth: usize,
        count: &mut usize,
    ) -> Result<()> {
        ensure!(depth <= 12, "Node nesting too deep");
        for n in nodes {
            *count += 1;
            ensure!(*count <= 4096, "Scene node limit exceeded");
            let kind = n
                .get("type")
                .and_then(Value::as_str)
                .context("Node requires type")?;
            let x = number(n, "x", 0.)? + ox;
            let y = number(n, "y", 0.)? + oy;
            let w = number(n, "width", 0.)?;
            let h = number(n, "height", 0.)?;
            ensure!(
                w >= 0.
                    && h >= 0.
                    && w <= 8192.
                    && h <= 8192.
                    && x.abs() <= 16384.
                    && y.abs() <= 16384.,
                "Invalid node geometry"
            );
            let mut paint = Paint::default();
            paint.anti_alias = true;
            let c = color(
                n.get("fill")
                    .or_else(|| n.get("color"))
                    .and_then(Value::as_str)
                    .unwrap_or("#E8E8EC"),
            )?;
            paint.set_color_rgba8(c[0], c[1], c[2], c[3]);
            if let Some(values) = n.get("gradient") {
                let values = values
                    .as_array()
                    .context("gradient must be a color array")?;
                ensure!(values.len() == 2, "gradient needs two colors");
                let mut stops = Vec::new();
                for (index, value) in values.iter().enumerate() {
                    let c = color(value.as_str().context("gradient color must be a string")?)?;
                    stops.push(GradientStop::new(
                        index as f32,
                        Color::from_rgba8(c[0], c[1], c[2], c[3]),
                    ));
                }
                if let Some(shader) = LinearGradient::new(
                    Point::from_xy(x, y),
                    Point::from_xy(x + w.max(1.), y + h.max(1.)),
                    stops,
                    SpreadMode::Pad,
                    Transform::identity(),
                ) {
                    paint.shader = shader;
                }
            }
            match kind {
                "group" => {
                    let children = n
                        .get("children")
                        .and_then(Value::as_array)
                        .context("group.children must be array")?;
                    self.nodes(pm, children, bundle, x, y, depth + 1, count)?;
                }
                "rect" | "circle" => {
                    if w < 0.01 || h < 0.01 {
                        continue;
                    }
                    let path = if kind == "circle" {
                        PathBuilder::from_oval(Rect::from_xywh(x, y, w, h).context("Bad oval")?)
                            .context("Bad oval")?
                    } else {
                        rounded(
                            x,
                            y,
                            w,
                            h,
                            [number(n, "radius", 0.)?.max(0.).min(w / 2.).min(h / 2.); 4],
                        )
                    };
                    pm.fill_path(
                        &path,
                        &paint,
                        FillRule::Winding,
                        Transform::identity(),
                        None,
                    );
                    if let Some(s) = n.get("stroke").and_then(Value::as_str) {
                        let c = color(s)?;
                        paint.set_color_rgba8(c[0], c[1], c[2], c[3]);
                        pm.stroke_path(
                            &path,
                            &paint,
                            &Stroke {
                                width: number(n, "stroke_width", 1.)?.clamp(0.1, 100.),
                                ..Default::default()
                            },
                            Transform::identity(),
                            None,
                        );
                    }
                }
                "ring" => {
                    if w < 1. || h < 1. {
                        continue;
                    }
                    let thickness = number(n, "thickness", 8.)?.clamp(1., w.min(h) / 2.);
                    let r = (w.min(h) - thickness) / 2.;
                    let cx = x + w / 2.;
                    let cy = y + h / 2.;
                    let stroke = Stroke {
                        width: thickness,
                        line_cap: LineCap::Round,
                        ..Default::default()
                    };
                    let circle = PathBuilder::from_circle(cx, cy, r).context("Invalid ring")?;
                    let mut track = Paint::default();
                    let tc = color(
                        n.get("track_color")
                            .and_then(Value::as_str)
                            .unwrap_or("#2C2C34"),
                    )?;
                    track.set_color_rgba8(tc[0], tc[1], tc[2], tc[3]);
                    pm.stroke_path(&circle, &track, &stroke, Transform::identity(), None);
                    let frac = number(n, "fraction", 0.)?.clamp(0., 1.);
                    if frac > 0.0001 {
                        let mut pb = PathBuilder::new();
                        let steps = (frac * 160.).ceil().max(2.) as usize;
                        for j in 0..=steps {
                            let a = -std::f32::consts::FRAC_PI_2
                                + std::f32::consts::TAU * frac * j as f32 / steps as f32;
                            let (px, py) = (cx + r * a.cos(), cy + r * a.sin());
                            if j == 0 {
                                pb.move_to(px, py)
                            } else {
                                pb.line_to(px, py)
                            }
                        }
                        if let Some(p) = pb.finish() {
                            pm.stroke_path(&p, &paint, &stroke, Transform::identity(), None);
                        }
                    }
                }
                "text" => {
                    let text = n
                        .get("text")
                        .and_then(Value::as_str)
                        .context("text must be a string")?;
                    ensure!(text.chars().count() <= 4096, "Text too long");
                    self.text(
                        pm,
                        x,
                        y,
                        number(n, "font_size", 22.)?.clamp(6., 240.),
                        text,
                        c,
                        if w > 0. { w } else { pm.width() as f32 - x },
                        n.get("align").and_then(Value::as_str).unwrap_or("left"),
                        n.get("wrap").and_then(Value::as_bool).unwrap_or(false),
                        if n.get("overflow").and_then(Value::as_str) == Some("marquee") {
                            Some(Marquee {
                                elapsed: number(n, "scroll_elapsed", 0.)?,
                                speed: number(n, "scroll_speed", 32.)?.clamp(8., 120.),
                                pause: number(n, "scroll_pause", 2.)?.clamp(0., 10.),
                            })
                        } else {
                            None
                        },
                        if n.get("valign").and_then(Value::as_str) == Some("middle") && h > 0. {
                            Some(h)
                        } else {
                            None
                        },
                    );
                }
                "line" | "path" => {
                    let points = n
                        .get("points")
                        .and_then(Value::as_array)
                        .context("points must be an array")?;
                    ensure!(points.len() <= 2048, "Too many path points");
                    let mut pb = PathBuilder::new();
                    for (j, p) in points.iter().enumerate() {
                        let a = p.as_array().context("Point must be [x,y]")?;
                        ensure!(a.len() == 2, "Invalid point");
                        let px = a[0].as_f64().context("Invalid point x")? as f32 + x;
                        let py = a[1].as_f64().context("Invalid point y")? as f32 + y;
                        ensure!(
                            px.is_finite()
                                && py.is_finite()
                                && px.abs() < 16384.
                                && py.abs() < 16384.,
                            "Invalid point range"
                        );
                        if j == 0 {
                            pb.move_to(px, py)
                        } else {
                            pb.line_to(px, py)
                        }
                    }
                    if let Some(p) = pb.finish() {
                        pm.stroke_path(
                            &p,
                            &paint,
                            &Stroke {
                                width: number(n, "thickness", 2.)?.clamp(0.1, 100.),
                                ..Default::default()
                            },
                            Transform::identity(),
                            None,
                        );
                    }
                }
                "image" => {
                    let inline = n.get("data_uri").and_then(Value::as_str);
                    let decoded;
                    let (asset, bytes) = if let Some(uri) = inline {
                        decoded = super::cover::decode_uri(uri)?;
                        ("runtime-cover", decoded.as_slice())
                    } else {
                        let asset = n
                            .get("asset")
                            .and_then(Value::as_str)
                            .context("image.asset missing")?;
                        let builtin: Option<&[u8]> = match asset {
                            "builtin/agents/codex.png" => {
                                Some(include_bytes!("../../studio-assets/agents/codex.png"))
                            }
                            "builtin/agents/codex-dark.png" => {
                                Some(include_bytes!("../../studio-assets/agents/codex-dark.png"))
                            }
                            "builtin/agents/kimi.png" => {
                                Some(include_bytes!("../../studio-assets/agents/kimi.png"))
                            }
                            "builtin/agents/kimi-light.png" => {
                                Some(include_bytes!("../../studio-assets/agents/kimi-light.png"))
                            }
                            "builtin/agents/kimi-dark.png" => {
                                Some(include_bytes!("../../studio-assets/agents/kimi-dark.png"))
                            }
                            "builtin/agents/claude.png" => {
                                Some(include_bytes!("../../studio-assets/agents/claude.png"))
                            }
                            "builtin/agents/cursor.png" => {
                                Some(include_bytes!("../../studio-assets/agents/cursor.png"))
                            }
                            _ => None,
                        };
                        (
                            asset,
                            if asset.starts_with(super::pet::BUILTIN_PREFIX) {
                                super::pet::builtin_asset(asset)
                            } else {
                                bundle.assets.get(asset).map(Vec::as_slice).or(builtin)
                            }.with_context(|| format!("Asset missing: {asset}"))?,
                        )
                    };
                    // Cache key includes content, so applied snapshots cannot see draft asset changes.
                    use std::hash::{Hash, Hasher};
                    let mut hasher = std::collections::hash_map::DefaultHasher::new();
                    bytes.hash(&mut hasher);
                    let key = format!("{asset}:{}", hasher.finish());
                    if !self.images.contains_key(&key) {
                        if inline.is_some()
                            && self
                                .images
                                .keys()
                                .filter(|k| k.starts_with("runtime-cover:"))
                                .count()
                                >= 8
                        {
                            self.images.retain(|k, _| !k.starts_with("runtime-cover:"));
                        }

                        let reader = image::ImageReader::new(std::io::Cursor::new(bytes))
                            .with_guessed_format()?;
                        let mut limits = image::Limits::default();
                        limits.max_image_width = Some(if inline.is_some() { 512 } else { 4096 });
                        limits.max_image_height = Some(if inline.is_some() { 512 } else { 4096 });
                        limits.max_alloc = Some(if inline.is_some() {
                            4 * 1024 * 1024
                        } else {
                            64 * 1024 * 1024
                        });
                        let mut reader = reader;
                        reader.limits(limits);
                        let im = reader.decode()?.to_rgba8();
                        let (iw, ih) = im.dimensions();
                        let mut raw = im.into_raw();
                        for px in raw.chunks_exact_mut(4) {
                            for k in 0..3 {
                                px[k] = ((px[k] as u16 * px[3] as u16 + 127) / 255) as u8;
                            }
                        }
                        // Reuse the image cache with eight recent pet frames and a 64MiB total bound.
                        while self.images.values().map(|p| p.data().len()).sum::<usize>() + raw.len() > 64 * 1024 * 1024
                            || (asset.starts_with("pets/") && self.images.keys().filter(|k| k.starts_with("pets/")).count() >= 8) {
                            let old = self.image_order.pop_front().context("Image exceeds cache budget")?;
                            self.images.remove(&old);
                        }
                        self.images.insert(
                            key.clone(),
                            Pixmap::from_vec(raw, IntSize::from_wh(iw, ih).context("Empty image")?)
                                .context("Invalid image")?,
                        );
                    }
                    self.image_order.retain(|old| old != &key && self.images.contains_key(old));
                    self.image_order.push_back(key.clone());
                    let im = &self.images[&key];
                    if w == 0. || h == 0. {
                        continue;
                    }
                    let cover = n.get("fit").and_then(Value::as_str) == Some("cover");
                    let (cx, cy, cw, ch) = if let Some(crop) = n.get("crop") {
                        let crop: [u32; 4] = serde_json::from_value(crop.clone()).context("Image crop must be [x,y,width,height]")?;
                        let [cx, cy, cw, ch] = crop;
                        ensure!(cw > 0 && ch > 0 && cx as u64 + cw as u64 <= im.width() as u64 && cy as u64 + ch as u64 <= im.height() as u64, "Image crop outside source");
                        (cx as f32, cy as f32, cw as f32, ch as f32)
                    } else { (0., 0., im.width() as f32, im.height() as f32) };
                    let s = if cover {
                        (w / cw).max(h / ch)
                    } else {
                        (w / cw).min(h / ch)
                    };
                    let bounds = if cover { Rect::from_xywh(x, y, w, h) }
                        else { Rect::from_xywh(x + (w-cw*s)/2., y + (h-ch*s)/2., cw*s, ch*s) }.context("Image bounds")?;
                    // Oversized pet cover geometry remains bottom-anchored, but its
                    // image-area clip must exclude the status footer. Parent-local
                    // coordinates also work inside groups; component layers bound the rest.
                    let bounds = if let Some(clip) = n.get("clip") {
                        let [left, top, width, height]: [f32; 4] = serde_json::from_value(clip.clone()).context("Image clip must be [x,y,width,height]")?;
                        ensure!([left,top,width,height].iter().all(|v| v.is_finite() && v.abs() <= 16384.) && width > 0. && height > 0., "Invalid image clip");
                        let Some(bounds) = bounds.intersect(&Rect::from_xywh(ox+left,oy+top,width,height).context("Image clip bounds")?) else { continue; };
                        bounds
                    } else { bounds };
                    let mut mask = Mask::new(pm.width(), pm.height()).context("Mask allocation")?;
                    mask.fill_path(&PathBuilder::from_rect(bounds), FillRule::Winding, true, Transform::identity());
                    let tx = x + (w - cw * s) / 2. - cx*s;
                    let ty = y + (h - ch * s) / 2. - cy*s;
                    pm.draw_pixmap(
                        0,
                        0,
                        im.as_ref(),
                        &PixmapPaint {
                            quality: FilterQuality::Bilinear,
                            ..Default::default()
                        },
                        Transform::from_row(s, 0., 0., s, tx, ty),
                        Some(&mask),
                    );
                }
                _ => bail!("Unknown drawing node: {kind}"),
            }
        }
        Ok(())
    }
    fn text(
        &mut self,
        pm: &mut Pixmap,
        x: f32,
        y: f32,
        size: f32,
        text: &str,
        c: [u8; 4],
        width: f32,
        align: &str,
        wrap: bool,
        marquee: Option<Marquee>,
        center_height: Option<f32>,
    ) {
        if self.glyphs.len() > 8192 {
            self.glyphs.clear();
        }
        let size_key = (size * 10.).round() as u32;
        let measure = |s: &str, font: &Font| {
            s.chars()
                .map(|ch| font_for(font, ch).metrics(ch, size).advance_width)
                .sum::<f32>()
        };
        let marquee = marquee.filter(|_| !wrap);
        let mut lines = Vec::new();
        if marquee.is_some() {
            lines.push(text.replace(['\r', '\n'], " "));
        } else {
            for line in text.lines() {
                let mut current = String::new();
                for ch in line.chars() {
                    let mut candidate = current.clone();
                    candidate.push(ch);
                    if measure(&candidate, &self.font) > width.max(1.) {
                        if wrap {
                            lines.push(std::mem::take(&mut current));
                            current.push(ch);
                        } else {
                            while !current.is_empty()
                                && measure(&(current.clone() + "…"), &self.font) > width
                            {
                                current.pop();
                            }
                            current.push('…');
                            break;
                        }
                    } else {
                        current.push(ch);
                    }
                }
                lines.push(current);
            }
        }
        let ascent = self
            .font
            .horizontal_line_metrics(size)
            .map(|m| m.ascent)
            .unwrap_or(size);
        // Center the visible glyph bounds, rather than the font's line box.
        let bounds = if center_height.is_some() {
            lines
                .iter()
                .map(|line| ink_bounds(&self.font, line, size))
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let block_top = bounds
            .iter()
            .enumerate()
            .filter_map(|(ln, b)| b.map(|b| b.2 + ln as f32 * size * 1.3))
            .reduce(f32::min);
        let block_bottom = bounds
            .iter()
            .enumerate()
            .filter_map(|(ln, b)| b.map(|b| b.3 + ln as f32 * size * 1.3))
            .reduce(f32::max);
        let first_baseline = match (center_height, block_top, block_bottom) {
            (Some(height), Some(top), Some(bottom)) => y + (height - (bottom - top)) / 2. - top,
            _ => y + ascent,
        };
        for (ln, line) in lines.iter().enumerate() {
            let tw = measure(line, &self.font);
            let scroll = marquee.filter(|_| tw > width);
            let mut pen = x + if let Some(m) = scroll {
                -m.offset(tw - width)
            } else {
                match align {
                    "center" => match bounds.get(ln).copied().flatten() {
                        Some((left, right, _, _)) => (width - (right - left)) / 2. - left,
                        None => (width - tw) / 2.,
                    },
                    "right" => width - tw,
                    _ => 0.,
                }
            };
            let baseline = first_baseline + ln as f32 * size * 1.3;
            if baseline > pm.height() as f32 + size {
                break;
            }
            for ch in line.chars() {
                let (m, bm) = self
                    .glyphs
                    .entry((ch, size_key))
                    .or_insert_with(|| font_for(&self.font, ch).rasterize(ch, size));
                let gx = pen.round() as i32 + m.xmin;
                let gy = baseline.round() as i32 - m.ymin - m.height as i32;
                let pw = pm.width() as i32;
                let ph = pm.height() as i32;
                let left = if marquee.is_some() { x.max(0.) } else { 0. };
                let right = if marquee.is_some() {
                    (x + width).min(pw as f32)
                } else {
                    pw as f32
                };
                if gx as f32 > right + size {
                    break;
                }
                if (gx + m.width as i32) as f32 <= left {
                    pen += m.advance_width;
                    continue;
                }
                for row in 0..m.height {
                    for col in 0..m.width {
                        let (px, py) = (gx + col as i32, gy + row as i32);
                        if px < 0 || py < 0 || px >= pw || py >= ph {
                            continue;
                        }
                        if (px as f32 + 0.5) < left || (px as f32 + 0.5) >= right {
                            continue;
                        }
                        let a = bm[row * m.width + col] as u32 * c[3] as u32 / 255;
                        if a == 0 {
                            continue;
                        }
                        let inv = 255 - a;
                        let d = &mut pm.data_mut()[((py * pw + px) * 4) as usize..][..4];
                        for k in 0..3 {
                            d[k] = ((c[k] as u32 * a + d[k] as u32 * inv + 127) / 255) as u8;
                        }
                        d[3] = (a + (d[3] as u32 * inv + 127) / 255) as u8;
                    }
                }
                pen += m.advance_width;
            }
        }
    }
}
fn ink_bounds(font: &Font, text: &str, size: f32) -> Option<(f32, f32, f32, f32)> {
    let mut bounds: Option<(f32, f32, f32, f32)> = None;
    let mut pen = 0.;
    for ch in text.chars() {
        let m = font_for(font, ch).metrics(ch, size);
        if m.width > 0 && m.height > 0 {
            let left = pen + m.xmin as f32;
            let right = left + m.width as f32;
            let top = -(m.ymin as f32) - m.height as f32;
            let bottom = -(m.ymin as f32);
            bounds = Some(match bounds {
                Some((l, r, t, b)) => (l.min(left), r.max(right), t.min(top), b.max(bottom)),
                None => (left, right, top, bottom),
            });
        }
        pen += m.advance_width;
    }
    bounds
}
fn number(v: &Value, key: &str, default: f32) -> Result<f32> {
    let n = match v.get(key) {
        Some(v) => v
            .as_f64()
            .with_context(|| format!("{key} must be numeric"))? as f32,
        None => default,
    };
    ensure!(n.is_finite(), "Non-finite number: {key}");
    Ok(n)
}
fn rounded(x: f32, y: f32, w: f32, h: f32, [tl, tr, br, bl]: [f32; 4]) -> tiny_skia::Path {
    let mut p = PathBuilder::new();
    p.move_to(x + tl, y);
    p.line_to(x + w - tr, y);
    p.quad_to(x + w, y, x + w, y + tr);
    p.line_to(x + w, y + h - br);
    p.quad_to(x + w, y + h, x + w - br, y + h);
    p.line_to(x + bl, y + h);
    p.quad_to(x, y + h, x, y + h - bl);
    p.line_to(x, y + tl);
    p.quad_to(x, y, x + tl, y);
    p.close();
    p.finish().unwrap()
}
pub fn framebuffer(pm: &Pixmap) -> crate::Framebuffer {
    let mut fb = crate::Framebuffer::new(crate::Resolution::new(pm.width(), pm.height()));
    for (src, dst) in pm
        .data()
        .chunks_exact(4)
        .zip(fb.as_bytes_mut().chunks_exact_mut(3))
    {
        dst.copy_from_slice(&src[..3]);
    }
    fb
}
pub fn jpeg(pm: &Pixmap, quality: u8) -> Result<Arc<Vec<u8>>> {
    let fb = framebuffer(pm);
    for q in [
        quality,
        quality.min(75),
        quality.min(55),
        quality.min(35),
        20,
    ] {
        match fb.to_jpeg(q) {
            Ok(v) => return Ok(Arc::new(v)),
            Err(crate::LcdError::FrameTooLarge(_)) => continue,
            Err(e) => return Err(e.into()),
        }
    }
    bail!("Frame still exceeds 450000 bytes at minimum JPEG quality")
}
pub fn png(pm: &Pixmap) -> Result<Vec<u8>> {
    Ok(pm.encode_png()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::model::{Scene, SizeVariant};
    use serde_json::json;
    #[test]
    fn ring_raster_clamps_fraction_and_thickness_and_starts_clockwise_at_twelve() {
        let mut renderer = Renderer::new().unwrap();
        let bundle = Bundle::zen();
        let mut raster = |fraction: f64, thickness: f64| {
            let mut pm = Pixmap::new(100, 100).unwrap();
            renderer.nodes(&mut pm, &[json!({"type":"ring","x":10,"y":10,"width":80,"height":80,"fraction":fraction,"thickness":thickness,"color":"#7AC6FF"})], &bundle, 0., 0., 0, &mut 0).unwrap();
            pm
        };
        assert_eq!(raster(-1., 8.).data(), raster(0., 8.).data());
        assert_eq!(raster(2., 8.).data(), raster(1., 8.).data());
        assert_eq!(raster(0.5, -10.).data(), raster(0.5, 1.).data());
        assert_eq!(raster(0.5, 100.).data(), raster(0.5, 40.).data());
        let quarter = raster(0.25, 8.);
        for (x, y) in [(50,14),(86,50)] {
            let p=quarter.pixel(x,y).unwrap();
            assert_eq!((p.red(),p.green(),p.blue(),p.alpha()),(122,198,255,255));
        }
        for (x, y) in [(50,86),(14,50)] {
            let p=quarter.pixel(x,y).unwrap();
            assert_eq!((p.red(),p.green(),p.blue(),p.alpha()),(44,44,52,255));
        }
    }
    #[test]
    fn all_themes_render_and_style_switch_preserves_geometry_and_bindings() {
        let mut b = Bundle::zen();
        let mut s = Scene::parse(&b.source).unwrap();
        let before = serde_json::to_value(&s.components).unwrap();
        let mut renderer = Renderer::new().unwrap();
        for p in super::super::theme::palettes() {
            for style in [
                super::super::theme::Style::Macos,
                super::super::theme::Style::Metro,
            ] {
                s.theme = Some(super::super::theme::Selection {
                    palette: p.id.clone(),
                    style,
                });
                b.source = super::super::model::rewrite(&b.source, &s).unwrap();
                let vm = SceneVm::new(&b).unwrap();
                assert_eq!(serde_json::to_value(&vm.scene.components).unwrap(), before);
                let out = renderer.render(&vm, &b, &BTreeMap::new(), 0., 0.).unwrap();
                assert!(
                    out.errors.is_empty(),
                    "{} {:?}: {:?}",
                    p.id,
                    style,
                    out.errors
                );
                let color = color(&p.background).unwrap();
                let corner = out.pixmap.pixel(0, 0).unwrap();
                assert_eq!([corner.red(), corner.green(), corner.blue()], color[..3]);
            }
        }
        s.theme = Some(super::super::theme::Selection {
            palette: "not-a-palette".into(),
            style: super::super::theme::Style::Macos,
        });
        assert!(s.validate().is_err());
    }
    #[test]
    fn simple_tiles_share_one_background_and_keep_square_corners() {
        let mut b = Bundle::zen();
        let mut scene = Scene::parse(&b.source).unwrap();
        scene.canvas.grid.mode = super::super::model::GridMode::Pixel;
        scene.canvas.grid.enabled = false;
        scene.components.truncate(2);
        for (index, c) in scene.components.iter_mut().enumerate() {
            c.component = "test.tile".into();
            c.x = index as f32 * 100.;
            c.y = 0.;
            c.width = 80.;
            c.height = 80.;
            c.cell = None;
            c.props.clear();
            c.bindings.clear();
        }
        b.scripts.clear();
        b.scripts.insert("tile.lua".into(), r##"return {api_version=1,id="test.tile",name="tile",default_background="#121217",render=function(c) return {} end}"##.into());
        let mut renderer = Renderer::new().unwrap();
        for id in ["macos-light", "macos-dark", "catppuccin-mocha"] {
            scene.theme = Some(super::super::theme::Selection {
                palette: id.into(),
                style: super::super::theme::Style::Metro,
            });
            b.source = toml::to_string(&scene).unwrap();
            let vm = SceneVm::new(&b).unwrap();
            let out = renderer.render(&vm, &b, &BTreeMap::new(), 0., 0.).unwrap();
            assert!(out.errors.is_empty());
            let palette = super::super::theme::palette(id).unwrap();
            let card = color(&palette.card).unwrap();
            for (x, y) in [(4, 4), (75, 75), (104, 4), (175, 75)] {
                let pixel = out.pixmap.pixel(x, y).unwrap();
                assert_eq!([pixel.red(), pixel.green(), pixel.blue()], card[..3]);
            }
            let background = color(&palette.background).unwrap();
            for (x, y) in [(2, 4), (80, 40), (102, 4)] {
                let pixel = out.pixmap.pixel(x, y).unwrap();
                assert_eq!([pixel.red(), pixel.green(), pixel.blue()], background[..3]);
            }
        }
    }
    #[test]
    fn logical_gutters_are_visible_at_neighbors_and_all_screen_edges_in_every_style() {
        let mut b = Bundle::zen();
        let mut scene = Scene::parse(&b.source).unwrap();
        scene.canvas.width = 128;
        scene.canvas.height = 128;
        scene.canvas.grid.columns = 2;
        scene.canvas.grid.rows = 2;
        scene.canvas.grid.gap = 8;
        scene.components.truncate(4);
        for (index, c) in scene.components.iter_mut().enumerate() {
            c.component = "test.tile".into();
            c.cell = Some(super::super::model::CellRect {
                col: index as u32 % 2,
                row: index as u32 / 2,
                columns: 1,
                rows: 1,
            });
            c.props.clear();
            c.bindings.clear();
        }
        b.scripts.clear();
        b.scripts.insert("tile.lua".into(), r##"return {api_version=1,id="test.tile",name="tile",default_background="#121217",render=function(c) return {} end}"##.into());
        let mut renderer = Renderer::new().unwrap();
        for style in [
            None,
            Some(super::super::theme::Style::Macos),
            Some(super::super::theme::Style::Metro),
        ] {
            scene.theme = style.map(|style| super::super::theme::Selection {
                palette: "macos-dark".into(),
                style,
            });
            b.source = toml::to_string(&scene).unwrap();
            let vm = SceneVm::new(&b).unwrap();
            let out = renderer.render(&vm, &b, &BTreeMap::new(), 0., 0.).unwrap();
            assert!(out.errors.is_empty());
            let background = if style.is_some() {
                "#0a0a0c"
            } else {
                &scene.canvas.background
            };
            let background = color(background).unwrap();
            for n in (0..8).chain(60..68).chain(120..128) {
                for (x, y) in [(n, 32), (32, n)] {
                    let pixel = out.pixmap.pixel(x, y).unwrap();
                    assert_eq!([pixel.red(), pixel.green(), pixel.blue()], background[..3]);
                }
            }
            for (x, y) in [(8, 32), (68, 32), (32, 8), (32, 68)] {
                let pixel = out.pixmap.pixel(x, y).unwrap();
                assert_ne!([pixel.red(), pixel.green(), pixel.blue()], background[..3]);
            }
        }
    }
    #[test]
    fn rotation_maps_all_corners_without_losing_pixels() {
        let mut pm = Pixmap::new(3, 2).unwrap();
        for (i, p) in pm.pixels_mut().iter_mut().enumerate() {
            *p = Color::from_rgba8(i as u8 * 20, 0, 0, 255)
                .premultiply()
                .to_color_u8();
        }
        for (angle, expected) in [
            (0, vec![0, 20, 40, 60, 80, 100]),
            (90, vec![60, 0, 80, 20, 100, 40]),
            (180, vec![100, 80, 60, 40, 20, 0]),
            (270, vec![40, 100, 20, 80, 0, 60]),
        ] {
            let out = rotate_output(&pm, angle);
            assert_eq!(
                out.pixels().iter().map(|p| p.red()).collect::<Vec<_>>(),
                expected
            );
            let back = rotate_output(&out, (360 - angle) % 360);
            assert_eq!(back.data(), pm.data());
        }
    }
    #[test]
    fn agent_cards_select_attention_show_provider_and_render_all_sizes() {
        let mut b = Bundle::zen();
        b.source = include_str!("../../studio-templates/legacy-v0.8/project.toml").into();
        let mut scene = Scene::parse(&b.source).unwrap();
        scene.canvas.grid.enabled = false;
        let meta = super::super::lua::descriptors(&b).unwrap();
        let original = scene
            .components
            .iter()
            .find(|c| c.component == "agent.card")
            .unwrap()
            .clone();
        let mut values = BTreeMap::new();
        super::super::agents::insert(&mut values, &super::super::agents::demo());
        let mut renderer = Renderer::new().unwrap();
        for (variant, size) in &meta["agent.card"].sizes {
            let mut c = original.clone();
            c.x = 0.;
            c.y = 0.;
            c.width = size.width as f32;
            c.height = size.height as f32;
            c.variant = Some(*variant);
            c.props.clear();
            c.bindings = meta["agent.card"]
                .inputs
                .keys()
                .map(|k| (k.clone(), "@default".into()))
                .collect();
            scene.components = vec![c];
            b.source = toml::to_string(&scene).unwrap();
            let vm = SceneVm::new(&b).unwrap();
            let nodes = vm.widgets[0].nodes(&values, 0., 0.).unwrap();
            assert!(nodes.iter().any(|n| n["text"] == "等待授权"));
            assert!(nodes
                .iter()
                .any(|n| n["fill"] == "#F4BC58" || n["color"] == "#F4BC58"));
            assert!(renderer
                .render(&vm, &b, &values, 0., 0.)
                .unwrap()
                .errors
                .is_empty());
        }
        scene.components[0]
            .props
            .insert("provider".into(), json!("DSH"));
        scene.components[0]
            .props
            .insert("status_color".into(), json!(false));
        b.source = toml::to_string(&scene).unwrap();
        let vm = SceneVm::new(&b).unwrap();
        let nodes = vm.widgets[0].nodes(&values, 0., 0.).unwrap();
        assert!(nodes.iter().any(|n| n["text"] == "执行中"));
        assert!(!nodes
            .iter()
            .any(|n| n["fill"] == "#F4BC58" || n["color"] == "#F4BC58"));
    }
    #[test]
    fn agent_cards_prompt_for_missing_hooks_without_hiding_normal_status() {
        let mut bundle = Bundle::zen();
        let mut scene = Scene::parse(&bundle.source).unwrap();
        scene.canvas.grid.mode = super::super::model::GridMode::Pixel;
        scene.canvas.grid.enabled = false;
        let mut component = scene
            .components
            .iter()
            .find(|c| c.component == "agent.card")
            .unwrap()
            .clone();
        component.x = 0.;
        component.y = 0.;
        component.cell = None;
        component.props.clear();
        component.props.insert("provider".into(), json!("Codex"));
        component.bindings = BTreeMap::from([("agents".into(), "@default".into())]);
        let mut renderer = Renderer::new().unwrap();
        for (width, height, variant) in [
            (80., 40., SizeVariant::Nano),
            (160., 80., SizeVariant::Mini),
            (320., 160., SizeVariant::Normal),
            (480., 320., SizeVariant::Large),
        ] {
            component.width = width;
            component.height = height;
            component.variant = Some(variant);
            scene.components = vec![component.clone()];
            bundle.source = toml::to_string(&scene).unwrap();
            let vm = SceneVm::new(&bundle).unwrap();
            for state in ["not_installed", "configured", "connected", "not_required"] {
                let values = BTreeMap::from([(
                    "agents.snapshots".into(),
                    json!([{"name":"Codex","state":"running","status":"执行中","detail":"继续显示当前任务","hook_status":state}]),
                )]);
                let nodes = vm.widgets[0].nodes(&values, 0., 0.).unwrap();
                assert_eq!(
                    nodes.iter().any(|n| n["text"]
                        .as_str()
                        .is_some_and(|text| text.contains("安装 Hook"))),
                    state == "not_installed"
                );
                if variant != SizeVariant::Nano {
                    assert!(nodes.iter().any(|n| n["text"] == "执行中"));
                }
                assert!(renderer
                    .render(&vm, &bundle, &values, 0., 0.)
                    .unwrap()
                    .errors
                    .is_empty());
            }
        }
    }
    #[test]
    fn agent_logos_and_compact_headers_fit_all_tiers_and_themes() {
        let mut b = Bundle::zen();
        let mut scene = Scene::parse(&b.source).unwrap();
        scene.canvas.grid.mode = super::super::model::GridMode::Pixel;
        scene.canvas.grid.enabled = false;
        let mut c = scene
            .components
            .iter()
            .find(|c| c.component == "agent.card")
            .unwrap()
            .clone();
        c.x = 0.;
        c.y = 0.;
        c.cell = None;
        c.props.clear();
        c.bindings = BTreeMap::from([("agents".into(), "agents.snapshots".into())]);
        let mut renderer = Renderer::new().unwrap();
        for palette in ["macos-light", "catppuccin-mocha"] {
            for style in [
                super::super::theme::Style::Macos,
                super::super::theme::Style::Metro,
            ] {
                scene.theme = Some(super::super::theme::Selection {
                    palette: palette.into(),
                    style,
                });
                for provider in ["Codex", "Kimi", "Claude Code", "Cursor", "DSH"] {
                    let values = BTreeMap::from([(
                        "agents.snapshots".into(),
                        json!([{"name":provider,"state":"running","status":"执行中","project":"a-long-project-name","detail":"正在分析组件主题的内部颜色层次并验证长文本、小尺寸布局与图标位置。重复检查状态、项目与任务信息的可读性。","activity":"使用工具读取组件并检查渲染结果。","stats":"模型 · 更新 15:00 · 会话事件","updated_at":1}]),
                    )]);
                    c.props.insert("provider".into(), json!(provider));
                    for (width, height, variant) in [
                        (80., 40., SizeVariant::Nano),
                        (160., 80., SizeVariant::Mini),
                        (320., 160., SizeVariant::Normal),
                        (470., 295., SizeVariant::Normal),
                        (480., 320., SizeVariant::Large),
                        (231., 143., SizeVariant::Normal),
                    ] {
                        c.width = width;
                        c.height = height;
                        c.variant = Some(variant);
                        scene.components = vec![c.clone()];
                        b.source = toml::to_string(&scene).unwrap();
                        let vm = SceneVm::new(&b).unwrap();
                        let nodes = vm.widgets[0].nodes(&values, 0., 0.).unwrap();
                        let status = nodes.iter().find(|n| n["text"] == "执行中").unwrap();
                        assert!(
                            status["y"].as_f64().unwrap() < 60.
                                && status["y"].as_f64().unwrap() < height as f64 * 0.4
                        );
                        if provider != "DSH" {
                            let logo = nodes.iter().find(|n| n["type"] == "image").unwrap();
                            let x = logo["x"].as_f64().unwrap();
                            let y = logo["y"].as_f64().unwrap();
                            assert!(
                                x > width as f64 * 0.65
                                    && x + logo["width"].as_f64().unwrap() <= width as f64
                            );
                            assert!(
                                y >= 0. && y + logo["height"].as_f64().unwrap() <= height as f64
                            );
                            for text in nodes.iter().filter(|n| n["type"] == "text") {
                                let text_y = text["y"].as_f64().unwrap();
                                if text_y < y + logo["height"].as_f64().unwrap()
                                    && text_y + text["font_size"].as_f64().unwrap() > y
                                {
                                    assert!(
                                        text["x"].as_f64().unwrap()
                                            + text["width"].as_f64().unwrap()
                                            <= x - 4.
                                    );
                                }
                            }
                        } else {
                            assert!(nodes.iter().any(|n| n["text"] == ">_"));
                        }
                        for text in nodes.iter().filter(|n| n["type"] == "text") {
                            assert!(text["y"].as_f64().unwrap() >= 0.);
                            assert!(
                                text["y"].as_f64().unwrap() + text["font_size"].as_f64().unwrap()
                                    <= height as f64
                            );
                        }
                        assert!(
                            renderer
                                .render(&vm, &b, &values, 0., 0.)
                                .unwrap()
                                .errors
                                .is_empty(),
                            "{provider} {palette} {variant:?}"
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn calendar_leap_month_and_analog_options_use_bound_local_values() {
        let mut b = Bundle::zen();
        b.source = include_str!("../../studio-templates/legacy-v0.8/project.toml").into();
        let mut s = Scene::parse(&b.source).unwrap();
        s.canvas.grid.enabled = false;
        s.components.truncate(1);
        let c = &mut s.components[0];
        c.x = 0.;
        c.y = 0.;
        c.width = 480.;
        c.height = 320.;
        c.variant = Some(SizeVariant::Large);
        c.props.clear();
        c.bindings.clear();
        c.component = "calendar.month".into();
        c.bindings.insert("calendar".into(), "@default".into());
        b.source = super::super::model::rewrite(&b.source, &s).unwrap();
        let vm = SceneVm::new(&b).unwrap();
        let nodes = vm.widgets[0]
            .nodes(
                &BTreeMap::from([("clock.calendar".into(), json!([2028, 2, 29, 1, 29]))]),
                0.,
                0.,
            )
            .unwrap();
        assert!(nodes.iter().any(|n| n["text"] == "29"));
        assert!(!nodes.iter().any(|n| n["text"] == "30"));
        assert_eq!(nodes.iter().filter(|n| n["type"] == "circle").count(), 1);
        let c = &mut s.components[0];
        c.component = "clock.analog".into();
        c.bindings.clear();
        c.bindings.insert("parts".into(), "@default".into());
        c.props.insert("show_seconds".into(), json!(false));
        c.props.insert("ticks".into(), json!("数字"));
        b.source = super::super::model::rewrite(&b.source, &s).unwrap();
        let vm = SceneVm::new(&b).unwrap();
        let nodes = vm.widgets[0]
            .nodes(
                &BTreeMap::from([("clock.parts".into(), json!([10, 8, 30]))]),
                0.,
                0.,
            )
            .unwrap();
        assert_eq!(nodes.iter().filter(|n| n["type"] == "line").count(), 2);
        assert!(nodes.iter().any(|n| n["text"] == "12"));
        let frame = Renderer::new()
            .unwrap()
            .render(&vm, &b, &BTreeMap::new(), 0., 0.)
            .unwrap();
        assert!(frame.errors.is_empty());
    }
    #[test]
    fn weather_icons_cover_wmo_forecasts_and_optional_details() {
        let mut b = Bundle::zen();
        b.source = include_str!("../../studio-templates/legacy-v0.8/project.toml").into();
        let mut scene = super::super::model::Scene::parse(&b.source).unwrap();
        scene.canvas.grid.enabled = false;
        scene.components.truncate(1);
        let c = &mut scene.components[0];
        c.component = "weather.current".into();
        c.x = 0.;
        c.y = 0.;
        c.width = 480.;
        c.height = 320.;
        c.variant = Some(super::super::model::SizeVariant::Large);
        c.props.clear();
        c.bindings.clear();
        c.bindings.insert("weather".into(), "@default".into());
        b.source = super::super::model::rewrite(&b.source, &scene).unwrap();
        let vm = SceneVm::new(&b).unwrap();
        let mut renderer = Renderer::new().unwrap();
        for code in [
            0, 1, 2, 3, 45, 48, 51, 53, 55, 56, 57, 61, 63, 65, 66, 67, 71, 73, 75, 77, 80, 81, 82,
            85, 86, 95, 96, 99, -1,
        ] {
            let mut weather = super::super::weather::demo(&["上海".into()]);
            weather[0]["code"] = serde_json::json!(code);
            let data = BTreeMap::from([("weather.locations".into(), weather)]);
            let frame = renderer.render(&vm, &b, &data, 0., 0.).unwrap();
            assert!(frame.errors.is_empty(), "{code}: {:?}", frame.errors);
            let nodes = vm.widgets[0].nodes(&data, 0., 0.).unwrap();
            assert!(nodes
                .iter()
                .any(|n| n["text"].as_str().is_some_and(|t| t.contains("日出 06:35"))));
            assert!(nodes.iter().any(|n| n["text"] == "12-05"));
        }
        scene.components[0]
            .props
            .insert("show_icon".into(), serde_json::json!(false));
        scene.components[0]
            .props
            .insert("show_sun".into(), serde_json::json!(false));
        b.source = super::super::model::rewrite(&b.source, &scene).unwrap();
        let vm = SceneVm::new(&b).unwrap();
        let nodes = vm.widgets[0]
            .nodes(
                &BTreeMap::from([(
                    "weather.locations".into(),
                    super::super::weather::demo(&["上海".into()]),
                )]),
                0.,
                0.,
            )
            .unwrap();
        assert!(nodes.iter().all(|n| n["type"] == "text"));
        assert!(!nodes
            .iter()
            .any(|n| n["text"].as_str().is_some_and(|t| t.contains("日出"))));
    }
    #[test]
    fn weather_secondary_text_stays_readable_in_compact_normal_cards() {
        let mut b = Bundle::zen();
        b.source = include_str!("../../studio-templates/legacy-v0.8/project.toml").into();
        let mut scene = Scene::parse(&b.source).unwrap();
        scene.canvas.grid.enabled = false;
        scene.components.truncate(1);
        let c = &mut scene.components[0];
        c.component = "weather.current".into();
        c.x = 0.;
        c.y = 0.;
        c.width = 240.;
        c.height = 141.;
        c.variant = Some(SizeVariant::Normal);
        c.props.clear();
        c.bindings.clear();
        c.bindings.insert("weather".into(), "@default".into());
        let data = BTreeMap::from([(
            "weather.locations".into(),
            super::super::weather::demo(&["上海".into()]),
        )]);
        for tomorrow in [false, true] {
            scene.components[0]
                .props
                .insert("show_tomorrow".into(), json!(tomorrow));
            b.source = super::super::model::rewrite(&b.source, &scene).unwrap();
            let vm = SceneVm::new(&b).unwrap();
            let nodes = vm.widgets[0].nodes(&data, 0., 0.).unwrap();
            let mut rows = Vec::new();
            for n in &nodes {
                if n["type"] == "text" {
                    let size = n["font_size"].as_f64().unwrap();
                    assert!(size >= 14.);
                    assert!(n["y"].as_f64().unwrap() + size <= 141.);
                    let text = n["text"].as_str().unwrap();
                    if ["湿度", "明日", "日出"].iter().any(|p| text.starts_with(p))
                        || text.contains("Open-Meteo")
                    {
                        rows.push(n);
                    }
                }
            }
            assert_eq!(rows.len(), if tomorrow { 4 } else { 3 });
            for pair in rows.windows(2) {
                assert!(
                    pair[0]["y"].as_f64().unwrap() + pair[0]["font_size"].as_f64().unwrap() + 2.
                        <= pair[1]["y"].as_f64().unwrap()
                );
            }
            assert_eq!(rows.last().unwrap()["font_size"], 14.);
            if !tomorrow {
                assert_eq!(rows[0]["font_size"], 16.);
            }
            assert!(Renderer::new()
                .unwrap()
                .render(&vm, &b, &data, 0., 0.)
                .unwrap()
                .errors
                .is_empty());
        }
    }
    #[test]
    fn tall_weather_cards_fill_remaining_height_with_details() {
        // 用户现场 5×8 逻辑格（48×12 网格）折算约 191×295、variant=mini：tall 卡此前只有
        // 名称/图标/温度/描述，底部留白过大。回归锁定：详情行按剩余高度自上而下补齐
        // （体感→湿度→风→逐日预报→日出日落），塞不下的行整体省略，任何行不溢出画布。
        let mut b = Bundle::zen();
        b.source = include_str!("../../studio-templates/legacy-v0.8/project.toml").into();
        let mut scene = Scene::parse(&b.source).unwrap();
        scene.canvas.grid.enabled = false;
        scene.components.truncate(1);
        let c = &mut scene.components[0];
        c.component = "weather.current".into();
        c.x = 0.;
        c.y = 0.;
        c.props.clear();
        c.bindings.clear();
        c.bindings.insert("weather".into(), "@default".into());
        let mut renderer = Renderer::new().unwrap();
        let artifacts =
            std::env::var_os("TROFEO_WEATHER_TALL_ARTIFACTS").map(std::path::PathBuf::from);
        if let Some(dir) = &artifacts {
            std::fs::create_dir_all(dir).unwrap();
        }
        let detail = |t: &str| {
            ["体感", "湿度", "风 ", "12-", "日出"].iter().any(|p| t.starts_with(p))
                || t.contains("Open-Meteo")
        };
        // (宽, 高, variant, 预期出现, 预期缺席)：191×295 为 5×8 实占几何；120×160 塞不下
        // 任何详情行；180×320 与 360×440 验证 normal/large 各自的行距预算（大卡可装下
        // 全部 5 日预报加日出日落一行）。
        for (w, h, variant, wants, absent) in [
            (
                191.,
                295.,
                SizeVariant::Mini,
                vec![
                    "体感 17°",
                    "湿度 62%",
                    "风 2.8 m/s",
                    "12-01 9°/19°",
                    "12-02 8°/18°",
                    "Open-Meteo",
                ],
                vec!["12-03", "日出"],
            ),
            (
                120.,
                160.,
                SizeVariant::Mini,
                vec!["上海", "18°", "多云"],
                vec!["体感", "湿度", "风 ", "12-", "Open-Meteo"],
            ),
            (
                180.,
                320.,
                SizeVariant::Normal,
                vec![
                    "体感 17°",
                    "湿度 62%",
                    "风 2.8 m/s",
                    "12-01 9°/19°",
                    "12-02 8°/18°",
                    "Open-Meteo",
                ],
                vec!["12-03", "日出"],
            ),
            (
                360.,
                440.,
                SizeVariant::Large,
                vec![
                    "体感 17°",
                    "湿度 62%",
                    "风 2.8 m/s",
                    "12-01 9°/19°",
                    "12-02 8°/18°",
                    "12-03 7°/17°",
                    "12-04 6°/16°",
                    "12-05 5°/15°",
                    "日出 06:35 · 日落 16:53",
                    "Open-Meteo",
                ],
                vec![],
            ),
        ] {
            scene.components[0].width = w;
            scene.components[0].height = h;
            scene.components[0].variant = Some(variant);
            b.source = super::super::model::rewrite(&b.source, &scene).unwrap();
            let vm = SceneVm::new(&b).unwrap();
            let data = BTreeMap::from([(
                "weather.locations".into(),
                super::super::weather::demo(&["上海".into()]),
            )]);
            let rendered = renderer.render(&vm, &b, &data, 0., 0.).unwrap();
            assert!(rendered.errors.is_empty(), "{w}x{h}: {:?}", rendered.errors);
            if let Some(dir) = &artifacts {
                std::fs::write(
                    dir.join(format!("weather-tall-{w}x{h}-{variant:?}.png")),
                    png(&rendered.pixmap).unwrap(),
                )
                .unwrap();
            }
            let nodes = vm.widgets[0].nodes(&data, 0., 0.).unwrap();
            let mut rows = Vec::new();
            let mut forecast = 0;
            for n in &nodes {
                if n["type"] != "text" {
                    continue;
                }
                let size = n["font_size"].as_f64().unwrap();
                assert!(size >= 14., "{w}x{h}: {n}");
                assert!(n["y"].as_f64().unwrap() + size <= h as f64 + 0.5, "{w}x{h}: {n}");
                let text = n["text"].as_str().unwrap();
                if text.starts_with("12-") {
                    forecast += 1;
                }
                if detail(text) {
                    rows.push(n);
                }
            }
            for want in &wants {
                assert!(
                    nodes.iter()
                        .any(|n| n["text"].as_str().is_some_and(|t| t.contains(want))),
                    "{w}x{h}: 缺少 {want}"
                );
            }
            for miss in &absent {
                assert!(
                    !nodes
                        .iter()
                        .any(|n| n["text"].as_str().is_some_and(|t| t.contains(miss))),
                    "{w}x{h}: 不应出现 {miss}"
                );
            }
            // 详情行按行距不重叠，行数正好等于预算：mini 2 条预报、normal 2 条、large 5 条。
            for pair in rows.windows(2) {
                assert!(
                    pair[0]["y"].as_f64().unwrap() + pair[0]["font_size"].as_f64().unwrap() + 2.
                        <= pair[1]["y"].as_f64().unwrap(),
                    "{w}x{h}: 行距不足"
                );
            }
            assert_eq!(
                forecast,
                if variant == SizeVariant::Large { 5 } else if w > 130. { 2 } else { 0 },
                "{w}x{h}: 预报行数"
            );
        }
        // 数据未就绪（空 locations→loading）：只显示名称/温度/描述，详情行与来源不出现。
        scene.components[0].width = 191.;
        scene.components[0].height = 295.;
        scene.components[0].variant = Some(SizeVariant::Mini);
        b.source = super::super::model::rewrite(&b.source, &scene).unwrap();
        let vm = SceneVm::new(&b).unwrap();
        let data = BTreeMap::from([("weather.locations".into(), json!([]))]);
        let rendered = renderer.render(&vm, &b, &data, 0., 0.).unwrap();
        assert!(rendered.errors.is_empty(), "{:?}", rendered.errors);
        let nodes = vm.widgets[0].nodes(&data, 0., 0.).unwrap();
        assert!(nodes
            .iter()
            .any(|n| n["text"].as_str().is_some_and(|t| t.contains("正在读取"))));
        // loading 态沿用既有行为：来源行可出现，但没有任何指标/预报/日出日落行。
        let metric = |t: &str| {
            ["体感", "湿度", "风 ", "12-", "日出"].iter().any(|p| t.starts_with(p))
        };
        assert!(nodes
            .iter()
            .all(|n| n["text"].as_str().is_none_or(|t| !metric(t))));
    }
    #[test]
    fn weather_city_bindings_and_inline_clock_render_at_every_size() {
        let mut b = Bundle::zen();
        b.source = include_str!("../../studio-templates/legacy-v0.8/project.toml").into();
        let mut scene = Scene::parse(&b.source).unwrap();
        scene.canvas.grid.enabled = false;
        let original = scene.components[0].clone();
        let mut r = Renderer::new().unwrap();
        let metadata = super::super::lua::descriptors(&b).unwrap();
        for component in ["weather.current", "clock.card"] {
            for (variant, size) in &metadata[component].sizes {
                let mut c = original.clone();
                c.component = component.into();
                c.x = 0.;
                c.y = 0.;
                c.width = size.width as f32;
                c.height = size.height as f32;
                c.variant = Some(*variant);
                c.props.clear();
                c.bindings = metadata[component]
                    .inputs
                    .keys()
                    .map(|k| (k.clone(), "@default".into()))
                    .collect();
                if component == "weather.current" {
                    c.props.insert("city".into(), json!("太原"));
                } else {
                    c.props.insert("inline".into(), json!(true));
                }
                scene.components = vec![c];
                b.source = toml::to_string(&scene).unwrap();
                let vm = SceneVm::new(&b).unwrap();
                let values = BTreeMap::from([
                    ("clock.time".into(), json!("22:08")),
                    ("clock.date".into(), json!("11月30日 周一")),
                    (
                        "weather.locations".into(),
                        super::super::weather::demo(&["上海".into(), "太原".into()]),
                    ),
                ]);
                let nodes = vm.widgets[0].nodes(&values, 0., 0.).unwrap();
                if component == "weather.current" {
                    assert_eq!(
                        vm.weather_requests(),
                        vec![super::super::weather::Query {
                            city: "太原".into(),
                            provider: super::super::weather::Provider::Auto,
                            use_device_location: false,
                        }]
                    );
                    assert!(nodes.iter().any(|n| n["text"]
                        .as_str()
                        .map(|s| s.contains("太原"))
                        .unwrap_or(false)));
                } else {
                    assert_eq!(nodes.len(), 2);
                    assert!(nodes.iter().all(|n| n["valign"] == "middle" && n["y"] == 0));
                }
                assert!(r
                    .render(&vm, &b, &values, 0., 0.)
                    .unwrap()
                    .errors
                    .is_empty());
            }
        }
    }
    #[test]
    fn missing_middle_dot_uses_bundled_fallback_and_remains_centered() {
        let mut renderer = Renderer::new().unwrap();
        assert!(!renderer.font.has_glyph('・'));
        assert!(font_for(&renderer.font, '・').has_glyph('・'));
        assert!(std::ptr::eq(font_for(&renderer.font, '曲'), &renderer.font));
        let mut pixmap = Pixmap::new(120, 64).unwrap();
        renderer.text(
            &mut pixmap,
            0.,
            0.,
            32.,
            "・",
            [255; 4],
            120.,
            "center",
            false,
            None,
            Some(64.),
        );
        let mut min = (120, 64);
        let mut max = (0, 0);
        for y in 0..64 {
            for x in 0..120 {
                if pixmap.pixel(x, y).unwrap().alpha() > 0 {
                    min = (min.0.min(x), min.1.min(y));
                    max = (max.0.max(x), max.1.max(y));
                }
            }
        }
        // A centered small dot, rather than the tall missing-glyph rectangle.
        assert!(max.0 > min.0 && max.1 > min.1);
        assert!(max.0 - min.0 < 16 && max.1 - min.1 < 16);
        assert!(((min.0 + max.0) as i32 - 119).abs() <= 2);
        assert!(((min.1 + max.1) as i32 - 63).abs() <= 2);
        for text in ["作曲：甲・乙", "Composer・Name", "普通中文 ABC123"] {
            assert!(text
                .chars()
                .all(|ch| font_for(&renderer.font, ch).has_glyph(ch)));
        }
    }
    #[test]
    fn ring_numbers_are_centered_by_visible_misans_glyph_bounds() {
        let mut r = Renderer::new().unwrap();
        for ch in "内存正在播放CPU0123456789%".chars() {
            assert_ne!(r.font.lookup_glyph_index(ch), 0);
        }
        for value in ["4%", "74%", "100%", "--"] {
            let mut pm = Pixmap::new(160, 160).unwrap();
            r.text(
                &mut pm,
                20.,
                20.,
                32.,
                value,
                [255; 4],
                120.,
                "center",
                false,
                None,
                Some(120.),
            );
            let mut min = (160, 160);
            let mut max = (0, 0);
            for y in 0..160 {
                for x in 0..160 {
                    if pm.pixel(x, y).unwrap().alpha() > 0 {
                        min = (min.0.min(x), min.1.min(y));
                        max = (max.0.max(x), max.1.max(y));
                    }
                }
            }
            assert!(
                (min.0 as f32 + max.0 as f32 + 1. - 160.).abs() <= 2.,
                "{value}: horizontal {min:?} {max:?}"
            );
            assert!(
                (min.1 as f32 + max.1 as f32 + 1. - 160.).abs() <= 2.,
                "{value}: vertical {min:?} {max:?}"
            );
        }
    }
    #[test]
    fn cpu_and_memory_auto_colors_are_optional_default_on_and_follow_thresholds() {
        for component in ["cpu.card", "memory.card"] {
            let mut b = Bundle::zen();
            b.source = include_str!("../../studio-templates/legacy-v0.8/project.toml").into();
            let mut scene = Scene::parse(&b.source).unwrap();
            let mut c = scene.components[0].clone();
            c.component = component.into();
            c.props.clear();
            c.width = 320.;
            c.height = 160.;
            c.variant = Some(SizeVariant::Normal);
            let input = if component == "cpu.card" {
                "usage"
            } else {
                "percent"
            };
            c.bindings = BTreeMap::from([(input.into(), "sample".into())]);
            for (value, expected) in [
                (69.9, "#7AC6FF"),
                (70., "#E7B95C"),
                (89.9, "#E7B95C"),
                (90., "#F2767A"),
                (100., "#F2767A"),
            ] {
                scene.components = vec![c.clone()];
                b.source = toml::to_string(&scene).unwrap();
                let vm = SceneVm::new(&b).unwrap();
                assert_eq!(
                    vm.metadata[component].properties["auto_color"].default,
                    true
                );
                let nodes = vm.widgets[0]
                    .nodes(
                        &BTreeMap::from([("sample".into(), serde_json::json!(value))]),
                        0.,
                        0.,
                    )
                    .unwrap();
                assert_eq!(
                    nodes.iter().find(|n| n["type"] == "ring").unwrap()["color"],
                    expected
                );
                let center = nodes.iter().find(|n| n["valign"] == "middle").unwrap();
                assert_eq!(center["color"], expected);
                assert_eq!(center["align"], "center");
            }
            c.props
                .insert("auto_color".into(), serde_json::json!(false));
            c.props
                .insert("accent".into(), serde_json::json!("#55AA88"));
            scene.components = vec![c];
            b.source = toml::to_string(&scene).unwrap();
            let vm = SceneVm::new(&b).unwrap();
            let nodes = vm.widgets[0]
                .nodes(
                    &BTreeMap::from([("sample".into(), serde_json::json!(99.))]),
                    0.,
                    0.,
                )
                .unwrap();
            assert_eq!(
                nodes.iter().find(|n| n["type"] == "ring").unwrap()["color"],
                "#55AA88"
            );
        }
    }
    #[test]
    fn marquee_reaches_both_ends_and_pauses_before_returning() {
        for (elapsed, expected) in [
            (0., 0.),
            (1., 0.),
            (2., 0.),
            (3., 30.),
            (6., 120.),
            (7., 120.),
            (8., 120.),
            (9., 90.),
            (12., 0.),
            (13., 0.),
        ] {
            let m = Marquee {
                elapsed,
                speed: 30.,
                pause: 2.,
            };
            assert!((m.offset(120.) - expected).abs() < 0.001, "at {elapsed}");
            assert_eq!(m.offset(0.), 0.);
        }
    }
    #[test]
    fn marquee_clips_unicode_text_to_its_column_and_keeps_short_names_still() {
        let mut r = Renderer::new().unwrap();
        let mut frame = |text: &str, elapsed: f32| {
            let mut pm = Pixmap::new(160, 45).unwrap();
            r.text(
                &mut pm,
                30.,
                2.,
                20.,
                text,
                [255, 255, 255, 255],
                80.,
                "right",
                false,
                Some(Marquee {
                    elapsed,
                    speed: 32.,
                    pause: 2.,
                }),
                None,
            );
            for y in 0..45 {
                for x in 0..160 {
                    if !(30..110).contains(&x) {
                        assert_eq!(pm.pixel(x, y).unwrap().alpha(), 0);
                    }
                }
            }
            assert!(pm.data().chunks_exact(4).any(|p| p[3] > 0));
            pm
        };
        assert_eq!(frame("短名", 0.).data(), frame("短名", 9.).data());
        let start = frame("很长的歌曲名称・作曲甲・乙现场特别版本 ABC 2026", 0.);
        assert_eq!(
            start.data(),
            frame("很长的歌曲名称・作曲甲・乙现场特别版本 ABC 2026", 1.).data()
        );
        assert_ne!(
            start.data(),
            frame("很长的歌曲名称・作曲甲・乙现场特别版本 ABC 2026", 4.).data()
        );
    }
    #[test]
    fn media_credits_share_a_row_with_large_clocks_and_restart_scroll_on_track_change() {
        let mut b = Bundle::zen();
        b.source = include_str!("../../studio-templates/legacy-v0.8/project.toml").into();
        let mut s = Scene::parse(&b.source).unwrap();
        s.canvas.grid.enabled = false;
        let mut c = s.components[0].clone();
        c.component = "media.now_playing".into();
        c.props.clear();
        c.variant = Some(SizeVariant::Normal);
        c.width = 320.;
        c.height = 160.;
        c.bindings = [
            ("title", "media.title"),
            ("artist", "media.artist"),
            ("album", "media.album"),
            ("duration", "media.duration"),
            ("position", "media.position"),
        ]
        .into_iter()
        .map(|(k, v)| (k.into(), v.into()))
        .collect();
        s.components = vec![c];
        b.source = toml::to_string(&s).unwrap();
        let vm = SceneVm::new(&b).unwrap();
        assert!(vm.animated());
        let mut data = BTreeMap::from([
            ("media.title".into(), serde_json::json!("长曲目名称")),
            ("media.artist".into(), serde_json::json!("歌手")),
            ("media.album".into(), serde_json::json!("专辑")),
            ("media.duration".into(), serde_json::json!(240.)),
            ("media.position".into(), serde_json::json!(60.)),
        ]);
        let nodes = vm.widgets[0].nodes(&data, 10., 0.1).unwrap();
        let artist = nodes.iter().find(|n| n["text"] == "歌手").unwrap();
        let album = nodes.iter().find(|n| n["text"] == "专辑").unwrap();
        assert_eq!(artist["y"], album["y"]);
        assert!(
            artist["x"].as_f64().unwrap() + artist["width"].as_f64().unwrap()
                < album["x"].as_f64().unwrap()
        );
        assert_eq!(album["align"], "right");
        let clocks = nodes
            .iter()
            .filter(|n| n["text"] == "1:00" || n["text"] == "4:00")
            .collect::<Vec<_>>();
        assert_eq!(clocks.len(), 2);
        assert!(clocks.iter().all(|n| n["font_size"] == 18));
        let elapsed = |nodes: Vec<Value>, title: &str| {
            nodes.into_iter().find(|n| n["text"] == title).unwrap()["scroll_elapsed"]
                .as_f64()
                .unwrap()
        };
        assert_eq!(elapsed(nodes, "长曲目名称"), 0.);
        assert_eq!(
            elapsed(vm.widgets[0].nodes(&data, 14., 0.1).unwrap(), "长曲目名称"),
            4.
        );
        data.insert("media.title".into(), serde_json::json!("下一首"));
        assert_eq!(
            elapsed(vm.widgets[0].nodes(&data, 15., 0.1).unwrap(), "下一首"),
            0.
        );
    }
    #[test]
    fn component_corner_radii_clip_each_corner_content_and_border_with_size_scaling() {
        let mut bundle = Bundle::zen();
        let mut scene = Scene::parse(&bundle.source).unwrap();
        scene.canvas.grid.mode = super::super::model::GridMode::Pixel;
        scene.canvas.grid.enabled = false;
        scene.canvas.width = 64;
        scene.canvas.height = 64;
        scene.canvas.background = "#010203".into();
        let mut component = scene.components[0].clone();
        component.component = "test.corners".into();
        component.x = 0.;
        component.y = 0.;
        component.width = 64.;
        component.height = 64.;
        component.cell = None;
        component.props.clear();
        component.bindings.clear();
        component.background = Some("#283040".into());
        bundle.scripts.insert("corners.lua".into(), "return {api_version=1,id='test.corners',name='Corners',render=function(c) return {{type='rect',x=0,y=0,width=c.size.width,height=c.size.height,fill='#D03040'}} end}".into());
        let mut renderer = Renderer::new().unwrap();
        for style in [
            None,
            Some(super::super::theme::Style::Macos),
            Some(super::super::theme::Style::Metro),
        ] {
            scene.theme = style.map(|style| super::super::theme::Selection {
                palette: "macos-dark".into(),
                style,
            });
            let background = color(
                scene
                    .theme
                    .as_ref()
                    .map(|_| {
                        super::super::theme::palette("macos-dark")
                            .unwrap()
                            .background
                            .as_str()
                    })
                    .unwrap_or("#010203"),
            )
            .unwrap();
            let inset = if style == Some(super::super::theme::Style::Metro) {
                3
            } else {
                0
            };
            let points = [
                (inset, inset),
                (63 - inset, inset),
                (63 - inset, 63 - inset),
                (inset, 63 - inset),
            ];
            for rounded_corner in 0..4 {
                let mut radii = [0.; 4];
                radii[rounded_corner] = 24.;
                component.corner_radii = Some(radii);
                for shown in [false, true] {
                    component.show_border = shown;
                    scene.components = vec![component.clone()];
                    bundle.source = toml::to_string(&scene).unwrap();
                    let output = renderer
                        .render(
                            &SceneVm::new(&bundle).unwrap(),
                            &bundle,
                            &BTreeMap::new(),
                            0.,
                            0.,
                        )
                        .unwrap();
                    assert!(output.errors.is_empty());
                    for (index, (x, y)) in points.iter().enumerate() {
                        let pixel = output.pixmap.pixel(*x, *y).unwrap();
                        assert_eq!(
                            [pixel.red(), pixel.green(), pixel.blue()] == background[..3],
                            index == rounded_corner,
                            "{style:?} corner {rounded_corner} point {index} border {shown}"
                        );
                    }
                    let center = output.pixmap.pixel(32, 32).unwrap();
                    assert_ne!(
                        [center.red(), center.green(), center.blue()],
                        background[..3]
                    );
                }
            }
            let mut renders = Vec::new();
            for radii in [[4096.; 4], [(64. - 2. * inset as f32) / 2.; 4]] {
                component.corner_radii = Some(radii);
                scene.components = vec![component.clone()];
                bundle.source = toml::to_string(&scene).unwrap();
                renders.push(
                    renderer
                        .render(
                            &SceneVm::new(&bundle).unwrap(),
                            &bundle,
                            &BTreeMap::new(),
                            0.,
                            0.,
                        )
                        .unwrap()
                        .pixmap,
                );
            }
            assert_eq!(renders[0].data(), renders[1].data(), "oversized {style:?}");
        }
    }
    #[test]
    fn component_border_can_be_hidden_without_changing_background_or_corner_mask() {
        let mut bundle = Bundle::zen();
        let mut scene = Scene::parse(&bundle.source).unwrap();
        scene.canvas.grid.mode = super::super::model::GridMode::Pixel;
        scene.canvas.grid.enabled = false;
        let mut component = scene.components[0].clone();
        component.component = "test.border".into();
        component.x = 0.;
        component.y = 0.;
        component.width = 80.;
        component.height = 40.;
        component.cell = None;
        component.props.clear();
        component.bindings.clear();
        component.background = Some("#00000000".into());
        bundle.scripts.insert("border.lua".into(), "return {api_version=1,id='test.border',name='Border',render=function(c) return {} end}".into());
        let mut renderer = Renderer::new().unwrap();
        for palette in ["macos-light", "catppuccin-mocha"] {
            scene.theme = Some(super::super::theme::Selection {
                palette: palette.into(),
                style: super::super::theme::Style::Macos,
            });
            let background =
                color(&super::super::theme::palette(palette).unwrap().background).unwrap();
            for shown in [true, false] {
                component.show_border = shown;
                component.background = Some("#00000000".into());
                scene.components = vec![component.clone()];
                bundle.source = toml::to_string(&scene).unwrap();
                let output = renderer
                    .render(
                        &SceneVm::new(&bundle).unwrap(),
                        &bundle,
                        &BTreeMap::new(),
                        0.,
                        0.,
                    )
                    .unwrap();
                assert!(output.errors.is_empty());
                let any_ink = (0..40).any(|y| {
                    (0..80).any(|x| {
                        let p = output.pixmap.pixel(x, y).unwrap();
                        [p.red(), p.green(), p.blue()] != background[..3]
                    })
                });
                assert_eq!(any_ink, shown, "transparent {palette}");
                component.background = Some("#121217".into());
                scene.components = vec![component.clone()];
                bundle.source = toml::to_string(&scene).unwrap();
                let output = renderer
                    .render(
                        &SceneVm::new(&bundle).unwrap(),
                        &bundle,
                        &BTreeMap::new(),
                        0.,
                        0.,
                    )
                    .unwrap();
                let corner = output.pixmap.pixel(0, 0).unwrap();
                let center = output.pixmap.pixel(40, 20).unwrap();
                assert_eq!(
                    [corner.red(), corner.green(), corner.blue()],
                    background[..3]
                );
                let card = color(&super::super::theme::palette(palette).unwrap().card).unwrap();
                assert_eq!([center.red(), center.green(), center.blue()], card[..3]);
            }
        }
    }
    #[test]
    fn rectangular_layers_preserve_transparency_opacity_and_order() {
        let mut b = Bundle::zen();
        b.source = include_str!("../../studio-templates/legacy-v0.8/project.toml").into();
        b.scripts.clear();
        b.scripts.insert("layer.lua".into(),r##"return {api_version=1,id="layer",name="layer",render=function(c) return {{type="rect",x=0,y=0,width=20,height=20,fill="#0000FF"}} end}"##.into());
        let mut s = Scene::parse(&b.source).unwrap();
        s.canvas.background = "#000000".into();
        let mut bottom = s.components[0].clone();
        bottom.component = "layer".into();
        bottom.x = 0.;
        bottom.y = 0.;
        bottom.width = 80.;
        bottom.height = 40.;
        bottom.props.clear();
        bottom.bindings.clear();
        bottom.background = Some("#FF0000".into());
        let mut top = bottom.clone();
        top.id = "top".into();
        top.background = Some("#00000000".into());
        top.opacity = 0.5;
        // Shift the top's blue drawing over the bottom's red area.
        top.x = 20.;
        s.components = vec![bottom, top];
        b.source = toml::to_string(&s).unwrap();
        let vm = SceneVm::new(&b).unwrap();
        let mut r = Renderer::new().unwrap();
        let out = r.render(&vm, &b, &BTreeMap::new(), 0., 0.1).unwrap();
        assert!(out.errors.is_empty());
        let p = out.pixmap.pixel(25, 5).unwrap();
        assert!((p.red() as i32 - 127).abs() <= 1 && (p.blue() as i32 - 128).abs() <= 1);
        let p = out.pixmap.pixel(45, 25).unwrap();
        assert_eq!((p.red(), p.blue()), (255, 0));
        s.components.reverse();
        b.source = toml::to_string(&s).unwrap();
        let out = r
            .render(&SceneVm::new(&b).unwrap(), &b, &BTreeMap::new(), 0., 0.1)
            .unwrap();
        let p = out.pixmap.pixel(25, 5).unwrap();
        assert_eq!((p.red(), p.blue()), (255, 0));
    }
    #[test]
    fn player_status_icons_are_centered_larger_and_replace_status_words() {
        let mut bundle = Bundle::zen();
        let mut scene = Scene::parse(&bundle.source).unwrap();
        scene.canvas.grid.mode = super::super::model::GridMode::Pixel;
        scene.canvas.grid.enabled = false;
        let meta = super::super::lua::descriptors(&bundle).unwrap()["media.now_playing"].clone();
        let mut component = scene.components[0].clone();
        component.component = meta.id;
        component.cell = None;
        component.x = 0.;
        component.y = 0.;
        component.props.clear();
        component.bindings = meta
            .inputs
            .keys()
            .map(|k| (k.clone(), "@default".into()))
            .collect();
        let mut renderer = Renderer::new().unwrap();
        for palette in ["macos-dark", "macos-light"] {
            for (variant, w, h, badge) in [
                (SizeVariant::Normal, 320., 143., 28.),
                (SizeVariant::Large, 640., 320., 36.),
            ] {
                component.width = w;
                component.height = h;
                component.variant = Some(variant);
                scene.components = vec![component.clone()];
                scene.theme = Some(super::super::theme::Selection {
                    palette: palette.into(),
                    style: super::super::theme::Style::Macos,
                });
                bundle.source = toml::to_string(&scene).unwrap();
                let vm = SceneVm::new(&bundle).unwrap();
                for state in [
                    "playing",
                    "paused",
                    "stopped",
                    "loading",
                    "unavailable",
                    "filtered",
                ] {
                    let mut snapshot = super::super::now_playing::Snapshot::demo(10.);
                    snapshot.state = state.into();
                    let mut data = BTreeMap::new();
                    snapshot.insert(&mut data);
                    let nodes = vm.widgets[0].nodes(&data, 0., 0.).unwrap();
                    let frame = &nodes[0];
                    assert_eq!(frame["width"].as_f64().unwrap(), badge);
                    assert_eq!(frame["height"].as_f64().unwrap(), badge);
                    let cx = frame["x"].as_f64().unwrap() + badge / 2.;
                    let cy = frame["y"].as_f64().unwrap() + badge / 2.;
                    let mut points = Vec::new();
                    for n in nodes.iter().skip(1).take_while(|n| n["type"] != "text") {
                        if let Some(p) = n["points"].as_array() {
                            for v in p {
                                points.push((v[0].as_f64().unwrap(), v[1].as_f64().unwrap()));
                            }
                        } else {
                            let x = n["x"].as_f64().unwrap();
                            let y = n["y"].as_f64().unwrap();
                            points.push((x, y));
                            points.push((
                                x + n["width"].as_f64().unwrap(),
                                y + n["height"].as_f64().unwrap(),
                            ));
                        }
                    }
                    let minx = points.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
                    let maxx = points.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
                    let miny = points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
                    let maxy = points.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
                    assert!(
                        ((minx + maxx) / 2. - cx).abs() < 0.001
                            && ((miny + maxy) / 2. - cy).abs() < 0.001,
                        "{state}"
                    );
                    assert!(nodes.iter().all(|n| n["text"] != data["media.status"]));
                    assert!(renderer
                        .render(&vm, &bundle, &data, 0., 0.)
                        .unwrap()
                        .errors
                        .is_empty());
                }
            }
        }
    }
    #[test]
    fn weather_source_and_location_modes_select_their_matching_city_data() {
        let mut bundle = Bundle::zen();
        let mut scene = Scene::parse(&bundle.source).unwrap();
        scene.canvas.grid.enabled = false;
        scene.canvas.grid.mode = super::super::model::GridMode::Pixel;
        let mut component = scene.components[0].clone();
        component.component = "weather.current".into();
        component.cell = None;
        component.width = 400.;
        component.height = 200.;
        component.props.clear();
        component.props.insert("provider".into(), json!("日本 JMA"));
        component
            .props
            .insert("use_device_location".into(), json!(true));
        component.bindings = BTreeMap::from([("weather".into(), "@default".into())]);
        scene.components = vec![component];
        bundle.source = toml::to_string(&scene).unwrap();
        let vm = SceneVm::new(&bundle).unwrap();
        let data = BTreeMap::from([(
            "weather.locations".into(),
            json!([
                {"city":"上海","requested_provider":"中国 CMA","use_device_location":true,"temperature":11,"source":"CMA · Open-Meteo"},
                {"city":"上海","requested_provider":"日本 JMA","use_device_location":false,"temperature":22,"source":"JMA · Open-Meteo"},
                {"city":"上海","requested_provider":"日本 JMA","use_device_location":true,"temperature":33,"source":"JMA · Open-Meteo"}
            ]),
        )]);
        let nodes = vm.widgets[0].nodes(&data, 0., 0.).unwrap();
        assert!(nodes.iter().any(|n| n["text"] == "33°C"));
        assert!(nodes.iter().any(|n| n["text"]
            .as_str()
            .is_some_and(|s| s.contains("JMA · Open-Meteo"))));
    }
    #[test]
    fn media_widget_renders_every_tier_and_empty_or_paused_states() {
        let mut b = Bundle::zen();
        b.source = include_str!("../../studio-templates/legacy-v0.8/project.toml").into();
        let mut s = Scene::parse(&b.source).unwrap();
        s.canvas.grid.enabled = false;
        let meta = super::super::lua::descriptors(&b).unwrap()["media.now_playing"].clone();
        let mut c = s.components[0].clone();
        c.component = meta.id.clone();
        c.props.clear();
        c.x = 0.;
        c.y = 0.;
        c.bindings = meta
            .inputs
            .keys()
            .map(|k| (k.clone(), "@default".into()))
            .collect();
        let mut r = Renderer::new().unwrap();
        for state in ["playing", "paused", "stopped", "unavailable"] {
            let mut snapshot = super::super::now_playing::Snapshot::demo(42.);
            snapshot.state = state.into();
            if matches!(state, "stopped" | "unavailable") {
                snapshot.title.clear();
                snapshot.message = "没有活动的系统媒体会话".into();
                snapshot.duration = None;
                snapshot.position = None;
            }
            let mut values = BTreeMap::new();
            snapshot.insert(&mut values);
            for (variant, size) in &meta.sizes {
                c.variant = Some(*variant);
                c.width = size.width as f32;
                c.height = size.height as f32;
                s.components = vec![c.clone()];
                b.source = toml::to_string(&s).unwrap();
                let vm = SceneVm::new(&b).unwrap();
                assert!(vm.uses_media());
                let rendered = r.render(&vm, &b, &values, 0., 0.1).unwrap();
                assert!(
                    rendered.errors.is_empty(),
                    "{:?} {state}: {:?}",
                    variant,
                    rendered.errors
                );
            }
        }
        c.visible = false;
        s.components = vec![c];
        b.source = toml::to_string(&s).unwrap();
        assert!(!SceneVm::new(&b).unwrap().uses_media());
    }
    #[test]
    fn lyrics_follow_seek_pause_and_fit_sizes_themes_and_fallbacks() {
        let mut bundle = Bundle::zen();
        bundle.source = include_str!("../../studio-templates/legacy-v0.8/project.toml").into();
        let mut scene = Scene::parse(&bundle.source).unwrap();
        scene.canvas.grid.enabled = false;
        let descriptor = super::super::lua::descriptors(&bundle).unwrap()["media.lyrics"].clone();
        let mut component = scene.components[0].clone();
        component.component = descriptor.id;
        component.x = 0.;
        component.y = 0.;
        component.width = 480.;
        component.height = 240.;
        component.props.clear();
        component.bindings = descriptor
            .inputs
            .keys()
            .map(|key| (key.clone(), "@default".into()))
            .collect();
        component.variant = Some(SizeVariant::Normal);
        scene.components = vec![component.clone()];
        scene.theme = None;
        bundle.source = toml::to_string(&scene).unwrap();
        let vm = SceneVm::new(&bundle).unwrap();
        assert!(vm.uses_lyrics() && vm.uses_media());
        let mut values = BTreeMap::from([
            (
                "media.lyrics".into(),
                json!(super::super::lyrics::parse_lrc(
                    "[00:00]第一句\n[00:05]第二句\n[00:10]第三句"
                )),
            ),
            ("media.lyrics_status".into(), json!("synced")),
            ("media.lyrics_source".into(), json!("测试歌词")),
            ("media.title".into(), json!("测试歌曲")),
            ("media.state".into(), json!("playing")),
            ("media.position".into(), json!(1.)),
        ]);
        for (position, expected) in [(1., "第一句"), (6., "第二句"), (1., "第一句")] {
            values.insert("media.position".into(), json!(position));
            let nodes = vm.widgets[0].nodes(&values, position, 0.1).unwrap();
            assert!(nodes
                .iter()
                .any(|node| node["text"] == expected && node["color"] == "#7AC6FFFF"));
        }
        // A natural line boundary moves the incoming line upwards over several frames.
        let scrolling = SceneVm::new(&bundle).unwrap();
        let y_of = |nodes: &[Value], text: &str| {
            nodes.iter().find(|node| node["text"] == text).unwrap()["y"]
                .as_f64()
                .unwrap()
        };
        values.insert("media.position".into(), json!(4.9));
        scrolling.widgets[0].nodes(&values, 0., 0.).unwrap();
        values.insert("media.position".into(), json!(5.05));
        let incoming = scrolling.widgets[0].nodes(&values, 0.1, 0.1).unwrap();
        values.insert("media.position".into(), json!(5.15));
        let moving = scrolling.widgets[0].nodes(&values, 0.2, 0.1).unwrap();
        assert!(y_of(&moving, "第二句") < y_of(&incoming, "第二句"));
        values.insert("media.state".into(), json!("paused"));
        let paused = scrolling.widgets[0].nodes(&values, 2., 1.8).unwrap();
        assert_eq!(y_of(&paused, "第二句"), y_of(&moving, "第二句"));
        values.insert("media.state".into(), json!("playing"));
        values.insert("media.position".into(), json!(5.6));
        let settled = scrolling.widgets[0].nodes(&values, 2.5, 0.5).unwrap();
        assert!(y_of(&settled, "第二句") < y_of(&paused, "第二句"));
        assert!(y_of(&settled, "第一句") < y_of(&settled, "第二句"));
        assert!(y_of(&settled, "第二句") < y_of(&settled, "第三句"));
        assert!(!settled
            .iter()
            .any(|node| node["text"] == "测试歌曲" || node["text"] == "测试歌词"));
        // Seeking backwards snaps to the correct sentence without a long reverse animation.
        values.insert("media.position".into(), json!(1.));
        let seek = scrolling.widgets[0].nodes(&values, 2.6, 0.1).unwrap();
        assert!(seek
            .iter()
            .any(|node| node["text"] == "第一句" && node["color"] == "#7AC6FFFF"));
        values.insert("media.state".into(), json!("paused"));
        let first = vm.widgets[0].nodes(&values, 10., 10.).unwrap();
        let second = vm.widgets[0].nodes(&values, 20., 10.).unwrap();
        let elapsed = |nodes: Vec<Value>| {
            nodes
                .into_iter()
                .find(|node| node["text"] == "第一句")
                .unwrap()["scroll_elapsed"]
                .clone()
        };
        assert_eq!(elapsed(first), elapsed(second));
        let mut renderer = Renderer::new().unwrap();
        values.insert(
            "media.lyrics".into(),
            json!(super::super::lyrics::parse_lrc(
                "[00:00]第一句\n[00:00]First example line\n[00:05]第二句\n[00:10]第三句"
            )),
        );
        let translated = SceneVm::new(&bundle).unwrap();
        let nodes = translated.widgets[0].nodes(&values, 0., 0.1).unwrap();
        let original = nodes.iter().find(|node| node["text"] == "第一句").unwrap();
        let translation = nodes
            .iter()
            .find(|node| node["text"] == "First example line")
            .unwrap();
        assert!(translation["y"].as_f64().unwrap() > original["y"].as_f64().unwrap());
        assert!(
            translation["font_size"].as_f64().unwrap() < original["font_size"].as_f64().unwrap()
        );
        // The background blends with content below while text retains its own opacity.
        let mut overlay = scene.clone();
        overlay.canvas.background = "#FF0000".into();
        overlay.components[0].background = Some("#0000FF88".into());
        bundle.source = toml::to_string(&overlay).unwrap();
        let rendered = renderer
            .render(&SceneVm::new(&bundle).unwrap(), &bundle, &values, 0., 0.1)
            .unwrap();
        let pixel = rendered.pixmap.pixel(2, 2).unwrap();
        assert!((pixel.red() as i32 - 119).abs() <= 1);
        assert!((pixel.blue() as i32 - 136).abs() <= 1);
        for palette in ["macos-light", "catppuccin-mocha"] {
            for style in [
                super::super::theme::Style::Macos,
                super::super::theme::Style::Metro,
            ] {
                scene.theme = Some(super::super::theme::Selection {
                    palette: palette.into(),
                    style,
                });
                for (variant, size) in &super::super::model::default_sizes() {
                    component.width = size.width as f32;
                    component.height = size.height as f32;
                    component.variant = Some(*variant);
                    scene.components = vec![component.clone()];
                    bundle.source = toml::to_string(&scene).unwrap();
                    for status in [
                        "synced",
                        "plain",
                        "instrumental",
                        "not_found",
                        "unavailable",
                        "loading",
                        "stopped",
                    ] {
                        values.insert("media.lyrics_status".into(), json!(status));
                        let vm = SceneVm::new(&bundle).unwrap();
                        let nodes = vm.widgets[0].nodes(&values, 0., 0.1).unwrap();
                        for node in &nodes {
                            let x = node["x"].as_f64().unwrap();
                            let y = node["y"].as_f64().unwrap();
                            assert!(x >= 0. && y >= 0., "{variant:?} {status}: {node}");
                            assert!(
                                x + node["width"].as_f64().unwrap() <= size.width as f64 + 0.1,
                                "{variant:?}: {node}"
                            );
                            assert!(
                                y + node["height"].as_f64().unwrap() <= size.height as f64 + 0.1,
                                "{variant:?}: {node}"
                            );
                            if node["type"] == "text" {
                                let minimum = if node["text"] == "First example line" {
                                    12.
                                } else {
                                    14.
                                };
                                assert!(node["font_size"].as_f64().unwrap() >= minimum);
                            }
                        }
                        let frame = renderer.render(&vm, &bundle, &values, 0., 0.1).unwrap();
                        assert!(
                            frame.errors.is_empty(),
                            "{variant:?} {status}: {:?}",
                            frame.errors
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn every_builtin_renders_at_all_four_sizes() {
        let mut b = Bundle::zen();
        b.source = include_str!("../../studio-templates/legacy-v0.8/project.toml").into();
        let mut s = Scene::parse(&b.source).unwrap();
        let template = s.components[0].clone();
        let metadata = super::super::lua::descriptors(&b).unwrap();
        let mut r = Renderer::new().unwrap();
        let data = BTreeMap::new();
        for d in metadata.values() {
            for (variant, size) in &d.sizes {
                let mut c = template.clone();
                c.component = d.id.clone();
                c.props.clear();
                c.bindings.clear();
                c.x = 0.;
                c.y = 0.;
                c.width = size.width as f32;
                c.height = size.height as f32;
                c.variant = Some(*variant);
                s.components = vec![c];
                b.source = toml::to_string(&s).unwrap();
                let out = r
                    .render(&SceneVm::new(&b).unwrap(), &b, &data, 0., 0.1)
                    .unwrap();
                assert!(
                    out.errors.is_empty(),
                    "{} {:?}: {:?}",
                    d.id,
                    variant,
                    out.errors
                );
                assert_eq!(s.components[0].variant, Some(*variant));
            }
        }
        assert_eq!(SizeVariant::infer(480., 320.), SizeVariant::Large);
    }
}
