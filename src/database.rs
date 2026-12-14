use crate::models::{
    format_iso_seconds, now_local, parse_iso_datetime, Deadline, Note, Subtask,
};
use rusqlite::{params, Connection, Result as SqlResult};
use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS deadlines (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    category TEXT NOT NULL DEFAULT 'Other',
    due_at TEXT NOT NULL,
    created_at TEXT NOT NULL,
    priority TEXT NOT NULL DEFAULT 'Normal',
    completed INTEGER NOT NULL DEFAULT 0,
    completed_at TEXT,
    all_day INTEGER NOT NULL DEFAULT 0,
    recurrence TEXT NOT NULL DEFAULT 'None',
    subtasks TEXT NOT NULL DEFAULT '[]',
    linked_note_id INTEGER REFERENCES notes(id) ON DELETE SET NULL
);
CREATE TABLE IF NOT EXISTS notes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL DEFAULT '',
    body TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    pinned INTEGER NOT NULL DEFAULT 0,
    position INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS notifications_sent (
    deadline_id INTEGER NOT NULL,
    kind TEXT NOT NULL,
    sent_at TEXT NOT NULL,
    PRIMARY KEY (deadline_id, kind),
    FOREIGN KEY (deadline_id) REFERENCES deadlines(id) ON DELETE CASCADE
);
";

const DEADLINE_MIGRATIONS: &[(&str, &str)] = &[
    (
        "description",
        "ALTER TABLE deadlines ADD COLUMN description TEXT NOT NULL DEFAULT ''",
    ),
    (
        "category",
        "ALTER TABLE deadlines ADD COLUMN category TEXT NOT NULL DEFAULT 'Other'",
    ),
    (
        "priority",
        "ALTER TABLE deadlines ADD COLUMN priority TEXT NOT NULL DEFAULT 'Normal'",
    ),
    (
        "completed",
        "ALTER TABLE deadlines ADD COLUMN completed INTEGER NOT NULL DEFAULT 0",
    ),
    (
        "completed_at",
        "ALTER TABLE deadlines ADD COLUMN completed_at TEXT",
    ),
    (
        "all_day",
        "ALTER TABLE deadlines ADD COLUMN all_day INTEGER NOT NULL DEFAULT 0",
    ),
    (
        "recurrence",
        "ALTER TABLE deadlines ADD COLUMN recurrence TEXT NOT NULL DEFAULT 'None'",
    ),
    (
        "subtasks",
        "ALTER TABLE deadlines ADD COLUMN subtasks TEXT NOT NULL DEFAULT '[]'",
    ),
    (
        "linked_note_id",
        "ALTER TABLE deadlines ADD COLUMN linked_note_id INTEGER",
    ),
];

const NOTE_MIGRATIONS: &[(&str, &str)] = &[
    (
        "pinned",
        "ALTER TABLE notes ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0",
    ),
    (
        "position",
        "ALTER TABLE notes ADD COLUMN position INTEGER NOT NULL DEFAULT 0",
    ),
];

pub fn default_db_path() -> PathBuf {
    if let Ok(override_path) = env::var("DEADLINE_DB_PATH") {
        if !override_path.trim().is_empty() {
            return PathBuf::from(override_path);
        }
    }
    let root = env::var("APPDATA")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let home = env::var("USERPROFILE")
                .or_else(|_| env::var("HOME"))
                .unwrap_or_else(|_| ".".to_string());
            PathBuf::from(home).join("AppData").join("Roaming")
        });
    root.join("DeadlineManager").join("deadlines.db")
}

pub struct Database {
    pub path: PathBuf,
    pub connection: Connection,
}

impl Database {
    pub fn open(path: Option<PathBuf>) -> SqlResult<Self> {
        let db_path = path.unwrap_or_else(default_db_path);
        if let Some(parent) = db_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let connection = Connection::open(&db_path)?;
        let _: String = connection.query_row("PRAGMA journal_mode=WAL", [], |row| row.get(0))?;
        connection.execute_batch("PRAGMA foreign_keys=ON;")?;
        let mut db = Self {
            path: db_path,
            connection,
        };
        db.migrate()?;
        Ok(db)
    }

    #[allow(dead_code)]
    pub fn open_at(path: impl AsRef<Path>) -> SqlResult<Self> {
        Self::open(Some(path.as_ref().to_path_buf()))
    }

    pub fn user_version(&self) -> SqlResult<i64> {
        self.connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
    }

    fn table_columns(&self, table: &str) -> SqlResult<HashSet<String>> {
        let mut stmt = self
            .connection
            .prepare(&format!("PRAGMA table_info({})", table))?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(1))?;
        let mut cols = HashSet::new();
        for r in rows {
            cols.insert(r?);
        }
        Ok(cols)
    }

    fn migrate(&mut self) -> SqlResult<()> {
        self.connection.execute_batch(SCHEMA)?;

        let cols = self.table_columns("deadlines")?;
        for (name, sql) in DEADLINE_MIGRATIONS {
            if !cols.contains(*name) {
                self.connection.execute(sql, [])?;
            }
        }

        let note_cols = self.table_columns("notes")?;
        let mut position_added = false;
        for (name, sql) in NOTE_MIGRATIONS {
            if !note_cols.contains(*name) {
                self.connection.execute(sql, [])?;
                if *name == "position" {
                    position_added = true;
                }
            }
        }
        if position_added {
            self.connection
                .execute("UPDATE notes SET position = id", [])?;
        }

        if self.user_version()? < 1 {
            self.connection.execute_batch("PRAGMA user_version = 1;")?;
        }
        Ok(())
    }

    pub fn has_notified(&self, deadline_id: i64, kind: &str) -> bool {
        self.connection
            .query_row(
                "SELECT 1 FROM notifications_sent WHERE deadline_id = ?1 AND kind = ?2",
                params![deadline_id, kind],
                |_| Ok(()),
            )
            .is_ok()
    }

    pub fn mark_notified(&self, deadline_id: i64, kind: &str) {
        let _ = self.connection.execute(
            "INSERT OR IGNORE INTO notifications_sent (deadline_id, kind, sent_at) VALUES (?1, ?2, ?3)",
            params![deadline_id, kind, format_iso_seconds(now_local())],
        );
    }

    pub fn all_deadlines(&self) -> Vec<Deadline> {
        let mut stmt = match self.connection.prepare(
            "SELECT id, title, description, category, due_at, created_at, priority,
                    completed, completed_at, all_day, recurrence, subtasks, linked_note_id
             FROM deadlines ORDER BY due_at ASC, id ASC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };

        let iter = match stmt.query_map([], |row| {
            let id: i64 = row.get(0)?;
            let title: String = row.get(1)?;
            let description: Option<String> = row.get(2)?;
            let category: Option<String> = row.get(3)?;
            let due_at_str: Option<String> = row.get(4)?;
            let created_at_str: Option<String> = row.get(5)?;
            let priority: Option<String> = row.get(6)?;
            let completed_int: i64 = row.get(7).unwrap_or(0);
            let completed_at_str: Option<String> = row.get(8)?;
            let all_day_int: i64 = row.get(9).unwrap_or(0);
            let recurrence: Option<String> = row.get(10)?;
            let subtasks_str: Option<String> = row.get(11)?;
            let linked_note_id: Option<i64> = row.get(12)?;

            let subtasks: Vec<Subtask> = subtasks_str
                .as_deref()
                .and_then(|s| serde_json::from_str(s).ok())
                .unwrap_or_default();

            Ok(Deadline {
                id: Some(id),
                title,
                description: description.unwrap_or_default(),
                category: category
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "Other".to_string()),
                priority: priority
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "Normal".to_string()),
                due_at: due_at_str
                    .as_deref()
                    .and_then(parse_iso_datetime)
                    .unwrap_or_else(now_local),
                created_at: created_at_str
                    .as_deref()
                    .and_then(parse_iso_datetime)
                    .unwrap_or_else(now_local),
                completed: completed_int != 0,
                completed_at: completed_at_str.as_deref().and_then(parse_iso_datetime),
                all_day: all_day_int != 0,
                recurrence: recurrence
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "None".to_string()),
                subtasks,
                linked_note_id,
            })
        }) {
            Ok(it) => it,
            Err(_) => return Vec::new(),
        };

        iter.flatten().collect()
    }

    pub fn add(&self, mut deadline: Deadline) -> SqlResult<Deadline> {
        let subtasks_json =
            serde_json::to_string(&deadline.subtasks).unwrap_or_else(|_| "[]".to_string());
        let completed_at = deadline.completed_at.map(format_iso_seconds);
        self.connection.execute(
            "INSERT INTO deadlines
                (title, description, category, due_at, created_at,
                 priority, completed, completed_at, all_day, recurrence,
                 subtasks, linked_note_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                deadline.title,
                deadline.description,
                deadline.category,
                format_iso_seconds(deadline.due_at),
                format_iso_seconds(deadline.created_at),
                deadline.priority,
                i64::from(deadline.completed),
                completed_at,
                i64::from(deadline.all_day),
                deadline.recurrence,
                subtasks_json,
                deadline.linked_note_id,
            ],
        )?;
        deadline.id = Some(self.connection.last_insert_rowid());
        Ok(deadline)
    }

    pub fn update(&self, deadline: &Deadline) -> SqlResult<()> {
        let Some(id) = deadline.id else {
            return Err(rusqlite::Error::InvalidParameterName(
                "Cannot update a deadline without an id".to_string(),
            ));
        };
        let subtasks_json =
            serde_json::to_string(&deadline.subtasks).unwrap_or_else(|_| "[]".to_string());
        let completed_at = deadline.completed_at.map(format_iso_seconds);
        self.connection.execute(
            "UPDATE deadlines SET
                title = ?1, description = ?2, category = ?3, due_at = ?4,
                created_at = ?5, priority = ?6, completed = ?7,
                completed_at = ?8, all_day = ?9, recurrence = ?10,
                subtasks = ?11, linked_note_id = ?12
             WHERE id = ?13",
            params![
                deadline.title,
                deadline.description,
                deadline.category,
                format_iso_seconds(deadline.due_at),
                format_iso_seconds(deadline.created_at),
                deadline.priority,
                i64::from(deadline.completed),
                completed_at,
                i64::from(deadline.all_day),
                deadline.recurrence,
                subtasks_json,
                deadline.linked_note_id,
                id,
            ],
        )?;
        Ok(())
    }

    pub fn delete(&self, deadline_id: i64) -> SqlResult<()> {
        self.connection
            .execute("DELETE FROM deadlines WHERE id = ?1", params![deadline_id])?;
        Ok(())
    }

    pub fn rename_category(&self, old_name: &str, new_name: &str) -> SqlResult<()> {
        self.connection.execute(
            "UPDATE deadlines SET category = ?1 WHERE category = ?2",
            params![new_name, old_name],
        )?;
        Ok(())
    }

    pub fn advance_deadline(&self, deadline_id: i64, next_due: chrono::NaiveDateTime) -> SqlResult<()> {
        self.connection.execute(
            "UPDATE deadlines SET due_at = ?1 WHERE id = ?2",
            params![format_iso_seconds(next_due), deadline_id],
        )?;
        self.connection.execute(
            "DELETE FROM notifications_sent WHERE deadline_id = ?1",
            params![deadline_id],
        )?;
        Ok(())
    }

    pub fn set_completed(&self, deadline_id: i64, completed: bool) -> SqlResult<()> {
        let completed_at = if completed {
            Some(format_iso_seconds(now_local()))
        } else {
            None
        };
        self.connection.execute(
            "UPDATE deadlines SET completed = ?1, completed_at = ?2 WHERE id = ?3",
            params![i64::from(completed), completed_at, deadline_id],
        )?;
        Ok(())
    }

    pub fn all_notes(&self) -> Vec<Note> {
        let mut stmt = match self.connection.prepare(
            "SELECT id, title, body, created_at, updated_at, pinned, position
             FROM notes ORDER BY pinned DESC, position ASC, id ASC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };

        let iter = match stmt.query_map([], |row| {
            let id: i64 = row.get(0)?;
            let title: Option<String> = row.get(1)?;
            let body: Option<String> = row.get(2)?;
            let created_at_str: Option<String> = row.get(3)?;
            let updated_at_str: Option<String> = row.get(4)?;
            let pinned: i64 = row.get(5).unwrap_or(0);
            let position: i64 = row.get(6).unwrap_or(0);
            Ok(Note {
                id: Some(id),
                title: title.unwrap_or_default(),
                body: body.unwrap_or_default(),
                created_at: created_at_str
                    .as_deref()
                    .and_then(parse_iso_datetime)
                    .unwrap_or_else(now_local),
                updated_at: updated_at_str
                    .as_deref()
                    .and_then(parse_iso_datetime)
                    .unwrap_or_else(now_local),
                pinned: pinned != 0,
                position,
            })
        }) {
            Ok(it) => it,
            Err(_) => return Vec::new(),
        };

        iter.flatten().collect()
    }

    pub fn add_note(&self, mut note: Note) -> SqlResult<Note> {
        self.connection.execute(
            "INSERT INTO notes
                (title, body, created_at, updated_at, pinned, position)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                note.title,
                note.body,
                format_iso_seconds(note.created_at),
                format_iso_seconds(note.updated_at),
                i64::from(note.pinned),
                note.position,
            ],
        )?;
        note.id = Some(self.connection.last_insert_rowid());
        Ok(note)
    }

    pub fn update_note(&self, note: &Note) -> SqlResult<()> {
        let Some(id) = note.id else {
            return Err(rusqlite::Error::InvalidParameterName(
                "Cannot update a note without an id".to_string(),
            ));
        };
        self.connection.execute(
            "UPDATE notes
             SET title = ?1, body = ?2, updated_at = ?3, pinned = ?4
             WHERE id = ?5",
            params![
                note.title,
                note.body,
                format_iso_seconds(note.updated_at),
                i64::from(note.pinned),
                id,
            ],
        )?;
        Ok(())
    }

    pub fn reorder_notes(&self, notes: &[Note]) -> SqlResult<()> {
        for (idx, note) in notes.iter().enumerate() {
            if let Some(id) = note.id {
                self.connection.execute(
                    "UPDATE notes SET position = ?1 WHERE id = ?2",
                    params![idx as i64, id],
                )?;
            }
        }
        Ok(())
    }

    pub fn delete_note(&self, note_id: i64) -> SqlResult<()> {
        self.connection
            .execute("DELETE FROM notes WHERE id = ?1", params![note_id])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, NaiveDate};

    #[test]
    fn test_database_pragmas_and_crud() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open_at(dir.path().join("test.db")).unwrap();
        assert!(db.user_version().unwrap() >= 1);
        let mode: String = db
            .connection
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert_eq!(mode.to_lowercase(), "wal");
        let fk: i64 = db
            .connection
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap();
        assert_eq!(fk, 1);

        let now = NaiveDate::from_ymd_opt(2026, 6, 1)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        let mut d = Deadline::new("Submit report", now + Duration::days(2));
        d.description = "PDF format".to_string();
        d.category = "Assignment".to_string();
        d.priority = "High".to_string();
        d.created_at = now;

        let created = db.add(d).unwrap();
        assert!(created.id.is_some());
        assert_eq!(db.all_deadlines().len(), 1);

        db.set_completed(created.id.unwrap(), true).unwrap();
        let fetched = &db.all_deadlines()[0];
        assert!(fetched.completed);
        assert!(fetched.completed_at.is_some());

        db.delete(created.id.unwrap()).unwrap();
        assert!(db.all_deadlines().is_empty());
    }

    #[test]
    fn test_note_crud_and_ordering() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open_at(dir.path().join("notes.db")).unwrap();
        let now = NaiveDate::from_ymd_opt(2026, 6, 1)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();

        let n1 = db
            .add_note(Note {
                id: None,
                title: "First".to_string(),
                body: "A".to_string(),
                created_at: now,
                updated_at: now,
                pinned: false,
                position: 0,
            })
            .unwrap();
        let mut n2 = db
            .add_note(Note {
                id: None,
                title: "Second".to_string(),
                body: "B".to_string(),
                created_at: now,
                updated_at: now,
                pinned: false,
                position: 1,
            })
            .unwrap();

        let titles: Vec<String> = db.all_notes().into_iter().map(|n| n.title).collect();
        assert_eq!(titles, vec!["First", "Second"]);

        n2.pinned = true;
        db.update_note(&n2).unwrap();
        let titles: Vec<String> = db.all_notes().into_iter().map(|n| n.title).collect();
        assert_eq!(titles, vec!["Second", "First"]);

        db.delete_note(n1.id.unwrap()).unwrap();
        let titles: Vec<String> = db.all_notes().into_iter().map(|n| n.title).collect();
        assert_eq!(titles, vec!["Second"]);
    }
}
