use crate::models::{Deadline, WorkflowConfig};
use chrono::NaiveDateTime;
use egui::{Color32, CornerRadius, Stroke, Style, Visuals};
use std::collections::HashMap;

#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub name: &'static str,
    pub is_dark: bool,
    pub bg: Color32,
    pub surface: Color32,
    pub surface_alt: Color32,
    pub surface_hover: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_dark: Color32,
    pub danger: Color32,
    pub danger_dark: Color32,
    pub warning: Color32,
    pub success: Color32,
    pub on_accent: Color32,
}

pub fn light_theme() -> Theme {
    Theme {
        name: "Light",
        is_dark: false,
        bg: hex("#f3f5f9"),
        surface: hex("#ffffff"),
        surface_alt: hex("#eef1f6"),
        surface_hover: hex("#e7ebf2"),
        border: hex("#e0e5ee"),
        border_strong: hex("#cbd4e1"),
        text: hex("#1b2430"),
        text_muted: hex("#687587"),
        accent: hex("#3b78e0"),
        accent_hover: hex("#2f68c9"),
        accent_dark: hex("#2f63c4"),
        danger: hex("#d64545"),
        danger_dark: hex("#bf3939"),
        warning: hex("#c88510"),
        success: hex("#2f9a63"),
        on_accent: hex("#ffffff"),
    }
}

pub fn dark_theme() -> Theme {
    Theme {
        name: "Dark",
        is_dark: true,
        bg: hex("#14171d"),
        surface: hex("#1c2027"),
        surface_alt: hex("#242932"),
        surface_hover: hex("#2b313c"),
        border: hex("#2e3541"),
        border_strong: hex("#3d4655"),
        text: hex("#e9edf4"),
        text_muted: hex("#9aa5b5"),
        accent: hex("#5b93f3"),
        accent_hover: hex("#74a5f7"),
        accent_dark: hex("#3d6fce"),
        danger: hex("#ef6a6a"),
        danger_dark: hex("#c94b4b"),
        warning: hex("#e0a23f"),
        success: hex("#4fb37c"),
        on_accent: hex("#ffffff"),
    }
}

pub fn get_theme(name: &str) -> Theme {
    if name.eq_ignore_ascii_case("Dark") {
        dark_theme()
    } else {
        light_theme()
    }
}

pub fn hex(code: &str) -> Color32 {
    parse_hex_color(code).unwrap_or(Color32::from_rgb(123, 135, 148))
}

pub fn parse_hex_color(code: &str) -> Option<Color32> {
    let s = code.trim().strip_prefix('#')?;
    if s.len() == 6 {
        let r = u8::from_str_radix(&s[0..2], 16).ok()?;
        let g = u8::from_str_radix(&s[2..4], 16).ok()?;
        let b = u8::from_str_radix(&s[4..6], 16).ok()?;
        Some(Color32::from_rgb(r, g, b))
    } else if s.len() == 3 {
        let r = u8::from_str_radix(&s[0..1], 16).ok()? * 17;
        let g = u8::from_str_radix(&s[1..2], 16).ok()? * 17;
        let b = u8::from_str_radix(&s[2..3], 16).ok()? * 17;
        Some(Color32::from_rgb(r, g, b))
    } else {
        None
    }
}

pub fn with_alpha(color: Color32, alpha: f32) -> Color32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
}

/// Blend `fg` with `alpha` onto opaque `bg` so card backgrounds and chips match Qt stylesheet alpha fills cleanly.
pub fn blend_over(bg: Color32, fg: Color32, alpha: f32) -> Color32 {
    let a = alpha.clamp(0.0, 1.0);
    let r = (bg.r() as f32 * (1.0 - a) + fg.r() as f32 * a).round() as u8;
    let g = (bg.g() as f32 * (1.0 - a) + fg.g() as f32 * a).round() as u8;
    let b = (bg.b() as f32 * (1.0 - a) + fg.b() as f32 * a).round() as u8;
    Color32::from_rgb(r, g, b)
}

pub fn rgb_to_hsv(color: Color32) -> (f64, f64, f64) {
    let r = color.r() as f64 / 255.0;
    let g = color.g() as f64 / 255.0;
    let b = color.b() as f64 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;

    let h = if delta <= 1e-9 {
        0.0
    } else if (max - r).abs() < 1e-9 {
        60.0 * (((g - b) / delta).rem_euclid(6.0))
    } else if (max - g).abs() < 1e-9 {
        60.0 * (((b - r) / delta) + 2.0)
    } else {
        60.0 * (((r - g) / delta) + 4.0)
    };
    let s = if max <= 1e-9 { 0.0 } else { delta / max };
    (h, s, max)
}

pub fn hsv_to_rgb(hue_deg: f64, sat: f64, val: f64) -> Color32 {
    let h = hue_deg.rem_euclid(360.0);
    let s = sat.clamp(0.0, 1.0);
    let v = val.clamp(0.0, 1.0);

    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;

    let (r1, g1, b1) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };

    Color32::from_rgb(
        ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

/// Replicates `QColor::lighter(factor)` (e.g. 148 = 1.48x HSV value; if value overflows 1.0, reduces saturation).
pub fn lighter(color: Color32, factor: i32) -> Color32 {
    if factor <= 0 {
        return color;
    }
    let f = factor as f64 / 100.0;
    let (h, mut s, mut v) = rgb_to_hsv(color);
    v *= f;
    if v > 1.0 {
        s /= v;
        v = 1.0;
    }
    hsv_to_rgb(h, s, v)
}

/// Replicates `QColor::darker(factor)` (e.g. 112 = V / 1.12).
pub fn darker(color: Color32, factor: i32) -> Color32 {
    if factor <= 0 {
        return color;
    }
    let f = factor as f64 / 100.0;
    let (h, s, v) = rgb_to_hsv(color);
    hsv_to_rgb(h, s, v / f)
}

pub fn urgency_color(theme: &Theme, state: &str) -> Color32 {
    match state {
        "overdue" | "critical" => theme.danger,
        "soon" => theme.warning,
        _ => theme.accent,
    }
}

pub fn category_badge_colors(
    theme: &Theme,
    category: &str,
    surface: Color32,
    cfg: &WorkflowConfig,
) -> (Color32, Color32) {
    let base = hex(&cfg.category_color(category));
    let fg = if theme.is_dark {
        lighter(base, 148)
    } else {
        darker(base, 112)
    };
    let bg = blend_over(surface, base, if theme.is_dark { 0.24 } else { 0.16 });
    (bg, fg)
}

pub fn calendar_chip_colors(
    theme: &Theme,
    category: &str,
    surface: Color32,
    hovered: bool,
    cfg: &WorkflowConfig,
) -> (Color32, Color32) {
    let base = hex(&cfg.category_color(category));
    let fg = if theme.is_dark {
        lighter(base, 155)
    } else {
        darker(base, 122)
    };
    let base_alpha: f32 = if theme.is_dark { 0.34 } else { 0.16 };
    let alpha = if hovered {
        (base_alpha + 0.14).min(0.55)
    } else {
        base_alpha
    };
    let bg = blend_over(surface, base, alpha);
    (bg, fg)
}

pub fn apply_egui_theme(ctx: &egui::Context, theme: &Theme) {
    let mut style: Style = (*ctx.style()).clone();
    let mut visuals = if theme.is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    visuals.panel_fill = theme.bg;
    visuals.window_fill = theme.surface;
    visuals.extreme_bg_color = theme.surface;
    visuals.faint_bg_color = theme.surface_alt;
    visuals.window_stroke = Stroke::new(1.0_f32, theme.border);
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.menu_corner_radius = CornerRadius::same(8);
    visuals.override_text_color = Some(theme.text);

    visuals.selection.bg_fill = theme.accent;
    visuals.selection.stroke = Stroke::new(1.0_f32, theme.on_accent);

    let radius = CornerRadius::same(8);
    visuals.widgets.noninteractive.bg_fill = theme.surface;
    visuals.widgets.noninteractive.weak_bg_fill = theme.surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, theme.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, theme.text);
    visuals.widgets.noninteractive.corner_radius = radius;

    visuals.widgets.inactive.bg_fill = theme.surface_alt;
    visuals.widgets.inactive.weak_bg_fill = theme.surface_alt;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, theme.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, theme.text);
    visuals.widgets.inactive.corner_radius = radius;

    visuals.widgets.hovered.bg_fill = theme.surface_hover;
    visuals.widgets.hovered.weak_bg_fill = theme.surface_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, theme.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, theme.text);
    visuals.widgets.hovered.corner_radius = radius;

    visuals.widgets.active.bg_fill = theme.border;
    visuals.widgets.active.weak_bg_fill = theme.border;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, theme.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, theme.text);
    visuals.widgets.active.corner_radius = radius;

    visuals.widgets.open.bg_fill = theme.surface_hover;
    visuals.widgets.open.weak_bg_fill = theme.surface_hover;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, theme.accent);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, theme.text);
    visuals.widgets.open.corner_radius = radius;

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    ctx.set_style(style);
}

// ---------------------------------------------------------------------------
// Cold-to-hot logarithmic spectrum for Timeline progress bars
// ---------------------------------------------------------------------------

const HUE_STOPS: &[(f64, f64)] = &[
    (0.0, 0.0),     // due or overdue: deep red
    (1.0, 12.0),    // within a day: red
    (3.0, 28.0),    // a few days: orange-red
    (7.0, 48.0),    // one week: amber
    (14.0, 70.0),   // two weeks: yellow
    (30.0, 110.0),  // one month: green
    (60.0, 135.0),  // two months: green-teal
    (120.0, 155.0), // four months: teal
    (240.0, 176.0), // eight months: cyan-blue
    (365.0, 192.0), // a year or more: muted blue
];
const HUE_JITTER: f64 = 1.5;
const MIN_HUE_GAP: f64 = 4.0;
const GOLDEN_RATIO: f64 = 0.618_033_988_749_894_9;

fn stable_seed(deadline: &Deadline) -> i64 {
    if let Some(id) = deadline.id {
        id
    } else {
        let title_sum: i64 = deadline.title.chars().map(|c| c as i64).sum();
        let ordinal = chrono::Datelike::num_days_from_ce(&deadline.due_at.date()) as i64;
        title_sum + ordinal
    }
}

fn jitter(seed: i64) -> f64 {
    ((seed as f64 * GOLDEN_RATIO).rem_euclid(1.0)) * 2.0 - 1.0
}

fn days_remaining(deadline: &Deadline, now: NaiveDateTime) -> f64 {
    let secs = (deadline.due_at - now).num_milliseconds() as f64 / 1000.0;
    (secs / 86_400.0).max(0.0)
}

fn hue_for_days(days: f64) -> f64 {
    let point = days.max(0.0).ln_1p();
    for pair in HUE_STOPS.windows(2) {
        let (day_a, hue_a) = pair[0];
        let (day_b, hue_b) = pair[1];
        let point_b = day_b.ln_1p();
        if point <= point_b {
            let point_a = day_a.ln_1p();
            let span = point_b - point_a;
            let share = if span <= 0.0 {
                0.0
            } else {
                (point - point_a) / span
            };
            return hue_a + (hue_b - hue_a) * share;
        }
    }
    HUE_STOPS.last().unwrap().1
}

fn make_spectrum_color(hue: f64, theme: &Theme, jit: f64, days: f64) -> Color32 {
    let mut saturation = 0.66 + jit * 0.04;
    let mut value = 0.80 + jit * 0.04;
    if days > 90.0 {
        let fade = ((days - 90.0) / 275.0).min(1.0);
        saturation -= 0.16 * fade;
        value += 0.03 * fade;
    }
    if theme.is_dark {
        saturation = (saturation + 0.06).min(1.0);
        value = (value + 0.16).min(1.0);
    }
    hsv_to_rgb(hue, saturation, value)
}

pub fn deadline_color(deadline: &Deadline, theme: &Theme, now: NaiveDateTime) -> Color32 {
    let days = days_remaining(deadline, now);
    let jit = jitter(stable_seed(deadline));
    let hue = hue_for_days(days) + jit * HUE_JITTER;
    make_spectrum_color(hue, theme, jit, days)
}

pub fn deadline_palette(
    deadlines: &[Deadline],
    theme: &Theme,
    now: NaiveDateTime,
) -> HashMap<i64, Color32> {
    let mut palette = HashMap::new();
    let mut active: Vec<(f64, i64, f64, f64)> = Vec::new();

    for (idx, d) in deadlines.iter().enumerate() {
        if d.completed {
            continue;
        }
        let key = d.id.unwrap_or(-(idx as i64) - 1);
        let jit = jitter(stable_seed(d));
        let days = days_remaining(d, now);
        let hue = hue_for_days(days) + jit * HUE_JITTER;
        if days <= 0.0 {
            palette.insert(key, make_spectrum_color(hue, theme, jit, days));
        } else {
            active.push((hue, key, jit, days));
        }
    }

    active.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    if !active.is_empty() {
        let denom = (active.len().saturating_sub(1)).max(1) as f64;
        let gap = MIN_HUE_GAP.min(200.0 / denom);
        let mut previous: Option<f64> = None;
        for (mut hue, key, jit, days) in active {
            if let Some(prev) = previous {
                if hue < prev + gap {
                    hue = prev + gap;
                }
            }
            previous = Some(hue);
            palette.insert(key, make_spectrum_color(hue, theme, jit, days));
        }
    }

    palette
}

pub fn bar_gradient(color: Color32) -> (Color32, Color32, Color32) {
    let (hue_degrees, saturation, value) = rgb_to_hsv(color);
    let heat = ((125.0 - hue_degrees) / 125.0).clamp(0.0, 1.0);
    let start = darker(color, (112.0 + 10.0 * heat) as i32);
    let middle = color;
    let warm_hue = (hue_degrees + 10.0 + 6.0 * heat).rem_euclid(360.0);
    let end = hsv_to_rgb(
        warm_hue,
        (saturation * 0.96).clamp(0.0, 1.0),
        (value * (1.06 + 0.04 * heat)).clamp(0.0, 1.0),
    );
    (start, middle, end)
}
