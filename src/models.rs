use chrono::{Datelike, Duration, Local, NaiveDate, NaiveDateTime, Timelike};
use serde::{Deserialize, Serialize};

pub const APP_NAME: &str = "Deadline Manager";
pub const APP_ID: &str = "DeadlineManager.App";
pub const VERSION: &str = "1.0.0";

pub const PRIORITIES: &[&str] = &["Low", "Normal", "High"];
pub const RECURRENCES: &[&str] = &[
    "None",
    "Daily",
    "Weekly",
    "Biweekly",
    "Monthly",
    "Bi-monthly",
    "Quarterly",
    "Bi-annually",
    "Yearly",
];
pub const GROUP_ORDER: &[&str] = &["Overdue", "Today", "Tomorrow", "This week", "Later"];

#[derive(Debug, Clone)]
pub struct WorkflowConfig {
    pub categories: Vec<(String, String)>,
    pub critical_hours: i64,
    pub soon_days: i64,
    pub window_days: i64,
}

impl Default for WorkflowConfig {
    fn default() -> Self {
        Self {
            categories: default_categories(),
            critical_hours: 24,
            soon_days: 3,
            window_days: 7,
        }
    }
}

impl WorkflowConfig {
    pub fn apply_custom_categories(&mut self, mapping: Vec<(String, String)>) {
        if mapping.is_empty() {
            self.categories = default_categories();
        } else {
            self.categories = mapping;
        }
    }

    pub fn set_urgency_thresholds(&mut self, critical_hours: i64, soon_days: i64, window_days: i64) {
        self.critical_hours = critical_hours.max(1);
        self.soon_days = soon_days.max(1);
        self.window_days = window_days.max(1);
    }

    pub fn category_color(&self, category: &str) -> String {
        self.categories
            .iter()
            .find(|(name, _)| name == category)
            .map(|(_, col)| col.clone())
            .unwrap_or_else(|| "#7b8794".to_string())
    }
}

pub fn default_categories() -> Vec<(String, String)> {
    vec![
        ("Assignment".to_string(), "#4c82f7".to_string()),
        ("Test".to_string(), "#e2536b".to_string()),
        ("Meeting".to_string(), "#26a679".to_string()),
        ("Personal".to_string(), "#9b6cf0".to_string()),
        ("Subscription".to_string(), "#f59e0b".to_string()),
        ("Other".to_string(), "#7b8794".to_string()),
    ]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subtask {
    pub title: String,
    #[serde(default)]
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deadline {
    pub id: Option<i64>,
    pub title: String,
    pub description: String,
    pub category: String,
    pub priority: String,
    pub due_at: NaiveDateTime,
    pub created_at: NaiveDateTime,
    pub all_day: bool,
    pub completed: bool,
    pub completed_at: Option<NaiveDateTime>,
    pub recurrence: String,
    pub subtasks: Vec<Subtask>,
    pub linked_note_id: Option<i64>,
}

impl Deadline {
    pub fn new(title: impl Into<String>, due_at: NaiveDateTime) -> Self {
        let now = now_local();
        Self {
            id: None,
            title: title.into(),
            description: String::new(),
            category: "Assignment".to_string(),
            priority: "Normal".to_string(),
            due_at,
            created_at: now,
            all_day: false,
            completed: false,
            completed_at: None,
            recurrence: "None".to_string(),
            subtasks: Vec::new(),
            linked_note_id: None,
        }
    }

    pub fn subtasks_progress(&self) -> (usize, usize) {
        let total = self.subtasks.len();
        let done = self.subtasks.iter().filter(|s| s.done).count();
        (done, total)
    }

    pub fn touched_description(&self, limit: usize) -> String {
        let collapsed = self
            .description
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let chars: Vec<char> = collapsed.chars().collect();
        if chars.len() <= limit {
            return collapsed;
        }
        let head: String = chars[..limit.saturating_sub(1)].iter().collect();
        format!("{}\u{2026}", head.trim_end())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub id: Option<i64>,
    pub title: String,
    pub body: String,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    pub pinned: bool,
    pub position: i64,
}

impl Note {
    pub fn new_empty() -> Self {
        let now = now_local();
        Self {
            id: None,
            title: String::new(),
            body: String::new(),
            created_at: now,
            updated_at: now,
            pinned: false,
            position: 0,
        }
    }

    pub fn display_title(&self) -> String {
        let trimmed = self.title.trim();
        if trimmed.is_empty() {
            "Untitled note".to_string()
        } else {
            trimmed.to_string()
        }
    }
}

pub fn now_local() -> NaiveDateTime {
    Local::now().naive_local()
}

pub fn format_iso_seconds(dt: NaiveDateTime) -> String {
    dt.format("%Y-%m-%dT%H:%M:%S").to_string()
}

pub fn parse_iso_datetime(value: &str) -> Option<NaiveDateTime> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%dT%H:%M:%S%.f")
        .or_else(|_| NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%dT%H:%M:%S"))
        .or_else(|_| NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M:%S%.f"))
        .or_else(|_| NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M:%S"))
        .or_else(|_| NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%dT%H:%M"))
        .or_else(|_| {
            NaiveDate::parse_from_str(trimmed, "%Y-%m-%d")
                .map(|d| d.and_hms_opt(0, 0, 0).unwrap())
        })
        .ok()
}

pub fn format_clock(moment: NaiveDateTime) -> String {
    let h = moment.hour();
    let hour12 = match h % 12 {
        0 => 12,
        v => v,
    };
    let suffix = if h < 12 { "AM" } else { "PM" };
    format!("{}:{:02} {}", hour12, moment.minute(), suffix)
}

pub fn format_due(deadline: &Deadline) -> String {
    let text = deadline.due_at.format("%a, %b %d, %Y").to_string();
    if !deadline.all_day {
        format!("{} \u{00b7} {}", text, format_clock(deadline.due_at))
    } else {
        text
    }
}

#[allow(dead_code)]
pub fn format_long_date(day: NaiveDate) -> String {
    day.format("%A, %B %d, %Y").to_string()
}

pub fn friendly_duration(seconds: f64, long_form: bool) -> String {
    let secs = (seconds as i64).abs();
    let minutes = secs / 60;
    if minutes < 1 {
        return if long_form {
            "less than a minute".to_string()
        } else {
            "<1 min".to_string()
        };
    }

    let days = minutes / 1440;
    let remainder = minutes % 1440;
    let hours = remainder / 60;
    let mins = remainder % 60;

    if long_form {
        let mut parts = Vec::new();
        if days > 0 {
            parts.push(format!("{} day{}", days, if days == 1 { "" } else { "s" }));
        }
        if hours > 0 {
            parts.push(format!(
                "{} hour{}",
                hours,
                if hours == 1 { "" } else { "s" }
            ));
        }
        if days == 0 && mins > 0 {
            parts.push(format!(
                "{} minute{}",
                mins,
                if mins == 1 { "" } else { "s" }
            ));
        }
        return parts.join(", ");
    }

    let mut parts = Vec::new();
    if days > 0 {
        parts.push(format!("{}d", days));
    }
    if hours > 0 {
        parts.push(format!("{}h", hours));
    }
    if days == 0 && mins > 0 {
        parts.push(format!("{}m", mins));
    }
    parts.join(" ")
}

pub fn diff_seconds(target: NaiveDateTime, base: NaiveDateTime) -> f64 {
    (target - base).num_milliseconds() as f64 / 1000.0
}

pub fn remaining_compact(deadline: &Deadline, now: NaiveDateTime) -> String {
    let seconds = diff_seconds(deadline.due_at, now);
    if seconds <= 0.0 {
        format!("Overdue {}", friendly_duration(-seconds, false))
    } else {
        format!("{} left", friendly_duration(seconds, false))
    }
}

#[allow(dead_code)]
pub fn remaining_long(deadline: &Deadline, now: NaiveDateTime) -> String {
    let seconds = diff_seconds(deadline.due_at, now);
    if seconds <= 0.0 {
        format!("Overdue by {}", friendly_duration(-seconds, true))
    } else {
        format!("In {}", friendly_duration(seconds, true))
    }
}

pub fn urgency_state(deadline: &Deadline, now: NaiveDateTime, cfg: &WorkflowConfig) -> &'static str {
    let seconds = diff_seconds(deadline.due_at, now);
    if seconds <= 0.0 {
        "overdue"
    } else if seconds < (cfg.critical_hours * 3600) as f64 {
        "critical"
    } else if seconds < (cfg.soon_days * 24 * 3600) as f64 {
        "soon"
    } else {
        "calm"
    }
}

pub fn group_for(deadline: &Deadline, now: NaiveDateTime) -> &'static str {
    if deadline.due_at < now {
        return "Overdue";
    }
    let today = now.date();
    let due_day = deadline.due_at.date();
    if due_day == today {
        return "Today";
    }
    if Some(due_day) == today.succ_opt() {
        return "Tomorrow";
    }
    if deadline.due_at <= now + Duration::days(7) {
        return "This week";
    }
    "Later"
}

pub fn remaining_seconds(deadline: &Deadline, now: NaiveDateTime) -> f64 {
    diff_seconds(deadline.due_at, now).max(0.0)
}

pub fn progress_scale(deadlines: &[Deadline], now: NaiveDateTime, cfg: &WorkflowConfig) -> f64 {
    let farthest = deadlines
        .iter()
        .map(|d| remaining_seconds(d, now))
        .fold(0.0_f64, f64::max);
    ((cfg.window_days * 24 * 3600) as f64).max(farthest)
}

pub fn remaining_fraction(deadline: &Deadline, now: NaiveDateTime, scale: f64) -> f64 {
    if scale <= 0.0 {
        return 0.0;
    }
    (remaining_seconds(deadline, now) / scale).clamp(0.0, 1.0)
}

pub fn deadline_matches(deadline: &Deadline, query: &str, category: &str) -> bool {
    if !category.is_empty() && category != "All categories" && deadline.category != category {
        return false;
    }
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    deadline.title.to_lowercase().contains(&q)
        || deadline.description.to_lowercase().contains(&q)
}

pub fn priority_rank(priority: &str) -> i32 {
    match priority {
        "High" => 0,
        "Normal" => 1,
        "Low" => 2,
        _ => 1,
    }
}

pub fn sort_key(deadline: &Deadline) -> (NaiveDateTime, i32, i64) {
    (
        deadline.due_at,
        priority_rank(&deadline.priority),
        deadline.id.unwrap_or(0),
    )
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    let next_month = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    let this_month = NaiveDate::from_ymd_opt(year, month, 1).unwrap();
    (next_month.unwrap() - this_month).num_days() as u32
}

fn add_months(due_at: NaiveDateTime, months: u32) -> Option<NaiveDateTime> {
    let total_months = (due_at.year() * 12) + (due_at.month() as i32 - 1) + months as i32;
    let year = total_months.div_euclid(12);
    let month = (total_months.rem_euclid(12) + 1) as u32;
    let last_day = days_in_month(year, month);
    let day = due_at.day().min(last_day);
    let date = NaiveDate::from_ymd_opt(year, month, day)?;
    Some(NaiveDateTime::new(date, due_at.time()))
}

pub fn next_occurrence(due_at: NaiveDateTime, recurrence: &str) -> Option<NaiveDateTime> {
    match recurrence {
        "Daily" => Some(due_at + Duration::days(1)),
        "Weekly" => Some(due_at + Duration::weeks(1)),
        "Biweekly" => Some(due_at + Duration::weeks(2)),
        "Monthly" => add_months(due_at, 1),
        "Bi-monthly" => add_months(due_at, 2),
        "Quarterly" => add_months(due_at, 3),
        "Bi-annually" => add_months(due_at, 6),
        "Yearly" => add_months(due_at, 12),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_deadline(
        title: &str,
        description: &str,
        category: &str,
        priority: &str,
        due_at: NaiveDateTime,
        id: i64,
    ) -> Deadline {
        let now = NaiveDate::from_ymd_opt(2026, 6, 1)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        Deadline {
            id: Some(id),
            title: title.to_string(),
            description: description.to_string(),
            category: category.to_string(),
            priority: priority.to_string(),
            due_at,
            created_at: now - Duration::days(1),
            all_day: false,
            completed: false,
            completed_at: None,
            recurrence: "None".to_string(),
            subtasks: Vec::new(),
            linked_note_id: None,
        }
    }

    #[test]
    fn test_urgency_state() {
        let cfg = WorkflowConfig::default();
        let now = NaiveDate::from_ymd_opt(2026, 6, 1)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        assert_eq!(
            urgency_state(
                &make_deadline("T", "", "Assignment", "Normal", now - Duration::hours(1), 1),
                now,
                &cfg
            ),
            "overdue"
        );
        assert_eq!(
            urgency_state(
                &make_deadline("T", "", "Assignment", "Normal", now + Duration::hours(5), 1),
                now,
                &cfg
            ),
            "critical"
        );
        assert_eq!(
            urgency_state(
                &make_deadline("T", "", "Assignment", "Normal", now + Duration::days(2), 1),
                now,
                &cfg
            ),
            "soon"
        );
        assert_eq!(
            urgency_state(
                &make_deadline("T", "", "Assignment", "Normal", now + Duration::days(10), 1),
                now,
                &cfg
            ),
            "calm"
        );
    }

    #[test]
    fn test_group_for() {
        let now = NaiveDate::from_ymd_opt(2026, 6, 1)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        assert_eq!(
            group_for(
                &make_deadline("T", "", "Assignment", "Normal", now - Duration::minutes(1), 1),
                now
            ),
            "Overdue"
        );
        assert_eq!(
            group_for(
                &make_deadline("T", "", "Assignment", "Normal", now + Duration::hours(2), 1),
                now
            ),
            "Today"
        );
        assert_eq!(
            group_for(
                &make_deadline("T", "", "Assignment", "Normal", now + Duration::days(1), 1),
                now
            ),
            "Tomorrow"
        );
        assert_eq!(
            group_for(
                &make_deadline("T", "", "Assignment", "Normal", now + Duration::days(4), 1),
                now
            ),
            "This week"
        );
        assert_eq!(
            group_for(
                &make_deadline("T", "", "Assignment", "Normal", now + Duration::days(14), 1),
                now
            ),
            "Later"
        );
    }

    #[test]
    fn test_remaining_compact_and_sort() {
        let now = NaiveDate::from_ymd_opt(2026, 6, 1)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        assert!(remaining_compact(
            &make_deadline("T", "", "Assignment", "Normal", now - Duration::minutes(45), 1),
            now
        )
        .contains("45m"));
        assert!(remaining_compact(
            &make_deadline(
                "T",
                "",
                "Assignment",
                "Normal",
                now + Duration::hours(3) + Duration::minutes(10),
                1
            ),
            now
        )
        .contains("3h"));
        assert!(remaining_compact(
            &make_deadline(
                "T",
                "",
                "Assignment",
                "Normal",
                now + Duration::days(2) + Duration::hours(4),
                1
            ),
            now
        )
        .contains("2d"));

        let d_low = make_deadline("T", "", "Assignment", "Low", now + Duration::days(1), 1);
        let d_high = make_deadline("T", "", "Assignment", "High", now + Duration::days(1), 2);
        let d_norm = make_deadline("T", "", "Assignment", "Normal", now + Duration::days(1), 3);
        let mut items = vec![d_low.clone(), d_high, d_norm];
        items.sort_by_key(sort_key);
        let prios: Vec<&str> = items.iter().map(|d| d.priority.as_str()).collect();
        assert_eq!(prios, vec!["High", "Normal", "Low"]);
        let cfg = WorkflowConfig::default();
        assert!(progress_scale(&[d_low], now, &cfg) > 0.0);
    }

    #[test]
    fn test_deadline_matches_and_monthly_recurrence() {
        let now = NaiveDate::from_ymd_opt(2026, 1, 31)
            .unwrap()
            .and_hms_opt(17, 0, 0)
            .unwrap();
        let d = make_deadline("CS101 Midterm", "Chapters 1-4", "Test", "Normal", now, 1);
        assert!(deadline_matches(&d, "midterm", "All categories"));
        assert!(deadline_matches(&d, "chapters", "Test"));
        assert!(!deadline_matches(&d, "chapters", "Personal"));
        assert!(!deadline_matches(&d, "homework", "All categories"));

        let feb = next_occurrence(now, "Monthly").unwrap();
        assert_eq!(feb.date(), NaiveDate::from_ymd_opt(2026, 2, 28).unwrap());
        let qtr = next_occurrence(now, "Quarterly").unwrap();
        assert_eq!(qtr.date(), NaiveDate::from_ymd_opt(2026, 4, 30).unwrap());
        let yr = next_occurrence(now, "Yearly").unwrap();
        assert_eq!(yr.date(), NaiveDate::from_ymd_opt(2027, 1, 31).unwrap());
    }
}
