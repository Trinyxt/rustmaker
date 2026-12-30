//! True 3D isometric MX Hall-effect switch vector renderer for GPUI `canvas`.
//!
//! Renders a tapered matte-charcoal bottom housing, mint-teal sloped top housing
//! with recessed LED pocket, recessed stem well, and an animated 3D `+` MX stem
//! that physically plunges into the housing according to actuation / travel depth.

use gpui::{Bounds, PathBuilder, Pixels, Point, Window, canvas, point, prelude::*, px, rgb};

const COS30: f32 = 0.866_025_4;
const SIN30: f32 = 0.5;

#[derive(Clone, Copy)]
struct Vec3(f32, f32, f32);

struct IsoProj {
    cx: f32,
    cy: f32,
    scale: f32,
}

impl IsoProj {
    fn pt(&self, p: Vec3) -> Point<Pixels> {
        let sx = self.cx + (p.0 - p.1) * COS30 * self.scale;
        let sy = self.cy + (p.0 + p.1) * SIN30 * self.scale - p.2 * self.scale;
        point(px(sx), px(sy))
    }
}

fn fill_poly(window: &mut Window, proj: &IsoProj, pts: &[Vec3], fill_hex: u32, stroke_hex: Option<u32>) {
    if pts.len() < 3 {
        return;
    }
    let mut builder = PathBuilder::fill();
    builder.move_to(proj.pt(pts[0]));
    for &p in &pts[1..] {
        builder.line_to(proj.pt(p));
    }
    builder.close();
    if let Ok(path) = builder.build() {
        window.paint_path(path, rgb(fill_hex));
    }

    if let Some(stroke) = stroke_hex {
        let mut sb = PathBuilder::stroke(px(1.15));
        sb.move_to(proj.pt(pts[0]));
        for &p in &pts[1..] {
            sb.line_to(proj.pt(p));
        }
        sb.close();
        if let Ok(path) = sb.build() {
            window.paint_path(path, rgb(stroke));
        }
    }
}

fn draw_box(
    window: &mut Window,
    proj: &IsoProj,
    x0: f32,
    x1: f32,
    y0: f32,
    y1: f32,
    z0: f32,
    z1: f32,
    top: u32,
    left: u32,
    right: u32,
    stroke: u32,
) {
    // +Y front-left face (in isometric where +X goes right-down, +Y goes left-down)
    fill_poly(
        window,
        proj,
        &[
            Vec3(x0, y1, z0),
            Vec3(x1, y1, z0),
            Vec3(x1, y1, z1),
            Vec3(x0, y1, z1),
        ],
        left,
        Some(stroke),
    );
    // +X front-right face
    fill_poly(
        window,
        proj,
        &[
            Vec3(x1, y0, z0),
            Vec3(x1, y1, z0),
            Vec3(x1, y1, z1),
            Vec3(x1, y0, z1),
        ],
        right,
        Some(stroke),
    );
    // Top face (+Z)
    fill_poly(
        window,
        proj,
        &[
            Vec3(x0, y0, z1),
            Vec3(x1, y0, z1),
            Vec3(x1, y1, z1),
            Vec3(x0, y1, z1),
        ],
        top,
        Some(stroke),
    );
}

fn shade_hex(hex: u32, factor: f32) -> u32 {
    let r = ((((hex >> 16) & 0xFF) as f32) * factor).round().clamp(0.0, 255.0) as u32;
    let g = ((((hex >> 8) & 0xFF) as f32) * factor).round().clamp(0.0, 255.0) as u32;
    let b = (((hex & 0xFF) as f32) * factor).round().clamp(0.0, 255.0) as u32;
    (r << 16) | (g << 8) | b
}

fn tint_hex(hex: u32, target: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |s: u32| -> u32 {
        let a = ((hex >> s) & 0xFF) as f32;
        let b = ((target >> s) & 0xFF) as f32;
        (a * (1.0 - t) + b * t).round().clamp(0.0, 255.0) as u32
    };
    (mix(16) << 16) | (mix(8) << 8) | mix(0)
}

fn paint_switch(bounds: Bounds<Pixels>, window: &mut Window, travel_mm: f32, actuated: bool, accent: u32) {
    let w: f32 = bounds.size.width.into();
    let h: f32 = bounds.size.height.into();
    let ox: f32 = bounds.origin.x.into();
    let oy: f32 = bounds.origin.y.into();

    let scale = (w.min(h) * 0.39).max(36.0);
    let proj = IsoProj {
        cx: ox + w * 0.50,
        cy: oy + h * 0.72,
        scale,
    };

    let outline = 0x1A1A1D;
    let stroke_top = 0x2A2A30;
    let stroke_stem = 0x45454C;

    // 1. Subtle neutral ground contact shadow
    fill_poly(
        window,
        &proj,
        &[
            Vec3(-0.56, -0.56, -0.02),
            Vec3(0.56, -0.56, -0.02),
            Vec3(0.56, 0.56, -0.02),
            Vec3(-0.56, 0.56, -0.02),
        ],
        0x111113,
        None,
    );

    // 2. Bottom housing (anodized dark graphite tapered frustum)
    let b0 = 0.50;
    let b1 = 0.64;
    let zb0 = 0.0;
    let zb1 = 0.44;
    // Front-left face (+Y)
    fill_poly(
        window,
        &proj,
        &[
            Vec3(-b0, b0, zb0),
            Vec3(b0, b0, zb0),
            Vec3(b1, b1, zb1),
            Vec3(-b1, b1, zb1),
        ],
        0x36363B,
        Some(outline),
    );
    // Front-right face (+X)
    fill_poly(
        window,
        &proj,
        &[
            Vec3(b0, -b0, zb0),
            Vec3(b0, b0, zb0),
            Vec3(b1, b1, zb1),
            Vec3(b1, -b1, zb1),
        ],
        0x252529,
        Some(outline),
    );
    // Bottom housing top rim (accent flange ledge)
    fill_poly(
        window,
        &proj,
        &[
            Vec3(-b1, -b1, zb1),
            Vec3(b1, -b1, zb1),
            Vec3(b1, b1, zb1),
            Vec3(-b1, b1, zb1),
        ],
        if actuated { accent } else { shade_hex(accent, 0.42) },
        Some(outline),
    );

    // 3. Top housing (smoked translucent graphite sloped pyramid frustum)
    let t0 = 0.59;
    let t1 = 0.36;
    let zt0 = 0.46;
    let zt1 = 0.90;

    // Front-left sloped face (+Y)
    fill_poly(
        window,
        &proj,
        &[
            Vec3(-t0, t0, zt0),
            Vec3(t0, t0, zt0),
            Vec3(t1, t1, zt1),
            Vec3(-t1, t1, zt1),
        ],
        0x48484F,
        Some(stroke_top),
    );
    // Recessed LED / latch window on front-left sloped face
    let wx0 = -0.26;
    let wx1 = 0.16;
    let wz0 = 0.56;
    let wz1 = 0.78;
    let lerp_y = |z: f32| t0 + (t1 - t0) * ((z - zt0) / (zt1 - zt0));
    let wy0 = lerp_y(wz0);
    let wy1 = lerp_y(wz1);
    let recess = 0.08;
    // Recessed pocket back wall (glows accent when actuated)
    fill_poly(
        window,
        &proj,
        &[
            Vec3(wx0, wy0 - recess, wz0),
            Vec3(wx1, wy0 - recess, wz0),
            Vec3(wx1, wy1 - recess, wz1),
            Vec3(wx0, wy1 - recess, wz1),
        ],
        if actuated { accent } else { 0x2E2E33 },
        Some(stroke_top),
    );
    // Recessed pocket inner side wall (left)
    fill_poly(
        window,
        &proj,
        &[
            Vec3(wx0, wy0, wz0),
            Vec3(wx0, wy0 - recess, wz0),
            Vec3(wx0, wy1 - recess, wz1),
            Vec3(wx0, wy1, wz1),
        ],
        0x222226,
        Some(stroke_top),
    );
    // Recessed pocket bottom sill
    fill_poly(
        window,
        &proj,
        &[
            Vec3(wx0, wy0, wz0),
            Vec3(wx1, wy0, wz0),
            Vec3(wx1, wy0 - recess, wz0),
            Vec3(wx0, wy0 - recess, wz0),
        ],
        0x5D5D66,
        Some(stroke_top),
    );

    // Front-right sloped face (+X)
    fill_poly(
        window,
        &proj,
        &[
            Vec3(t0, -t0, zt0),
            Vec3(t0, t0, zt0),
            Vec3(t1, t1, zt1),
            Vec3(t1, -t1, zt1),
        ],
        0x34343A,
        Some(stroke_top),
    );
    // Small side bevel facet on front-right face
    fill_poly(
        window,
        &proj,
        &[
            Vec3(t0, 0.24, zt0),
            Vec3(t0, t0, zt0),
            Vec3(t1, t1, zt1),
            Vec3(t1, 0.16, zt1),
        ],
        0x3F3F46,
        Some(stroke_top),
    );

    // Top housing flat rim (+Z)
    fill_poly(
        window,
        &proj,
        &[
            Vec3(-t1, -t1, zt1),
            Vec3(t1, -t1, zt1),
            Vec3(t1, t1, zt1),
            Vec3(-t1, t1, zt1),
        ],
        0x5C5C65,
        Some(stroke_top),
    );

    // 4. Recessed stem well in center of top deck
    let well = 0.25;
    fill_poly(
        window,
        &proj,
        &[
            Vec3(-well, -well, zt1),
            Vec3(well, -well, zt1),
            Vec3(well, well, zt1),
            Vec3(-well, well, zt1),
        ],
        0x232327,
        Some(stroke_top),
    );
    // Inner dust-guard floor (brightens to accent tint when actuated)
    let floor = 0.21;
    fill_poly(
        window,
        &proj,
        &[
            Vec3(-floor, -floor, zt1 - 0.03),
            Vec3(floor, -floor, zt1 - 0.03),
            Vec3(floor, floor, zt1 - 0.03),
            Vec3(-floor, floor, zt1 - 0.03),
        ],
        if actuated { tint_hex(accent, 0xFFFFFF, 0.35) } else { 0x35353B },
        Some(stroke_stem),
    );

    // 5. Animated 3D extruded MX `+` cross stem
    // Travel 0.0 mm -> stem sits high (z1 = 1.36); Travel 4.0 mm -> stem plunges (z1 = 0.98)
    let plunge = (travel_mm.clamp(0.0, 4.0) / 4.0) * 0.36;
    let z_base = zt1 - 0.02;
    let z_top = (1.36 - plunge).max(z_base + 0.06);

    let arm = 0.175;
    let half_w = 0.056;
    let stem_top = if actuated { tint_hex(accent, 0xFFFFFF, 0.25) } else { accent };
    let stem_left = if actuated { accent } else { shade_hex(accent, 0.84) };
    let stem_right = if actuated { shade_hex(accent, 0.82) } else { shade_hex(accent, 0.66) };

    // Paint back-to-front in isometric order:
    // 1) Back-left arm (-X)
    draw_box(
        window,
        &proj,
        -arm,
        -half_w,
        -half_w,
        half_w,
        z_base,
        z_top,
        stem_top,
        stem_left,
        stem_right,
        stroke_stem,
    );
    // 2) Back-right arm (-Y)
    draw_box(
        window,
        &proj,
        -half_w,
        half_w,
        -arm,
        -half_w,
        z_base,
        z_top,
        stem_top,
        stem_left,
        stem_right,
        stroke_stem,
    );
    // 3) Center pillar
    draw_box(
        window,
        &proj,
        -half_w,
        half_w,
        -half_w,
        half_w,
        z_base,
        z_top,
        stem_top,
        stem_left,
        stem_right,
        stroke_stem,
    );
    // 4) Front-left arm (+Y)
    draw_box(
        window,
        &proj,
        -half_w,
        half_w,
        half_w,
        arm,
        z_base,
        z_top,
        stem_top,
        stem_left,
        stem_right,
        stroke_stem,
    );
    // 5) Front-right arm (+X)
    draw_box(
        window,
        &proj,
        half_w,
        arm,
        -half_w,
        half_w,
        z_base,
        z_top,
        stem_top,
        stem_left,
        stem_right,
        stroke_stem,
    );

    // Clean unified `+` top cap so there are no internal seam lines across the cross top
    fill_poly(
        window,
        &proj,
        &[
            Vec3(-half_w, -arm, z_top),
            Vec3(half_w, -arm, z_top),
            Vec3(half_w, -half_w, z_top),
            Vec3(arm, -half_w, z_top),
            Vec3(arm, half_w, z_top),
            Vec3(half_w, half_w, z_top),
            Vec3(half_w, arm, z_top),
            Vec3(-half_w, arm, z_top),
            Vec3(-half_w, half_w, z_top),
            Vec3(-arm, half_w, z_top),
            Vec3(-arm, -half_w, z_top),
            Vec3(-half_w, -half_w, z_top),
        ],
        stem_top,
        Some(stroke_stem),
    );
}

pub fn render_iso_switch(travel_mm: f32, actuated: bool, accent: u32) -> impl IntoElement {
    canvas(
        move |_, _, _| {},
        move |bounds, _, window, _| {
            paint_switch(bounds, window, travel_mm, actuated, accent);
        },
    )
    .size_full()
}

/// Animated startup brand mark: keycap settles with a tactile press while the
/// magnetic actuation pulse traces left-to-right (`progress` in `0.0..=1.0`).
pub fn render_animated_logo_mark(accent: u32, progress: f32) -> impl IntoElement {
    let t = progress.clamp(0.0, 1.0);
    canvas(
        move |_, _, _| {},
        move |bounds, _, window, _| {
            let w: f32 = bounds.size.width.into();
            let h: f32 = bounds.size.height.into();
            let ox: f32 = bounds.origin.x.into();
            let oy: f32 = bounds.origin.y.into();
            let s = w.min(h) / 128.0;

            // Smooth single tactile keycap press & release over t = 0.0..0.34
            let press_u = (t / 0.34).clamp(0.0, 1.0);
            let press_dy = (press_u * std::f32::consts::PI).sin() * 5.0;

            let p = |x: f32, y: f32| point(px(ox + x * s), px(oy + y * s));
            let p_cap = |x: f32, y: f32| point(px(ox + x * s), px(oy + (y + press_dy) * s));

            let fill_round = |x: f32,
                              y: f32,
                              rw: f32,
                              rh: f32,
                              r: f32,
                              color: u32,
                              dy: f32,
                              win: &mut Window| {
                let pt = |px_x: f32, px_y: f32| point(px(ox + px_x * s), px(oy + (px_y + dy) * s));
                let mut pb = PathBuilder::fill();
                pb.move_to(pt(x + r, y));
                pb.line_to(pt(x + rw - r, y));
                pb.line_to(pt(x + rw, y + r));
                pb.line_to(pt(x + rw, y + rh - r));
                pb.line_to(pt(x + rw - r, y + rh));
                pb.line_to(pt(x + r, y + rh));
                pb.line_to(pt(x, y + rh - r));
                pb.line_to(pt(x, y + r));
                pb.close();
                if let Ok(path) = pb.build() {
                    win.paint_path(path, rgb(color));
                }
            };

            // Keycap skirt stays grounded while the top cap presses cleanly into it
            fill_round(12.0, 22.0, 104.0, 92.0, 18.0, 0x262629, 0.0, window);
            fill_round(16.0, 16.0, 96.0, 82.0, 14.0, 0x19191B, press_dy, window);

            // Subtle inner bevel hairline on cap face
            let mut rim = PathBuilder::stroke(px((2.0 * s).max(1.0)));
            rim.move_to(p_cap(28.0, 20.0));
            rim.line_to(p_cap(100.0, 20.0));
            if let Ok(path) = rim.build() {
                window.paint_path(path, rgb(0x34343A));
            }

            // Trace the magnetic actuation pulse smoothly from left to right (t = 0.16..0.72)
            let trace_raw = ((t - 0.16) / 0.56).clamp(0.0, 1.0);
            let trace = 1.0 - (1.0 - trace_raw).powi(3);

            let pts: [(f32, f32); 7] = [
                (32.0, 58.0),
                (47.0, 58.0),
                (56.0, 38.0),
                (69.0, 76.0),
                (79.0, 48.0),
                (86.0, 58.0),
                (96.0, 58.0),
            ];

            // Compute cumulative segment lengths
            let mut seg_lens = [0.0f32; 6];
            let mut total_len = 0.0f32;
            for i in 0..6 {
                let dx = pts[i + 1].0 - pts[i].0;
                let dy = pts[i + 1].1 - pts[i].1;
                let l = (dx * dx + dy * dy).sqrt();
                seg_lens[i] = l;
                total_len += l;
            }

            // Faint baseline guide inside cap
            let mut guide = PathBuilder::stroke(px((4.0 * s).max(1.0)));
            guide.move_to(p_cap(32.0, 58.0));
            guide.line_to(p_cap(96.0, 58.0));
            if let Ok(path) = guide.build() {
                window.paint_path(path, rgb(0x252529));
            }

            if trace > 0.001 {
                let mut remain = total_len * trace;
                let mut pulse = PathBuilder::stroke(px((9.5 * s).max(1.8)));
                pulse.move_to(p_cap(pts[0].0, pts[0].1));
                let mut head = pts[0];

                for i in 0..6 {
                    let l = seg_lens[i];
                    if remain >= l {
                        head = pts[i + 1];
                        pulse.line_to(p_cap(head.0, head.1));
                        remain -= l;
                    } else if remain > 0.0 {
                        let f = remain / l;
                        head = (
                            pts[i].0 + (pts[i + 1].0 - pts[i].0) * f,
                            pts[i].1 + (pts[i + 1].1 - pts[i].1) * f,
                        );
                        pulse.line_to(p_cap(head.0, head.1));
                        break;
                    } else {
                        break;
                    }
                }

                if let Ok(path) = pulse.build() {
                    window.paint_path(path, rgb(accent));
                }

                // Bright leading spark dot while actively tracing
                if trace_raw < 0.99 {
                    let r = 4.6;
                    let hx = head.0;
                    let hy = head.1 + press_dy;
                    let mut dot = PathBuilder::fill();
                    dot.move_to(p(hx - r, hy));
                    dot.line_to(p(hx, hy - r));
                    dot.line_to(p(hx + r, hy));
                    dot.line_to(p(hx, hy + r));
                    dot.close();
                    if let Ok(path) = dot.build() {
                        window.paint_path(path, rgb(tint_hex(accent, 0xFFFFFF, 0.55)));
                    }
                }
            }
        },
    )
    .size_full()
}

/// Flat machined brand mark: anodized keycap silhouette with a themed actuation pulse.
pub fn render_logo_mark(accent: u32) -> impl IntoElement {
    canvas(
        move |_, _, _| {},
        move |bounds, _, window, _| {
            let w: f32 = bounds.size.width.into();
            let h: f32 = bounds.size.height.into();
            let ox: f32 = bounds.origin.x.into();
            let oy: f32 = bounds.origin.y.into();
            let s = w.min(h) / 128.0;
            let p = |x: f32, y: f32| point(px(ox + x * s), px(oy + y * s));

            let fill_round = |x: f32, y: f32, rw: f32, rh: f32, r: f32, color: u32, win: &mut Window| {
                let mut pb = PathBuilder::fill();
                pb.move_to(p(x + r, y));
                pb.line_to(p(x + rw - r, y));
                pb.line_to(p(x + rw, y + r));
                pb.line_to(p(x + rw, y + rh - r));
                pb.line_to(p(x + rw - r, y + rh));
                pb.line_to(p(x + r, y + rh));
                pb.line_to(p(x, y + rh - r));
                pb.line_to(p(x, y + r));
                pb.close();
                if let Ok(path) = pb.build() {
                    win.paint_path(path, rgb(color));
                }
            };

            // Machined graphite keycap base + face
            fill_round(12.0, 22.0, 104.0, 92.0, 18.0, 0x262629, window);
            fill_round(16.0, 16.0, 96.0, 82.0, 14.0, 0x19191B, window);

            // Magnetic actuation pulse line
            let mut pulse = PathBuilder::stroke(px((10.0 * s).max(1.8)));
            pulse.move_to(p(32.0, 58.0));
            pulse.line_to(p(47.0, 58.0));
            pulse.line_to(p(56.0, 38.0));
            pulse.line_to(p(69.0, 76.0));
            pulse.line_to(p(79.0, 48.0));
            pulse.line_to(p(86.0, 58.0));
            pulse.line_to(p(96.0, 58.0));
            if let Ok(path) = pulse.build() {
                window.paint_path(path, rgb(accent));
            }
        },
    )
    .size_full()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MascotMood {
    Idle,
    Thinking,
    Happy,
    Error,
}

/// Compact Claw'd-inspired animated pixel-art critter mascot (13x10 pixel grid).
/// Supports idle breathing/blinking, thinking hop + waving claws + spark,
/// happy celebration jump + `^ ^` eyes, and error expression.
pub fn render_mascot(accent: u32, mood: MascotMood, blink: bool, phase: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            let px_s = (w / 13.0).min(h / 10.0);
            let ox = f32::from(bounds.origin.x) + (w - px_s * 13.0) * 0.5;
            let oy = f32::from(bounds.origin.y) + (h - px_s * 10.0) * 0.5;

            let bob = match mood {
                MascotMood::Idle => (phase * 2.2).sin() * 0.16,
                MascotMood::Thinking => -(phase * 7.5).sin().abs() * 0.65,
                MascotMood::Happy => -(phase * 9.0).sin().abs() * 0.85,
                MascotMood::Error => 0.25,
            };

            let rect = |gx: f32, gy: f32, gw: f32, gh: f32, color: u32, win: &mut Window| {
                let mut pb = PathBuilder::fill();
                let x0 = ox + gx * px_s;
                let y0 = oy + (gy + bob) * px_s;
                let x1 = x0 + gw * px_s;
                let y1 = y0 + gh * px_s;
                pb.move_to(point(px(x0), px(y0)));
                pb.line_to(point(px(x1), px(y0)));
                pb.line_to(point(px(x1), px(y1)));
                pb.line_to(point(px(x0), px(y1)));
                pb.close();
                if let Ok(path) = pb.build() {
                    win.paint_path(path, rgb(color));
                }
            };

            let body = accent;
            let body_hi = tint_hex(accent, 0xFFFFFF, 0.22);
            let body_shade = shade_hex(accent, 0.72);
            let spark_hi = tint_hex(accent, 0xFFFFFF, 0.55);
            let eye = 0x111113;

            // Ground shadow (shrinks slightly during hop)
            let shadow_w = (8.6 + bob * 1.4).clamp(6.0, 9.0);
            let sx0 = ox + (6.5 - shadow_w * 0.5) * px_s;
            let sy0 = oy + 9.25 * px_s;
            let mut sh = PathBuilder::fill();
            sh.move_to(point(px(sx0), px(sy0)));
            sh.line_to(point(px(sx0 + shadow_w * px_s), px(sy0)));
            sh.line_to(point(px(sx0 + shadow_w * px_s), px(sy0 + 0.55 * px_s)));
            sh.line_to(point(px(sx0), px(sy0 + 0.55 * px_s)));
            sh.close();
            if let Ok(path) = sh.build() {
                window.paint_path(path, rgb(0x0B0B0D));
            }

            // Main blocky body (wide head/torso)
            rect(2.0, 1.8, 9.0, 1.0, body_hi, window);
            rect(2.0, 2.8, 9.0, 3.8, body, window);
            rect(2.0, 6.6, 9.0, 0.75, body_shade, window);

            // Side nub arms (alternating wave when thinking, raised when happy)
            let (left_arm_y, right_arm_y) = match mood {
                MascotMood::Idle => (4.2, 4.2),
                MascotMood::Thinking => {
                    let wave = (phase * 8.0).sin() * 0.85;
                    (3.4 + wave, 3.4 - wave)
                }
                MascotMood::Happy => (2.8, 2.8),
                MascotMood::Error => (4.9, 4.9),
            };
            rect(0.4, left_arm_y, 1.6, 1.5, body, window);
            rect(11.0, right_arm_y, 1.6, 1.5, body, window);

            // Eyes
            match mood {
                MascotMood::Happy => {
                    // Happy `^ ^` pixel eyes
                    rect(3.5, 4.2, 0.55, 0.65, eye, window);
                    rect(4.0, 3.65, 0.65, 0.6, eye, window);
                    rect(4.6, 4.2, 0.55, 0.65, eye, window);

                    rect(7.9, 4.2, 0.55, 0.65, eye, window);
                    rect(8.4, 3.65, 0.65, 0.6, eye, window);
                    rect(9.0, 4.2, 0.55, 0.65, eye, window);
                }
                MascotMood::Thinking => {
                    // Focused narrow eyes looking slightly toward active thought
                    let glance = (phase * 3.5).sin() * 0.35;
                    rect(3.6 + glance, 4.2, 1.4, 0.7, eye, window);
                    rect(8.0 + glance, 4.2, 1.4, 0.7, eye, window);
                }
                MascotMood::Error => {
                    // Flat worried eyes
                    rect(3.5, 4.3, 1.5, 0.55, eye, window);
                    rect(8.0, 4.3, 1.5, 0.55, eye, window);
                }
                MascotMood::Idle => {
                    if blink {
                        rect(3.6, 4.3, 1.35, 0.55, eye, window);
                        rect(8.05, 4.3, 1.35, 0.55, eye, window);
                    } else {
                        rect(3.6, 3.6, 1.3, 1.45, eye, window);
                        rect(8.1, 3.6, 1.3, 1.45, eye, window);
                    }
                }
            }

            // Animated pixel sparks above head when thinking or celebrating
            match mood {
                MascotMood::Thinking => {
                    let step = ((phase * 4.5) as usize) % 3;
                    let sx = match step {
                        0 => 4.2,
                        1 => 6.1,
                        _ => 8.0,
                    };
                    rect(sx, 0.3, 0.85, 0.85, spark_hi, window);
                    rect(sx + 1.5, 0.65, 0.55, 0.55, body_hi, window);
                }
                MascotMood::Happy => {
                    let tw = (phase * 10.0).sin() > 0.0;
                    if tw {
                        rect(1.0, 0.7, 0.8, 0.8, spark_hi, window);
                        rect(11.2, 0.5, 0.8, 0.8, spark_hi, window);
                    } else {
                        rect(1.6, 0.3, 0.65, 0.65, body_hi, window);
                        rect(10.6, 0.9, 0.65, 0.65, body_hi, window);
                    }
                }
                _ => {}
            }

            // Four stubby Claw'd legs (subtle alternating step when thinking)
            let leg_shift = if mood == MascotMood::Thinking {
                (phase * 8.0).sin() * 0.28
            } else {
                0.0
            };
            rect(2.3, 7.35 + leg_shift.max(0.0), 1.3, 1.7, body_shade, window);
            rect(4.5, 7.35 + (-leg_shift).max(0.0), 1.3, 1.7, body_shade, window);
            rect(7.2, 7.35 + leg_shift.max(0.0), 1.3, 1.7, body_shade, window);
            rect(9.4, 7.35 + (-leg_shift).max(0.0), 1.3, 1.7, body_shade, window);
        },
    )
    .size_full()
}
