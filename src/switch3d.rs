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
    // Bottom housing top rim (machined copper-amber flange ledge)
    fill_poly(
        window,
        &proj,
        &[
            Vec3(-b1, -b1, zb1),
            Vec3(b1, -b1, zb1),
            Vec3(b1, b1, zb1),
            Vec3(-b1, b1, zb1),
        ],
        if actuated { 0xE5984E } else { 0x5A4430 },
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
    // Recessed pocket back wall (glows warm amber when actuated)
    fill_poly(
        window,
        &proj,
        &[
            Vec3(wx0, wy0 - recess, wz0),
            Vec3(wx1, wy0 - recess, wz0),
            Vec3(wx1, wy1 - recess, wz1),
            Vec3(wx0, wy1 - recess, wz1),
        ],
        if actuated { 0xE5984E } else { 0x2E2E33 },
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
    // Inner dust-guard floor (warms to amber when actuated)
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
        if actuated { 0xF3B678 } else { 0x35353B },
        Some(stroke_stem),
    );

    // 5. Animated 3D extruded MX `+` cross stem
    // Travel 0.0 mm -> stem sits high (z1 = 1.36); Travel 4.0 mm -> stem plunges (z1 = 0.98)
    let plunge = (travel_mm.clamp(0.0, 4.0) / 4.0) * 0.36;
    let z_base = zt1 - 0.02;
    let z_top = (1.36 - plunge).max(z_base + 0.06);

    let arm = 0.175;
    let half_w = 0.056;
    let stem_top = if actuated { 0xF5B971 } else { 0xE5984E };
    let stem_left = if actuated { 0xE09B4B } else { 0xC67D38 };
    let stem_right = if actuated { 0xB8752F } else { 0x9E5E24 };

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

/// Flat machined brand mark: anodized keycap silhouette with a copper actuation pulse.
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

            // Copper magnetic actuation pulse line
            let mut pulse = PathBuilder::stroke(px((10.0 * s).max(1.8)));
            pulse.move_to(p(32.0, 58.0));
            pulse.line_to(p(47.0, 58.0));
            pulse.line_to(p(56.0, 38.0));
            pulse.line_to(p(69.0, 76.0));
            pulse.line_to(p(79.0, 48.0));
            pulse.line_to(p(86.0, 58.0));
            pulse.line_to(p(96.0, 58.0));
            if let Ok(path) = pulse.build() {
                window.paint_path(path, rgb(0xE5984E));
            }
        },
    )
    .size_full()
}
