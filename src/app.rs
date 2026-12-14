use crate::autostart;
use crate::backup::create_rolling_backup_async;
use crate::calendar_view::{render_calendar, CalendarAction, CalendarState};
use crate::database::Database;
use crate::dialogs::{
    paint_modal_backdrop, EditorDialog, EditorOutcome, SettingsDialog, SettingsOutcome,
    SubtaskDialog,
};
use crate::models::{
    diff_seconds, next_occurrence, now_local, Deadline, WorkflowConfig, APP_NAME,
};
use crate::notes_view::{render_notes, NotesState};
use crate::settings::AppSettings;
use crate::theme::{apply_egui_theme, get_theme, Theme};
use crate::timeline_view::{render_timeline, TimelineAction};
use crate::tray::{
    show_balloon_notification, wake_hidden_window, TrayAction, TrayController, ICON_PNG_BYTES,
};
use crate::widgets::{ghost_button, primary_button, toggle_pill_button};
use chrono::NaiveDate;
use egui::{
    vec2, Align, Align2, Color32, ColorImage, ComboBox, CornerRadius, CursorIcon, Frame, Key,
    Layout, Margin, RichText, Stroke, TextEdit, TextureHandle, TextureOptions, ViewportCommand,
};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

const SETTINGS_DARK_PNG: &[u8] = include_bytes!("../assets/settings_dark_theme.png");
const SETTINGS_LIGHT_PNG: &[u8] = include_bytes!("../assets/settings_light_theme.png");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Timeline = 0,
    Calendar = 1,
    Notes = 2,
}

impl ActiveTab {
    pub fn from_name(name: &str) -> Self {
        match name {
            "Calendar" => Self::Calendar,
            "Notes" => Self::Notes,
            _ => Self::Timeline,
        }
    }
}

pub struct DeadlineManagerApp {
    db: Database,
    settings: AppSettings,
    workflow: WorkflowConfig,
    theme: Theme,
    theme_dirty: bool,
    active_tab: ActiveTab,
    search_query: String,
    focus_search_next: bool,
    category_filter: String,
    completed_expanded: bool,
    deadlines_cache: Vec<Deadline>,
    calendar_state: CalendarState,
    notes_state: Option<NotesState>,
    editor_dialog: Option<EditorDialog>,
    subtask_dialog: Option<SubtaskDialog>,
    settings_dialog: Option<SettingsDialog>,
    confirm_delete_deadline: Option<Deadline>,
    warning_banner: Option<String>,
    last_tick: Instant,
    last_tick_date: NaiveDate,
    force_quit: bool,
    hidden_to_tray: bool,
    tray: Option<TrayController>,
    show_requested_flag: Arc<AtomicBool>,
    app_icon_tex: Option<TextureHandle>,
    settings_dark_tex: Option<TextureHandle>,
    settings_light_tex: Option<TextureHandle>,
}

impl DeadlineManagerApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        db: Database,
        settings: AppSettings,
        show_requested_flag: Arc<AtomicBool>,
    ) -> Self {
        let mut workflow = WorkflowConfig::default();
        let custom_cats = settings.parsed_categories();
        if !custom_cats.is_empty() {
            workflow.apply_custom_categories(custom_cats);
        }
        workflow.set_urgency_thresholds(
            settings.critical_hours,
            settings.soon_days,
            settings.window_days,
        );

        let theme = get_theme(&settings.theme);
        apply_egui_theme(&cc.egui_ctx, &theme);

        // Background startup tasks (rolling backup + startup entry repair)
        create_rolling_backup_async(db.path.clone(), 5);
        autostart::sync();

        auto_advance_recurring(&db);
        let active_tab = ActiveTab::from_name(&settings.default_view);
        let deadlines_cache = db.all_deadlines();
        let notes_state = if active_tab == ActiveTab::Notes {
            Some(NotesState::new(&db))
        } else {
            None
        };

        let tray = TrayController::new(cc.egui_ctx.clone());

        // Background watcher to wake the hidden Win32/eframe window when a second instance
        // connects via SingleInstance while the primary window is hidden in the tray,
        // and to check due/1h/24h notifications every 30s even when UI repaints are paused.
        {
            let ctx_wake = cc.egui_ctx.clone();
            let flag_wake = Arc::clone(&show_requested_flag);
            let _ = std::thread::Builder::new()
                .name("deadline-ipc-wake".to_string())
                .spawn(move || {
                    let mut ticks = 0u32;
                    loop {
                        std::thread::sleep(Duration::from_millis(150));
                        if flag_wake.load(Ordering::SeqCst) {
                            wake_hidden_window();
                            ctx_wake.request_repaint();
                        }
                        ticks += 1;
                        if ticks >= 200 {
                            ticks = 0;
                            if let Ok(bg_db) = Database::open(None) {
                                check_notifications_db(&bg_db, &bg_db.all_deadlines());
                            }
                        }
                    }
                });
        }
        let app_icon_tex = load_png_texture(&cc.egui_ctx, "app_icon_hdr", ICON_PNG_BYTES);
        let settings_dark_tex =
            load_png_texture(&cc.egui_ctx, "settings_dark_hdr", SETTINGS_DARK_PNG);
        let settings_light_tex =
            load_png_texture(&cc.egui_ctx, "settings_light_hdr", SETTINGS_LIGHT_PNG);

        Self {
            db,
            settings,
            workflow,
            theme,
            theme_dirty: false,
            active_tab,
            search_query: String::new(),
            focus_search_next: false,
            category_filter: "All categories".to_string(),
            completed_expanded: false,
            deadlines_cache,
            calendar_state: CalendarState::new(),
            notes_state,
            editor_dialog: None,
            subtask_dialog: None,
            settings_dialog: None,
            confirm_delete_deadline: None,
            warning_banner: None,
            last_tick: Instant::now(),
            last_tick_date: now_local().date(),
            force_quit: false,
            hidden_to_tray: false,
            tray,
            show_requested_flag,
            app_icon_tex,
            settings_dark_tex,
            settings_light_tex,
        }
    }

    fn refresh_all(&mut self) {
        self.deadlines_cache = self.db.all_deadlines();
        if let Some(ref mut notes) = self.notes_state {
            notes.reload(&self.db, &self.search_query, None);
        }
    }

    fn ensure_notes(&mut self) -> &mut NotesState {
        if self.notes_state.is_none() {
            self.notes_state = Some(NotesState::new(&self.db));
        }
        self.notes_state.as_mut().unwrap()
    }

    fn set_tab(&mut self, tab: ActiveTab) {
        if tab == ActiveTab::Notes && self.notes_state.is_none() {
            self.notes_state = Some(NotesState::new(&self.db));
        }
        self.active_tab = tab;
    }

    fn open_new_deadline(&mut self, default_date: Option<NaiveDate>) {
        let date = default_date.or_else(|| {
            if self.active_tab == ActiveTab::Calendar {
                Some(self.calendar_state.selected)
            } else {
                None
            }
        });
        let notes = self.db.all_notes();
        self.editor_dialog = Some(EditorDialog::new(None, date, notes, &self.workflow));
    }

    fn open_edit_deadline(&mut self, deadline: Deadline) {
        let notes = self.db.all_notes();
        self.editor_dialog = Some(EditorDialog::new(Some(deadline), None, notes, &self.workflow));
    }

    fn toggle_deadline_completed(&mut self, deadline: Deadline) {
        let Some(id) = deadline.id else {
            return;
        };
        let completing = !deadline.completed;
        let _ = self.db.set_completed(id, completing);
        if completing && deadline.recurrence != "None" {
            if let Some(next_due) = next_occurrence(deadline.due_at, &deadline.recurrence) {
                let mut next_item = Deadline::new(deadline.title, next_due);
                next_item.description = deadline.description;
                next_item.category = deadline.category;
                next_item.priority = deadline.priority;
                next_item.all_day = deadline.all_day;
                next_item.recurrence = deadline.recurrence;
                let _ = self.db.add(next_item);
            }
        }
        self.refresh_all();
    }

    fn open_linked_note(&mut self, note_id: i64) {
        if !self.search_query.is_empty() {
            self.search_query.clear();
        }
        self.set_tab(ActiveTab::Notes);
        let db_ref = &self.db;
        if let Some(ref mut notes) = self.notes_state {
            notes.show_note(db_ref, note_id);
        }
    }

    fn has_modal_open(&self) -> bool {
        self.editor_dialog.is_some()
            || self.subtask_dialog.is_some()
            || self.settings_dialog.is_some()
            || self.confirm_delete_deadline.is_some()
            || self.warning_banner.is_some()
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.has_modal_open() {
            return;
        }
        let mut open_new = false;
        let mut focus_search = false;
        let mut open_settings = false;
        let mut switch_tab: Option<ActiveTab> = None;
        let mut do_refresh = false;
        let mut clear_search = false;

        ctx.input(|i| {
            if i.modifiers.ctrl && i.key_pressed(Key::N) {
                open_new = true;
            }
            if i.modifiers.ctrl && i.key_pressed(Key::F) {
                focus_search = true;
            }
            if i.modifiers.ctrl && i.key_pressed(Key::Comma) {
                open_settings = true;
            }
            if i.modifiers.ctrl && i.key_pressed(Key::Num1) {
                switch_tab = Some(ActiveTab::Timeline);
            }
            if i.modifiers.ctrl && i.key_pressed(Key::Num2) {
                switch_tab = Some(ActiveTab::Calendar);
            }
            if i.modifiers.ctrl && i.key_pressed(Key::Num3) {
                switch_tab = Some(ActiveTab::Notes);
            }
            if i.modifiers.ctrl && i.key_pressed(Key::R) {
                do_refresh = true;
            }
            if i.key_pressed(Key::Escape) && !self.search_query.is_empty() {
                clear_search = true;
            }
        });

        if open_new {
            self.open_new_deadline(None);
        }
        if focus_search {
            self.focus_search_next = true;
        }
        if open_settings {
            self.settings_dialog = Some(SettingsDialog::new(
                self.theme.name,
                &self.settings.default_view,
                &self.workflow,
            ));
        }
        if let Some(t) = switch_tab {
            self.set_tab(t);
        }
        if do_refresh {
            self.refresh_all();
        }
        if clear_search {
            self.search_query.clear();
        }
    }

    fn tick_periodic(&mut self) {
        let now = now_local();
        auto_advance_recurring(&self.db);
        self.deadlines_cache = self.db.all_deadlines();
        let today = now.date();
        if today != self.last_tick_date {
            self.last_tick_date = today;
        }
        self.check_notifications();
    }

    fn check_notifications(&self) {
        if self.tray.is_none() {
            return;
        }
        check_notifications_db(&self.db, &self.deadlines_cache);
    }

    fn show_from_tray(&mut self, ctx: &egui::Context) {
        self.hidden_to_tray = false;
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
    }

    fn save_window_geometry(&mut self, ctx: &egui::Context) {
        ctx.input(|i| {
            if let Some(inner) = i.viewport().inner_rect {
                if inner.width() >= 640.0 && inner.height() >= 480.0 {
                    self.settings.window_width = inner.width();
                    self.settings.window_height = inner.height();
                }
            }
            if let Some(outer) = i.viewport().outer_rect {
                self.settings.window_x = Some(outer.min.x);
                self.settings.window_y = Some(outer.min.y);
            }
        });
        self.settings.save();
    }

    fn handle_tray_and_ipc(&mut self, ctx: &egui::Context) {
        // Single-instance wakeup
        if self.show_requested_flag.swap(false, Ordering::SeqCst) {
            self.show_from_tray(ctx);
        }

        // System tray menu / click events
        let actions = self
            .tray
            .as_ref()
            .map(|t| t.poll())
            .unwrap_or_default();
        for act in actions {
            match act {
                TrayAction::ShowWindow => self.show_from_tray(ctx),
                TrayAction::ToggleVisibility => {
                    if self.hidden_to_tray {
                        self.show_from_tray(ctx);
                    } else {
                        self.hidden_to_tray = true;
                        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                    }
                }
                TrayAction::NewDeadline => {
                    self.show_from_tray(ctx);
                    self.open_new_deadline(None);
                }
                TrayAction::Quit => {
                    if let Some(ref mut notes) = self.notes_state {
                        notes.flush(&self.db);
                    }
                    self.save_window_geometry(ctx);
                    self.force_quit = true;
                    self.tray = None;
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }

        // Intercept window X button -> hide to tray
        let close_requested = ctx.input(|i| i.viewport().close_requested());
        if close_requested {
            if let Some(ref mut notes) = self.notes_state {
                notes.flush(&self.db);
            }
            self.save_window_geometry(ctx);
            if !self.force_quit && self.tray.is_some() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.hidden_to_tray = true;
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                if !self.settings.tray_hint_shown {
                    show_balloon_notification(
                        "Deadline Manager is still running",
                        "It stays in the notification area so reminders keep working. Right-click the tray icon and choose Quit to exit completely.",
                    );
                    self.settings.tray_hint_shown = true;
                    self.settings.save();
                }
            }
        }
    }

    fn render_header(&mut self, ui: &mut egui::Ui) {
        Frame::NONE
            .fill(self.theme.surface)
            .inner_margin(Margin {
                left: 20,
                right: 16,
                top: 12,
                bottom: 12,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;

                    if let Some(ref tex) = self.app_icon_tex {
                        ui.add(
                            egui::Image::new(tex)
                                .fit_to_exact_size(vec2(28.0, 28.0))
                                .corner_radius(CornerRadius::same(6)),
                        );
                    }

                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(
                            RichText::new(APP_NAME)
                                .size(17.0)
                                .strong()
                                .color(self.theme.text),
                        );
                        ui.label(
                            RichText::new("Keep every deadline in sight")
                                .size(11.0)
                                .color(self.theme.text_muted),
                        );
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        ui.spacing_mut().interact_size.y = 32.0;

                        // Settings gear button
                        let gear_tex = if self.theme.is_dark {
                            self.settings_dark_tex.as_ref()
                        } else {
                            self.settings_light_tex.as_ref()
                        };
                        let gear_resp = if let Some(tex) = gear_tex {
                            ui.add(
                                egui::Button::image(
                                    egui::Image::new(tex).fit_to_exact_size(vec2(18.0, 18.0)),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(8))
                                .min_size(vec2(34.0, 34.0)),
                            )
                        } else {
                            ui.add(
                                egui::Button::new(RichText::new("\u{2699}").size(17.0))
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE),
                            )
                        };
                        if gear_resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if gear_resp.on_hover_text("Settings (Ctrl+,)").clicked() {
                            self.settings_dialog = Some(SettingsDialog::new(
                                self.theme.name,
                                &self.settings.default_view,
                                &self.workflow,
                            ));
                        }

                        // + New deadline button
                        if primary_button(ui, &self.theme, "+  New deadline")
                            .on_hover_text("Create a deadline (Ctrl+N)")
                            .clicked()
                        {
                            self.open_new_deadline(None);
                        }

                        // Category filter combo
                        let cats = &self.workflow.categories;
                        ComboBox::from_id_salt("header_category_filter")
                            .width(150.0)
                            .selected_text(&self.category_filter)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.category_filter,
                                    "All categories".to_string(),
                                    "All categories",
                                );
                                for (name, _) in cats {
                                    ui.selectable_value(
                                        &mut self.category_filter,
                                        name.clone(),
                                        name,
                                    );
                                }
                            });

                        // Search input
                        Frame::NONE
                            .fill(self.theme.surface_alt)
                            .stroke(Stroke::new(1.0_f32, self.theme.border))
                            .corner_radius(CornerRadius::same(9))
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.set_width(228.0);
                                ui.horizontal(|ui| {
                                    let has_text = !self.search_query.is_empty();
                                    let edit_w = if has_text { 196.0 } else { 216.0 };
                                    let search_resp = ui.add(
                                        TextEdit::singleline(&mut self.search_query)
                                            .hint_text("Search deadlines")
                                            .frame(false)
                                            .desired_width(edit_w),
                                    );
                                    if self.focus_search_next {
                                        search_resp.request_focus();
                                        self.focus_search_next = false;
                                    }
                                    if has_text {
                                        let clear_resp = ui.add(
                                            egui::Label::new(
                                                RichText::new("\u{2715}")
                                                    .size(11.0)
                                                    .color(self.theme.text_muted),
                                            )
                                            .sense(egui::Sense::click()),
                                        );
                                        if clear_resp.hovered() {
                                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                        }
                                        if clear_resp.clicked() {
                                            self.search_query.clear();
                                        }
                                    }
                                });
                            });
                    });
                });
            });

        // Bottom 1px border of header
        let rect = ui.min_rect();
        let y = ui.cursor().top();
        ui.painter().line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            Stroke::new(1.0_f32, self.theme.border),
        );
    }

    fn render_topbar(&mut self, ui: &mut egui::Ui) {
        Frame::NONE
            .fill(self.theme.bg)
            .inner_margin(Margin {
                left: 20,
                right: 20,
                top: 13,
                bottom: 0,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    // Segmented control: Timeline | Calendar | Notes
                    Frame::NONE
                        .fill(self.theme.surface_alt)
                        .stroke(Stroke::new(1.0_f32, self.theme.border))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(3))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            for (tab, label, tip) in [
                                (
                                    ActiveTab::Timeline,
                                    "Timeline",
                                    "Deadline bars, nearest first (Ctrl+1)",
                                ),
                                (ActiveTab::Calendar, "Calendar", "Month calendar (Ctrl+2)"),
                                (
                                    ActiveTab::Notes,
                                    "Notes",
                                    "Notepad: create and switch notes (Ctrl+3)",
                                ),
                            ] {
                                let selected = self.active_tab == tab;
                                let fill = if selected {
                                    self.theme.surface
                                } else {
                                    Color32::TRANSPARENT
                                };
                                let fg = if selected {
                                    self.theme.text
                                } else {
                                    self.theme.text_muted
                                };
                                let btn = egui::Button::new(
                                    RichText::new(label).size(13.0).strong().color(fg),
                                )
                                .fill(fill)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(7))
                                .min_size(vec2(88.0, 28.0));
                                let resp = ui.add(btn);
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                if resp.on_hover_text(tip).clicked() {
                                    self.set_tab(tab);
                                }
                            }
                        });

                    // Right side: Status summary
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.render_status_summary(ui);
                    });
                });
            });
    }

    fn render_status_summary(&self, ui: &mut egui::Ui) {
        if self.deadlines_cache.is_empty() {
            ui.label(
                RichText::new("No deadlines yet")
                    .size(12.0)
                    .color(self.theme.text_muted),
            );
            return;
        }
        let now = now_local();
        let active = self
            .deadlines_cache
            .iter()
            .filter(|d| !d.completed)
            .count();
        let overdue = self
            .deadlines_cache
            .iter()
            .filter(|d| !d.completed && d.due_at < now)
            .count();
        let done = self.deadlines_cache.iter().filter(|d| d.completed).count();

        // Note: parent layout is right_to_left, so push in reverse visual order
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if done > 0 {
                ui.label(
                    RichText::new(format!("{} completed", done))
                        .size(12.0)
                        .color(self.theme.text_muted),
                );
                ui.label(
                    RichText::new("\u{00b7}")
                        .size(12.0)
                        .color(self.theme.text_muted),
                );
            }
            if overdue > 0 {
                ui.label(
                    RichText::new(format!("{} overdue", overdue))
                        .size(12.0)
                        .color(self.theme.danger),
                );
                ui.label(
                    RichText::new("\u{00b7}")
                        .size(12.0)
                        .color(self.theme.text_muted),
                );
            }
            ui.label(
                RichText::new(format!("{} active", active))
                    .size(12.0)
                    .color(self.theme.text_muted),
            );
        });
    }

    fn render_modals(&mut self, ctx: &egui::Context) {
        // 1. Add / Edit Deadline Modal
        if let Some(mut dlg) = self.editor_dialog.take() {
            match dlg.show(ctx, &self.theme) {
                EditorOutcome::Open => {
                    self.editor_dialog = Some(dlg);
                }
                EditorOutcome::Cancelled => {}
                EditorOutcome::Saved(result) => {
                    if result.id.is_some() {
                        let _ = self.db.update(&result);
                    } else {
                        let _ = self.db.add(result);
                    }
                    self.refresh_all();
                }
            }
        }

        // 2. Quick Subtasks Checklist Modal
        if let Some(mut dlg) = self.subtask_dialog.take() {
            if let Some(updated) = dlg.show(ctx, &self.theme) {
                if updated != dlg.deadline.subtasks {
                    let mut d = dlg.deadline;
                    d.subtasks = updated;
                    if d.id.is_some() {
                        let _ = self.db.update(&d);
                    }
                    self.refresh_all();
                }
            } else {
                self.subtask_dialog = Some(dlg);
            }
        }

        // 3. Settings Modal
        if let Some(mut dlg) = self.settings_dialog.take() {
            match dlg.show(ctx, &self.db.path, &self.theme) {
                SettingsOutcome::Open => {
                    self.settings_dialog = Some(dlg);
                }
                SettingsOutcome::Cancelled => {}
                SettingsOutcome::Saved(values) => {
                    if values.autostart != autostart::is_enabled()
                        && !autostart::set_enabled(values.autostart)
                    {
                        self.warning_banner = Some(
                            "Windows did not accept the startup change. You can still launch the app manually.".to_string(),
                        );
                    }

                    for (old_name, new_name) in &values.renamed_categories {
                        let _ = self.db.rename_category(old_name, new_name);
                        if self.category_filter == *old_name {
                            self.category_filter = new_name.clone();
                        }
                    }

                    self.settings.default_view = values.default_view;
                    let new_theme = get_theme(&values.theme);
                    if new_theme.name != self.theme.name {
                        self.theme = new_theme;
                        self.settings.theme = new_theme.name.to_string();
                        self.theme_dirty = true;
                    }

                    if !values.categories.is_empty() {
                        self.workflow.apply_custom_categories(values.categories);
                        self.settings.categories_raw = self
                            .workflow
                            .categories
                            .iter()
                            .map(|(k, v)| format!("{}: {}", k, v))
                            .collect::<Vec<_>>()
                            .join("\n");
                        if self.category_filter != "All categories"
                            && !self
                                .workflow
                                .categories
                                .iter()
                                .any(|(n, _)| n == &self.category_filter)
                        {
                            self.category_filter = "All categories".to_string();
                        }
                    }

                    self.workflow.set_urgency_thresholds(
                        values.critical_hours,
                        values.soon_days,
                        values.window_days,
                    );
                    self.settings.critical_hours = values.critical_hours;
                    self.settings.soon_days = values.soon_days;
                    self.settings.window_days = values.window_days;
                    self.settings.save();
                    self.refresh_all();
                }
            }
        }

        // 4. Delete deadline confirmation dialog
        if let Some(target) = self.confirm_delete_deadline.clone() {
            paint_modal_backdrop(ctx, "del_deadline_scrim");
            let mut close = ctx.input(|i| i.key_pressed(Key::Escape));
            let mut confirm = false;
            egui::Window::new("Delete deadline")
                .id(egui::Id::new("delete_deadline_modal"))
                .order(egui::Order::Foreground)
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .fixed_size(vec2(380.0, 160.0))
                .frame(
                    Frame::NONE
                        .fill(self.theme.surface)
                        .stroke(Stroke::new(1.0_f32, self.theme.border_strong))
                        .corner_radius(CornerRadius::same(14))
                        .inner_margin(Margin::symmetric(24, 18)),
                )
                .show(ctx, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.label(
                        RichText::new(format!("Delete \u{201c}{}\u{201d}?", target.title))
                            .size(16.0)
                            .strong()
                            .color(self.theme.text),
                    );
                    ui.label(
                        RichText::new("This action can't be undone.")
                            .size(12.5)
                            .color(self.theme.text_muted),
                    );
                    ui.add_space(12.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let del_btn = egui::Button::new(
                            RichText::new("Delete")
                                .color(Color32::WHITE)
                                .size(13.0)
                                .strong(),
                        )
                        .fill(self.theme.danger)
                        .corner_radius(CornerRadius::same(8))
                        .min_size(vec2(76.0, 32.0));
                        let resp = ui.add(del_btn);
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            confirm = true;
                            close = true;
                        }
                        if ghost_button(ui, &self.theme, "Cancel").clicked() {
                            close = true;
                        }
                    });
                });

            if confirm {
                if let Some(id) = target.id {
                    let _ = self.db.delete(id);
                    self.refresh_all();
                }
            }
            if close {
                self.confirm_delete_deadline = None;
            }
        }

        // 5. Warning popup (e.g. startup registry denial)
        if let Some(msg) = self.warning_banner.clone() {
            paint_modal_backdrop(ctx, "warn_scrim");
            let mut close = ctx.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::Enter));
            egui::Window::new("Startup setting")
                .id(egui::Id::new("warning_modal"))
                .order(egui::Order::Foreground)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .fixed_size(vec2(380.0, 150.0))
                .show(ctx, |ui| {
                    ui.label(RichText::new(msg).size(13.0).color(self.theme.text));
                    ui.add_space(14.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary_button(ui, &self.theme, "OK").clicked() {
                            close = true;
                        }
                    });
                });
            if close {
                self.warning_banner = None;
            }
        }
    }
}

impl eframe::App for DeadlineManagerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.hidden_to_tray {
            ctx.request_repaint_after(Duration::from_secs(15));
        }

        if self.theme_dirty {
            apply_egui_theme(ctx, &self.theme);
            self.theme_dirty = false;
        }

        self.handle_tray_and_ipc(ctx);

        if self.last_tick.elapsed() >= Duration::from_secs(30) {
            self.last_tick = Instant::now();
            self.tick_periodic();
        }

        self.handle_shortcuts(ctx);

        egui::TopBottomPanel::top("main_header_panel")
            .frame(Frame::NONE.fill(self.theme.bg))
            .show_separator_line(false)
            .show(ctx, |ui| {
                self.render_header(ui);
                self.render_topbar(ui);
            });

        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(self.theme.bg))
            .show(ctx, |ui| match self.active_tab {
                ActiveTab::Timeline => {
                    if let Some(act) = render_timeline(
                        ui,
                        &self.deadlines_cache,
                        &self.search_query,
                        &self.category_filter,
                        &mut self.completed_expanded,
                        &self.theme,
                        &self.workflow,
                    ) {
                        match act {
                            TimelineAction::NewDeadline => self.open_new_deadline(None),
                            TimelineAction::ClearFilters => {
                                self.search_query.clear();
                                self.category_filter = "All categories".to_string();
                            }
                            TimelineAction::Edit(d) => self.open_edit_deadline(d),
                            TimelineAction::Delete(d) => self.confirm_delete_deadline = Some(d),
                            TimelineAction::ToggleDone(d) => self.toggle_deadline_completed(d),
                            TimelineAction::OpenLinkedNote(nid) => self.open_linked_note(nid),
                            TimelineAction::OpenSubtasks(d) => {
                                self.subtask_dialog = Some(SubtaskDialog::new(d));
                            }
                        }
                    }
                }
                ActiveTab::Calendar => {
                    if let Some(act) = render_calendar(
                        ui,
                        &mut self.calendar_state,
                        &self.deadlines_cache,
                        &self.search_query,
                        &self.category_filter,
                        &self.theme,
                        &self.workflow,
                    ) {
                        match act {
                            CalendarAction::AddOnDate(day) => self.open_new_deadline(Some(day)),
                            CalendarAction::Edit(d) => self.open_edit_deadline(d),
                            CalendarAction::Delete(d) => self.confirm_delete_deadline = Some(d),
                            CalendarAction::ToggleDone(d) => self.toggle_deadline_completed(d),
                        }
                    }
                }
                ActiveTab::Notes => {
                    let theme_copy = self.theme;
                    let query_copy = self.search_query.clone();
                    let deadlines_copy = self.deadlines_cache.clone();
                    let _ = self.ensure_notes();
                    if let Some(ref mut notes_state) = self.notes_state {
                        render_notes(
                            ui,
                            notes_state,
                            &self.db,
                            &deadlines_copy,
                            &query_copy,
                            &theme_copy,
                        );
                    }
                }
            });

        self.render_modals(ctx);
    }
}

fn auto_advance_recurring(db: &Database) {
    let now = now_local();
    for d in db.all_deadlines() {
        if d.completed || d.recurrence == "None" || d.due_at > now {
            continue;
        }
        let Some(id) = d.id else {
            continue;
        };
        let mut next_due = d.due_at;
        let mut steps = 0;
        while next_due <= now && steps < 500 {
            if let Some(n) = next_occurrence(next_due, &d.recurrence) {
                next_due = n;
                steps += 1;
            } else {
                break;
            }
        }
        if next_due > d.due_at {
            let _ = db.advance_deadline(id, next_due);
        }
    }
}

fn check_notifications_db(db: &Database, items: &[Deadline]) {
    let now = now_local();
    for d in items {
        if d.completed {
            continue;
        }
        let Some(id) = d.id else {
            continue;
        };
        let secs = diff_seconds(d.due_at, now);
        let kind = if secs <= 0.0 {
            Some("due")
        } else if secs <= 3600.0 {
            Some("1h")
        } else if secs <= 24.0 * 3600.0 {
            Some("24h")
        } else {
            None
        };

        if let Some(k) = kind {
            if !db.has_notified(id, k) {
                db.mark_notified(id, k);
                let msg = match k {
                    "due" => "Due now!",
                    "1h" => "Due in < 1 hour",
                    _ => "Due in < 24 hours",
                };
                show_balloon_notification(&d.title, msg);
            }
        }
    }
}

fn load_png_texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_image = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture(name, color_image, TextureOptions::LINEAR))
}
