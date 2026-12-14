use crate::database::Database;
use crate::models::{now_local, Deadline, Note};
use crate::theme::{blend_over, Theme};
use crate::widgets::{
    card_action_button, danger_action_button, elide_text, make_splitter, primary_button,
    toggle_pill_button,
};
use egui::{
    vec2, Align, Align2, CornerRadius, CursorIcon, FontId, Frame, Layout, Margin, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui,
};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use std::time::{Duration, Instant};

pub struct NotesState {
    pub current_note: Option<Note>,
    pub title_buf: String,
    pub body_buf: String,
    pub dirty: bool,
    pub last_edit: Option<Instant>,
    pub preview_mode: bool,
    pub confirm_delete: Option<Note>,
    pub focus_title_next: bool,
    pub focus_body_next: bool,
    md_cache: CommonMarkCache,
}

impl NotesState {
    pub fn new(db: &Database) -> Self {
        let mut s = Self {
            current_note: None,
            title_buf: String::new(),
            body_buf: String::new(),
            dirty: false,
            last_edit: None,
            preview_mode: false,
            confirm_delete: None,
            focus_title_next: false,
            focus_body_next: false,
            md_cache: CommonMarkCache::default(),
        };
        s.reload(db, "", None);
        s
    }

    pub fn flush(&mut self, db: &Database) {
        if !self.dirty {
            return;
        }
        if let Some(ref mut note) = self.current_note {
            note.title = self.title_buf.clone();
            note.body = self.body_buf.clone();
            note.updated_at = now_local();
            let _ = db.update_note(note);
        }
        self.dirty = false;
        self.last_edit = None;
    }

    pub fn tick_autosave(&mut self, db: &Database) {
        if self.dirty {
            if let Some(last) = self.last_edit {
                if last.elapsed() >= Duration::from_millis(500) {
                    self.flush(db);
                }
            }
        }
    }

    pub fn reload(&mut self, db: &Database, search_query: &str, select_id: Option<i64>) {
        self.flush(db);
        let q = search_query.trim().to_lowercase();
        let notes: Vec<Note> = db
            .all_notes()
            .into_iter()
            .filter(|n| {
                if q.is_empty() {
                    true
                } else {
                    n.title.to_lowercase().contains(&q) || n.body.to_lowercase().contains(&q)
                }
            })
            .collect();

        let target_id = select_id.or_else(|| self.current_note.as_ref().and_then(|n| n.id));
        let chosen = target_id
            .and_then(|id| notes.iter().find(|n| n.id == Some(id)).cloned())
            .or_else(|| notes.first().cloned());

        match chosen {
            Some(note) => self.load_note(note),
            None => self.clear_editor(),
        }
    }

    pub fn show_note(&mut self, db: &Database, note_id: i64) -> bool {
        self.flush(db);
        let notes = db.all_notes();
        if let Some(found) = notes.into_iter().find(|n| n.id == Some(note_id)) {
            self.load_note(found);
            self.focus_body_next = true;
            true
        } else {
            false
        }
    }

    fn load_note(&mut self, note: Note) {
        self.title_buf = note.title.clone();
        self.body_buf = note.body.clone();
        self.current_note = Some(note);
        self.dirty = false;
        self.last_edit = None;
    }

    fn clear_editor(&mut self) {
        self.current_note = None;
        self.title_buf.clear();
        self.body_buf.clear();
        self.dirty = false;
        self.last_edit = None;
    }

    pub fn new_note(&mut self, db: &Database) {
        self.flush(db);
        let created = match db.add_note(Note::new_empty()) {
            Ok(n) => n,
            Err(_) => return,
        };
        let mut all = db.all_notes();
        promote_to_group_top(&mut all, created.id);
        let _ = db.reorder_notes(&all);
        self.reload(db, "", created.id);
        self.focus_title_next = true;
    }

    fn toggle_pin(&mut self, db: &Database) {
        let Some(ref mut current) = self.current_note else {
            return;
        };
        if current.id.is_none() {
            return;
        }
        self.flush(db);
        if let Some(ref mut note) = self.current_note {
            note.pinned = !note.pinned;
            let note_id = note.id;
            let _ = db.update_note(note);
            let mut all = db.all_notes();
            promote_to_group_top(&mut all, note_id);
            let _ = db.reorder_notes(&all);
            self.reload(db, "", note_id);
        }
    }

    fn move_current(&mut self, db: &Database, delta: isize) {
        let Some(current_id) = self.current_note.as_ref().and_then(|n| n.id) else {
            return;
        };
        self.flush(db);
        let mut notes = db.all_notes();
        let Some(idx) = notes.iter().position(|n| n.id == Some(current_id)) else {
            return;
        };
        let neighbour = idx as isize + delta;
        if neighbour < 0 || neighbour >= notes.len() as isize {
            return;
        }
        let n_idx = neighbour as usize;
        if notes[idx].pinned != notes[n_idx].pinned {
            return;
        }
        notes.swap(idx, n_idx);
        let _ = db.reorder_notes(&notes);
        self.reload(db, "", Some(current_id));
    }
}

fn promote_to_group_top(notes: &mut Vec<Note>, note_id: Option<i64>) {
    let Some(id) = note_id else {
        return;
    };
    let Some(idx) = notes.iter().position(|n| n.id == Some(id)) else {
        return;
    };
    let note = notes.remove(idx);
    let target = if note.pinned {
        0
    } else {
        notes.iter().filter(|n| n.pinned).count()
    };
    notes.insert(target, note);
}

fn item_text(title: &str, pinned: bool) -> String {
    let trimmed = title.trim();
    let label = if trimmed.is_empty() {
        "Untitled note"
    } else {
        trimmed
    };
    if pinned {
        format!("\u{2605}  {}", label)
    } else {
        label.to_string()
    }
}

pub fn render_notes(
    ui: &mut Ui,
    state: &mut NotesState,
    db: &Database,
    all_deadlines: &[Deadline],
    search_query: &str,
    theme: &Theme,
) {
    state.tick_autosave(db);

    let q = search_query.trim().to_lowercase();
    let visible_notes: Vec<Note> = db
        .all_notes()
        .into_iter()
        .filter(|n| {
            if q.is_empty() {
                true
            } else {
                let title = if state.current_note.as_ref().and_then(|c| c.id) == n.id {
                    state.title_buf.as_str()
                } else {
                    n.title.as_str()
                };
                let body = if state.current_note.as_ref().and_then(|c| c.id) == n.id {
                    state.body_buf.as_str()
                } else {
                    n.body.as_str()
                };
                title.to_lowercase().contains(&q) || body.to_lowercase().contains(&q)
            }
        })
        .collect();

    // Ensure selection stays synchronized with current filter
    let current_id = state.current_note.as_ref().and_then(|n| n.id);
    if let Some(cid) = current_id {
        if !visible_notes.iter().any(|n| n.id == Some(cid)) {
            if let Some(first) = visible_notes.first().cloned() {
                state.flush(db);
                state.load_note(first);
            } else {
                state.flush(db);
                state.clear_editor();
            }
        }
    } else if let Some(first) = visible_notes.first().cloned() {
        state.load_note(first);
    }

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
                state,
                "notes_splitter",
                0.29,
                195.0,
                340.0,
                |ui, state| {
                    // Left sidebar: Notes list
                    Frame::NONE
                        .fill(theme.surface)
                        .stroke(Stroke::new(1.0_f32, theme.border))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::symmetric(14, 12))
                        .show(ui, |ui| {
                            ui.set_min_size(ui.available_size());
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("Notes")
                                        .size(15.0)
                                        .strong()
                                        .color(theme.text),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if primary_button(ui, theme, "+ New")
                                        .on_hover_text("Create a new note")
                                        .clicked()
                                    {
                                        state.new_note(db);
                                    }
                                });
                            });

                            ui.add_space(6.0);

                            let mut select_note: Option<Note> = None;
                            let mut drag_move: Option<(i64, i64)> = None;
                            let dragged_id = ui
                                .ctx()
                                .data(|d| d.get_temp::<Option<i64>>(egui::Id::new("notes_drag_id")))
                                .flatten();

                            ScrollArea::vertical()
                                .id_salt("notes_list_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 4.0;
                                    let active_id =
                                        state.current_note.as_ref().and_then(|n| n.id);
                                    for note in &visible_notes {
                                        let is_selected = note.id == active_id;
                                        let live_title = if is_selected {
                                            state.title_buf.as_str()
                                        } else {
                                            note.title.as_str()
                                        };
                                        let display = item_text(live_title, note.pinned);
                                        let item_w = ui.available_width();
                                        let (rect, resp) = ui.allocate_exact_size(
                                            vec2(item_w, 34.0),
                                            Sense::click_and_drag(),
                                        );
                                        let hovered = resp.hovered();
                                        if hovered {
                                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                        }
                                        if resp.drag_started() {
                                            if let Some(nid) = note.id {
                                                ui.ctx().data_mut(|d| {
                                                    d.insert_temp(
                                                        egui::Id::new("notes_drag_id"),
                                                        Some(nid),
                                                    )
                                                });
                                            }
                                        }
                                        let is_drop_target = dragged_id.is_some()
                                            && dragged_id != note.id
                                            && hovered;
                                        if is_drop_target && ui.input(|i| i.pointer.any_released()) {
                                            if let (Some(src), Some(dst)) = (dragged_id, note.id) {
                                                drag_move = Some((src, dst));
                                            }
                                        }

                                        let (bg, border_col) = if is_drop_target {
                                            (
                                                blend_over(theme.surface, theme.accent, 0.22),
                                                theme.accent,
                                            )
                                        } else if is_selected {
                                            (
                                                blend_over(theme.surface, theme.accent, 0.13),
                                                theme.accent,
                                            )
                                        } else if hovered {
                                            (theme.surface_hover, theme.border)
                                        } else {
                                            (theme.surface_alt, theme.border)
                                        };
                                        ui.painter().rect(
                                            rect,
                                            CornerRadius::same(8),
                                            bg,
                                            Stroke::new(1.0_f32, border_col),
                                            StrokeKind::Inside,
                                        );
                                        let font = FontId::proportional(13.0);
                                        let elided =
                                            elide_text(ui, &display, &font, rect.width() - 20.0);
                                        ui.painter().text(
                                            egui::pos2(rect.left() + 10.0, rect.center().y),
                                            Align2::LEFT_CENTER,
                                            elided,
                                            font,
                                            theme.text,
                                        );
                                        let tip = format!(
                                            "{}{} (drag to reorder)",
                                            if note.pinned {
                                                "Pinned note  \u{00b7}  "
                                            } else {
                                                ""
                                            },
                                            note.display_title()
                                        );
                                        if resp.on_hover_text(tip).clicked() && !is_selected {
                                            select_note = Some(note.clone());
                                        }
                                    }
                                });

                            if ui.input(|i| i.pointer.any_released()) && dragged_id.is_some() {
                                ui.ctx().data_mut(|d| {
                                    d.insert_temp(egui::Id::new("notes_drag_id"), None::<i64>)
                                });
                            }

                            if let Some((src_id, dst_id)) = drag_move {
                                state.flush(db);
                                let mut all = db.all_notes();
                                if let (Some(s_idx), Some(d_idx)) = (
                                    all.iter().position(|n| n.id == Some(src_id)),
                                    all.iter().position(|n| n.id == Some(dst_id)),
                                ) {
                                    if all[s_idx].pinned == all[d_idx].pinned {
                                        let moved = all.remove(s_idx);
                                        all.insert(d_idx, moved);
                                        let _ = db.reorder_notes(&all);
                                        state.reload(db, search_query, Some(src_id));
                                    }
                                }
                            } else if let Some(chosen) = select_note {
                                state.flush(db);
                                state.load_note(chosen);
                            }
                        });
                },
                |ui, state| {
                    // Right pane: Note editor
                    Frame::NONE
                        .fill(theme.surface)
                        .stroke(Stroke::new(1.0_f32, theme.border))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin {
                            left: 18,
                            right: 18,
                            top: 14,
                            bottom: 12,
                        })
                        .show(ui, |ui| {
                            ui.set_min_size(ui.available_size());
                            let has_note = state.current_note.is_some();

                            // Title edit
                            ui.add_enabled_ui(has_note, |ui| {
                                let title_resp = ui.add(
                                    TextEdit::singleline(&mut state.title_buf)
                                        .hint_text("Note title")
                                        .font(FontId::proportional(18.0))
                                        .frame(false)
                                        .desired_width(f32::INFINITY),
                                );
                                if state.focus_title_next {
                                    title_resp.request_focus();
                                    state.focus_title_next = false;
                                }
                                if title_resp.changed() && has_note {
                                    state.dirty = true;
                                    state.last_edit = Some(Instant::now());
                                }
                                let stroke_col = if title_resp.has_focus() {
                                    theme.accent
                                } else {
                                    theme.border
                                };
                                let stroke_w: f32 = if title_resp.has_focus() { 2.0 } else { 1.0 };
                                let y = title_resp.rect.bottom() + 4.0;
                                ui.painter().line_segment(
                                    [
                                        egui::pos2(title_resp.rect.left(), y),
                                        egui::pos2(title_resp.rect.right(), y),
                                    ],
                                    Stroke::new(stroke_w, stroke_col),
                                );
                            });

                            ui.add_space(6.0);

                            if let Some(note_id) = state.current_note.as_ref().and_then(|n| n.id) {
                                let linked_titles: Vec<&str> = all_deadlines
                                    .iter()
                                    .filter(|d| d.linked_note_id == Some(note_id))
                                    .map(|d| d.title.as_str())
                                    .collect();
                                if !linked_titles.is_empty() {
                                    ui.label(
                                        RichText::new(format!(
                                            "\u{1f517} Linked to: {}",
                                            linked_titles.join(", ")
                                        ))
                                        .size(11.5)
                                        .color(theme.accent),
                                    );
                                    ui.add_space(4.0);
                                }
                            }

                            // Body / Markdown preview
                            let footer_h = 34.0;
                            let body_h = (ui.available_height() - footer_h).max(80.0);
                            ui.allocate_ui_with_layout(
                                vec2(ui.available_width(), body_h),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    ScrollArea::vertical()
                                        .id_salt("note_body_scroll")
                                        .auto_shrink([false, false])
                                        .max_height(body_h)
                                        .show(ui, |ui| {
                                            if state.preview_mode && has_note {
                                                CommonMarkViewer::new().show(
                                                    ui,
                                                    &mut state.md_cache,
                                                    &state.body_buf,
                                                );

                                                // Interactive checklist toggles for `- [ ]` / `- [x]` lines
                                                let mut toggle_line: Option<usize> = None;
                                                let tasks: Vec<(usize, bool, String)> = state
                                                    .body_buf
                                                    .lines()
                                                    .enumerate()
                                                    .filter_map(|(idx, line)| {
                                                        let t = line.trim_start();
                                                        if let Some(rest) = t.strip_prefix("- [ ] ") {
                                                            Some((idx, false, rest.to_string()))
                                                        } else if let Some(rest) = t
                                                            .strip_prefix("- [x] ")
                                                            .or_else(|| t.strip_prefix("- [X] "))
                                                        {
                                                            Some((idx, true, rest.to_string()))
                                                        } else {
                                                            None
                                                        }
                                                    })
                                                    .collect();
                                                if !tasks.is_empty() {
                                                    ui.add_space(10.0);
                                                    ui.separator();
                                                    ui.label(
                                                        RichText::new("Checklist")
                                                            .size(11.5)
                                                            .strong()
                                                            .color(theme.text_muted),
                                                    );
                                                    for (idx, mut checked, label) in tasks {
                                                        if ui.checkbox(&mut checked, label).changed() {
                                                            toggle_line = Some(idx);
                                                        }
                                                    }
                                                }
                                                if let Some(line_idx) = toggle_line {
                                                    let mut lines: Vec<String> = state
                                                        .body_buf
                                                        .lines()
                                                        .map(|l| l.to_string())
                                                        .collect();
                                                    if let Some(line) = lines.get_mut(line_idx) {
                                                        if line.contains("- [ ] ") {
                                                            *line = line.replacen("- [ ] ", "- [x] ", 1);
                                                        } else if line.contains("- [x] ") {
                                                            *line = line.replacen("- [x] ", "- [ ] ", 1);
                                                        } else if line.contains("- [X] ") {
                                                            *line = line.replacen("- [X] ", "- [ ] ", 1);
                                                        }
                                                        state.body_buf = lines.join("\n");
                                                        state.dirty = true;
                                                        state.last_edit = Some(Instant::now());
                                                    }
                                                }
                                            } else {
                                                ui.add_enabled_ui(has_note, |ui| {
                                                    let body_resp = ui.add_sized(
                                                        vec2(
                                                            ui.available_width(),
                                                            body_h - 6.0,
                                                        ),
                                                        TextEdit::multiline(&mut state.body_buf)
                                                            .hint_text("Start typing. Everything here is saved automatically.")
                                                            .font(FontId::proportional(13.5))
                                                            .frame(false)
                                                            .desired_width(f32::INFINITY),
                                                    );
                                                    if state.focus_body_next {
                                                        body_resp.request_focus();
                                                        state.focus_body_next = false;
                                                    }
                                                    if body_resp.changed() && has_note {
                                                        state.dirty = true;
                                                        state.last_edit = Some(Instant::now());
                                                    }
                                                });
                                            }
                                        });
                                },
                            );

                            // Footer row
                            ui.horizontal(|ui| {
                                let status_str = if let Some(ref note) = state.current_note {
                                    let words = state.body_buf.split_whitespace().count();
                                    let stamp = note.updated_at.format("%b %d, %H:%M");
                                    let prefix = if state.dirty { "Editing\u{2026}" } else { "Saved" };
                                    format!(
                                        "{}  \u{00b7}  Updated {}  \u{00b7}  {} words",
                                        prefix, stamp, words
                                    )
                                } else {
                                    "No notes yet".to_string()
                                };
                                ui.label(
                                    RichText::new(status_str)
                                        .size(11.0)
                                        .color(theme.text_muted),
                                );

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    ui.add_enabled_ui(has_note, |ui| {
                                        if danger_action_button(ui, theme, "Delete note").clicked()
                                        {
                                            state.confirm_delete = state.current_note.clone();
                                        }

                                        let is_pinned = state
                                            .current_note
                                            .as_ref()
                                            .map(|n| n.pinned)
                                            .unwrap_or(false);
                                        let pin_lbl = if is_pinned { "Pinned" } else { "Pin" };
                                        let pin_tip = if is_pinned {
                                            "Unpin this note"
                                        } else {
                                            "Pin this note to the top"
                                        };
                                        if toggle_pill_button(
                                            ui,
                                            theme,
                                            pin_lbl,
                                            is_pinned,
                                            theme.accent,
                                        )
                                        .on_hover_text(pin_tip)
                                        .clicked()
                                        {
                                            state.toggle_pin(db);
                                        }

                                        if card_action_button(ui, theme, "\u{2193} Down")
                                            .on_hover_text("Move this note down within its group")
                                            .clicked()
                                        {
                                            state.move_current(db, 1);
                                        }

                                        if card_action_button(ui, theme, "\u{2191} Up")
                                            .on_hover_text("Move this note up within its group")
                                            .clicked()
                                        {
                                            state.move_current(db, -1);
                                        }

                                        if toggle_pill_button(
                                            ui,
                                            theme,
                                            "Preview",
                                            state.preview_mode,
                                            theme.accent,
                                        )
                                        .on_hover_text("Toggle Markdown preview")
                                        .clicked()
                                        {
                                            state.preview_mode = !state.preview_mode;
                                        }
                                    });
                                });
                            });
                        });
                },
            );
        });

    // Delete confirmation modal
    if let Some(note_to_del) = state.confirm_delete.clone() {
        let mut close_modal = false;
        let mut confirm = false;
        egui::Window::new("Delete note")
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .fixed_size(vec2(360.0, 140.0))
            .show(ui.ctx(), |ui| {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!(
                        "Delete \u{201c}{}\u{201d}?",
                        note_to_del.display_title()
                    ))
                    .size(14.5)
                    .strong()
                    .color(theme.text),
                );
                ui.add_space(16.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let del_btn = egui::Button::new(
                        RichText::new("Yes")
                            .color(Color32::WHITE)
                            .size(13.0)
                            .strong(),
                    )
                    .fill(theme.danger)
                    .corner_radius(CornerRadius::same(8));
                    if ui.add(del_btn).clicked() {
                        confirm = true;
                        close_modal = true;
                    }
                    if crate::widgets::ghost_button(ui, theme, "No").clicked() {
                        close_modal = true;
                    }
                });
            });

        if confirm {
            state.dirty = false;
            state.last_edit = None;
            if let Some(id) = note_to_del.id {
                let _ = db.delete_note(id);
                let remaining = db.all_notes();
                let _ = db.reorder_notes(&remaining);
            }
            state.current_note = None;
            state.reload(db, search_query, None);
        }
        if close_modal {
            state.confirm_delete = None;
        }
    }
}

use egui::Color32;
