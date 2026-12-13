use crate::theme::{blend_over, with_alpha, Theme};
use egui::{
    epaint::{Mesh, Vertex},
    pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Pos2, Rect, Response,
    RichText, Sense, Shape, Stroke, StrokeKind, Ui,
};

pub fn primary_button(ui: &mut Ui, theme: &Theme, label: &str) -> Response {
    let text = RichText::new(label)
        .color(theme.on_accent)
        .size(13.0)
        .strong();
    let btn = egui::Button::new(text)
        .fill(theme.accent)
        .stroke(Stroke::new(1.0_f32, theme.accent))
        .corner_radius(CornerRadius::same(8))
        .min_size(vec2(0.0, 32.0));
    let resp = ui.add(btn);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

pub fn ghost_button(ui: &mut Ui, theme: &Theme, label: &str) -> Response {
    let text = RichText::new(label).color(theme.text_muted).size(13.0);
    let btn = egui::Button::new(text)
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(8))
        .min_size(vec2(0.0, 30.0));
    let resp = ui.add(btn);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

pub fn card_action_button(ui: &mut Ui, theme: &Theme, label: &str) -> Response {
    let id = ui.make_persistent_id(label);
    let font = FontId::proportional(12.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), theme.text_muted);
    let size = vec2(galley.size().x + 14.0, 23.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let _ = id;
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), theme.surface_alt);
    }
    let fg = if hovered {
        theme.text
    } else {
        theme.text_muted
    };
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, label, font, fg);
    resp
}

pub fn danger_action_button(ui: &mut Ui, theme: &Theme, label: &str) -> Response {
    let font = FontId::proportional(12.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), theme.text_muted);
    let size = vec2(galley.size().x + 14.0, 23.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(6),
            blend_over(theme.surface, theme.danger, 0.10),
        );
    }
    let fg = if hovered {
        theme.danger
    } else {
        theme.text_muted
    };
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, label, font, fg);
    resp
}

pub fn toggle_pill_button(
    ui: &mut Ui,
    theme: &Theme,
    label: &str,
    checked: bool,
    active_color: Color32,
) -> Response {
    let font = FontId::proportional(12.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), theme.text);
    let size = vec2((galley.size().x + 22.0).max(58.0), 28.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let (bg, border, fg) = if checked {
        (
            blend_over(theme.surface, active_color, 0.14),
            active_color,
            active_color,
        )
    } else if hovered {
        (Color32::TRANSPARENT, active_color, theme.text)
    } else {
        (Color32::TRANSPARENT, theme.border, theme.text_muted)
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(8),
        bg,
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, label, font, fg);
    resp
}

pub fn done_toggle_button(ui: &mut Ui, theme: &Theme, completed: bool) -> Response {
    let label = if completed { "\u{2713} Done" } else { "Done" };
    let font = FontId::proportional(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), theme.text);
    let size = vec2(galley.size().x + 20.0, 23.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let (bg, border, fg) = if completed {
        (
            blend_over(theme.surface, theme.success, 0.15),
            theme.success,
            theme.success,
        )
    } else if hovered {
        (Color32::TRANSPARENT, theme.success, theme.success)
    } else {
        (Color32::TRANSPARENT, theme.border, theme.text_muted)
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(7),
        bg,
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, label, font, fg);
    resp
}

pub fn draw_pill_badge(
    ui: &mut Ui,
    text: &str,
    bg: Color32,
    fg: Color32,
    font_size: f32,
) -> Response {
    let font = FontId::proportional(font_size);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), fg);
    let size = vec2(galley.size().x + 16.0, galley.size().y + 6.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(7), bg);
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, text, font, fg);
    resp
}

pub fn elide_text(ui: &Ui, text: &str, font: &FontId, max_width: f32) -> String {
    if max_width <= 8.0 || text.is_empty() {
        return String::new();
    }
    let full = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE);
    if full.size().x <= max_width {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    let mut best = "\u{2026}".to_string();
    while lo <= hi {
        let mid = (lo + hi) / 2;
        let candidate = format!("{}\u{2026}", chars[..mid].iter().collect::<String>().trim_end());
        let g = ui
            .painter()
            .layout_no_wrap(candidate.clone(), font.clone(), Color32::WHITE);
        if g.size().x <= max_width {
            best = candidate;
            lo = mid + 1;
        } else {
            if mid == 0 {
                break;
            }
            hi = mid - 1;
        }
    }
    best
}

/// Paints the thick pill-shaped remaining-time gradient bar with 3 color stops (start -> 55% mid -> end).
pub fn draw_gradient_progress_bar(
    ui: &mut Ui,
    height: f32,
    width: f32,
    fraction: f64,
    track: Color32,
    c_start: Color32,
    c_mid: Color32,
    c_end: Color32,
) -> Response {
    let w = width.max(height);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, height), Sense::hover());

    // Paint the track with the exact same antialiased capsule renderer so both track and fill share identical roundness
    paint_pill_gradient(ui.painter(), rect, track, track, track);

    let frac = fraction.clamp(0.0, 1.0) as f32;
    if frac > 0.0 {
        let fill_w = (rect.width() * frac).max(height).min(rect.width());
        let fill_rect = Rect::from_min_size(rect.min, vec2(fill_w, height));
        paint_pill_gradient(ui.painter(), fill_rect, c_start, c_mid, c_end);
    }

    resp
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t).round() as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t).round() as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t).round() as u8,
        (a.a() as f32 + (b.a() as f32 - a.a() as f32) * t).round() as u8,
    )
}

fn gradient_at(c0: Color32, c_mid: Color32, c1: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.55 {
        lerp_color(c0, c_mid, t / 0.55)
    } else {
        lerp_color(c_mid, c1, (t - 0.55) / 0.45)
    }
}

fn paint_pill_gradient(
    painter: &egui::Painter,
    rect: Rect,
    c0: Color32,
    c_mid: Color32,
    c1: Color32,
) {
    let h = rect.height();
    let w = rect.width();
    if w <= 1.0 || h <= 1.0 {
        return;
    }

    let r = (h * 0.5).min(w * 0.5);
    let cap_segments = 24usize;
    let body_segments = 16usize;
    let outline = shapes_to_outline(rect, r, cap_segments, body_segments);
    let mesh = build_antialiased_capsule_gradient_mesh(
        &outline,
        rect,
        c0,
        c_mid,
        c1,
        painter.pixels_per_point(),
    );
    painter.add(Shape::mesh(mesh));
}

fn shapes_to_outline(rect: Rect, r: f32, cap_segments: usize, body_segments: usize) -> Vec<Pos2> {
    let left_cx = rect.left() + r;
    let right_cx = rect.right() - r;
    let cy = rect.center().y;
    let has_body = (right_cx - left_cx) > 0.5;
    let mut pts = Vec::with_capacity(cap_segments * 2 + body_segments * 2 + 4);

    // Right semicircular cap: -PI/2 -> +PI/2 (include end vertex only when there is a horizontal body)
    let right_end = if has_body { cap_segments } else { cap_segments - 1 };
    for i in 0..=right_end {
        let theta = -std::f32::consts::FRAC_PI_2
            + std::f32::consts::PI * (i as f32 / cap_segments as f32);
        pts.push(pos2(right_cx + r * theta.cos(), cy + r * theta.sin()));
    }
    if has_body {
        for i in 1..body_segments {
            let frac = i as f32 / body_segments as f32;
            pts.push(pos2(right_cx + (left_cx - right_cx) * frac, cy + r));
        }
    }
    // Left semicircular cap: +PI/2 -> 3*PI/2
    let left_end = if has_body { cap_segments } else { cap_segments - 1 };
    for i in 0..=left_end {
        let theta = std::f32::consts::FRAC_PI_2
            + std::f32::consts::PI * (i as f32 / cap_segments as f32);
        pts.push(pos2(left_cx + r * theta.cos(), cy + r * theta.sin()));
    }
    if has_body {
        for i in 1..body_segments {
            let frac = i as f32 / body_segments as f32;
            pts.push(pos2(left_cx + (right_cx - left_cx) * frac, cy - r));
        }
    }
    pts
}

fn color_on_rect_gradient(pos: Pos2, rect: Rect, c0: Color32, c_mid: Color32, c1: Color32) -> Color32 {
    // Diagonal projection from (rect.left(), rect.top()) to (rect.right(), rect.bottom())
    let dx = (rect.width()).max(1.0);
    let dy = (rect.height()).max(1.0);
    let vx = pos.x - rect.left();
    let vy = pos.y - rect.top();
    let denom = dx * dx + dy * dy;
    let t = ((vx * dx + vy * dy) / denom).clamp(0.0, 1.0);
    gradient_at(c0, c_mid, c1, t)
}

fn build_antialiased_capsule_gradient_mesh(
    pts: &[Pos2],
    rect: Rect,
    c0: Color32,
    c_mid: Color32,
    c1: Color32,
    pixels_per_point: f32,
) -> Mesh {
    let n = pts.len();
    let mut mesh = Mesh::default();
    if n < 3 {
        return mesh;
    }

    let feather = 1.0 / pixels_per_point.max(1.0);
    let half_feather = feather * 0.5;

    // Compute outward unit normal for each vertex of the clockwise convex polygon
    let mut normals = Vec::with_capacity(n);
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let curr = pts[i];
        let next = pts[(i + 1) % n];

        let e1 = (curr - prev).normalized();
        let e2 = (next - curr).normalized();
        // Screen space (+X right, +Y down): clockwise tangent (tx, ty) has outward normal (ty, -tx)
        let n1 = vec2(e1.y, -e1.x);
        let n2 = vec2(e2.y, -e2.x);
        let avg = (n1 + n2).normalized();
        normals.push(if avg.length_sq() > 0.01 { avg } else { n1 });
    }

    // Center spine point for fan triangulation (split into left/right spine along cy so
    // wide capsules have well-proportioned triangles and smooth gradient interpolation)
    let r = (rect.height() * 0.5).min(rect.width() * 0.5);
    let left_cx = rect.left() + r;
    let right_cx = rect.right() - r;
    let cy = rect.center().y;

    // Inner solid vertices (inset by half_feather) + outer transparent AA vertices (outset by half_feather)
    let mut inner_idx = Vec::with_capacity(n);
    let mut outer_idx = Vec::with_capacity(n);
    let mut spine_idx = Vec::with_capacity(n);

    for i in 0..n {
        let p = pts[i];
        let norm = normals[i];
        let p_in = p - norm * half_feather;
        let p_out = p + norm * half_feather;

        let col = color_on_rect_gradient(p, rect, c0, c_mid, c1);
        let col_transparent = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 0);

        let idx_in = mesh.vertices.len() as u32;
        mesh.vertices.push(Vertex {
            pos: p_in,
            uv: Pos2::ZERO,
            color: col,
        });
        inner_idx.push(idx_in);

        let idx_out = mesh.vertices.len() as u32;
        mesh.vertices.push(Vertex {
            pos: p_out,
            uv: Pos2::ZERO,
            color: col_transparent,
        });
        outer_idx.push(idx_out);

        // Closest point on the capsule's horizontal centerline segment [left_cx..right_cx]
        let sx = p.x.clamp(left_cx, right_cx);
        let sp = pos2(sx, cy);
        let scol = color_on_rect_gradient(sp, rect, c0, c_mid, c1);
        let idx_sp = mesh.vertices.len() as u32;
        mesh.vertices.push(Vertex {
            pos: sp,
            uv: Pos2::ZERO,
            color: scol,
        });
        spine_idx.push(idx_sp);
    }

    for i in 0..n {
        let j = (i + 1) % n;
        // Interior quad between centerline spine and inner perimeter: (sp_i, in_i, in_j, sp_j)
        mesh.indices.extend_from_slice(&[
            spine_idx[i],
            inner_idx[i],
            inner_idx[j],
            spine_idx[i],
            inner_idx[j],
            spine_idx[j],
        ]);

        // Anti-aliased 1px feather skirt around perimeter: (in_i, out_i, out_j, in_j)
        mesh.indices.extend_from_slice(&[
            inner_idx[i],
            outer_idx[i],
            outer_idx[j],
            inner_idx[i],
            outer_idx[j],
            inner_idx[j],
        ]);
    }

    mesh
}

pub fn section_field_label(ui: &mut Ui, theme: &Theme, text: &str) {
    ui.label(
        RichText::new(text)
            .size(11.0)
            .strong()
            .color(theme.text_muted),
    );
}

pub fn subtle_track_color(theme: &Theme, is_overdue: bool) -> Color32 {
    if is_overdue {
        with_alpha(theme.danger, 0.10)
    } else {
        with_alpha(theme.border, 0.12)
    }
}

pub fn make_splitter<S>(
    ui: &mut Ui,
    ctx_state: &mut S,
    id_salt: &str,
    default_fraction: f32,
    min_left: f32,
    min_right: f32,
    left_fn: impl FnOnce(&mut Ui, &mut S),
    right_fn: impl FnOnce(&mut Ui, &mut S),
) {
    let avail = ui.available_size();
    let total_w = avail.x.max(min_left + min_right + 14.0);
    let handle_w = 10.0;
    let id = Id::new(id_salt);
    let mut left_w = ui
        .ctx()
        .data_mut(|d| d.get_temp::<f32>(id))
        .unwrap_or(total_w * default_fraction);
    left_w = left_w.clamp(min_left, (total_w - min_right - handle_w).max(min_left));
    let right_w = (total_w - left_w - handle_w).max(min_right);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;

        ui.allocate_ui_with_layout(
            vec2(left_w, avail.y),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_height(avail.y);
                left_fn(ui, ctx_state);
            },
        );

        let (sep_rect, sep_resp) =
            ui.allocate_exact_size(vec2(handle_w, avail.y), Sense::drag());
        if sep_resp.hovered() || sep_resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        if sep_resp.dragged() {
            left_w = (left_w + sep_resp.drag_delta().x).clamp(
                min_left,
                (total_w - min_right - handle_w).max(min_left),
            );
            ui.ctx().data_mut(|d| d.insert_temp(id, left_w));
        }

        ui.allocate_ui_with_layout(
            vec2(right_w, avail.y),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_height(avail.y);
                right_fn(ui, ctx_state);
            },
        );
        let _ = sep_rect;
    });
}
