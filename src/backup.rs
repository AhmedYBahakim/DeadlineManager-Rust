use crate::models::{
    format_iso_seconds, now_local, parse_iso_datetime, Deadline, Subtask,
};
use rusqlite::{backup::Backup, Connection};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

pub fn create_rolling_backup(db_path: &Path, keep: usize) -> Option<PathBuf> {
    if !db_path.exists() {
        return None;
    }
    let backup_dir = db_path.parent()?.join("backups");
    fs::create_dir_all(&backup_dir).ok()?;
    let stamp = now_local().format("%Y%m%d_%H%M%S").to_string();
    let dest = backup_dir.join(format!("deadlines_{}.db", stamp));

    let backup_result = (|| -> rusqlite::Result<()> {
        let src = Connection::open(db_path)?;
        src.busy_timeout(Duration::from_secs(5))?;
        let mut dst = Connection::open(&dest)?;
        let backup = Backup::new(&src, &mut dst)?;
        backup.run_to_completion(100, Duration::from_millis(10), None)
    })();

    if backup_result.is_err() {
        let _ = fs::remove_file(&dest);
        return None;
    }

    if let Ok(entries) = fs::read_dir(&backup_dir) {
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with("deadlines_") && n.ends_with(".db"))
                    .unwrap_or(false)
            })
            .collect();
        files.sort();
        if files.len() > keep {
            let remove_count = files.len() - keep;
            for old in files.into_iter().take(remove_count) {
                let _ = fs::remove_file(old);
            }
        }
    }

    Some(dest)
}

pub fn create_rolling_backup_async(db_path: PathBuf, keep: usize) {
    let _ = thread::Builder::new()
        .name("deadline-manager-backup".to_string())
        .spawn(move || {
            let _ = create_rolling_backup(&db_path, keep);
        });
}

#[derive(Serialize, Deserialize)]
struct JsonDeadline {
    #[serde(default = "default_title")]
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default = "default_category")]
    category: String,
    #[serde(default = "default_priority")]
    priority: String,
    due_at: String,
    #[serde(default)]
    created_at: Option<String>,
    #[serde(default)]
    completed: bool,
    #[serde(default)]
    all_day: bool,
    #[serde(default = "default_recurrence")]
    recurrence: String,
    #[serde(default)]
    subtasks: Vec<Subtask>,
}

fn default_title() -> String {
    "Untitled".to_string()
}
fn default_category() -> String {
    "Other".to_string()
}
fn default_priority() -> String {
    "Normal".to_string()
}
fn default_recurrence() -> String {
    "None".to_string()
}

#[allow(dead_code)]
pub fn export_json(deadlines: &[Deadline], path: &Path) -> io::Result<()> {
    let payload: Vec<JsonDeadline> = deadlines
        .iter()
        .map(|d| JsonDeadline {
            title: d.title.clone(),
            description: d.description.clone(),
            category: d.category.clone(),
            priority: d.priority.clone(),
            due_at: format_iso_seconds(d.due_at),
            created_at: Some(format_iso_seconds(d.created_at)),
            completed: d.completed,
            all_day: d.all_day,
            recurrence: d.recurrence.clone(),
            subtasks: d.subtasks.clone(),
        })
        .collect();
    let json = serde_json::to_string_pretty(&payload).map_err(io::Error::other)?;
    fs::write(path, json)
}

#[allow(dead_code)]
pub fn import_json(path: &Path) -> io::Result<Vec<Deadline>> {
    let text = fs::read_to_string(path)?;
    let items: Vec<JsonDeadline> = serde_json::from_str(&text).map_err(io::Error::other)?;
    let now = now_local();
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let due_at = parse_iso_datetime(&item.due_at).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "Invalid due_at timestamp")
        })?;
        let created_at = item
            .created_at
            .as_deref()
            .and_then(parse_iso_datetime)
            .unwrap_or(now);
        out.push(Deadline {
            id: None,
            title: item.title,
            description: item.description,
            category: item.category,
            priority: item.priority,
            due_at,
            created_at,
            completed: item.completed,
            completed_at: if item.completed { Some(now) } else { None },
            all_day: item.all_day,
            recurrence: item.recurrence,
            subtasks: item.subtasks,
            linked_note_id: None,
        });
    }
    Ok(out)
}

#[allow(dead_code)]
pub fn export_csv(deadlines: &[Deadline], path: &Path) -> io::Result<()> {
    let mut writer = csv::Writer::from_path(path).map_err(io::Error::other)?;
    writer
        .write_record([
            "title",
            "description",
            "category",
            "priority",
            "due_at",
            "completed",
            "all_day",
            "recurrence",
        ])
        .map_err(io::Error::other)?;
    for d in deadlines {
        writer
            .write_record([
                d.title.as_str(),
                d.description.as_str(),
                d.category.as_str(),
                d.priority.as_str(),
                &format_iso_seconds(d.due_at),
                if d.completed { "1" } else { "0" },
                if d.all_day { "1" } else { "0" },
                d.recurrence.as_str(),
            ])
            .map_err(io::Error::other)?;
    }
    writer.flush()
}

#[allow(dead_code)]
pub fn import_csv(path: &Path) -> io::Result<Vec<Deadline>> {
    let mut reader = csv::Reader::from_path(path).map_err(io::Error::other)?;
    let now = now_local();
    let mut out = Vec::new();
    for result in reader.records() {
        let record = result.map_err(io::Error::other)?;
        let title = record.get(0).unwrap_or("Untitled").to_string();
        let description = record.get(1).unwrap_or("").to_string();
        let category = record.get(2).unwrap_or("Other").to_string();
        let priority = record.get(3).unwrap_or("Normal").to_string();
        let due_str = record.get(4).unwrap_or("");
        let due_at = parse_iso_datetime(due_str).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "Invalid due_at timestamp")
        })?;
        let completed = record.get(5).unwrap_or("0").parse::<i32>().unwrap_or(0) != 0;
        let all_day = record.get(6).unwrap_or("0").parse::<i32>().unwrap_or(0) != 0;
        let recurrence = record.get(7).unwrap_or("None").to_string();
        out.push(Deadline {
            id: None,
            title,
            description,
            category,
            priority,
            due_at,
            created_at: now,
            completed,
            completed_at: if completed { Some(now) } else { None },
            all_day,
            recurrence,
            subtasks: Vec::new(),
            linked_note_id: None,
        });
    }
    Ok(out)
}

#[allow(dead_code)]
pub fn export_ics(deadlines: &[Deadline], path: &Path) -> io::Result<()> {
    let mut lines = vec![
        "BEGIN:VCALENDAR".to_string(),
        "VERSION:2.0".to_string(),
        "PRODID:-//DeadlineManager//EN".to_string(),
    ];
    for d in deadlines {
        let dt = d.due_at.format("%Y%m%dT%H%M%S").to_string();
        lines.push("BEGIN:VEVENT".to_string());
        lines.push(format!(
            "UID:deadline-{}@deadlinemanager",
            d.id.unwrap_or(0)
        ));
        lines.push(format!("DTSTART:{}", dt));
        lines.push(format!("SUMMARY:{}", d.title));
        lines.push(format!("CATEGORIES:{}", d.category));
        lines.push("END:VEVENT".to_string());
    }
    lines.push("END:VCALENDAR".to_string());
    fs::write(path, format!("{}\r\n", lines.join("\r\n")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::Database;
    use chrono::{Duration, NaiveDate};

    #[test]
    fn test_rolling_backup_captures_current_rows() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open_at(dir.path().join("backup.db")).unwrap();
        let now = NaiveDate::from_ymd_opt(2026, 6, 1)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        let mut d = Deadline::new("Back me up", now + Duration::days(1));
        d.created_at = now;
        db.add(d).unwrap();

        let destination = create_rolling_backup(&db.path, 5).unwrap();
        assert!(destination.exists());

        let snapshot = Connection::open(&destination).unwrap();
        let title: String = snapshot
            .query_row("SELECT title FROM deadlines", [], |r| r.get(0))
            .unwrap();
        assert_eq!(title, "Back me up");
    }
}
