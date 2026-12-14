# Deadline Manager (Rust Build)

A native Rust desktop build of **Deadline Manager** with three linked dashboards:

- **Timeline**: hierarchical deadline bars (`Overdue` -> `Today` -> `Tomorrow` -> `This week` -> `Later`), each with a live countdown and a thick remaining-time pill gradient bar on a logarithmic cold-to-hot color spectrum.
- **Startup with Windows**: opt-in option for program startup per user sign-in on timeline, calendar, or notes page configurable in settings. 
- **Calendar**: a 6x7 month grid with color-coded deadline chips, a resizable day detail panel, and quick add/edit/delete/toggle actions.
- **Notes**: a notepad with a searchable note list, an auto-saving editor, Markdown preview, pinning, and group-aware up/down reordering.

Built natively in Rust using `eframe`/`egui` and bundled `rusqlite`. Fully compatible with the existing SQLite database and Windows settings.

## Features

- Shares the exact local SQLite database at `%APPDATA%\DeadlineManager\deadlines.db` (or `DEADLINE_DB_PATH` override) with WAL mode and automatic rolling snapshots in `backups\`.
- Title, optional description, custom categories & colors, priority (`Low`, `Normal`, `High`), recurrence (`None`, `Daily`, `Weekly`, `Biweekly`, `Monthly`), due date, optional 12-hour time presets, subtasks checklist, and linked notes.
- Light and Dark visual themes, default startup dashboard, and urgency window settings persisted under `HKCU\Software\DeadlineManager\DeadlineManager`.
- **Start with Windows** toggle in the top bar and Settings (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`).
- Single-instance enforcement: launching a second copy brings the existing running window to the front and exits immediately.
- System tray integration: closing the window hides to the notification area so due/1h/24h reminders continue running; choose **Quit** from the tray menu to exit completely.
- Keyboard shortcuts: `Ctrl+N` new deadline, `Ctrl+F` search, `Ctrl+1` timeline, `Ctrl+2` calendar, `Ctrl+3` notes, `Ctrl+R` refresh, `Ctrl+,` settings, `Esc` clear search.

## Build & Run

### Run tests
```bat
cargo test
```

### Build standalone release `.exe`
Run `build_exe.bat` or:
```bat
cargo build --release
```

All icons and theme assets are compiled directly into the standalone binary at:
- `target\release\DeadlineManager.exe`
- `dist\DeadlineManager.exe` (when built via `build_exe.bat`)
