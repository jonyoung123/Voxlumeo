//! Native renderer for the audience stage (NDI output, Phase 9).
//!
//! Draws the same `RenderPayload` that the OBS overlay and the projector
//! show, into an RGBA frame with transparency. Its rules mirror
//! `src/styles/stage.css` (the one audience stylesheet):
//! - sizes follow the frame height: text 5 % (fullscreen 6.4 %), the
//!   reference line 2.6 % (3 %), line height 1.28, all times the style's
//!   font scale
//! - safe margins are a percentage of the frame, as `padding` in the CSS
//! - the box has 0.45 em × 0.9 em padding and a 0.3 em radius, measured
//!   against a 16 px root font at 1080 px and scaled with the frame
//! - plates, colours, alignment, layouts and the outline-plus-shadow
//!   treatment match the CSS; lines are balanced like `text-wrap: balance`
//!
//! Only approved payload text is drawn; nothing else exists here.

use std::sync::OnceLock;

use rustybuzz::{Face, UnicodeBuffer};
use tiny_skia::{
    Color, FillRule, Paint, PathBuilder, Pixmap, PremultipliedColorU8, Rect, Stroke, Transform,
};

use super::program::{OutputStyle, Plate, RenderPayload, StageLayout, TextAlign};

/// Lato Bold 2.015 (SIL Open Font License; `assets/fonts/OFL.txt`), the
/// face the overlay uses (`font-weight: 700`).
const FONT: &[u8] = include_bytes!("../../assets/fonts/Lato-Bold.ttf");

fn face() -> &'static Face<'static> {
    static FACE: OnceLock<Face<'static>> = OnceLock::new();
    FACE.get_or_init(|| Face::from_slice(FONT, 0).expect("bundled Lato Bold is a valid font"))
}

/// A finished frame: straight (not premultiplied) BGRA, row-major, no
/// padding between rows, which is what NDI's BGRA format expects.
#[derive(Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

impl Frame {
    /// Alpha of one pixel (tests and diagnostics).
    pub fn alpha_at(&self, x: u32, y: u32) -> u8 {
        self.bgra[((y * self.width + x) * 4 + 3) as usize]
    }
}

const INK: (u8, u8, u8) = (0x14, 0x18, 0x2b);
const PAPER: (u8, u8, u8) = (0xf5, 0xf4, 0xfb);
const MINT: (u8, u8, u8) = (0xb7, 0xf4, 0xd1);

/// One shaped run of text: glyph ids with pen positions, in pixels.
struct Shaped {
    glyphs: Vec<(u16, f32)>,
    width: f32,
}

fn shape(text: &str, px: f32) -> Shaped {
    let face = face();
    let scale = px / face.units_per_em() as f32;
    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(text);
    let output = rustybuzz::shape(face, &[], buffer);
    let mut pen = 0.0;
    let mut glyphs = Vec::with_capacity(output.len());
    for (info, pos) in output.glyph_infos().iter().zip(output.glyph_positions()) {
        glyphs.push((info.glyph_id as u16, pen + pos.x_offset as f32 * scale));
        pen += pos.x_advance as f32 * scale;
    }
    Shaped { glyphs, width: pen }
}

fn width_of(text: &str, px: f32) -> f32 {
    shape(text, px).width
}

/// Greedy wrap at `max` pixels; words longer than a line break anywhere
/// (`overflow-wrap: anywhere`).
fn wrap_greedy(text: &str, px: f32, max: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_owned()
        } else {
            format!("{current} {word}")
        };
        if width_of(&candidate, px) <= max || current.is_empty() && width_of(word, px) <= max {
            current = candidate;
            continue;
        }
        if !current.is_empty() {
            lines.push(std::mem::take(&mut current));
        }
        if width_of(word, px) <= max {
            current = word.to_owned();
        } else {
            // Break an over-long word by characters.
            let mut piece = String::new();
            for c in word.chars() {
                piece.push(c);
                if width_of(&piece, px) > max && piece.chars().count() > 1 {
                    piece.pop();
                    lines.push(std::mem::take(&mut piece));
                    piece.push(c);
                }
            }
            current = piece;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// `text-wrap: balance`: the narrowest width that keeps the greedy line
/// count, so a two-line verse splits evenly instead of leaving one word.
fn wrap_balanced(text: &str, px: f32, max: f32) -> Vec<String> {
    let greedy = wrap_greedy(text, px, max);
    if greedy.len() < 2 {
        return greedy;
    }
    let (mut lo, mut hi) = (max / greedy.len() as f32, max);
    for _ in 0..12 {
        let mid = (lo + hi) / 2.0;
        if wrap_greedy(text, px, mid).len() > greedy.len() {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    wrap_greedy(text, px, hi)
}

fn color(rgb: (u8, u8, u8), alpha: f32) -> Color {
    Color::from_rgba8(
        rgb.0,
        rgb.1,
        rgb.2,
        (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

fn text_path(shaped: &Shaped, px: f32, x: f32, baseline: f32) -> Option<tiny_skia::Path> {
    struct Builder<'a> {
        pb: &'a mut PathBuilder,
        x: f32,
        y: f32,
        s: f32,
    }
    impl rustybuzz::ttf_parser::OutlineBuilder for Builder<'_> {
        fn move_to(&mut self, x: f32, y: f32) {
            self.pb.move_to(self.x + x * self.s, self.y - y * self.s);
        }
        fn line_to(&mut self, x: f32, y: f32) {
            self.pb.line_to(self.x + x * self.s, self.y - y * self.s);
        }
        fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
            self.pb.quad_to(
                self.x + x1 * self.s,
                self.y - y1 * self.s,
                self.x + x * self.s,
                self.y - y * self.s,
            );
        }
        fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
            self.pb.cubic_to(
                self.x + x1 * self.s,
                self.y - y1 * self.s,
                self.x + x2 * self.s,
                self.y - y2 * self.s,
                self.x + x * self.s,
                self.y - y * self.s,
            );
        }
        fn close(&mut self) {
            self.pb.close();
        }
    }
    let face = face();
    let s = px / face.units_per_em() as f32;
    let mut pb = PathBuilder::new();
    for &(glyph, gx) in &shaped.glyphs {
        let mut builder = Builder {
            pb: &mut pb,
            x: x + gx,
            y: baseline,
            s,
        };
        let _ = face.outline_glyph(rustybuzz::ttf_parser::GlyphId(glyph), &mut builder);
    }
    pb.finish()
}

/// Three box-blur passes approximate a Gaussian of `sigma` on an alpha map.
fn blur(alpha: &mut [f32], w: usize, h: usize, sigma: f32) {
    let r = ((sigma * (12.0f32 / 3.0 + 1.0).sqrt()) / 2.0)
        .round()
        .max(1.0) as usize;
    let mut tmp = vec![0.0f32; alpha.len()];
    for _ in 0..3 {
        for y in 0..h {
            let row = &alpha[y * w..(y + 1) * w];
            let out = &mut tmp[y * w..(y + 1) * w];
            let mut sum: f32 = row[..r.min(w)].iter().sum();
            for x in 0..w {
                if x + r < w {
                    sum += row[x + r];
                }
                if x > r {
                    sum -= row[x - r - 1];
                }
                out[x] = sum / (2 * r + 1) as f32;
            }
        }
        for x in 0..w {
            let mut sum: f32 = (0..r.min(h)).map(|y| tmp[y * w + x]).sum();
            for y in 0..h {
                if y + r < h {
                    sum += tmp[(y + r) * w + x];
                }
                if y > r {
                    sum -= tmp[(y - r - 1) * w + x];
                }
                alpha[y * w + x] = sum / (2 * r + 1) as f32;
            }
        }
    }
}

struct Run {
    shaped: Shaped,
    px: f32,
    x: f32,
    baseline: f32,
    rgb: (u8, u8, u8),
}

/// Render one payload into a `width` × `height` frame (overlay style).
pub fn render(payload: &RenderPayload, width: u32, height: u32) -> Frame {
    let mut pixmap = Pixmap::new(width.max(2), height.max(2)).expect("frame size is valid");
    let (w, h) = (pixmap.width() as f32, pixmap.height() as f32);
    let style: OutputStyle = payload.style;
    let fullscreen = style.layout == StageLayout::Fullscreen;
    if fullscreen {
        pixmap.fill(color(INK, 1.0));
    }
    if payload.visible && !payload.lines.is_empty() {
        draw_box(&mut pixmap, payload, &style, w, h, fullscreen);
    }
    to_bgra(&pixmap)
}

fn draw_box(
    pixmap: &mut Pixmap,
    payload: &RenderPayload,
    style: &OutputStyle,
    w: f32,
    h: f32,
    fullscreen: bool,
) {
    let scale = style.font_scale.clamp(0.5, 2.5);
    let text_px = h * if fullscreen { 0.064 } else { 0.05 } * scale;
    let meta_px = h * if fullscreen { 0.03 } else { 0.026 } * scale;
    let line_h = text_px * 1.28;
    let meta_line_h = meta_px * 1.2;
    let em = 16.0 * h / 1080.0;
    let (box_pad_x, box_pad_y, radius) = (0.9 * em, 0.45 * em, 0.3 * em);
    let margin = f32::from(style.margin.min(20)) / 100.0;
    let (pad_x, pad_y) = (w * margin, h * margin);
    let avail = (w - 2.0 * pad_x).max(1.0);
    let box_max = if style.layout == StageLayout::LowerThird {
        avail
    } else {
        avail * 0.88
    };
    let inner_max = (box_max - 2.0 * box_pad_x).max(text_px);

    let lines: Vec<String> = payload
        .lines
        .iter()
        .flat_map(|l| wrap_balanced(l, text_px, inner_max))
        .collect();
    let meta: Vec<String> = match (&payload.meta, style.show_meta) {
        (Some(m), true) if !m.trim().is_empty() => wrap_greedy(m, meta_px, inner_max),
        _ => Vec::new(),
    };
    let shaped: Vec<Shaped> = lines.iter().map(|l| shape(l, text_px)).collect();
    let meta_shaped: Vec<Shaped> = meta.iter().map(|l| shape(l, meta_px)).collect();
    let inner_w = shaped
        .iter()
        .chain(meta_shaped.iter())
        .map(|s| s.width)
        .fold(0.0f32, f32::max)
        .min(inner_max);
    let meta_block = if meta_shaped.is_empty() {
        0.0
    } else {
        0.55 * meta_px + meta_line_h * meta_shaped.len() as f32
    };
    let box_w = inner_w + 2.0 * box_pad_x;
    let box_h = line_h * shaped.len() as f32 + meta_block + 2.0 * box_pad_y;
    let box_x = match style.align {
        TextAlign::Left => pad_x,
        TextAlign::Center => (w - box_w) / 2.0,
        TextAlign::Right => w - pad_x - box_w,
    };
    let box_y = match style.layout {
        StageLayout::LowerThird => h - pad_y - box_h,
        _ => (h - box_h) / 2.0,
    };

    // Plate behind the text (the overlay default has none).
    let plate = match style.plate {
        Plate::None => None,
        Plate::Translucent => Some(color(INK, 0.72)),
        Plate::Solid => Some(color(INK, 1.0)),
    };
    if let Some(fill) = plate
        && let Some(path) = rounded_rect(box_x, box_y, box_w, box_h, radius)
    {
        let mut paint = Paint::default();
        paint.set_color(fill);
        paint.anti_alias = true;
        pixmap.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    let face = face();
    let line_x = |width: f32| match style.align {
        TextAlign::Left => box_x + box_pad_x,
        TextAlign::Center => box_x + (box_w - width) / 2.0,
        TextAlign::Right => box_x + box_w - box_pad_x - width,
    };
    let baseline_in = |px: f32, lh: f32| {
        let units = face.units_per_em() as f32;
        let (asc, desc) = (
            face.ascender() as f32 * px / units,
            face.descender() as f32 * px / units,
        );
        (lh - (asc - desc)) / 2.0 + asc
    };
    let text_rgb = if fullscreen { PAPER } else { (255, 255, 255) };
    let mut runs: Vec<Run> = Vec::new();
    let mut y = box_y + box_pad_y;
    for s in shaped {
        let x = line_x(s.width);
        runs.push(Run {
            baseline: y + baseline_in(text_px, line_h),
            shaped: s,
            px: text_px,
            x,
            rgb: text_rgb,
        });
        y += line_h;
    }
    if !meta_shaped.is_empty() {
        y += 0.55 * meta_px;
        for s in meta_shaped {
            let x = line_x(s.width);
            runs.push(Run {
                baseline: y + baseline_in(meta_px, meta_line_h),
                shaped: s,
                px: meta_px,
                x,
                rgb: MINT,
            });
            y += meta_line_h;
        }
    }

    if !fullscreen {
        draw_shadows(pixmap, &runs, box_x, box_y, box_w, box_h, text_px);
    }
    for run in &runs {
        if let Some(path) = text_path(&run.shaped, run.px, run.x, run.baseline) {
            let mut paint = Paint::default();
            paint.set_color(color(run.rgb, 1.0));
            paint.anti_alias = true;
            pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }
}

/// The CSS `text-shadow` stack: a tight outline (0 0 0.06em, 95 %), a
/// close shadow (0 0.05em 0.12em, 90 %) and a soft one (0 0.1em 0.4em, 60 %).
fn draw_shadows(
    pixmap: &mut Pixmap,
    runs: &[Run],
    box_x: f32,
    box_y: f32,
    box_w: f32,
    box_h: f32,
    text_px: f32,
) {
    let spread = 0.6 * text_px;
    let (fw, fh) = (pixmap.width() as i32, pixmap.height() as i32);
    let x0 = ((box_x - spread).floor() as i32).clamp(0, fw);
    let y0 = ((box_y - spread).floor() as i32).clamp(0, fh);
    let x1 = ((box_x + box_w + spread).ceil() as i32).clamp(0, fw);
    let y1 = ((box_y + box_h + spread).ceil() as i32).clamp(0, fh);
    let (rw, rh) = ((x1 - x0) as u32, (y1 - y0) as u32);
    if rw == 0 || rh == 0 {
        return;
    }
    let Some(mut mask) = Pixmap::new(rw, rh) else {
        return;
    };
    let shift = Transform::from_translate(-(x0 as f32), -(y0 as f32));
    let mut paint = Paint::default();
    paint.set_color(Color::BLACK);
    paint.anti_alias = true;
    for run in runs {
        if let Some(path) = text_path(&run.shaped, run.px, run.x, run.baseline) {
            mask.fill_path(&path, &paint, FillRule::Winding, shift, None);
            // The 0.06em outline, drawn as a stroke and softened below.
            let stroke = Stroke {
                width: 0.06 * run.px,
                ..Stroke::default()
            };
            mask.stroke_path(&path, &paint, &stroke, shift, None);
        }
    }
    let base: Vec<f32> = mask
        .pixels()
        .iter()
        .map(|p| p.alpha() as f32 / 255.0)
        .collect();
    let (w, h) = (rw as usize, rh as usize);
    let layers = [
        (0.0, 0.03 * text_px, 0.95),
        (0.05 * text_px, 0.06 * text_px, 0.9),
        (0.1 * text_px, 0.2 * text_px, 0.6),
    ];
    let mut total = vec![0.0f32; base.len()];
    for (dy, sigma, strength) in layers {
        let shift_rows = dy.round() as usize;
        let mut layer = vec![0.0f32; base.len()];
        for y in shift_rows..h {
            layer[y * w..(y + 1) * w]
                .copy_from_slice(&base[(y - shift_rows) * w..(y - shift_rows + 1) * w]);
        }
        blur(&mut layer, w, h, sigma.max(0.5));
        for (t, a) in total.iter_mut().zip(layer) {
            // "Over" composition of successive black shadows.
            let a = (a * strength).min(1.0);
            *t = *t + a * (1.0 - *t);
        }
    }
    let pixels = pixmap.pixels_mut();
    for y in 0..h {
        for x in 0..w {
            let a = total[y * w + x];
            if a <= 0.002 {
                continue;
            }
            let i = (y0 as usize + y) * fw as usize + x0 as usize + x;
            let dst = pixels[i];
            let keep = 1.0 - a;
            let blend = |c: u8| (c as f32 * keep).round() as u8;
            let alpha = (a * 255.0 + dst.alpha() as f32 * keep).round().min(255.0) as u8;
            pixels[i] = PremultipliedColorU8::from_rgba(
                blend(dst.red()).min(alpha),
                blend(dst.green()).min(alpha),
                blend(dst.blue()).min(alpha),
                alpha,
            )
            .unwrap_or(dst);
        }
    }
}

fn rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w / 2.0).min(h / 2.0);
    let rect = Rect::from_xywh(x, y, w, h)?;
    let mut pb = PathBuilder::new();
    pb.move_to(rect.left() + r, rect.top());
    pb.line_to(rect.right() - r, rect.top());
    pb.quad_to(rect.right(), rect.top(), rect.right(), rect.top() + r);
    pb.line_to(rect.right(), rect.bottom() - r);
    pb.quad_to(rect.right(), rect.bottom(), rect.right() - r, rect.bottom());
    pb.line_to(rect.left() + r, rect.bottom());
    pb.quad_to(rect.left(), rect.bottom(), rect.left(), rect.bottom() - r);
    pb.line_to(rect.left(), rect.top() + r);
    pb.quad_to(rect.left(), rect.top(), rect.left() + r, rect.top());
    pb.close();
    pb.finish()
}

/// Premultiplied RGBA → straight BGRA.
fn to_bgra(pixmap: &Pixmap) -> Frame {
    let mut bgra = Vec::with_capacity(pixmap.data().len());
    for p in pixmap.pixels() {
        let a = p.alpha();
        let straight = |c: u8| {
            if a == 0 {
                0
            } else {
                ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8
            }
        };
        bgra.extend_from_slice(&[
            straight(p.blue()),
            straight(p.green()),
            straight(p.red()),
            a,
        ]);
    }
    Frame {
        width: pixmap.width(),
        height: pixmap.height(),
        bgra,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(lines: &[&str], meta: Option<&str>, style: OutputStyle) -> RenderPayload {
        RenderPayload {
            epoch: "e".into(),
            revision: 1,
            visible: true,
            kind: None,
            lines: lines.iter().map(|l| (*l).to_owned()).collect(),
            meta: meta.map(str::to_owned),
            style,
        }
    }

    fn opaque_rows(frame: &Frame) -> (u32, u32) {
        let mut first = u32::MAX;
        let mut last = 0;
        for y in 0..frame.height {
            if (0..frame.width).any(|x| frame.alpha_at(x, y) > 128) {
                first = first.min(y);
                last = y;
            }
        }
        (first, last)
    }

    #[test]
    fn blank_and_hidden_frames_are_fully_transparent() {
        let mut hidden = payload(
            &["For God so loved the world"],
            Some("John 3:16 · WEB"),
            OutputStyle::OVERLAY_DEFAULT,
        );
        hidden.visible = false;
        let frame = render(&hidden, 640, 360);
        assert_eq!(frame.bgra.len(), 640 * 360 * 4);
        assert!(frame.bgra.as_chunks::<4>().0.iter().all(|p| p[3] == 0));
    }

    #[test]
    fn lower_third_text_sits_in_the_bottom_safe_area() {
        let frame = render(
            &payload(
                &["For God so loved the world"],
                Some("John 3:16 · WEB"),
                OutputStyle::OVERLAY_DEFAULT,
            ),
            1920,
            1080,
        );
        let (top, bottom) = opaque_rows(&frame);
        assert!(
            top > 1080 / 2,
            "text starts in the lower half (top row {top})"
        );
        assert!(
            bottom < 1080 - 1080 * 6 / 100,
            "inside the 6 % margin (bottom row {bottom})"
        );
        // The camera stays visible: no plate, so the top of the frame is clear.
        assert!((0..1920).all(|x| frame.alpha_at(x, 100) == 0));
        // Text is white (BGR 255) where it is opaque.
        let i = frame
            .bgra
            .as_chunks::<4>()
            .0
            .iter()
            .position(|p| p[3] == 255 && p[0] > 250 && p[1] > 250 && p[2] > 250);
        assert!(i.is_some(), "white text pixels present");
    }

    #[test]
    fn plates_layouts_and_alignment_follow_the_style() {
        let solid = OutputStyle {
            plate: Plate::Solid,
            layout: StageLayout::Center,
            align: TextAlign::Left,
            ..OutputStyle::OVERLAY_DEFAULT
        };
        let frame = render(&payload(&["Amazing grace"], None, solid), 1280, 720);
        let (top, bottom) = opaque_rows(&frame);
        let middle = (top + bottom) / 2;
        assert!(
            (330..=390).contains(&middle),
            "centred vertically (middle row {middle})"
        );
        // Left aligned: the plate starts at the left safe margin.
        let first_x = (0..1280)
            .find(|&x| frame.alpha_at(x, middle) == 255)
            .unwrap();
        assert!(
            (70..=82).contains(&first_x),
            "plate starts at the 6 % margin (x {first_x})"
        );

        let fullscreen = OutputStyle {
            layout: StageLayout::Fullscreen,
            ..OutputStyle::OVERLAY_DEFAULT
        };
        let frame = render(&payload(&["Amazing grace"], None, fullscreen), 640, 360);
        assert!(
            frame.bgra.as_chunks::<4>().0.iter().all(|p| p[3] == 255),
            "fullscreen is opaque"
        );
    }

    #[test]
    fn long_lines_wrap_and_balance_within_the_frame() {
        let text = "And we know that all things work together for good to those who love God, to those who are called according to his purpose.";
        let lines = wrap_balanced(text, 54.0, 1600.0);
        assert!(lines.len() >= 2);
        let widths: Vec<f32> = lines.iter().map(|l| width_of(l, 54.0)).collect();
        assert!(widths.iter().all(|&w| w <= 1600.0));
        let (min, max) = widths
            .iter()
            .fold((f32::MAX, 0.0f32), |(a, b), &w| (a.min(w), b.max(w)));
        assert!(
            min > max * 0.6,
            "balanced lines, not one long and one short: {widths:?}"
        );
        // An unbreakable word still fits by breaking anywhere.
        let long = "x".repeat(200);
        assert!(
            wrap_greedy(&long, 54.0, 400.0)
                .iter()
                .all(|l| width_of(l, 54.0) <= 400.0)
        );
        let frame = render(
            &payload(
                &[text],
                Some("Romans 8:28 · WEB"),
                OutputStyle::OVERLAY_DEFAULT,
            ),
            1280,
            720,
        );
        let (top, _) = opaque_rows(&frame);
        assert!(top > 0, "nothing clipped at the top");
    }
}

#[cfg(test)]
mod preview {
    use super::*;

    /// Writes sample frames over a checkerboard for visual review:
    /// `VX_FRAME_DIR=/path cargo test write_preview_frames -- --ignored`.
    #[test]
    #[ignore = "writes PNG files for visual review"]
    fn write_preview_frames() {
        let dir = std::env::var("VX_FRAME_DIR").expect("set VX_FRAME_DIR");
        let samples = [
            (
                "lower-third",
                OutputStyle::OVERLAY_DEFAULT,
                vec![
                    "For God so loved the world, that he gave his one and only Son, that whoever believes in him should not perish, but have eternal life.",
                ],
                Some("John 3:16 · WEB"),
            ),
            (
                "translucent-left",
                OutputStyle {
                    plate: Plate::Translucent,
                    align: TextAlign::Left,
                    ..OutputStyle::OVERLAY_DEFAULT
                },
                vec![
                    "Amazing grace! How sweet the sound",
                    "That saved a wretch like me!",
                ],
                Some("Amazing Grace"),
            ),
            (
                "fullscreen",
                OutputStyle {
                    layout: StageLayout::Fullscreen,
                    ..OutputStyle::OVERLAY_DEFAULT
                },
                vec!["The Lord is my shepherd; I shall not want."],
                Some("Psalm 23:1 · KJV"),
            ),
        ];
        for (name, style, lines, meta) in samples {
            let payload = RenderPayload {
                epoch: "e".into(),
                revision: 1,
                visible: true,
                kind: None,
                lines: lines.into_iter().map(str::to_owned).collect(),
                meta: meta.map(str::to_owned),
                style,
            };
            let frame = render(&payload, 1920, 1080);
            let mut out = Pixmap::new(1920, 1080).unwrap();
            for (i, (px, src)) in out
                .pixels_mut()
                .iter_mut()
                .zip(frame.bgra.as_chunks::<4>().0.iter())
                .enumerate()
            {
                let (x, y) = (i % 1920, i / 1920);
                // A bright/dark checkerboard shows both outline and alpha.
                let bg: f32 = if (x / 60 + y / 60) % 2 == 0 {
                    235.0
                } else {
                    90.0
                };
                let a = src[3] as f32 / 255.0;
                let mix = |c: u8| (c as f32 * a + bg * (1.0 - a)).round() as u8;
                *px = PremultipliedColorU8::from_rgba(mix(src[2]), mix(src[1]), mix(src[0]), 255)
                    .unwrap();
            }
            out.save_png(format!("{dir}/{name}.png")).unwrap();
        }
    }
}
