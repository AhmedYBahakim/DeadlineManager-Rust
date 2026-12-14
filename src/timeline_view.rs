use crate::models::{
    deadline_matches, diff_seconds, format_due, friendly_duration, group_for, now_local,
    progress_scale, remaining_compact, remaining_fraction, sort_key, urgency_state, Deadline,
    WorkflowConfig, GROUP_ORDER,
};
use crate::theme::{
    bar_gradient, blend_over, category_badge_colors, darker, deadline_color, deadline_palette,
    lighter, urgency_color, Theme,
};
use crate::widgets::{
    card_action_button, danger_action_button, done_toggle_button, draw_gradient_progress_bar,
    draw_pill_badge, elide_text, primary_button, subtle_track_color,
};
use chrono::NaiveDateTime;
use egui::{
    vec2, Align, Color32, CornerRadius, CursorIcon, FontId, Frame, Layout, Margin, RichText,
    ScrollArea, Sense, Stroke, Ui,
};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub enum TimelineAction {
    NewDeadline,
    ClearFilters,
    Edit(Deadline),
    Delete(Deadline),
    ToggleDone(Deadline),
    AdvanceCycle(Deadline),
    OpenLinkedNote(i64),
    OpenSubtasks(Deadline),
}

fn status_label(state: &str) -> &'static str {
    match state {
        "calm" => "ON TRACK",
        "soon" => "SOON",
        "critical" => "URGENT",
        "overdue" => "OVERDUE",
        _ => "ON TRACK",
    }
}

pub fn render_timeline(
    ui: &mut Ui,
    all_items: &[Deadline],
    search_query: &str,
    category_filter: &str,
    completed_expanded: &mut bool,
    theme: &Theme,
    cfg: &WorkflowConfig,
) -> Option<TimelineAction> {
    let mut action: Option<TimelineAction> = None;
    let now = now_local();
    let filtering =
        !search_query.trim().is_empty() || (category_filter != "All categories" && !category_filter.is_empty());

    let mut active = Vec::new();
    let mut completed = Vec::new();
    for d in all_items {
        if !deadline_matches(d, search_query, category_filter) {
            continue;
        }
        if d.completed {
            completed.push(d.clone());
        } else {
            active.push(d.clone());
        }
    }
    active.sort_by_key(sort_key);
    completed.sort_by(|a, b| sort_key(b).cmp(&sort_key(a)));

    let all_uncompleted: Vec<Deadline> = all_items
        .iter()
        .filter(|d| !d.completed)
        .cloned()
        .collect();
    let scale = progress_scale(&all_uncompleted, now, cfg);
    let palette = deadline_palette(&all_uncompleted, theme, now);

    ScrollArea::vertical()
        .id_salt("timeline_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::NONE
                .inner_margin(Margin {
                    left: 20,
                    right: 20,
                    top: 14,
                    bottom: 20,
                })
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;

                    if all_items.is_empty() {
                        if render_empty_card(
                            ui,
                            theme,
                            "No deadlines yet",
                            "Add an assignment, a test, a meeting or anything else with a\ndate. It will appear here and on your calendar.",
                            "Add your first deadline",
                        ) {
                            action = Some(TimelineAction::NewDeadline);
                        }
                    } else if filtering && active.is_empty() && completed.is_empty() {
                        if render_empty_card(
                            ui,
                            theme,
                            "No deadlines match",
                            "Try a different search term or category filter.",
                            "Clear filters",
                        ) {
                            action = Some(TimelineAction::ClearFilters);
                        }
                    } else {
                        let completed_total = all_items.iter().filter(|d| d.completed).count();
                        if active.is_empty() && !filtering {
                            if completed_total > 0 {
                                ui.add_space(6.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new(
                                            "You're all caught up \u{2014} nothing on the horizon.",
                                        )
                                        .color(theme.text_muted)
                                        .size(13.0),
                                    );
                                });
                                ui.add_space(6.0);
                            } else if render_empty_card(
                                ui,
                                theme,
                                "No active deadlines",
                                "Everything here is completed. Add something new to\nkeep the countdown running.",
                                "Add a deadline",
                            ) {
                                action = Some(TimelineAction::NewDeadline);
                            }
                        }

                        let mut buckets: HashMap<&'static str, Vec<Deadline>> = HashMap::new();
                        for name in GROUP_ORDER {
                            buckets.insert(*name, Vec::new());
                        }
                        for d in &active {
                            let g = group_for(d, now);
                            if let Some(list) = buckets.get_mut(g) {
                                list.push(d.clone());
                            }
                        }

                        for &group_name in GROUP_ORDER {
                            let Some(mut group_items) = buckets.remove(group_name) else {
                                continue;
                            };
                            if group_items.is_empty() {
                                continue;
                            }
                            if group_name == "Overdue" {
                                group_items.sort_by(|a, b| sort_key(b).cmp(&sort_key(a)));
                            } else {
                                group_items.sort_by_key(sort_key);
                            }

                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(format!(
                                    "{}  \u{00b7}  {}",
                                    group_name.to_uppercase(),
                                    group_items.len()
                                ))
                                .size(10.5)
                                .strong()
                                .color(theme.text_muted),
                            );

                            for d in &group_items {
                                let bar_col = d
                                    .id
                                    .and_then(|id| palette.get(&id).copied())
                                    .unwrap_or_else(|| deadline_color(d, theme, now));
                                if let Some(act) =
                                    render_deadline_card(ui, d, theme, cfg, now, scale, bar_col)
                                {
                                    action = Some(act);
                                }
                            }
                        }
                    }

                    if !completed.is_empty() {
                        ui.add_space(8.0);
                        let arrow = if *completed_expanded {
                            "\u{25be}"
                        } else {
                            "\u{25b8}"
                        };
                        let label = format!("{}  Completed ({})", arrow, completed.len());
                        let btn = egui::Button::new(
                            RichText::new(label)
                                .size(12.0)
                                .strong()
                                .color(theme.text_muted),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE);
                        let resp = ui.add(btn);
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            *completed_expanded = !*completed_expanded;
                        }

                        if *completed_expanded {
                            for d in &completed {
                                let bar_col = deadline_color(d, theme, now);
                                if let Some(act) =
                                    render_deadline_card(ui, d, theme, cfg, now, scale, bar_col)
                                {
                                    action = Some(act);
                                }
                            }
                        }
                    }
                });
        });

    action
}

fn render_empty_card(
    ui: &mut Ui,
    theme: &Theme,
    title: &str,
    body: &str,
    action_text: &str,
) -> bool {
    let mut clicked = false;
    Frame::NONE
        .fill(theme.surface)
        .stroke(Stroke::new(1.0_f32, theme.border_strong))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(36, 38))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 9.0;
                ui.label(RichText::new(title).size(19.0).strong().color(theme.text));
                ui.label(RichText::new(body).size(13.0).color(theme.text_muted));
                ui.add_space(4.0);
                if primary_button(ui, theme, action_text).clicked() {
                    clicked = true;
                }
            });
        });
    clicked
}

fn render_deadline_card(
    ui: &mut Ui,
    deadline: &Deadline,
    theme: &Theme,
    cfg: &WorkflowConfig,
    now: NaiveDateTime,
    scale: f64,
    bar_color: Color32,
) -> Option<TimelineAction> {
    let mut action: Option<TimelineAction> = None;
    let state = urgency_state(deadline, now, cfg);
    let is_overdue = !deadline.completed && state == "overdue";

    let card_bg = if deadline.completed {
        theme.surface_alt
    } else if is_overdue {
        blend_over(theme.surface, theme.danger, 0.05)
    } else {
        theme.surface
    };

    let card_border = if is_overdue {
        blend_over(theme.surface, theme.danger, 0.45)
    } else {
        theme.border
    };

    Frame::NONE
        .fill(card_bg)
        .stroke(Stroke::new(1.0_f32, card_border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin {
            left: 12,
            right: 12,
            top: 8,
            bottom: 7,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;

            // Row 1: Category chip + Priority dot + Elided Title + Right Status Badge
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;

                let (cat_bg, cat_fg) =
                    category_badge_colors(theme, &deadline.category, card_bg, cfg);
                draw_pill_badge(ui, &deadline.category, cat_bg, cat_fg, 10.5);

                if deadline.priority == "High" {
                    ui.label(RichText::new("\u{25cf}").color(theme.danger).size(11.0))
                        .on_hover_text("High priority");
                } else if deadline.priority == "Low" {
                    ui.label(RichText::new("\u{25cb}").color(theme.text_muted).size(11.0))
                        .on_hover_text("Low priority");
                }

                let (badge_text, badge_bg, badge_fg) = if deadline.completed {
                    (
                        "Completed",
                        blend_over(card_bg, theme.success, 0.14),
                        theme.success,
                    )
                } else {
                    let u_col = urgency_color(theme, state);
                    (
                        status_label(state),
                        blend_over(card_bg, u_col, 0.13),
                        u_col,
                    )
                };

                // Reserve space on the right for the badge so title elides cleanly
                let badge_font = FontId::proportional(10.0);
                let badge_w = ui
                    .painter()
                    .layout_no_wrap(badge_text.to_string(), badge_font, badge_fg)
                    .size()
                    .x
                    + 24.0;
                let title_max_w = (ui.available_width() - badge_w).max(40.0);
                let title_font = FontId::proportional(14.0);
                let elided_title = elide_text(ui, &deadline.title, &title_font, title_max_w);

                let mut title_rt = RichText::new(elided_title)
                    .size(14.0)
                    .strong()
                    .color(theme.text);
                if deadline.completed {
                    title_rt = title_rt.strikethrough();
                }
                ui.add(egui::Label::new(title_rt).extend())
                    .on_hover_text(&deadline.title);

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    draw_pill_badge(ui, badge_text, badge_bg, badge_fg, 10.0);
                });
            });

            // Optional Row 2: Description
            let desc = deadline.touched_description(280);
            if !desc.is_empty() {
                let desc_font = FontId::proportional(11.0);
                let elided_desc = elide_text(ui, &desc, &desc_font, ui.available_width());
                ui.add(
                    egui::Label::new(
                        RichText::new(elided_desc)
                            .size(11.0)
                            .color(theme.text_muted),
                    )
                    .extend(),
                )
                .on_hover_text(deadline.description.trim());
            }

            // Row 3: Thick Remaining-time Bar + Countdown text (hidden when completed)
            if !deadline.completed {
                let (c_left, c_mid, c_right) = bar_gradient(bar_color);
                let fraction = remaining_fraction(deadline, now, scale);
                let (rem_text, rem_color) = if state == "overdue" {
                    let secs = diff_seconds(now, deadline.due_at);
                    (
                        format!("{} ago", friendly_duration(secs, false)),
                        theme.danger,
                    )
                } else {
                    let col = if theme.is_dark {
                        lighter(bar_color, 126)
                    } else {
                        darker(bar_color, 112)
                    };
                    (remaining_compact(deadline, now), col)
                };

                let track = subtle_track_color(theme, state == "overdue");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let rem_w = 102.0;
                    let bar_w = (ui.available_width() - rem_w - 10.0).max(40.0);
                    let bar_resp = draw_gradient_progress_bar(
                        ui, 20.0, bar_w, fraction, track, c_left, c_mid, c_right,
                    );
                    bar_resp.on_hover_text(format!(
                        "{} \u{00b7} due {}",
                        remaining_compact(deadline, now),
                        format_due(deadline)
                    ));

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_sized(
                            vec2(rem_w, 20.0),
                            egui::Label::new(
                                RichText::new(rem_text)
                                    .size(12.0)
                                    .strong()
                                    .color(rem_color),
                            ),
                        );
                    });
                });
            }

            // Row 4: Footer (Due timestamp on left, action buttons on right)
            ui.horizontal(|ui| {
                let due_str = if deadline.completed {
                    format!("Was due {}", format_due(deadline))
                } else {
                    format_due(deadline)
                };
                ui.label(RichText::new(due_str).size(11.0).color(theme.text_muted));

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;

                    if danger_action_button(ui, theme, "Delete")
                        .on_hover_text("Delete this deadline")
                        .clicked()
                    {
                        action = Some(TimelineAction::Delete(deadline.clone()));
                    }

                    if card_action_button(ui, theme, "Edit")
                        .on_hover_text("Edit this deadline")
                        .clicked()
                    {
                        action = Some(TimelineAction::Edit(deadline.clone()));
                    }

                    if let Some(note_id) = deadline.linked_note_id {
                        if card_action_button(ui, theme, "\u{1f4dd}")
                            .on_hover_text("Open the linked note")
                            .clicked()
                        {
                            action = Some(TimelineAction::OpenLinkedNote(note_id));
                        }
                    }

                    if !deadline.completed {
                        if deadline.recurrence != "None" {
                            if card_action_button(
                                ui,
                                theme,
                                &format!("\u{21bb} {}", deadline.recurrence),
                            )
                            .on_hover_text(format!(
                                "Repeats {} \u{2014} click to advance to next cycle",
                                deadline.recurrence.to_lowercase()
                            ))
                            .clicked()
                            {
                                action = Some(TimelineAction::AdvanceCycle(deadline.clone()));
                            }
                        }

                        if !deadline.subtasks.is_empty() {
                            let (done_cnt, total_cnt) = deadline.subtasks_progress();
                            let sub_label = format!("\u{2611} {}/{}", done_cnt, total_cnt);
                            if card_action_button(ui, theme, &sub_label)
                                .on_hover_text(format!(
                                    "Open checklist \u{2014} {} of {} done",
                                    done_cnt, total_cnt
                                ))
                                .clicked()
                            {
                                action = Some(TimelineAction::OpenSubtasks(deadline.clone()));
                            }
                        }
                    }

                    let done_tip = if deadline.completed {
                        "Reopen this deadline"
                    } else {
                        "Mark as done"
                    };
                    if done_toggle_button(ui, theme, deadline.completed)
                        .on_hover_text(done_tip)
                        .clicked()
                    {
                        action = Some(TimelineAction::ToggleDone(deadline.clone()));
                    }

                    let _ = Sense::hover();
                });
            });
        });

    action
}
