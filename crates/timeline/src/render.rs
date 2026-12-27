//! `main.html`: a self-contained, offline, light/dark vertical timeline.
use chrono::{Datelike, NaiveDate};
use icm_core::{workspace as ws, Epic, EpicStatus, Error, EventKind, Result};
use minijinja::{context, Environment};
use std::path::Path;

const TEMPLATE: &str = include_str!("main.html.j2");

/// Lucide-style icon paths (24x24), the same as the app.
fn icon(k: EventKind) -> &'static str {
    match k {
        EventKind::Ms => r#"<path d="M4 15s1-1 4-1 5 2 8 2 4-1 4-1V3s-1 1-4 1-5-2-8-2-4 1-4 1zM4 22v-7"/>"#,
        EventKind::Pr => {
            r#"<circle cx="18" cy="18" r="3"/><circle cx="6" cy="6" r="3"/><path d="M13 6h3a2 2 0 0 1 2 2v7M6 9v12"/>"#
        }
        EventKind::File => {
            r#"<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/>"#
        }
        EventKind::Ses => r#"<path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/>"#,
        EventKind::Man => r#"<circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/>"#,
    }
}

fn kind_class(k: EventKind) -> &'static str {
    match k {
        EventKind::Ms => "ms",
        EventKind::Pr => "pr",
        EventKind::File => "file",
        EventKind::Ses => "ses",
        EventKind::Man => "man",
    }
}

/// `5 Jan 2027`; text that is not a date is shown as it is.
pub(crate) fn fmt_date(d: &str) -> String {
    match NaiveDate::parse_from_str(d, "%Y-%m-%d") {
        Ok(x) => {
            const M: [&str; 12] = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ];
            format!("{} {} {}", x.day(), M[x.month0() as usize], x.year())
        }
        Err(_) => d.to_string(),
    }
}

/// Share of the epic's days that are gone, 2 to 100 (as `prog()` in the UI).
pub(crate) fn progress(start: &str, end: &str, today: &str) -> i64 {
    let p = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok();
    let (Some(a), Some(b), Some(n)) = (p(start), p(end), p(today)) else {
        return 2;
    };
    let total = (b - a).num_days();
    if total <= 0 {
        return if n >= b { 100 } else { 2 };
    }
    let r = ((n - a).num_days() as f64 / total as f64 * 100.0).round() as i64;
    r.clamp(2, 100)
}

/// The page for `epic` (as `get_epic` reads it from disk), as of `today`.
pub fn render(epic: &Epic, today: &str) -> Result<String> {
    let mut env = Environment::new();
    env.add_template("main.html", TEMPLATE).map_err(tmpl_err)?;
    let mut rows = Vec::with_capacity(epic.events.len() + 1);
    let mut now_done = false;
    let mut left = false;
    for e in &epic.events {
        if !now_done && e.d.as_str() > today {
            rows.push(context! { now => true, date => fmt_date(today) });
            now_done = true;
        }
        left = !left;
        rows.push(context! {
            now => false,
            side => if left { "L" } else { "R" },
            plan => e.plan,
            kind => kind_class(e.k),
            icon => icon(e.k),
            date => fmt_date(&e.d),
            title => e.t.as_str(),
            sub => e.s.as_str(),
        });
    }
    if !now_done {
        rows.push(context! { now => true, date => fmt_date(today) });
    }
    let ms: Vec<_> = epic.events.iter().filter(|e| e.k == EventKind::Ms).collect();
    let status_label = match epic.status {
        EpicStatus::Active => "Active",
        EpicStatus::Paused => "Paused",
        EpicStatus::Done => "Done",
    };
    let status = status_label.to_ascii_lowercase();
    let out = env
        .get_template("main.html")
        .map_err(tmpl_err)?
        .render(context! {
            name => epic.name.as_str(),
            status => status,
            status_label => status_label,
            start => fmt_date(&epic.start),
            end => fmt_date(&epic.end),
            repos => &epic.repos,
            progress => progress(&epic.start, &epic.end, today),
            ms_done => ms.iter().filter(|e| !e.plan).count(),
            ms_total => ms.len(),
            rows => rows,
            notes => &epic.notes,
        })
        .map_err(tmpl_err)?;
    Ok(out)
}

fn tmpl_err(e: minijinja::Error) -> Error {
    Error::Process(format!("main.html template: {e}"))
}

/// Writes `main.html` into the epic folder in one step.
pub(crate) fn write(dir: &Path, html: &str) -> Result<std::path::PathBuf> {
    let p = dir.join(ws::MAIN_HTML);
    ws::atomic_write(&p, html.as_bytes())?;
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fmt_date_formats_and_passes_through() {
        assert_eq!(fmt_date("2027-01-05"), "5 Jan 2027");
        assert_eq!(fmt_date("2026-12-31"), "31 Dec 2026");
        assert_eq!(fmt_date("soon"), "soon");
        assert_eq!(fmt_date(""), "");
    }

    #[test]
    fn progress_matches_the_ui_rules() {
        assert_eq!(progress("2026-12-01", "2027-01-01", "2026-12-01"), 2);
        assert_eq!(progress("2026-12-01", "2026-12-11", "2026-12-06"), 50);
        assert_eq!(progress("2026-12-01", "2026-12-11", "2030-01-01"), 100);
        assert_eq!(progress("2026-12-01", "2026-12-01", "2026-12-01"), 100);
        assert_eq!(progress("2026-12-01", "2026-12-01", "2026-11-01"), 2);
        assert_eq!(progress("", "", "2026-12-01"), 2);
    }

    #[test]
    fn icons_and_classes_cover_every_kind() {
        for k in [
            EventKind::Ms,
            EventKind::Pr,
            EventKind::File,
            EventKind::Ses,
            EventKind::Man,
        ] {
            assert!(icon(k).starts_with('<'));
            assert!(!kind_class(k).is_empty());
        }
    }
}
