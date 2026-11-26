//! ZEN —— 卡片式仪表盘 v2：tiny-skia 抗锯齿渲染 + 中文 TTF 字体。
//!
//! 渲染层：tiny-skia（圆角卡片/描边圆环/圆角频谱条）+ fontdue（TTF 文字）。
//! 数据层与 USB 驱动完全复用 trofeo-lcd。
//! 用法：
//!   zen                驱动 LCD
//!   zen --demo         假数据驱动
//!   zen --snapshot x.png [--demo]   渲染一帧存 PNG

#[cfg(target_os = "macos")]
#[path = "../smc_macos.rs"]
mod smc_macos;
#[cfg(target_os = "macos")]
#[path = "../audio_macos.rs"]
mod audio_macos;
#[cfg(target_os = "macos")]
#[path = "../amd_pm_macos.rs"]
mod amd_pm_macos;
#[path = "../pawnio.rs"]
mod pawnio;
#[path = "../audio.rs"]
mod audio;
#[path = "../cpu_sensor.rs"]
mod cpu_sensor;
#[path = "../cpu_freq.rs"]
mod cpu_freq;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use chrono::Local;
use fontdue::{Font, FontSettings};
use rustfft::num_complex::Complex32;
use rustfft::FftPlanner;
use sysinfo::System;
use tiny_skia::*;
use trofeo_lcd::{png_save, Framebuffer, LyLcd, Resolution, Rotation, TROFEO_VISION_9_16};

// ---------- 配色 ----------
const BG: (u8, u8, u8) = (10, 10, 12);
const FG: (u8, u8, u8) = (232, 232, 236);
const DIM: (u8, u8, u8) = (110, 110, 120);
const CARD_BG: (u8, u8, u8) = (18, 18, 23);
const CARD_EDGE: (u8, u8, u8) = (36, 36, 44);
const ACCENT: (u8, u8, u8) = (122, 198, 255);
const WARN: (u8, u8, u8) = (255, 178, 96);

const FFT_SIZE: usize = 1024;
const NUM_BARS: usize = 96;
const SAMPLE_RATE: u32 = 44_100;

// ---------- 文字渲染（fontdue → tiny-skia pixmap） ----------

struct TextR {
    font: Font,
}

impl TextR {
    fn load() -> Self {
        let candidates: Vec<(PathBuf, u32)> = vec![
            (PathBuf::from("/System/Library/Fonts/STHeiti Medium.ttc"), 0),
            (PathBuf::from("/System/Library/Fonts/Supplemental/Arial Unicode.ttf"), 0),
            (PathBuf::from("/System/Library/Fonts/HelveticaNeue.ttc"), 0),
        ];
        for (path, idx) in candidates {
            if let Ok(data) = std::fs::read(&path) {
                let settings = FontSettings {
                    collection_index: idx,
                    ..Default::default()
                };
                if let Ok(font) = Font::from_bytes(data, settings) {
                    eprintln!("font: {}", path.display());
                    return Self { font };
                }
            }
        }
        panic!("no usable font found");
    }

    fn draw(&self, pm: &mut Pixmap, x: f32, baseline: f32, size: f32, text: &str, c: (u8, u8, u8)) -> f32 {
        let mut pen_x = x;
        let w = pm.width() as i32;
        let h = pm.height() as i32;
        let data = pm.pixels_mut();
        for ch in text.chars() {
            let (metrics, bitmap) = self.font.rasterize(ch, size);
            let gx = pen_x as i32 + metrics.xmin;
            let gy = baseline as i32 - metrics.ymin - metrics.height as i32;
            for row in 0..metrics.height {
                for col in 0..metrics.width {
                    let cov = bitmap[row * metrics.width + col];
                    if cov == 0 {
                        continue;
                    }
                    let px = gx + col as i32;
                    let py = gy + row as i32;
                    if px < 0 || py < 0 || px >= w || py >= h {
                        continue;
                    }
                    let i = (py as usize) * (w as usize) + (px as usize);
                    let a = cov as u32;
                    let inv = 255 - a;
                    let d = data[i];
                    let nr = ((c.0 as u32 * a + d.red() as u32 * inv) / 255) as u8;
                    let ng = ((c.1 as u32 * a + d.green() as u32 * inv) / 255) as u8;
                    let nb = ((c.2 as u32 * a + d.blue() as u32 * inv) / 255) as u8;
                    data[i] = PremultipliedColorU8::from_rgba(nr, ng, nb, 255).unwrap();
                }
            }
            pen_x += metrics.advance_width;
        }
        pen_x - x
    }

    fn width(&self, size: f32, text: &str) -> f32 {
        text.chars()
            .map(|c| self.font.metrics(c, size).advance_width)
            .sum()
    }
}

// ---------- 图形助手 ----------

/// 手写圆角矩形路径（tiny-skia 0.11 移除了 RoundedRect）
fn rrect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> tiny_skia::Path {
    let mut pb = PathBuilder::new();
    let (x2, y2) = (x + w, y + h);
    pb.move_to(x + r, y);
    pb.line_to(x2 - r, y);
    pb.quad_to(x2, y, x2, y + r);
    pb.line_to(x2, y2 - r);
    pb.quad_to(x2, y2, x2 - r, y2);
    pb.line_to(x + r, y2);
    pb.quad_to(x, y2, x, y2 - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    pb.finish().unwrap()
}

fn card(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32) {
    let path = rrect_path(x, y, w, h, 16.0);
    let mut paint = Paint::default();
    paint.set_color_rgba8(CARD_BG.0, CARD_BG.1, CARD_BG.2, 255);
    pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    paint.set_color_rgba8(CARD_EDGE.0, CARD_EDGE.1, CARD_EDGE.2, 255);
    let stroke = Stroke { width: 1.0, ..Default::default() };
    pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
}

fn rrect_fill(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, c: (u8, u8, u8)) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let r = r.min(w / 2.0).min(h / 2.0);
    let path = rrect_path(x, y, w, h, r);
    let mut paint = Paint::default();
    paint.set_color_rgba8(c.0, c.1, c.2, 255);
    pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
}

fn circle(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, c: (u8, u8, u8)) {
    let rect = Rect::from_xywh(cx - r, cy - r, r * 2.0, r * 2.0).unwrap();
    let mut pb = PathBuilder::new();
    pb.push_oval(rect);
    let mut paint = Paint::default();
    paint.set_color_rgba8(c.0, c.1, c.2, 255);
    pm.fill_path(&pb.finish().unwrap(), &paint, FillRule::Winding, Transform::identity(), None);
}

/// 环形仪表：从顶部开始顺时针，frac 部分高亮
fn ring(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, width: f32, frac: f32, warn: bool) {
    let mut paint = Paint::default();
    paint.anti_alias = true;
    let stroke = Stroke { width, line_cap: LineCap::Round, ..Default::default() };
    // 底环
    paint.set_color_rgba8(44, 44, 52, 255);
    let rect = Rect::from_xywh(cx - r, cy - r, r * 2.0, r * 2.0).unwrap();
    let mut pb = PathBuilder::new();
    pb.push_oval(rect);
    pm.stroke_path(&pb.finish().unwrap(), &paint, &stroke, Transform::identity(), None);
    // 进度弧
    let frac = frac.clamp(0.0, 1.0);
    if frac > 0.005 {
        let c = if warn { WARN } else { ACCENT };
        paint.set_color_rgba8(c.0, c.1, c.2, 255);
        let start = -std::f32::consts::FRAC_PI_2;
        let end = start + frac * std::f32::consts::TAU;
        let steps = 72;
        let mut pb = PathBuilder::new();
        for i in 0..=steps {
            let a = start + (end - start) * (i as f32 / steps as f32);
            let (px, py) = (cx + r * a.cos(), cy + r * a.sin());
            if i == 0 {
                pb.move_to(px, py);
            } else {
                pb.line_to(px, py);
            }
        }
        pm.stroke_path(&pb.finish().unwrap(), &paint, &stroke, Transform::identity(), None);
    }
}

// ---------- Agent 状态（Kimi / ChatGPT / DSH） ----------

#[derive(Clone, Default)]
struct AgentRow {
    name: String,
    exists: bool,
    active: bool,
    status: String,
    info1: String,
    info2: String,
}

fn newest_file_recursive(dir: &Path, depth: u32, fname: &str) -> Option<PathBuf> {
    if depth == 0 || !dir.is_dir() {
        return None;
    }
    let mut best: Option<(SystemTime, PathBuf)> = None;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            let candidate = if p.is_dir() {
                newest_file_recursive(&p, depth - 1, fname)
            } else if p.file_name().map(|n| n == fname).unwrap_or(false) {
                Some(p.clone())
            } else {
                None
            };
            if let Some(c) = candidate {
                if let Ok(m) = c.metadata().and_then(|m| m.modified()) {
                    if best.as_ref().map(|(t, _)| m > *t).unwrap_or(true) {
                        best = Some((m, c));
                    }
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

fn sanitize(s: &str, max: usize) -> String {
    let collapsed = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() > max {
        let cut: String = collapsed.chars().take(max.saturating_sub(1)).collect();
        format!("{cut}…")
    } else {
        collapsed
    }
}

fn ago_string(mtime: SystemTime) -> String {
    let secs = SystemTime::now()
        .duration_since(mtime)
        .map(|d| d.as_secs())
        .unwrap_or(u64::MAX);
    if secs < 60 {
        "刚刚".into()
    } else if secs < 3600 {
        format!("{} 分钟前", secs / 60)
    } else if secs < 86400 {
        format!("{} 小时前", secs / 3600)
    } else {
        format!("{} 天前", secs / 86400)
    }
}

fn fmt_tokens(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1e6)
    } else if n >= 1000 {
        format!("{:.1}K", n as f64 / 1e3)
    } else {
        format!("{n}")
    }
}

/// Kimi Work：最新的 wire.jsonl 即当前活跃会话。
fn collect_kimi(home: &Path) -> AgentRow {
    let base = home.join("Library/Application Support/kimi-desktop/daimon-share/daimon/runtime/kimi-code/home/sessions");
    let Some(wire) = newest_file_recursive(&base, 5, "wire.jsonl") else {
        return AgentRow { name: "KIMI".into(), status: "未运行".into(), ..Default::default() };
    };
    let mtime = wire.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
    let since_last = SystemTime::now().duration_since(mtime).map(|d| d.as_secs()).unwrap_or(u64::MAX);

    let project = wire
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .map(|conv| conv.join("state.json"))
        .and_then(|s| std::fs::read_to_string(s).ok())
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("cwd").and_then(|c| c.as_str()).map(|s| s.to_string()))
        .and_then(|cwd| cwd.rsplit('/').next().map(|s| s.to_string()))
        .unwrap_or_default();

    let text = std::fs::read_to_string(&wire).unwrap_or_default();
    let mut msgs = 0u32;
    let mut out_tokens = 0u64;
    let mut last_user_text = String::new();
    let mut pending: std::collections::HashMap<String, String> = std::collections::HashMap::new();

    for line in text.lines() {
        if line.contains("\"usage.record\"") {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                if let Some(o) = v.pointer("/usage/output").and_then(|x| x.as_u64()) {
                    out_tokens += o;
                }
            }
            continue;
        }
        if line.contains("\"role\":\"user\"") {
            msgs += 1;
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                if let Some(parts) = v.pointer("/message/message/content").and_then(|c| c.as_array()) {
                    for part in parts {
                        if let Some(t) = part.get("text").and_then(|x| x.as_str()) {
                            let t = t.trim();
                            if !t.starts_with('<') && t.len() > 3 {
                                last_user_text = t.to_string();
                            }
                        }
                    }
                }
            }
            continue;
        }
        if line.contains("\"tool.call\"") {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                let ev = &v["event"];
                let id = ev.get("toolCallId").and_then(|x| x.as_str()).unwrap_or("").to_string();
                let name = ev.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                if !id.is_empty() {
                    pending.insert(id, name);
                }
            }
        } else if line.contains("\"tool.result\"") {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                if let Some(id) = v["event"].get("toolCallId").and_then(|x| x.as_str()) {
                    pending.remove(id);
                }
            }
        }
    }

    let (status, detail) = if !pending.is_empty() {
        let tool = pending.values().next().cloned().unwrap_or_default();
        if tool == "AskUserQuestion" {
            ("等待确认".to_string(), "需要你回复问题".to_string())
        } else {
            ("执行中".to_string(), format!("工具: {}", tool))
        }
    } else if since_last < 20 {
        ("思考中".to_string(), sanitize(&project, 18))
    } else {
        ("等待输入".to_string(), sanitize(&project, 18))
    };

    let snippet = sanitize(&last_user_text, 20);
    let info1 = if detail.starts_with("工具:") || detail.starts_with("需要") {
        detail
    } else if !snippet.is_empty() {
        snippet
    } else {
        detail
    };

    AgentRow {
        name: "KIMI".into(),
        exists: true,
        active: !pending.is_empty() || since_last < 20,
        status,
        info1,
        info2: format!("{} 条消息 · 输出 {} · {}", msgs, fmt_tokens(out_tokens), ago_string(mtime)),
    }
}

fn process_running(sys: &System, needle: &str) -> bool {
    sys.processes()
        .values()
        .any(|p| p.name().to_lowercase().contains(&needle.to_lowercase()))
}

fn collect_process_row(sys: &System, name: &str, needle: &str) -> AgentRow {
    let running = process_running(sys, needle);
    AgentRow {
        name: name.into(),
        exists: running,
        active: running,
        status: if running { "运行中" } else { "未运行" }.into(),
        info1: String::new(),
        info2: String::new(),
    }
}

fn collect_agents(home: &Path, sys: &System) -> Vec<AgentRow> {
    vec![
        collect_kimi(home),
        collect_process_row(sys, "CHATGPT", "chatgpt"),
        collect_process_row(sys, "DSH", "dsh"),
    ]
}

// ---------- 频谱 ----------

fn hann_window(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| 0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / (n as f32 - 1.0)).cos()))
        .collect()
}

fn precompute_bar_bins(fft_size: usize) -> Vec<(usize, usize)> {
    let nyquist = fft_size / 2;
    let hz_per_bin = SAMPLE_RATE as f32 / fft_size as f32;
    let (f_lo, f_hi) = (45f32, 15_000f32);
    (0..NUM_BARS)
        .map(|i| {
            let t0 = i as f32 / NUM_BARS as f32;
            let t1 = (i + 1) as f32 / NUM_BARS as f32;
            let f0 = f_lo * (f_hi / f_lo).powf(t0);
            let f1 = f_lo * (f_hi / f_lo).powf(t1);
            let b0 = ((f0 / hz_per_bin) as usize).min(nyquist - 1);
            let b1 = ((f1 / hz_per_bin) as usize).max(b0 + 1).min(nyquist);
            (b0, b1)
        })
        .collect()
}

fn is_silent(samples: &[f32], threshold: f32) -> bool {
    samples.iter().fold(0f32, |a, &s| a.max(s.abs())) < threshold
}

fn compute_bars(
    samples: &[f32],
    hann: &[f32],
    fft: &dyn rustfft::Fft<f32>,
    bar_bins: &[(usize, usize)],
    running_max: &mut f32,
) -> Vec<f32> {
    let mut buf: Vec<Complex32> = samples
        .iter()
        .zip(hann.iter())
        .map(|(s, w)| Complex32::new(s * w, 0.0))
        .collect();
    fft.process(&mut buf);
    let nyquist_bin = buf.len() / 2;
    let magnitudes: Vec<f32> = buf[..nyquist_bin].iter().map(|c| c.norm()).collect();
    let mut frame_max = 1e-6f32;
    let mut bars = vec![0f32; NUM_BARS];
    for (bar, &(lo, hi)) in bars.iter_mut().zip(bar_bins.iter()) {
        let mag = magnitudes[lo..hi].iter().fold(0f32, |a, &m| a.max(m));
        *bar = mag;
        frame_max = frame_max.max(mag);
    }
    *running_max = if frame_max > *running_max { frame_max } else { *running_max * 0.98 };
    let reference = (*running_max).max(1e-6);
    for bar in bars.iter_mut() {
        *bar = (*bar / reference).clamp(0.0, 1.0).powf(0.6);
    }
    bars
}

// ---------- 布局 ----------

#[allow(clippy::too_many_arguments)]
fn render(
    pm: &mut Pixmap,
    tr: &TextR,
    agents: &[AgentRow],
    bars: &[f32],
    cpu: f32,
    cores: &[f32],
    mem_used_gb: f32,
    mem_total_gb: f32,
    mem_frac: f32,
    temp: Option<f32>,
    tick: u64,
) {
    let w = pm.width() as f32;
    let h = pm.height() as f32;
    pm.fill(Color::from_rgba8(BG.0, BG.1, BG.2, 255));

    let card_y = 14f32;
    let card_h = h - 62.0 - 18.0 - card_y;

    // ===== 卡片 1：CPU =====
    let c1x = 14f32;
    let c1w = 400f32;
    card(pm, c1x, card_y, c1w, card_h);
    tr.draw(pm, c1x + 26.0, card_y + 40.0, 22.0, "CPU", DIM);
    let tmp = temp.map(|t| format!("{:.0}°C", t)).unwrap_or_else(|| "--".into());
    tr.draw(pm, c1x + 26.0, card_y + 72.0, 18.0, &tmp, DIM);
    let ring_cx = c1x + 112.0;
    let ring_cy = card_y + 172.0;
    ring(pm, ring_cx, ring_cy, 74.0, 9.0, cpu / 100.0, cpu > 85.0);
    let pct = format!("{:.0}%", cpu);
    let pw = tr.width(34.0, &pct);
    tr.draw(pm, ring_cx - pw / 2.0, ring_cy + 12.0, 34.0, &pct, FG);
    tr.draw(pm, c1x + 26.0, card_y + card_h - 30.0, 16.0, "12 核负载", DIM);
    // 每核负载条
    let bx = c1x + 236.0;
    for (i, c) in cores.iter().take(12).enumerate() {
        let y = card_y + 92.0 + i as f32 * 22.0;
        if y + 8.0 > card_y + card_h - 16.0 {
            break;
        }
        rrect_fill(pm, bx, y, 140.0, 8.0, 4.0, (34, 34, 40));
        rrect_fill(pm, bx, y, 140.0 * (c / 100.0).clamp(0.0, 1.0), 8.0, 4.0, DIM);
    }

    // ===== 卡片 2：KIMI =====
    let c2x = 430f32;
    let c2w = 460f32;
    card(pm, c2x, card_y, c2w, card_h);
    if let Some(kimi) = agents.first() {
        tr.draw(pm, c2x + 26.0, card_y + 40.0, 22.0, "KIMI", DIM);
        let dot_c = if kimi.active {
            if (tick / 5) % 2 == 0 { ACCENT } else { (30, 60, 84) }
        } else {
            (64, 64, 72)
        };
        circle(pm, c2x + 34.0, card_y + 82.0, 8.0, dot_c);
        tr.draw(pm, c2x + 56.0, card_y + 92.0, 28.0, &kimi.status, FG);
        tr.draw(pm, c2x + 26.0, card_y + 150.0, 22.0, &kimi.info1, ACCENT);
        tr.draw(pm, c2x + 26.0, card_y + 210.0, 18.0, &kimi.info2, DIM);
    }

    // ===== 卡片 3：其他 AGENT =====
    let c3x = 906f32;
    let c3w = 400f32;
    card(pm, c3x, card_y, c3w, card_h);
    tr.draw(pm, c3x + 26.0, card_y + 40.0, 22.0, "其他 AGENT", DIM);
    for (i, row) in agents.iter().skip(1).take(2).enumerate() {
        let y = card_y + 88.0 + i as f32 * 116.0;
        let dc = if row.active {
            if (tick / 5) % 2 == 0 { ACCENT } else { (30, 60, 84) }
        } else if row.exists {
            (64, 64, 72)
        } else {
            CARD_EDGE
        };
        circle(pm, c3x + 34.0, y + 10.0, 7.0, dc);
        let tc = if row.exists { FG } else { DIM };
        tr.draw(pm, c3x + 56.0, y + 20.0, 24.0, row.name.as_str(), tc);
        tr.draw(pm, c3x + 56.0, y + 54.0, 18.0, &row.status, DIM);
        if i == 0 {
            rrect_fill(pm, c3x + 26.0, y + 84.0, c3w - 52.0, 1.0, 0.0, CARD_EDGE);
        }
    }

    // ===== 卡片 4：内存 + 时钟 =====
    let c4x = 1322f32;
    let c4w = w - 14.0 - c4x;
    card(pm, c4x, card_y, c4w, card_h);
    tr.draw(pm, c4x + 26.0, card_y + 40.0, 22.0, "内存", DIM);
    let mring_cx = c4x + 112.0;
    let mring_cy = card_y + 172.0;
    ring(pm, mring_cx, mring_cy, 74.0, 9.0, mem_frac, mem_frac > 0.85);
    let mpct = format!("{:.0}%", mem_frac * 100.0);
    let mw = tr.width(34.0, &mpct);
    tr.draw(pm, mring_cx - mw / 2.0, mring_cy + 12.0, 34.0, &mpct, FG);
    let memdetail = format!("{:.1} / {:.0} GB", mem_used_gb, mem_total_gb);
    let mdw = tr.width(18.0, &memdetail);
    tr.draw(pm, mring_cx - mdw / 2.0, card_y + 296.0, 18.0, &memdetail, DIM);
    // 时钟
    let now = Local::now();
    let time = now.format("%H:%M").to_string();
    let secs = now.format("%S").to_string();
    let date = now.format("%m月%d日 %a").to_string().replace("Mon", "周一").replace("Tue", "周二").replace("Wed", "周三").replace("Thu", "周四").replace("Fri", "周五").replace("Sat", "周六").replace("Sun", "周日");
    let clk_x = c4x + 250.0;
    tr.draw(pm, clk_x, card_y + 190.0, 72.0, &time, FG);
    let tw2 = tr.width(72.0, &time);
    tr.draw(pm, clk_x + tw2 + 10.0, card_y + 190.0, 24.0, &secs, DIM);
    tr.draw(pm, clk_x, card_y + 250.0, 20.0, &date, DIM);

    // ===== 底部频谱 =====
    let spec_top = h - 58.0;
    rrect_fill(pm, 0.0, spec_top - 6.0, w, 1.0, 0.0, CARD_EDGE);
    let bw = 16f32;
    let gap = 4f32;
    let max_h = 44f32;
    for (i, v) in bars.iter().enumerate() {
        let x = i as f32 * (bw + gap);
        if x + bw > w {
            break;
        }
        let bh = max_h * v;
        if bh <= 1.0 {
            rrect_fill(pm, x, h - 10.0, bw, 2.0, 1.0, CARD_EDGE);
        } else {
            rrect_fill(pm, x, h - 10.0 - bh, bw, bh, 2.0, DIM);
            rrect_fill(pm, x, h - 10.0 - bh, bw, 3.0, 1.5, ACCENT);
        }
    }
}

// ---------- 主程序 ----------

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let demo = args.iter().any(|a| a == "--demo");
    let snapshot = args
        .windows(2)
        .find(|w| w[0] == "--snapshot")
        .map(|w| PathBuf::from(&w[1]));

    let home = std::env::var("HOME").map(PathBuf::from).unwrap_or_default();
    let resolution: Resolution = TROFEO_VISION_9_16;

    let audio_ring = if snapshot.is_some() {
        None
    } else {
        match audio::spawn_capture() {
            Ok(r) => Some(r),
            Err(e) => {
                eprintln!("audio capture unavailable: {e}");
                None
            }
        }
    };

    let tr = TextR::load();
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(FFT_SIZE);
    let hann = hann_window(FFT_SIZE);
    let bar_bins = precompute_bar_bins(FFT_SIZE);
    let mut bar_heights = vec![0f32; NUM_BARS];
    let mut running_max = 1e-6f32;

    let mut sys = System::new_all();
    sys.refresh_all();
    let sensor = cpu_sensor::CpuSensor::new();

    let mut pm = Pixmap::new(resolution.width, resolution.height).unwrap();
    let mut fb = Framebuffer::new(resolution);

    let mut lcd = if snapshot.is_none() { Some(LyLcd::open()?) } else { None };

    let mut agents: Vec<AgentRow> = Vec::new();
    let mut last_agent = Instant::now() - Duration::from_secs(60);
    let mut last_sys = Instant::now() - Duration::from_secs(60);
    let mut cpu_v = 0f32;
    let mut cores_v: Vec<f32> = Vec::new();
    let mut mem_frac_v = 0f32;
    let mut mem_used_gb = 0f32;
    let mut mem_total_gb = 0f32;
    let mut temp_v: Option<f32> = None;
    let mut last_sound = Instant::now();
    let mut tick: u64 = 0;

    loop {
        let frame_start = Instant::now();
        tick += 1;

        let samples = audio_ring
            .as_ref()
            .map(|r| audio::take_latest(r, FFT_SIZE))
            .unwrap_or_else(|| vec![0f32; FFT_SIZE]);
        let sound_active = !is_silent(&samples, 0.005);
        if sound_active {
            last_sound = Instant::now();
        }
        let raw = compute_bars(&samples, &hann, fft.as_ref(), &bar_bins, &mut running_max);
        for (hgt, &target) in bar_heights.iter_mut().zip(raw.iter()) {
            if target > *hgt {
                *hgt = target;
            } else {
                *hgt = *hgt * 0.75 + target * 0.25;
            }
        }

        if last_sys.elapsed() >= Duration::from_secs(2) {
            sys.refresh_cpu_usage();
            sys.refresh_memory();
            cpu_v = sys.global_cpu_info().cpu_usage();
            cores_v = sys.cpus().iter().map(|c| c.cpu_usage()).collect();
            mem_frac_v = sys.used_memory() as f32 / sys.total_memory().max(1) as f32;
            mem_used_gb = sys.used_memory() as f32 / 1e9;
            mem_total_gb = sys.total_memory() as f32 / 1e9;
            temp_v = sensor.get_temp_c();
            last_sys = Instant::now();
        }

        if last_agent.elapsed() >= Duration::from_secs(3) {
            sys.refresh_processes();
            agents = if demo {
                vec![
                    AgentRow {
                        name: "KIMI".into(),
                        exists: true,
                        active: tick % 10 < 6,
                        status: "执行中".into(),
                        info1: "工具: Bash".into(),
                        info2: "128 条消息 · 输出 947.5K · 刚刚".into(),
                    },
                    AgentRow {
                        name: "CHATGPT".into(),
                        exists: true,
                        active: false,
                        status: "运行中".into(),
                        info1: String::new(),
                        info2: String::new(),
                    },
                    AgentRow {
                        name: "DSH".into(),
                        exists: false,
                        active: false,
                        status: "未运行".into(),
                        info1: String::new(),
                        info2: String::new(),
                    },
                ]
            } else {
                collect_agents(&home, &sys)
            };
            last_agent = Instant::now();
        }

        render(&mut pm, &tr, &agents, &bar_heights, cpu_v, &cores_v, mem_used_gb, mem_total_gb, mem_frac_v, temp_v, tick);

        // RGBA → RGB 拷入帧缓冲
        {
            let src = pm.pixels();
            let dst = fb.as_bytes_mut();
            for (i, px) in src.iter().enumerate() {
                dst[i * 3] = px.red();
                dst[i * 3 + 1] = px.green();
                dst[i * 3 + 2] = px.blue();
            }
        }

        if let Some(path) = &snapshot {
            png_save::save(&fb, path.to_string_lossy().trim_end_matches(".png"))?;
            println!("snapshot saved near {}", path.display());
            return Ok(());
        }

        if let Some(l) = lcd.as_ref() {
            l.send_framebuffer(&fb, 88, Rotation::Deg0)?;
        }

        let idle = last_sound.elapsed() >= Duration::from_millis(800) && !agents.iter().any(|a| a.active);
        let target = Duration::from_secs_f32(1.0 / if idle { 2.0 } else { 12.0 });
        let spent = frame_start.elapsed();
        if spent < target {
            std::thread::sleep(target - spent);
        }
    }
}
