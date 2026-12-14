use crate::autostart;
use crate::models::{
    now_local, Deadline, Note, Subtask, WorkflowConfig, PRIORITIES, RECURRENCES, VERSION,
};
use crate::theme::{blend_over, hex, Theme};
use crate::widgets::{
    card_action_button, ghost_button, primary_button, section_field_label, toggle_pill_button,
};
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use egui::{
    vec2, Align, Align2, Color32, ComboBox, CornerRadius, CursorIcon, Frame, Key, Layout,
    Margin, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui,
};
use std::collections::HashSet;
use std::path::Path;

// ===========================================================================
// Add / Edit Deadline Modal Dialog
// ===========================================================================

pub struct EditorDialog {
    pub existing: Option<Deadline>,
    pub title: String,
    pub title_error: bool,
    pub category: String,
    pub priority: String,
    pub recurrence: String,
    pub due_date: NaiveDate,
    pub picker_open: bool,
    pub picker_year: i32,
    pub picker_month: u32,
    pub hour_12: u32,
    pub minute: u32,
    pub is_pm: bool,
    pub all_day: bool,
    pub description: String,
    pub subtask_input: String,
    pub subtasks: Vec<Subtask>,
    pub selected_subtasks: HashSet<usize>,
    pub linked_note_id: Option<i64>,
    pub completed: bool,
    pub notes: Vec<Note>,
    pub categories: Vec<(String, String)>,
    pub focus_title_first_frame: bool,
}

pub enum EditorOutcome {
    Open,
    Cancelled,
    Saved(Deadline),
}

impl EditorDialog {
    pub fn new(
        existing: Option<Deadline>,
        default_date: Option<NaiveDate>,
        notes: Vec<Note>,
        cfg: &WorkflowConfig,
    ) -> Self {
        let now = now_local();
        let cats = cfg.categories.clone();
        let first_cat = cats
            .first()
            .map(|(n, _)| n.clone())
            .unwrap_or_else(|| "Assignment".to_string());

        if let Some(ref d) = existing {
            let (hour_12, is_pm) = to_12h(d.due_at.hour());
            let due_date = d.due_at.date();
            return Self {
                existing: existing.clone(),
                title: d.title.clone(),
                title_error: false,
                category: d.category.clone(),
                priority: d.priority.clone(),
                recurrence: d.recurrence.clone(),
                due_date,
                picker_open: false,
                picker_year: due_date.year(),
                picker_month: due_date.month(),
                hour_12,
                minute: d.due_at.minute(),
                is_pm,
                all_day: d.all_day,
                description: d.description.clone(),
                subtask_input: String::new(),
                subtasks: d.subtasks.clone(),
                selected_subtasks: HashSet::new(),
                linked_note_id: d.linked_note_id,
                completed: d.completed,
                notes,
                categories: cats,
                focus_title_first_frame: true,
            };
        }

        let (target_date, all_day) = match default_date {
            None => ((now + Duration::days(1)).date(), false),
            Some(day) => (day, now.hour() >= 17 && day == now.date()),
        };

        Self {
            existing: None,
            title: String::new(),
            title_error: false,
            category: first_cat,
            priority: "Normal".to_string(),
            recurrence: "None".to_string(),
            due_date: target_date,
            picker_open: false,
            picker_year: target_date.year(),
            picker_month: target_date.month(),
            hour_12: 5,
            minute: 0,
            is_pm: true,
            all_day,
            description: String::new(),
            subtask_input: String::new(),
            subtasks: Vec::new(),
            selected_subtasks: HashSet::new(),
            linked_note_id: None,
            completed: false,
            notes,
            categories: cats,
            focus_title_first_frame: true,
        }
    }

    fn candidate_due(&self) -> NaiveDateTime {
        if self.all_day {
            self.due_date
                .and_time(NaiveTime::from_hms_opt(23, 59, 0).unwrap())
        } else {
            let h24 = to_24h(self.hour_12, self.is_pm);
            let t = NaiveTime::from_hms_opt(h24, self.minute.min(59), 0).unwrap();
            self.due_date.and_time(t)
        }
    }

    fn apply_time_preset(&mut self, h24: u32, min: u32) {
        self.all_day = false;
        let (h12, pm) = to_12h(h24);
        self.hour_12 = h12;
        self.minute = min;
        self.is_pm = pm;
    }

    fn add_subtask(&mut self) {
        let trimmed = self.subtask_input.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        self.subtasks.push(Subtask {
            title: trimmed,
            done: false,
        });
        self.subtask_input.clear();
    }

    fn remove_selected_subtasks(&mut self) {
        if self.selected_subtasks.is_empty() {
            return;
        }
        let mut idx = 0usize;
        let sel = self.selected_subtasks.clone();
        self.subtasks.retain(|_| {
            let keep = !sel.contains(&idx);
            idx += 1;
            keep
        });
        self.selected_subtasks.clear();
    }

    fn try_build_result(&mut self) -> Option<Deadline> {
        let trimmed_title = self.title.trim().to_string();
        if trimmed_title.is_empty() {
            self.title_error = true;
            self.focus_title_first_frame = true;
            return None;
        }
        let now = now_local();
        let due_at = self.candidate_due();
        let completed_at = if self.completed {
            self.existing
                .as_ref()
                .filter(|e| e.completed)
                .and_then(|e| e.completed_at)
                .or(Some(now))
        } else {
            None
        };

        Some(Deadline {
            id: self.existing.as_ref().and_then(|e| e.id),
            title: trimmed_title,
            description: self.description.trim().to_string(),
            category: self.category.clone(),
            priority: self.priority.clone(),
            due_at,
            created_at: self
                .existing
                .as_ref()
                .map(|e| e.created_at)
                .unwrap_or(now),
            all_day: self.all_day,
            completed: self.completed,
            completed_at,
            recurrence: self.recurrence.clone(),
            subtasks: self.subtasks.clone(),
            linked_note_id: self.linked_note_id,
        })
    }

    pub fn show(&mut self, ctx: &egui::Context, theme: &Theme) -> EditorOutcome {
        let mut outcome = EditorOutcome::Open;

        // Backdrop scrim
        paint_modal_backdrop(ctx, "editor_scrim");

        let ctrl_enter = ctx.input(|i| i.modifiers.ctrl && i.key_pressed(Key::Enter));
        let esc_pressed = ctx.input(|i| i.key_pressed(Key::Escape));
        if esc_pressed && !self.picker_open {
            return EditorOutcome::Cancelled;
        }

        let win_title = if self.existing.is_some() {
            "Edit deadline"
        } else {
            "New deadline"
        };

        egui::Window::new(win_title)
            .id(egui::Id::new("deadline_editor_modal"))
            .order(egui::Order::Foreground)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .fixed_size(vec2(580.0, 620.0))
            .frame(
                Frame::NONE
                    .fill(theme.surface)
                    .stroke(Stroke::new(1.0_f32, theme.border_strong))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::symmetric(26, 20)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 9.0;

                // Header
                ui.label(
                    RichText::new(win_title)
                        .size(20.0)
                        .strong()
                        .color(theme.text),
                );
                let subtitle = if self.existing.is_some() {
                    "Update the details \u{2014} the timeline will reorder itself."
                } else {
                    "It will show up on the timeline and calendar right away."
                };
                ui.label(RichText::new(subtitle).size(12.0).color(theme.text_muted));
                ui.add_space(2.0);

                // Title
                section_field_label(ui, theme, "TITLE");
                let border_col = if self.title_error {
                    theme.danger
                } else {
                    theme.border
                };
                Frame::NONE
                    .fill(theme.surface)
                    .stroke(Stroke::new(1.0_f32, border_col))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        let resp = ui.add(
                            TextEdit::singleline(&mut self.title)
                                .hint_text("e.g. History essay, Physics test, Team stand-up")
                                .frame(false)
                                .desired_width(f32::INFINITY),
                        );
                        if self.focus_title_first_frame {
                            resp.request_focus();
                            self.focus_title_first_frame = false;
                        }
                        if resp.changed() && self.title_error {
                            self.title_error = false;
                        }
                    });
                if self.title_error {
                    ui.label(
                        RichText::new("Please enter a title.")
                            .size(11.0)
                            .strong()
                            .color(theme.danger),
                    );
                }

                // Category / Priority / Repeat
                let cats = &self.categories;
                let col_w = (ui.available_width() - 28.0) / 3.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    ui.vertical(|ui| {
                        section_field_label(ui, theme, "CATEGORY");
                        ComboBox::from_id_salt("editor_cat_combo")
                            .width(col_w)
                            .selected_text(&self.category)
                            .show_ui(ui, |ui| {
                                for (name, color) in cats {
                                    ui.horizontal(|ui| {
                                        let (r, _) =
                                            ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                                        ui.painter().circle_filled(r.center(), 4.0, hex(color));
                                        ui.selectable_value(
                                            &mut self.category,
                                            name.clone(),
                                            name,
                                        );
                                    });
                                }
                            });
                    });

                    ui.vertical(|ui| {
                        section_field_label(ui, theme, "PRIORITY");
                        ComboBox::from_id_salt("editor_prio_combo")
                            .width(col_w)
                            .selected_text(&self.priority)
                            .show_ui(ui, |ui| {
                                for &p in PRIORITIES {
                                    ui.selectable_value(&mut self.priority, p.to_string(), p);
                                }
                            });
                    });

                    ui.vertical(|ui| {
                        section_field_label(ui, theme, "REPEAT");
                        ComboBox::from_id_salt("editor_recur_combo")
                            .width(col_w)
                            .selected_text(&self.recurrence)
                            .show_ui(ui, |ui| {
                                for &r in RECURRENCES {
                                    ui.selectable_value(&mut self.recurrence, r.to_string(), r);
                                }
                            });
                    });
                });

                // Due date + Time + All day
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;

                    ui.vertical(|ui| {
                        section_field_label(ui, theme, "DUE DATE");
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let date_str = self.due_date.format("%a, %b %-d, %Y").to_string();
                            Frame::NONE
                                .fill(theme.surface)
                                .stroke(Stroke::new(1.0_f32, theme.border))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(10, 6))
                                .show(ui, |ui| {
                                    ui.set_min_width(175.0);
                                    ui.label(RichText::new(date_str).size(13.0).color(theme.text));
                                });

                            let cal_btn = egui::Button::new(RichText::new("\u{1f4c5}").size(14.0))
                                .fill(theme.surface_alt)
                                .stroke(Stroke::new(1.0_f32, theme.border))
                                .corner_radius(CornerRadius::same(8))
                                .min_size(vec2(34.0, 32.0));
                            let cal_resp = ui
                                .add(cal_btn)
                                .on_hover_text("Pick a date from the calendar");
                            if cal_resp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            if cal_resp.clicked() {
                                self.picker_open = !self.picker_open;
                                self.picker_year = self.due_date.year();
                                self.picker_month = self.due_date.month();
                            }
                        });
                    });

                    ui.vertical(|ui| {
                        section_field_label(ui, theme, "TIME");
                        ui.add_enabled_ui(!self.all_day, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                ui.add(
                                    egui::DragValue::new(&mut self.hour_12)
                                        .range(1..=12)
                                        .speed(0.1),
                                );
                                ui.label(":");
                                ui.add(
                                    egui::DragValue::new(&mut self.minute)
                                        .range(0..=59)
                                        .speed(0.2)
                                        .custom_formatter(|n, _| format!("{:02}", n as u32)),
                                );
                                let ampm_txt = if self.is_pm { "PM" } else { "AM" };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(ampm_txt).size(12.0).strong(),
                                        )
                                        .min_size(vec2(38.0, 28.0)),
                                    )
                                    .clicked()
                                {
                                    self.is_pm = !self.is_pm;
                                }
                            });
                        });
                    });

                    ui.vertical(|ui| {
                        ui.add_space(18.0);
                        let lbl = if self.all_day {
                            "\u{2713} All day"
                        } else {
                            "All day"
                        };
                        if toggle_pill_button(ui, theme, lbl, self.all_day, theme.accent)
                            .on_hover_text("Due at the end of the chosen date")
                            .clicked()
                        {
                            self.all_day = !self.all_day;
                        }
                    });
                });

                // Inline Calendar date picker popup when toggled
                if self.picker_open {
                    self.render_inline_calendar_picker(ui, theme);
                }

                // Time presets
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (lbl, h, m) in [("12:00 AM", 0, 0), ("5:00 PM", 17, 0), ("11:59 PM", 23, 59)]
                    {
                        if card_action_button(ui, theme, lbl).clicked() {
                            self.apply_time_preset(h, m);
                        }
                    }
                });

                // Past date warning
                if self.candidate_due() < now_local() {
                    ui.label(
                        RichText::new(
                            "This date is already in the past \u{2014} it will show as overdue.",
                        )
                        .size(11.0)
                        .strong()
                        .color(theme.warning),
                    );
                }

                // Description
                section_field_label(ui, theme, "DESCRIPTION (OPTIONAL)");
                Frame::NONE
                    .fill(theme.surface)
                    .stroke(Stroke::new(1.0_f32, theme.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ScrollArea::vertical()
                            .id_salt("editor_desc_scroll")
                            .max_height(64.0)
                            .show(ui, |ui| {
                                ui.add(
                                    TextEdit::multiline(&mut self.description)
                                        .hint_text(
                                            "Add notes, requirements, or a meeting link\u{2026}",
                                        )
                                        .desired_rows(3)
                                        .frame(false)
                                        .desired_width(f32::INFINITY),
                                );
                            });
                    });

                // Subtasks input + Add / Remove
                ui.horizontal(|ui| {
                    let sub_resp = ui.add(
                        TextEdit::singleline(&mut self.subtask_input)
                            .hint_text("Add a subtask\u{2026}")
                            .desired_width(ui.available_width() - 125.0),
                    );
                    if sub_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        self.add_subtask();
                        sub_resp.request_focus();
                    }
                    if card_action_button(ui, theme, "Add").clicked() {
                        self.add_subtask();
                    }
                    ui.add_enabled_ui(!self.selected_subtasks.is_empty(), |ui| {
                        if card_action_button(ui, theme, "Remove")
                            .on_hover_text("Remove the selected subtask (or press Delete)")
                            .clicked()
                        {
                            self.remove_selected_subtasks();
                        }
                    });
                });

                if !self.selected_subtasks.is_empty()
                    && ui.input(|i| i.key_pressed(Key::Delete))
                {
                    self.remove_selected_subtasks();
                }

                // Subtasks list
                Frame::NONE
                    .fill(theme.surface)
                    .stroke(Stroke::new(1.0_f32, theme.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ScrollArea::vertical()
                            .id_salt("editor_subtasks_scroll")
                            .min_scrolled_height(64.0)
                            .max_height(68.0)
                            .show(ui, |ui| {
                                if self.subtasks.is_empty() {
                                    ui.label(
                                        RichText::new("No subtasks added")
                                            .size(11.5)
                                            .color(theme.text_muted),
                                    );
                                }
                                for (idx, item) in self.subtasks.iter_mut().enumerate() {
                                    let is_sel = self.selected_subtasks.contains(&idx);
                                    let row_bg = if is_sel {
                                        blend_over(theme.surface, theme.accent, 0.14)
                                    } else {
                                        Color32::TRANSPARENT
                                    };
                                    Frame::NONE
                                        .fill(row_bg)
                                        .corner_radius(CornerRadius::same(5))
                                        .inner_margin(Margin::symmetric(4, 2))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.checkbox(&mut item.done, "");
                                                let lbl_resp = ui.add(
                                                    egui::Label::new(
                                                        RichText::new(&item.title)
                                                            .size(12.5)
                                                            .color(theme.text),
                                                    )
                                                    .sense(Sense::click()),
                                                );
                                                if lbl_resp.clicked() {
                                                    if is_sel {
                                                        self.selected_subtasks.remove(&idx);
                                                    } else {
                                                        self.selected_subtasks.insert(idx);
                                                    }
                                                }
                                            });
                                        });
                                }
                            });
                    });

                // Linked note selector
                ui.horizontal(|ui| {
                    section_field_label(ui, theme, "LINKED NOTE");
                    ui.add_space(6.0);
                    let selected_note_label = self
                        .linked_note_id
                        .and_then(|id| self.notes.iter().find(|n| n.id == Some(id)))
                        .map(|n| n.display_title())
                        .unwrap_or_else(|| "None".to_string());

                    ComboBox::from_id_salt("editor_linked_note_combo")
                        .width(ui.available_width())
                        .selected_text(selected_note_label)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.linked_note_id, None, "None");
                            for note in &self.notes {
                                ui.selectable_value(
                                    &mut self.linked_note_id,
                                    note.id,
                                    note.display_title(),
                                );
                            }
                        });
                });

                ui.add_space(4.0);

                // Footer buttons
                ui.horizontal(|ui| {
                    let comp_lbl = if self.completed {
                        "\u{2713} Completed"
                    } else {
                        "Mark completed"
                    };
                    if toggle_pill_button(ui, theme, comp_lbl, self.completed, theme.accent)
                        .clicked()
                    {
                        self.completed = !self.completed;
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let save_lbl = if self.existing.is_some() {
                            "Save changes"
                        } else {
                            "Add deadline"
                        };
                        if primary_button(ui, theme, save_lbl).clicked() || ctrl_enter {
                            if let Some(d) = self.try_build_result() {
                                outcome = EditorOutcome::Saved(d);
                            }
                        }
                        if ghost_button(ui, theme, "Cancel").clicked() {
                            outcome = EditorOutcome::Cancelled;
                        }
                    });
                });
            });

        outcome
    }

    fn render_inline_calendar_picker(&mut self, ui: &mut Ui, theme: &Theme) {
        Frame::NONE
            .fill(theme.surface_alt)
            .stroke(Stroke::new(1.0_f32, theme.border_strong))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if card_action_button(ui, theme, "\u{2039}").clicked() {
                        if self.picker_month == 1 {
                            self.picker_month = 12;
                            self.picker_year -= 1;
                        } else {
                            self.picker_month -= 1;
                        }
                    }
                    let heading =
                        NaiveDate::from_ymd_opt(self.picker_year, self.picker_month, 1)
                            .unwrap_or(self.due_date)
                            .format("%B %Y")
                            .to_string();
                    ui.label(RichText::new(heading).size(13.0).strong().color(theme.text));
                    if card_action_button(ui, theme, "\u{203a}").clicked() {
                        if self.picker_month == 12 {
                            self.picker_month = 1;
                            self.picker_year += 1;
                        } else {
                            self.picker_month += 1;
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if card_action_button(ui, theme, "Close").clicked() {
                            self.picker_open = false;
                        }
                    });
                });

                let first =
                    NaiveDate::from_ymd_opt(self.picker_year, self.picker_month, 1).unwrap();
                let offset = first.weekday().num_days_from_monday() as i64;
                let mut cursor = first - Duration::days(offset);

                egui::Grid::new("inline_date_picker_grid")
                    .spacing(vec2(4.0, 3.0))
                    .show(ui, |ui| {
                        for wd in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] {
                            ui.label(
                                RichText::new(wd)
                                    .size(10.5)
                                    .strong()
                                    .color(theme.text_muted),
                            );
                        }
                        ui.end_row();

                        for _ in 0..6 {
                            for _ in 0..7 {
                                let d = cursor;
                                let in_month = d.month() == self.picker_month;
                                let is_sel = d == self.due_date;
                                let fg = if is_sel {
                                    theme.on_accent
                                } else if in_month {
                                    theme.text
                                } else {
                                    theme.text_muted
                                };
                                let fill = if is_sel {
                                    theme.accent
                                } else {
                                    Color32::TRANSPARENT
                                };
                                let btn = egui::Button::new(
                                    RichText::new(format!("{:2}", d.day())).size(11.5).color(fg),
                                )
                                .fill(fill)
                                .stroke(Stroke::NONE)
                                .min_size(vec2(28.0, 22.0));
                                if ui.add(btn).clicked() {
                                    self.due_date = d;
                                    self.picker_open = false;
                                }
                                cursor += Duration::days(1);
                            }
                            ui.end_row();
                        }
                    });
            });
    }
}

fn to_12h(hour24: u32) -> (u32, bool) {
    let is_pm = hour24 >= 12;
    let h12 = match hour24 % 12 {
        0 => 12,
        v => v,
    };
    (h12, is_pm)
}

fn to_24h(hour12: u32, is_pm: bool) -> u32 {
    let h = hour12.clamp(1, 12) % 12;
    if is_pm {
        h + 12
    } else {
        h
    }
}

// ===========================================================================
// Quick Subtask Checklist Modal Dialog
// ===========================================================================

pub struct SubtaskDialog {
    pub deadline: Deadline,
    pub subtasks: Vec<Subtask>,
}

impl SubtaskDialog {
    pub fn new(deadline: Deadline) -> Self {
        let subtasks = deadline.subtasks.clone();
        Self { deadline, subtasks }
    }

    /// Returns `Some(updated_subtasks)` when closed with Done or Escape.
    pub fn show(&mut self, ctx: &egui::Context, theme: &Theme) -> Option<Vec<Subtask>> {
        paint_modal_backdrop(ctx, "subtask_scrim");
        let mut closed = ctx.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::Enter));

        egui::Window::new("Subtasks")
            .id(egui::Id::new("subtask_checklist_modal"))
            .order(egui::Order::Foreground)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .fixed_size(vec2(440.0, 320.0))
            .frame(
                Frame::NONE
                    .fill(theme.surface)
                    .stroke(Stroke::new(1.0_f32, theme.border_strong))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::symmetric(24, 20)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.label(
                    RichText::new("Subtasks")
                        .size(20.0)
                        .strong()
                        .color(theme.text),
                );
                ui.label(
                    RichText::new(&self.deadline.title)
                        .size(12.5)
                        .color(theme.text_muted),
                );

                let total = self.subtasks.len();
                let done = self.subtasks.iter().filter(|s| s.done).count();
                ui.label(
                    RichText::new(format!("{} of {} complete", done, total))
                        .size(12.0)
                        .color(theme.text_muted),
                );

                Frame::NONE
                    .fill(theme.surface_alt)
                    .stroke(Stroke::new(1.0_f32, theme.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ScrollArea::vertical()
                            .id_salt("subtask_dialog_scroll")
                            .min_scrolled_height(170.0)
                            .max_height(175.0)
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 6.0;
                                for item in &mut self.subtasks {
                                    let label = if item.title.trim().is_empty() {
                                        "Untitled subtask"
                                    } else {
                                        item.title.trim()
                                    };
                                    ui.checkbox(&mut item.done, RichText::new(label).size(13.0));
                                }
                            });
                    });

                ui.add_space(4.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary_button(ui, theme, "Done").clicked() {
                        closed = true;
                    }
                });
            });

        if closed {
            Some(self.subtasks.clone())
        } else {
            None
        }
    }
}

// ===========================================================================
// Settings Modal Dialog
// ===========================================================================

pub struct SettingsValues {
    pub theme: String,
    pub default_view: String,
    pub autostart: bool,
    pub categories: Vec<(String, String)>,
    pub renamed_categories: Vec<(String, String)>,
    pub critical_hours: i64,
    pub soon_days: i64,
    pub window_days: i64,
}

pub enum SettingsOutcome {
    Open,
    Cancelled,
    Saved(SettingsValues),
}

pub struct SettingsDialog {
    pub theme_choice: String,
    pub default_view: String,
    pub startup_enabled: bool,
    pub categories: Vec<(String, String)>,
    pub renamed_categories: Vec<(String, String)>,
    pub selected_cat_idx: Option<usize>,
    pub cat_edit_name: String,
    pub cat_edit_rgb: [u8; 3],
    pub critical_hours: i64,
    pub soon_days: i64,
    pub window_days: i64,
}

impl SettingsDialog {
    pub fn new(current_theme: &str, default_view: &str, cfg: &WorkflowConfig) -> Self {
        let categories = cfg.categories.clone();
        let (selected_cat_idx, cat_edit_name, cat_edit_rgb) =
            if let Some((name, col)) = categories.first() {
                let c = hex(col);
                (Some(0), name.clone(), [c.r(), c.g(), c.b()])
            } else {
                (None, String::new(), [76, 130, 247])
            };
        Self {
            theme_choice: current_theme.to_string(),
            default_view: default_view.to_string(),
            startup_enabled: autostart::is_enabled(),
            categories,
            renamed_categories: Vec::new(),
            selected_cat_idx,
            cat_edit_name,
            cat_edit_rgb,
            critical_hours: cfg.critical_hours,
            soon_days: cfg.soon_days,
            window_days: cfg.window_days,
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, db_path: &Path, theme: &Theme) -> SettingsOutcome {
        paint_modal_backdrop(ctx, "settings_scrim");
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            return SettingsOutcome::Cancelled;
        }

        let mut outcome = SettingsOutcome::Open;

        egui::Window::new("Settings")
            .id(egui::Id::new("settings_modal"))
            .order(egui::Order::Foreground)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .fixed_size(vec2(580.0, 650.0))
            .frame(
                Frame::NONE
                    .fill(theme.bg)
                    .stroke(Stroke::new(1.0_f32, theme.border_strong))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::symmetric(26, 20)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 10.0;

                ui.label(
                    RichText::new("Settings")
                        .size(20.0)
                        .strong()
                        .color(theme.text),
                );
                ui.label(
                    RichText::new("Make Deadline Manager fit the way you work.")
                        .size(12.0)
                        .color(theme.text_muted),
                );

                // Appearance section
                settings_section(ui, theme, "Appearance", |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Theme").size(13.0).color(theme.text));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ComboBox::from_id_salt("settings_theme_combo")
                                .width(150.0)
                                .selected_text(&self.theme_choice)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut self.theme_choice,
                                        "Light".to_string(),
                                        "Light",
                                    );
                                    ui.selectable_value(
                                        &mut self.theme_choice,
                                        "Dark".to_string(),
                                        "Dark",
                                    );
                                });
                        });
                    });
                    ui.label(
                        RichText::new(
                            "Switch between a bright palette and a comfortable dark one.",
                        )
                        .size(12.0)
                        .color(theme.text_muted),
                    );
                });

                // Startup section
                settings_section(ui, theme, "Startup", |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Open Deadline Manager when I sign in")
                                .size(13.0)
                                .color(theme.text),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let lbl = if self.startup_enabled { "On" } else { "Off" };
                            let tip = if self.startup_enabled {
                                "Deadline Manager will open when you sign in."
                            } else {
                                "Deadline Manager will not open automatically."
                            };
                            if toggle_pill_button(
                                ui,
                                theme,
                                lbl,
                                self.startup_enabled,
                                theme.accent,
                            )
                            .on_hover_text(tip)
                            .clicked()
                            {
                                self.startup_enabled = !self.startup_enabled;
                            }
                        });
                    });
                    ui.label(
                        RichText::new(
                            "Adds a per-user Windows startup entry. No administrator rights needed, and you can review it later under Settings \u{2192} Apps \u{2192} Startup or Task Manager \u{2192} Startup apps.",
                        )
                        .size(11.5)
                        .color(theme.text_muted),
                    );
                });

                // General section
                settings_section(ui, theme, "General", |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Dashboard shown at launch")
                                .size(13.0)
                                .color(theme.text),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ComboBox::from_id_salt("settings_view_combo")
                                .width(150.0)
                                .selected_text(&self.default_view)
                                .show_ui(ui, |ui| {
                                    for v in ["Timeline", "Calendar", "Notes"] {
                                        ui.selectable_value(
                                            &mut self.default_view,
                                            v.to_string(),
                                            v,
                                        );
                                    }
                                });
                        });
                    });
                });

                // Data section
                settings_section(ui, theme, "Data", |ui| {
                    ui.label(
                        RichText::new(db_path.display().to_string())
                            .size(11.5)
                            .color(theme.text_muted),
                    );
                    let open_btn = egui::Button::new(
                        RichText::new("Open data folder")
                            .size(12.5)
                            .color(theme.text),
                    )
                    .fill(theme.surface_alt)
                    .stroke(Stroke::new(1.0_f32, theme.border))
                    .corner_radius(CornerRadius::same(8));
                    let resp = ui.add(open_btn);
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        if let Some(parent) = db_path.parent() {
                            let _ = std::fs::create_dir_all(parent);
                            let _ = std::process::Command::new("explorer").arg(parent).spawn();
                        }
                    }
                });

                // Categories & Urgency Windows section
                settings_section(ui, theme, "Categories & Urgency Windows", |ui| {
                    // Selectable category chips/list
                    Frame::NONE
                        .fill(theme.bg)
                        .stroke(Stroke::new(1.0_f32, theme.border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(8, 6))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ScrollArea::vertical()
                                .id_salt("settings_cats_scroll")
                                .min_scrolled_height(78.0)
                                .max_height(82.0)
                                .show(ui, |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                                        for idx in 0..self.categories.len() {
                                            let (name, col_hex) = &self.categories[idx];
                                            let is_sel = self.selected_cat_idx == Some(idx);
                                            let dot_col = hex(col_hex);
                                            let bg = if is_sel {
                                                blend_over(theme.surface, theme.accent, 0.16)
                                            } else {
                                                theme.surface
                                            };
                                            let border_col = if is_sel {
                                                theme.accent
                                            } else {
                                                theme.border
                                            };

                                            let resp = Frame::NONE
                                                .fill(bg)
                                                .stroke(Stroke::new(1.0_f32, border_col))
                                                .corner_radius(CornerRadius::same(7))
                                                .inner_margin(Margin::symmetric(8, 4))
                                                .show(ui, |ui| {
                                                    ui.horizontal(|ui| {
                                                        ui.spacing_mut().item_spacing.x = 6.0;
                                                        let (r, _) = ui.allocate_exact_size(
                                                            vec2(10.0, 10.0),
                                                            Sense::hover(),
                                                        );
                                                        ui.painter().circle_filled(
                                                            r.center(),
                                                            4.5,
                                                            dot_col,
                                                        );
                                                        ui.label(
                                                            RichText::new(name)
                                                                .size(12.0)
                                                                .color(theme.text),
                                                        );
                                                    });
                                                })
                                                .response
                                                .interact(Sense::click());

                                            if resp.hovered() {
                                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                            }
                                            if resp.clicked() {
                                                self.selected_cat_idx = Some(idx);
                                                self.cat_edit_name = name.clone();
                                                self.cat_edit_rgb =
                                                    [dot_col.r(), dot_col.g(), dot_col.b()];
                                            }
                                        }
                                    });
                                });
                        });

                    // Category editor row: Color picker + Name + Add / Update / Remove buttons
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.color_edit_button_srgb(&mut self.cat_edit_rgb)
                            .on_hover_text("Pick category color");

                        ui.add(
                            TextEdit::singleline(&mut self.cat_edit_name)
                                .hint_text("Category name")
                                .desired_width(175.0),
                        );

                        let trimmed = self.cat_edit_name.trim().to_string();
                        let hex_str = format!(
                            "#{:02x}{:02x}{:02x}",
                            self.cat_edit_rgb[0], self.cat_edit_rgb[1], self.cat_edit_rgb[2]
                        );

                        if card_action_button(ui, theme, "Add")
                            .on_hover_text("Add as a new category")
                            .clicked()
                            && !trimmed.is_empty()
                        {
                            if let Some(pos) =
                                self.categories.iter().position(|(n, _)| n == &trimmed)
                            {
                                self.categories[pos].1 = hex_str;
                                self.selected_cat_idx = Some(pos);
                            } else {
                                self.categories.push((trimmed, hex_str));
                                self.selected_cat_idx = Some(self.categories.len() - 1);
                            }
                        }

                        ui.add_enabled_ui(
                            self.selected_cat_idx.is_some()
                                && !self.cat_edit_name.trim().is_empty(),
                            |ui| {
                                if card_action_button(ui, theme, "Update")
                                    .on_hover_text("Update the selected category")
                                    .clicked()
                                {
                                    if let Some(idx) = self.selected_cat_idx {
                                        if idx < self.categories.len() {
                                            let old_name = self.categories[idx].0.clone();
                                            let new_name = self.cat_edit_name.trim().to_string();
                                            if old_name != new_name {
                                                self.renamed_categories.push((old_name, new_name.clone()));
                                            }
                                            self.categories[idx] = (
                                                new_name,
                                                format!(
                                                    "#{:02x}{:02x}{:02x}",
                                                    self.cat_edit_rgb[0],
                                                    self.cat_edit_rgb[1],
                                                    self.cat_edit_rgb[2]
                                                ),
                                            );
                                        }
                                    }
                                }
                            },
                        );

                        ui.add_enabled_ui(
                            self.selected_cat_idx.is_some() && self.categories.len() > 1,
                            |ui| {
                                if card_action_button(ui, theme, "Remove")
                                    .on_hover_text("Remove the selected category")
                                    .clicked()
                                {
                                    if let Some(idx) = self.selected_cat_idx {
                                        if idx < self.categories.len() {
                                            self.categories.remove(idx);
                                            if self.categories.is_empty() {
                                                self.selected_cat_idx = None;
                                                self.cat_edit_name.clear();
                                            } else {
                                                let next = idx.min(self.categories.len() - 1);
                                                self.selected_cat_idx = Some(next);
                                                let (n, c) = &self.categories[next];
                                                let col = hex(c);
                                                self.cat_edit_name = n.clone();
                                                self.cat_edit_rgb = [col.r(), col.g(), col.b()];
                                            }
                                        }
                                    }
                                }
                            },
                        );
                    });

                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.label(RichText::new("Critical <").size(12.5));
                        ui.add(
                            egui::DragValue::new(&mut self.critical_hours)
                                .range(1..=168)
                                .suffix(" h"),
                        );
                        ui.add_space(6.0);
                        ui.label(RichText::new("Soon <").size(12.5));
                        ui.add(
                            egui::DragValue::new(&mut self.soon_days)
                                .range(1..=30)
                                .suffix(" d"),
                        );
                        ui.add_space(6.0);
                        ui.label(RichText::new("Window").size(12.5));
                        ui.add(
                            egui::DragValue::new(&mut self.window_days)
                                .range(1..=60)
                                .suffix(" d"),
                        );
                    });
                });

                // Footer
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "Deadline Manager {} \u{00b7} stored only on this device",
                            VERSION
                        ))
                        .size(11.0)
                        .color(theme.text_muted),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary_button(ui, theme, "Save").clicked() {
                            outcome = SettingsOutcome::Saved(SettingsValues {
                                theme: self.theme_choice.clone(),
                                default_view: self.default_view.clone(),
                                autostart: self.startup_enabled,
                                categories: self.categories.clone(),
                                renamed_categories: self.renamed_categories.clone(),
                                critical_hours: self.critical_hours,
                                soon_days: self.soon_days,
                                window_days: self.window_days,
                            });
                        }
                        if ghost_button(ui, theme, "Cancel").clicked() {
                            outcome = SettingsOutcome::Cancelled;
                        }
                    });
                });
            });

        outcome
    }
}

fn settings_section(ui: &mut Ui, theme: &Theme, title: &str, body: impl FnOnce(&mut Ui)) {
    Frame::NONE
        .fill(theme.surface)
        .stroke(Stroke::new(1.0_f32, theme.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.label(RichText::new(title).size(13.0).strong().color(theme.text));
            body(ui);
        });
}

pub fn paint_modal_backdrop(ctx: &egui::Context, id_salt: &str) {
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new(id_salt))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click_and_drag());
            ui.painter().rect_filled(
                rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(10, 14, 22, 115),
            );
            let _ = StrokeKind::Inside;
        });
}
