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

fn paint_switch(bounds: Bounds<Pixels>, window: &mut Window, travel_mm: f32, actuated: bool) {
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

    let outline = 0x20242B;
    let stroke_teal = 0x22695E;
    let stroke_stem = 0x454C57;

    // 1. Subtle ground contact shadow
    fill_poly(
        window,
        &proj,
        &[
            Vec3(-0.56, -0.56, -0.02),
            Vec3(0.56, -0.56, -0.02),
            Vec3(0.56, 0.56, -0.02),
            Vec3(-0.56, 0.56, -0.02),
        ],
        0x0F131C,
        None,
    );

    // 2. Bottom housing (matte charcoal tapered frustum: wider at top, narrower at base)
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
        0x52565E,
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
        0x363940,
        Some(outline),
    );
    // Bottom housing top rim (mint flange ledge)
    fill_poly(
        window,
        &proj,
        &[
            Vec3(-b1, -b1, zb1),
            Vec3(b1, -b1, zb1),
            Vec3(b1, b1, zb1),
            Vec3(-b1, b1, zb1),
        ],
        0x57CBB8,
        Some(stroke_teal),
    );

    // 3. Top housing (mint-teal sloped pyramid frustum)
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
        0x66D9C6,
        Some(stroke_teal),
    );
    // Recessed LED / latch window on front-left sloped face (matching reference image)
    let wx0 = -0.26;
    let wx1 = 0.16;
    let wz0 = 0.56;
    let wz1 = 0.78;
    let lerp_y = |z: f32| t0 + (t1 - t0) * ((z - zt0) / (zt1 - zt0));
    let wy0 = lerp_y(wz0);
    let wy1 = lerp_y(wz1);
    let recess = 0.08;
    // Recessed pocket back wall
    fill_poly(
        window,
        &proj,
        &[
            Vec3(wx0, wy0 - recess, wz0),
            Vec3(wx1, wy0 - recess, wz0),
            Vec3(wx1, wy1 - recess, wz1),
            Vec3(wx0, wy1 - recess, wz1),
        ],
        0x3FA594,
        Some(stroke_teal),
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
        0x2D8073,
        Some(stroke_teal),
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
        0x7CE6D4,
        Some(stroke_teal),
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
        0x47B4A2,
        Some(stroke_teal),
    );
    // Small side bevel facet on front-right face (like reference MX clip rib)
    fill_poly(
        window,
        &proj,
        &[
            Vec3(t0, 0.24, zt0),
            Vec3(t0, t0, zt0),
            Vec3(t1, t1, zt1),
            Vec3(t1, 0.16, zt1),
        ],
        0x55C4B2,
        Some(stroke_teal),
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
        0x82EADB,
        Some(stroke_teal),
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
        0x2D8073,
        Some(stroke_teal),
    );
    // Inner white dust-guard floor (brightens subtly when actuated)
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
        if actuated { 0xD8FFF6 } else { 0xECEFF3 },
        Some(stroke_stem),
    );

    // 5. Animated 3D extruded MX `+` cross stem
    // Travel 0.0 mm -> stem sits high (z1 = 1.36); Travel 4.0 mm -> stem plunges (z1 = 0.98)
    let plunge = (travel_mm.clamp(0.0, 4.0) / 4.0) * 0.36;
    let z_base = zt1 - 0.02;
    let z_top = (1.36 - plunge).max(z_base + 0.06);

    let arm = 0.175;
    let half_w = 0.056;
    let stem_top = if actuated { 0xFFFFFF } else { 0xF3F5F8 };
    let stem_left = if actuated { 0xDFFAF3 } else { 0xD6DBE2 };
    let stem_right = if actuated { 0xB8E6DB } else { 0xB4BCC7 };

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

pub fn render_iso_switch(travel_mm: f32, actuated: bool) -> impl IntoElement {
    canvas(
        move |_, _, _| {},
        move |bounds, _, window, _| {
            paint_switch(bounds, window, travel_mm, actuated);
        },
    )
    .size_full()
}

/// Crisp vector brand mark: hexagonal switch housing with an MX `+` stem.
pub fn render_logo_mark() -> impl IntoElement {
    canvas(
        move |_, _, _| {},
        move |bounds, _, window, _| {
            let w: f32 = bounds.size.width.into();
            let h: f32 = bounds.size.height.into();
            let ox: f32 = bounds.origin.x.into();
            let oy: f32 = bounds.origin.y.into();
            let s = w.min(h) / 128.0;
            let p = |x: f32, y: f32| point(px(ox + x * s), px(oy + y * s));

            // Outer hexagon frame
            let mut hex = PathBuilder::fill();
            hex.move_to(p(22.0, 38.0));
            hex.line_to(p(64.0, 14.0));
            hex.line_to(p(106.0, 38.0));
            hex.line_to(p(106.0, 90.0));
            hex.line_to(p(64.0, 114.0));
            hex.line_to(p(22.0, 90.0));
            hex.close();
            if let Ok(path) = hex.build() {
                window.paint_path(path, rgb(0x151B27));
            }
            let mut hex_s = PathBuilder::stroke(px((4.5 * s).max(1.2)));
            hex_s.move_to(p(22.0, 38.0));
            hex_s.line_to(p(64.0, 14.0));
            hex_s.line_to(p(106.0, 38.0));
            hex_s.line_to(p(106.0, 90.0));
            hex_s.line_to(p(64.0, 114.0));
            hex_s.line_to(p(22.0, 90.0));
            hex_s.close();
            if let Ok(path) = hex_s.build() {
                window.paint_path(path, rgb(0x38BDF8));
            }

            // Inner mint-teal collar
            let mut inner = PathBuilder::fill();
            inner.move_to(p(36.0, 46.0));
            inner.line_to(p(64.0, 30.0));
            inner.line_to(p(92.0, 46.0));
            inner.line_to(p(92.0, 78.0));
            inner.line_to(p(64.0, 94.0));
            inner.line_to(p(36.0, 78.0));
            inner.close();
            if let Ok(path) = inner.build() {
                window.paint_path(path, rgb(0x0F2A3A));
            }
            let mut inner_s = PathBuilder::stroke(px((3.0 * s).max(1.0)));
            inner_s.move_to(p(36.0, 46.0));
            inner_s.line_to(p(64.0, 30.0));
            inner_s.line_to(p(92.0, 46.0));
            inner_s.line_to(p(92.0, 78.0));
            inner_s.line_to(p(64.0, 94.0));
            inner_s.line_to(p(36.0, 78.0));
            inner_s.close();
            if let Ok(path) = inner_s.build() {
                window.paint_path(path, rgb(0x5AD4C0));
            }

            // Crisp MX `+` stem
            let mut cross = PathBuilder::fill();
            cross.move_to(p(56.0, 41.0));
            cross.line_to(p(72.0, 41.0));
            cross.line_to(p(72.0, 56.0));
            cross.line_to(p(87.0, 56.0));
            cross.line_to(p(87.0, 72.0));
            cross.line_to(p(72.0, 72.0));
            cross.line_to(p(72.0, 87.0));
            cross.line_to(p(56.0, 87.0));
            cross.line_to(p(56.0, 72.0));
            cross.line_to(p(41.0, 72.0));
            cross.line_to(p(41.0, 56.0));
            cross.line_to(p(56.0, 56.0));
            cross.close();
            if let Ok(path) = cross.build() {
                window.paint_path(path, rgb(0xF2F5FA));
            }

            // Center sky-blue dot (small square/diamond for sharp rendering)
            let mut dot = PathBuilder::fill();
            dot.move_to(p(64.0, 58.0));
            dot.line_to(p(70.0, 64.0));
            dot.line_to(p(64.0, 70.0));
            dot.line_to(p(58.0, 64.0));
            dot.close();
            if let Ok(path) = dot.build() {
                window.paint_path(path, rgb(0x38BDF8));
            }
        },
    )
    .size_full()
}

/// Renders the 2D pixel-art rustmaker mascot: a blocky critter body (wide head, side
/// nub arms, four stubby legs) in cobalt blue with a dark-slate gaming headset, mic
/// boom, and a tiny chest status LED. Grid: 15x11 pixels.
pub fn render_mascot(thinking: bool) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            let px_size = (w / 15.0).min(h / 11.0);
            let ox = f32::from(bounds.origin.x) + (w - px_size * 15.0) * 0.5;
            let oy = f32::from(bounds.origin.y) + (h - px_size * 11.0) * 0.5;

            let rect = |gx: f32, gy: f32, gw: f32, gh: f32, color: u32, window: &mut Window| {
                let mut pb = PathBuilder::fill();
                let x0 = ox + gx * px_size;
                let y0 = oy + gy * px_size;
                let x1 = x0 + gw * px_size;
                let y1 = y0 + gh * px_size;
                pb.move_to(point(px(x0), px(y0)));
                pb.line_to(point(px(x1), px(y0)));
                pb.line_to(point(px(x1), px(y1)));
                pb.line_to(point(px(x0), px(y1)));
                pb.close();
                if let Ok(path) = pb.build() {
                    window.paint_path(path, rgb(color));
                }
            };

            let body = 0x3B82F6; // Cobalt blue body
            let body_hi = 0x60A5FA; // Sky-blue top highlight
            let body_shade = 0x1D4ED8; // Deep-blue belly shade
            let eye = 0x0B0F19; // Crisp dark pixel eyes
            let glint = 0xF1F5F9; // Eye shine
            let band = 0x1E293B; // Dark-slate headset band
            let cup = 0x14B8A6; // Mint-teal headset earcups
            let cup_hi = 0x5EEAD4; // Bright mint highlight
            let mic_led = if thinking { 0xFBBF24 } else { 0x5EEAD4 }; // Mic & chest LED

            // Headset headband over top of head
            rect(3.0, 1.0, 9.0, 0.9, band, window);
            rect(2.3, 1.8, 1.1, 1.6, band, window);
            rect(11.6, 1.8, 1.1, 1.6, band, window);

            // Top body highlight + main blocky body
            rect(3.0, 2.2, 9.0, 0.9, body_hi, window);
            rect(3.0, 3.1, 9.0, 4.1, body, window);
            rect(3.0, 7.0, 9.0, 0.8, body_shade, window);

            // Two blocky side nub arms
            rect(1.0, 5.0, 2.0, 1.8, body, window);
            rect(12.0, 5.0, 2.0, 1.8, body, window);

            // Mint-teal headset earcups sitting on sides of head
            rect(1.8, 3.2, 1.3, 2.4, cup, window);
            rect(1.8, 3.2, 0.5, 0.9, cup_hi, window);
            rect(11.9, 3.2, 1.3, 2.4, cup, window);
            rect(12.7, 3.2, 0.5, 0.9, cup_hi, window);

            // Tiny headset mic boom curving across lower-right cheek
            rect(11.4, 5.5, 1.1, 0.55, band, window);
            rect(9.4, 5.9, 2.1, 0.55, band, window);
            rect(8.7, 5.8, 0.8, 0.8, mic_led, window);

            // Two dark square eyes (squint slightly when thinking)
            if thinking {
                rect(4.6, 4.4, 1.5, 0.75, eye, window);
                rect(8.9, 4.4, 1.5, 0.75, eye, window);
                // Little thinking spark above headband
                rect(11.5, 0.0, 0.9, 0.9, mic_led, window);
            } else {
                rect(4.7, 3.8, 1.4, 1.4, eye, window);
                rect(8.9, 3.8, 1.4, 1.4, eye, window);
                // Tiny eye glint pixels
                rect(4.9, 4.0, 0.45, 0.45, glint, window);
                rect(9.1, 4.0, 0.45, 0.45, glint, window);
            }

            // Tiny chest status LED pixel (like a keyboard Caps indicator)
            rect(7.0, 6.2, 1.0, 0.6, mic_led, window);

            // Four stubby pixel legs
            rect(3.2, 7.8, 1.4, 2.2, body, window);
            rect(5.5, 7.8, 1.4, 2.2, body, window);
            rect(8.1, 7.8, 1.4, 2.2, body, window);
            rect(10.4, 7.8, 1.4, 2.2, body, window);
        },
    )
    .size_full()
}
