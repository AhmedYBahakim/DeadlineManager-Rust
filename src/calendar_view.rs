use crate::models::{
    deadline_matches, format_clock, format_due, now_local, Deadline, WorkflowConfig,
};
use crate::theme::{blend_over, calendar_chip_colors, hex, with_alpha, Theme};
use crate::widgets::{
    card_action_button, danger_action_button, elide_text, make_splitter, primary_button,
};
use chrono::{Datelike, Duration, NaiveDate};
use egui::{
    vec2, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Layout, Margin,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui,
};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub enum CalendarAction {
    AddOnDate(NaiveDate),
    Edit(Deadline),
    Delete(Deadline),
    ToggleDone(Deadline),
}

pub struct CalendarState {
    pub year: i32,
    pub month: u32,
    pub selected: NaiveDate,
}

impl CalendarState {
    pub fn new() -> Self {
        let today = now_local().date();
        Self {
            year: today.year(),
            month: today.month(),
            selected: today,
        }
    }

    pub fn go_today(&mut self) {
        let today = now_local().date();
        self.year = today.year();
        self.month = today.month();
        self.selected = today;
    }

    pub fn shift_month(&mut self, delta: i32) {
        let mut month = self.month as i32 + delta;
        let mut year = self.year;
        while month < 1 {
            month += 12;
            year -= 1;
        }
        while month > 12 {
            month -= 12;
            year += 1;
        }
        self.year = year;
        self.month = month as u32;
        let today = now_local().date();
        if today.year() == self.year && today.month() == self.month {
            self.selected = today;
        } else if let Some(first) = NaiveDate::from_ymd_opt(self.year, self.month, 1) {
            self.selected = first;
        }
    }

    pub fn calendar_weeks(&self) -> Vec<[NaiveDate; 7]> {
        let first = NaiveDate::from_ymd_opt(self.year, self.month, 1).unwrap();
        let weekday_offset = first.weekday().num_days_from_monday() as i64;
        let mut cursor = first - Duration::days(weekday_offset);
        let mut weeks = Vec::with_capacity(6);
        for _ in 0..6 {
            let mut week = [cursor; 7];
            for item in &mut week {
                *item = cursor;
                cursor += Duration::days(1);
            }
            weeks.push(week);
        }
        weeks
    }
}

pub fn render_calendar(
    ui: &mut Ui,
    state: &mut CalendarState,
    all_items: &[Deadline],
    search_query: &str,
    category_filter: &str,
    theme: &Theme,
    cfg: &WorkflowConfig,
) -> Option<CalendarAction> {
    let today = now_local().date();

    if state.selected.year() != state.year || state.selected.month() != state.month {
        state.selected = if today.year() == state.year && today.month() == state.month {
            today
        } else {
            NaiveDate::from_ymd_opt(state.year, state.month, 1).unwrap_or(today)
        };
    }

    let mut by_day: HashMap<NaiveDate, Vec<Deadline>> = HashMap::new();
    for d in all_items {
        if deadline_matches(d, search_query, category_filter) {
            by_day.entry(d.due_at.date()).or_default().push(d.clone());
        }
    }

    let mut ctx_pair = (state, None::<CalendarAction>);
    Frame::NONE
        .inner_margin(Margin {
            left: 20,
            right: 20,
            top: 14,
            bottom: 20,
        })
        .show(ui, |ui| {
            make_splitter(
                ui,
                &mut ctx_pair,
                "calendar_splitter",
                0.67,
                380.0,
                230.0,
                |ui, (state, action)| {
                    // Left: Month header + 6x7 day grid
                    ui.horizontal(|ui| {
                        let month_title = NaiveDate::from_ymd_opt(state.year, state.month, 1)
                            .unwrap_or(today)
                            .format("%B %Y")
                            .to_string();
                        ui.label(
                            RichText::new(month_title)
                                .size(19.0)
                                .strong()
                                .color(theme.text),
                        );

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if nav_button(ui, theme, "\u{203a}", Some(34.0))
                                .on_hover_text("Next month")
                                .clicked()
                            {
                                state.shift_month(1);
                            }
                            if nav_button(ui, theme, "\u{2039}", Some(34.0))
                                .on_hover_text("Previous month")
                                .clicked()
                            {
                                state.shift_month(-1);
                            }
                            if nav_button(ui, theme, "Today", None).clicked() {
                                state.go_today();
                            }
                        });
                    });

                    ui.add_space(8.0);

                    let spacing = 6.0;
                    let grid_w = ui.available_width();
                    let col_w = ((grid_w - spacing * 6.0) / 7.0).max(42.0);

                    // Weekday header
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = spacing;
                        for name in ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] {
                            ui.allocate_ui_with_layout(
                                vec2(col_w, 20.0),
                                Layout::centered_and_justified(egui::Direction::LeftToRight),
                                |ui| {
                                    ui.label(
                                        RichText::new(name)
                                            .size(11.0)
                                            .strong()
                                            .color(theme.text_muted),
                                    );
                                },
                            );
                        }
                    });

                    ui.add_space(4.0);

                    let avail_h = ui.available_height();
                    let row_h = ((avail_h - spacing * 5.0) / 6.0).max(54.0);
                    let weeks = state.calendar_weeks();
                    ui.spacing_mut().item_spacing.y = spacing;

                    for week in weeks {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = spacing;
                            for day in week {
                                if let Some(cell_act) = render_day_cell(
                                    ui,
                                    state,
                                    day,
                                    today,
                                    vec2(col_w, row_h),
                                    by_day.get(&day).map(|v| v.as_slice()).unwrap_or(&[]),
                                    theme,
                                    cfg,
                                ) {
                                    *action = Some(cell_act);
                                }
                            }
                        });
                    }
                },
                |ui, (state, action)| {
                    // Right: Day detail side panel
                    Frame::NONE
                        .fill(theme.surface)
                        .stroke(Stroke::new(1.0_f32, theme.border))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::symmetric(16, 14))
                        .show(ui, |ui| {
                            ui.set_min_size(ui.available_size());
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.label(
                                        RichText::new(state.selected.format("%A").to_string())
                                            .size(15.0)
                                            .strong()
                                            .color(theme.text),
                                    );
                                    ui.label(
                                        RichText::new(
                                            state.selected.format("%B %d, %Y").to_string(),
                                        )
                                        .size(12.0)
                                        .color(theme.text_muted),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                                    if primary_button(ui, theme, "+ Add")
                                        .on_hover_text("Add a deadline for the selected day")
                                        .clicked()
                                    {
                                        *action = Some(CalendarAction::AddOnDate(state.selected));
                                    }
                                });
                            });

                            ui.add_space(4.0);
                            let entries = by_day
                                .get(&state.selected)
                                .map(|v| v.as_slice())
                                .unwrap_or(&[]);
                            let count_text = match entries.len() {
                                0 => "Nothing scheduled".to_string(),
                                1 => "1 deadline".to_string(),
                                n => format!("{} deadlines", n),
                            };
                            ui.label(RichText::new(count_text).size(12.0).color(theme.text_muted));
                            ui.add_space(6.0);

                            ScrollArea::vertical()
                                .id_salt("calendar_side_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    if entries.is_empty() {
                                        ui.add_space(24.0);
                                        ui.vertical_centered(|ui| {
                                            ui.label(
                                                RichText::new(
                                                    "Nothing due this day. Enjoy the breathing room.",
                                                )
                                                .size(12.5)
                                                .color(theme.text_muted),
                                            );
                                        });
                                    } else {
                                        ui.spacing_mut().item_spacing.y = 8.0;
                                        for d in entries {
                                            if let Some(side_act) =
                                                render_side_entry(ui, d, theme, cfg)
                                            {
                                                *action = Some(side_act);
                                            }
                                        }
                                    }
                                });
                        });
                },
            );
        });
    ctx_pair.1
}

fn nav_button(ui: &mut Ui, theme: &Theme, text: &str, fixed_w: Option<f32>) -> egui::Response {
    let mut btn = egui::Button::new(
        RichText::new(text)
            .size(13.5)
            .strong()
            .color(theme.text_muted),
    )
    .fill(theme.surface_alt)
    .stroke(Stroke::new(1.0_f32, theme.border))
    .corner_radius(CornerRadius::same(8));
    if let Some(w) = fixed_w {
        btn = btn.min_size(vec2(w, 28.0));
    } else {
        btn = btn.min_size(vec2(0.0, 28.0));
    }
    let resp = ui.add(btn);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

fn render_day_cell(
    ui: &mut Ui,
    state: &mut CalendarState,
    day: NaiveDate,
    today: NaiveDate,
    size: egui::Vec2,
    items: &[Deadline],
    theme: &Theme,
    cfg: &WorkflowConfig,
) -> Option<CalendarAction> {
    let mut action: Option<CalendarAction> = None;
    let outside = day.month() != state.month || day.year() != state.year;
    let selected = day == state.selected;
    let is_today = day == today;

    let (rect, cell_resp) = ui.allocate_exact_size(size, Sense::click());
    let pointer_in_cell = ui
        .ctx()
        .pointer_hover_pos()
        .map(|p| rect.contains(p))
        .unwrap_or(false);
    if pointer_in_cell {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let bg = if selected {
        blend_over(theme.surface, theme.accent, 0.12)
    } else if outside {
        Color32::TRANSPARENT
    } else {
        theme.surface
    };

    let border = if selected || is_today {
        Stroke::new(1.0_f32, theme.accent)
    } else if outside {
        Stroke::NONE
    } else if pointer_in_cell {
        Stroke::new(1.0_f32, theme.border_strong)
    } else {
        Stroke::new(1.0_f32, theme.border)
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(10),
        bg,
        border,
        StrokeKind::Inside,
    );

    // Day number badge at top-left
    let num_rect = egui::Rect::from_min_size(rect.min + vec2(6.0, 4.0), vec2(22.0, 20.0));
    if is_today {
        ui.painter()
            .rect_filled(num_rect, CornerRadius::same(9), theme.accent);
    }
    let num_color = if is_today {
        theme.on_accent
    } else if outside {
        theme.text_muted
    } else {
        theme.text
    };
    ui.painter().text(
        num_rect.center(),
        Align2::CENTER_CENTER,
        day.day().to_string(),
        FontId::proportional(12.0),
        num_color,
    );

    let mut chip_clicked = false;
    if !items.is_empty() {
        let chip_x = rect.left() + 6.0;
        let chip_w = (rect.width() - 12.0).max(16.0);
        let mut y = rect.top() + 26.0;
        let chip_font = FontId::proportional(10.0);

        for deadline in items.iter().take(3) {
            if y + 17.0 > rect.bottom() - 4.0 {
                break;
            }
            let chip_rect = egui::Rect::from_min_size(egui::pos2(chip_x, y), vec2(chip_w, 17.0));
            let chip_id = ui.make_persistent_id(("cal_chip", day, deadline.id));
            let chip_resp = ui.interact(chip_rect, chip_id, Sense::click());
            let hovered = chip_resp.hovered();
            if hovered {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let cat_for_color = if deadline.completed {
                "Other"
            } else {
                deadline.category.as_str()
            };
            let chip_surface = if outside { theme.bg } else { bg };
            let (mut c_bg, mut c_fg) =
                calendar_chip_colors(theme, cat_for_color, chip_surface, hovered, cfg);
            if outside && !hovered {
                c_bg = with_alpha(c_bg, 0.22);
                c_fg = with_alpha(c_fg, 0.35);
            }
            ui.painter()
                .rect_filled(chip_rect, CornerRadius::same(4), c_bg);

            let prefix = if deadline.completed { "\u{2713} " } else { "" };
            let raw_label = format!("{}{}", prefix, deadline.title);
            let elided = elide_text(ui, &raw_label, &chip_font, chip_w - 10.0);
            ui.painter().text(
                egui::pos2(chip_rect.left() + 5.0, chip_rect.center().y),
                Align2::LEFT_CENTER,
                elided,
                chip_font.clone(),
                c_fg,
            );

            let mut tip = format!("{}\n{}", deadline.title, format_due(deadline));
            if deadline.completed {
                tip.push_str("\nCompleted");
            }
            let chip_resp = chip_resp.on_hover_text(tip);
            if chip_resp.clicked() {
                chip_clicked = true;
                state.year = day.year();
                state.month = day.month();
                state.selected = day;
                action = Some(CalendarAction::Edit(deadline.clone()));
            }
            y += 19.0;
        }

        if items.len() > 3 && y + 13.0 <= rect.bottom() - 2.0 {
            let more_text = format!("+{} more", items.len() - 3);
            let more_col = if outside {
                with_alpha(theme.text_muted, 0.35)
            } else {
                theme.text_muted
            };
            ui.painter().text(
                egui::pos2(chip_x + 3.0, y + 6.0),
                Align2::LEFT_CENTER,
                more_text,
                FontId::proportional(10.0),
                more_col,
            );
        }
    }

    if !chip_clicked {
        if cell_resp.double_clicked() {
            state.year = day.year();
            state.month = day.month();
            state.selected = day;
            action = Some(CalendarAction::AddOnDate(day));
        } else if cell_resp.clicked() {
            state.year = day.year();
            state.month = day.month();
            state.selected = day;
        }
    }

    action
}

fn render_side_entry(
    ui: &mut Ui,
    deadline: &Deadline,
    theme: &Theme,
    cfg: &WorkflowConfig,
) -> Option<CalendarAction> {
    let mut action: Option<CalendarAction> = None;

    let frame_resp = Frame::NONE
        .fill(theme.surface_alt)
        .stroke(Stroke::new(1.0_f32, theme.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                let (dot_rect, _) = ui.allocate_exact_size(vec2(8.0, 14.0), Sense::hover());
                let dot_color = hex(&cfg.category_color(&deadline.category));
                ui.painter().circle_filled(
                    egui::pos2(dot_rect.center().x, dot_rect.top() + 7.0),
                    4.0,
                    dot_color,
                );

                let mut title_rt = RichText::new(&deadline.title)
                    .size(12.5)
                    .strong()
                    .color(theme.text);
                if deadline.completed {
                    title_rt = title_rt.strikethrough();
                }
                ui.add(egui::Label::new(title_rt).wrap());

                if deadline.completed {
                    ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                        Frame::NONE
                            .fill(theme.surface)
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(6, 1))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("Done")
                                        .size(10.0)
                                        .strong()
                                        .color(theme.success),
                                );
                            });
                    });
                }
            });

            let desc = deadline.description.trim();
            if !desc.is_empty() {
                ui.add(
                    egui::Label::new(
                        RichText::new(desc)
                            .size(11.5)
                            .color(theme.text_muted),
                    )
                    .wrap(),
                );
            }

            ui.horizontal(|ui| {
                let when = if deadline.all_day {
                    "All day".to_string()
                } else {
                    format_clock(deadline.due_at)
                };
                ui.label(RichText::new(when).size(11.0).color(theme.text_muted));

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if danger_action_button(ui, theme, "Delete").clicked() {
                        action = Some(CalendarAction::Delete(deadline.clone()));
                    }
                    if card_action_button(ui, theme, "Edit").clicked() {
                        action = Some(CalendarAction::Edit(deadline.clone()));
                    }
                    let toggle_lbl = if deadline.completed { "Reopen" } else { "Done" };
                    if card_action_button(ui, theme, toggle_lbl).clicked() {
                        action = Some(CalendarAction::ToggleDone(deadline.clone()));
                    }
                });
            });
        });

    frame_resp.response.on_hover_text(format_due(deadline));
    action
}
