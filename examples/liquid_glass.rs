//! Offline feasibility experiment only. No USB and no production renderer integration.
//! cargo run --release --features studio --example liquid_glass -- --snapshot artifacts/liquid-glass/dashboard.png --frames 60
use anyhow::{Context, Result};
use fontdue::{Font, FontSettings, Metrics};
use image::{imageops, RgbaImage};
use serde_json::json;
use std::{collections::HashMap, path::PathBuf, time::Instant};
use tiny_skia::*;
use trofeo_lcd::studio::render::{jpeg, png};
const W: u32 = 1920;
const H: u32 = 462;
const CARDS: [f32; 4] = [24., 496., 968., 1440.];

fn card(x: f32) -> Path {
    let (y, w, h, r) = (44., 456., 350., 30.);
    let mut p = PathBuilder::new();
    p.move_to(x + r, y);
    p.line_to(x + w - r, y);
    p.quad_to(x + w, y, x + w, y + r);
    p.line_to(x + w, y + h - r);
    p.quad_to(x + w, y + h, x + w - r, y + h);
    p.line_to(x + r, y + h);
    p.quad_to(x, y + h, x, y + h - r);
    p.line_to(x, y + r);
    p.quad_to(x, y, x + r, y);
    p.close();
    p.finish().unwrap()
}
struct Text {
    font: Font,
    glyphs: HashMap<(char, u32), (Metrics, Vec<u8>)>,
}
impl Text {
    fn draw(
        &mut self,
        pm: &mut Pixmap,
        x: f32,
        baseline: f32,
        size: u32,
        value: &str,
        color: [u8; 3],
    ) {
        let mut x = x;
        for ch in value.chars() {
            let (m, alpha) = self
                .glyphs
                .entry((ch, size))
                .or_insert_with(|| self.font.rasterize(ch, size as f32));
            if let Some(mut glyph) = Pixmap::new(m.width as u32, m.height as u32) {
                for (pixel, a) in glyph.pixels_mut().iter_mut().zip(alpha) {
                    *pixel = PremultipliedColorU8::from_rgba(
                        (color[0] as u16 * *a as u16 / 255) as u8,
                        (color[1] as u16 * *a as u16 / 255) as u8,
                        (color[2] as u16 * *a as u16 / 255) as u8,
                        *a,
                    )
                    .unwrap();
                }
                pm.draw_pixmap(
                    (x + m.xmin as f32).round() as i32,
                    baseline.round() as i32 - m.ymin - m.height as i32,
                    glyph.as_ref(),
                    &PixmapPaint::default(),
                    Transform::identity(),
                    None,
                );
            }
            x += m.advance_width;
        }
    }
}
fn render(background: &Pixmap, method: &str, cached: &Pixmap, text: &mut Text) -> Pixmap {
    let mut pm = background.clone();
    let blurred;
    let backdrop = if method == "full-blur" {
        let rgba = RgbaImage::from_raw(W, H, background.data().to_vec()).unwrap();
        blurred = Pixmap::from_vec(
            imageops::blur(&rgba, 12.).into_raw(),
            IntSize::from_wh(W, H).unwrap(),
        )
        .unwrap();
        &blurred
    } else if method == "cached-quarter" {
        cached
    } else {
        background
    };
    for (index, x) in CARDS.into_iter().enumerate() {
        let path = card(x);
        let mut mask = Mask::new(W, H).unwrap();
        mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
        pm.draw_pixmap(
            0,
            0,
            backdrop.as_ref(),
            &PixmapPaint::default(),
            Transform::from_translate(1., -1.),
            Some(&mask),
        );
        let mut paint = Paint::default();
        paint.shader = LinearGradient::new(
            Point::from_xy(x, 44.),
            Point::from_xy(x + 456., 394.),
            vec![
                GradientStop::new(0., Color::from_rgba8(255, 255, 255, 44)),
                GradientStop::new(0.46, Color::from_rgba8(235, 244, 255, 16)),
                GradientStop::new(1., Color::from_rgba8(12, 24, 50, 98)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap();
        pm.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
        paint.shader = LinearGradient::new(
            Point::from_xy(x, 44.),
            Point::from_xy(x + 456., 394.),
            vec![
                GradientStop::new(0., Color::from_rgba8(255, 255, 255, 210)),
                GradientStop::new(0.35, Color::from_rgba8(255, 255, 255, 45)),
                GradientStop::new(1., Color::from_rgba8(206, 228, 255, 110)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap();
        pm.stroke_path(
            &path,
            &paint,
            &Stroke {
                width: 1.6,
                ..Default::default()
            },
            Transform::identity(),
            None,
        );
        let white = [245, 249, 255];
        let muted = [206, 223, 245];
        let left = x + 28.;
        text.draw(
            &mut pm,
            left,
            88.,
            18,
            [
                "SYSTEM / 系统",
                "AGENT / 状态",
                "WEATHER / 天气",
                "LOCAL / 时间",
            ][index],
            muted,
        );
        match index {
            0 => {
                let circle = PathBuilder::from_circle(x + 122., 211., 76.).unwrap();
                let mut p = Paint::default();
                p.set_color_rgba8(255, 255, 255, 52);
                pm.stroke_path(
                    &circle,
                    &p,
                    &Stroke {
                        width: 9.,
                        ..Default::default()
                    },
                    Transform::identity(),
                    None,
                );
                let mut line = PathBuilder::new();
                for i in 0..=60 {
                    let a = -std::f32::consts::FRAC_PI_2
                        + i as f32 / 60. * std::f32::consts::TAU * 0.42;
                    let (px, py) = (x + 122. + a.cos() * 76., 211. + a.sin() * 76.);
                    if i == 0 {
                        line.move_to(px, py)
                    } else {
                        line.line_to(px, py)
                    }
                }
                p.set_color_rgba8(155, 233, 255, 255);
                pm.stroke_path(
                    &line.finish().unwrap(),
                    &p,
                    &Stroke {
                        width: 9.,
                        line_cap: LineCap::Round,
                        ..Default::default()
                    },
                    Transform::identity(),
                    None,
                );
                text.draw(&mut pm, x + 65., 225., 38, "42%", white);
                text.draw(&mut pm, x + 230., 178., 18, "CPU LOAD", muted);
                text.draw(&mut pm, x + 230., 226., 31, "3.1 GHz", white);
                text.draw(&mut pm, left, 340., 18, "8 核心 · 内存 12.4 / 17 GB", muted);
            }
            1 => {
                text.draw(&mut pm, left, 157., 40, "Codex", white);
                text.draw(&mut pm, left, 213., 28, "等待授权", [255, 223, 132]);
                text.draw(&mut pm, left, 268., 19, "正在验证渲染与组件状态", white);
                text.draw(&mut pm, left, 340., 17, "Hook 已接入 · 示例数据", muted);
            }
            2 => {
                text.draw(&mut pm, left, 154., 30, "上海", white);
                text.draw(&mut pm, left, 235., 64, "18°", white);
                text.draw(&mut pm, x + 220., 216., 27, "多云", white);
                text.draw(&mut pm, left, 292., 18, "明日 10°–20°    风 2.8 m/s", muted);
                text.draw(&mut pm, left, 340., 17, "日出 06:35 · 日落 16:53", muted);
            }
            _ => {
                text.draw(&mut pm, left, 226., 78, "10:08", white);
                text.draw(&mut pm, left, 285., 25, "12月01日  周二", white);
                text.draw(&mut pm, left, 340., 17, "Liquid Glass · 离线 PoC", muted);
            }
        }
    }
    text.draw(
        &mut pm,
        28.,
        433.,
        16,
        &format!("TROFEO STUDIO  /  {method}  /  1920 × 462  /  SIMULATED DATA"),
        [215, 231, 255],
    );
    pm
}
fn main() -> Result<()> {
    let mut snapshot = PathBuf::from("artifacts/liquid-glass/dashboard.png");
    let mut frames = 60usize;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--snapshot" => snapshot = args.next().context("--snapshot requires a path")?.into(),
            "--frames" => frames = args.next().context("--frames requires a count")?.parse()?,
            _ => anyhow::bail!("Unknown argument {arg}"),
        }
    }
    anyhow::ensure!((5..=1000).contains(&frames), "frames must be 5..1000");
    let dir = snapshot.parent().context("snapshot parent")?;
    std::fs::create_dir_all(dir)?;
    let stem = snapshot
        .file_stem()
        .context("snapshot filename")?
        .to_string_lossy();
    let mut background = Pixmap::new(W, H).unwrap();
    let mut paint = Paint::default();
    paint.shader = LinearGradient::new(
        Point::from_xy(0., 0.),
        Point::from_xy(W as f32, H as f32),
        vec![
            GradientStop::new(0., Color::from_rgba8(14, 49, 98, 255)),
            GradientStop::new(0.48, Color::from_rgba8(77, 49, 128, 255)),
            GradientStop::new(1., Color::from_rgba8(16, 99, 119, 255)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap();
    background.fill_rect(
        Rect::from_xywh(0., 0., W as f32, H as f32).unwrap(),
        &paint,
        Transform::identity(),
        None,
    );
    for (x, y, r, c) in [
        (300., 180., 270., [41, 149, 196, 150]),
        (800., 410., 240., [189, 88, 186, 145]),
        (1460., 60., 230., [37, 199, 177, 145]),
    ] {
        paint.shader = RadialGradient::new(
            Point::from_xy(x, y),
            Point::from_xy(x, y),
            r,
            vec![
                GradientStop::new(0., Color::from_rgba8(c[0], c[1], c[2], c[3])),
                GradientStop::new(1., Color::from_rgba8(c[0], c[1], c[2], 0)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap();
        background.fill_path(
            &PathBuilder::from_circle(x, y, r).unwrap(),
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    // Fine detail deliberately crosses card edges to reveal blur and JPEG damage.
    for i in 0..100 {
        let mut p = Paint::default();
        p.set_color_rgba8(182, 231, 255, if i % 5 == 0 { 80 } else { 28 });
        background.fill_rect(
            Rect::from_xywh(i as f32 * 24. - 200., -200., 2., 900.).unwrap(),
            &p,
            Transform::from_rotate(18.),
            None,
        );
    }
    let mut text = Text {
        font: Font::from_bytes(
            include_bytes!("../studio-assets/fonts/MiSans-Regular.ttf") as &[u8],
            FontSettings::default(),
        )
        .map_err(|e| anyhow::anyhow!(e))?,
        glyphs: HashMap::new(),
    };
    let cold = Instant::now();
    let rgba = RgbaImage::from_raw(W, H, background.data().to_vec()).unwrap();
    let small = imageops::resize(&rgba, W / 4, H.div_ceil(4), imageops::FilterType::Triangle);
    let small = imageops::blur(&small, 3.);
    let cached = Pixmap::from_vec(
        imageops::resize(&small, W, H, imageops::FilterType::Triangle).into_raw(),
        IntSize::from_wh(W, H).unwrap(),
    )
    .unwrap();
    let cache_ms = cold.elapsed().as_secs_f64() * 1000.;
    let mut results = Vec::new();
    for method in ["gradient", "full-blur", "cached-quarter"] {
        for _ in 0..3 {
            std::hint::black_box(render(&background, method, &cached, &mut text));
        }
        let mut render_ms = Vec::new();
        let mut jpeg_ms = Vec::new();
        let mut total_ms = Vec::new();
        let mut sizes = Vec::new();
        let mut last = None;
        for _ in 0..frames {
            let began = Instant::now();
            let frame = render(&background, method, &cached, &mut text);
            let drawn = began.elapsed().as_secs_f64() * 1000.;
            let encoded = jpeg(&frame, 88)?;
            let total = began.elapsed().as_secs_f64() * 1000.;
            render_ms.push(drawn);
            jpeg_ms.push(total - drawn);
            total_ms.push(total);
            sizes.push(encoded.len());
            last = Some((frame, encoded));
        }
        let (frame, encoded) = last.unwrap();
        std::fs::write(dir.join(format!("{stem}-{method}.png")), png(&frame)?)?;
        std::fs::write(dir.join(format!("{stem}-{method}.jpg")), encoded.as_slice())?;
        let decoded = image::load_from_memory(&encoded)?.to_rgb8();
        decoded.save(dir.join(format!("{stem}-{method}-jpeg.png")))?;
        let mut error = 0.;
        let mut absolute = 0.;
        let mut edge_error = 0.;
        let mut edge_count = 0usize;
        for (index, (a, b)) in frame
            .data()
            .chunks_exact(4)
            .zip(decoded.pixels())
            .enumerate()
        {
            let (x, y) = ((index as u32 % W) as f32, (index as u32 / W) as f32);
            let edge = CARDS.iter().any(|cx| {
                x >= *cx
                    && x < *cx + 456.
                    && (44. ..394.).contains(&y)
                    && (x - *cx < 4. || *cx + 456. - x < 4. || y < 48. || y > 390.)
            });
            for channel in 0..3 {
                let diff = (a[channel] as f64 - b[channel] as f64).abs();
                absolute += diff;
                error += diff * diff;
                if edge {
                    edge_error += diff;
                    edge_count += 1;
                }
            }
        }
        let summary = |values: &mut Vec<f64>| {
            let mean = values.iter().sum::<f64>() / values.len() as f64;
            values.sort_by(f64::total_cmp);
            json!({"mean":mean,"p50":values[values.len()/2],"p95":values[((values.len() as f64*0.95).ceil() as usize-1).min(values.len()-1)],"max":values[values.len()-1]})
        };
        let count = (W * H * 3) as f64;
        let mse = error / count;
        results.push(json!({"method":method,"frames":frames,"render_ms":summary(&mut render_ms),"jpeg_ms":summary(&mut jpeg_ms),"render_plus_jpeg_ms":summary(&mut total_ms),"jpeg_bytes":sizes.iter().sum::<usize>()/frames,"jpeg_mae":absolute/count,"jpeg_psnr_db":10.*(255.*255./mse).log10(),"highlight_edge_mae":edge_error/edge_count as f64}));
    }
    let report = json!({"experiment":"offline only; no USB; simulated data","width":W,"height":H,"jpeg_quality":88,"cached_quarter_build_ms":cache_ms,"cache_invalidation":"fixed background in this experiment; changing background/dimensions requires rebuilding the cache; foreground is drawn every frame","glyph_cache":"warm after three frames; font loading excluded","results":results});
    std::fs::write(
        dir.join("benchmark.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
