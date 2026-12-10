//! Rendu du recapitulatif (PRD 9.5) : sujet, HTML (tableaux + styles inline, compatible Gmail) et texte brut.
use chrono::{Datelike, NaiveDate, Weekday};
use serde::Serialize;

#[derive(Debug, Clone, Default)]
pub struct DTask {
    pub title: String,
    pub project: String,
    pub color: String,
    pub priority: i64,
    pub due: Option<String>,
    pub estimate_min: Option<i64>,
}

#[derive(Debug, Clone, Default)]
pub struct DNote {
    pub title: String,
    pub project: String,
    pub summary: String,
}

/// Contenu deja filtre (sections et projets choisis) : une section desactivee est simplement vide.
#[derive(Debug, Clone, Default)]
pub struct DigestData {
    pub date: NaiveDate,
    pub english: bool,
    pub overdue: Vec<DTask>,
    pub today: Vec<DTask>,
    pub upcoming: Vec<DTask>,
    pub ai_created: Vec<DTask>,
    pub notes_yesterday: Vec<DNote>,
    pub errors: Vec<DNote>,
    pub show_stats: bool,
    pub done_yesterday: i64,
    pub notes_captured_yesterday: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Rendered {
    pub subject: String,
    pub html: String,
    pub text: String,
    pub task_count: i64,
    pub is_empty: bool,
}

impl DigestData {
    /// Nombre de taches annoncees dans l'objet : en retard + du jour.
    pub fn task_count(&self) -> i64 {
        (self.overdue.len() + self.today.len()) as i64
    }
    pub fn is_empty(&self) -> bool {
        self.overdue.is_empty()
            && self.today.is_empty()
            && self.upcoming.is_empty()
            && self.ai_created.is_empty()
            && self.notes_yesterday.is_empty()
            && self.errors.is_empty()
            && !(self.show_stats && (self.done_yesterday > 0 || self.notes_captured_yesterday > 0))
    }
}

const DAYS_FR: [&str; 7] = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
const DAYS_EN: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS_FR: [&str; 12] =
    ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
const MONTHS_EN: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

fn weekday_idx(w: Weekday) -> usize {
    w.num_days_from_monday() as usize
}

/// "mardi 21 octobre 2026" / "Tuesday 21 October 2026"
pub fn long_date(d: NaiveDate, en: bool) -> String {
    let (days, months) = if en { (&DAYS_EN, &MONTHS_EN) } else { (&DAYS_FR, &MONTHS_FR) };
    format!("{} {} {} {}", days[weekday_idx(d.weekday())], d.day(), months[d.month0() as usize], d.year())
}

fn short_date(iso: &str, en: bool) -> String {
    let Ok(d) = NaiveDate::parse_from_str(iso, "%Y-%m-%d") else { return iso.to_string() };
    let (days, months) = if en { (&DAYS_EN, &MONTHS_EN) } else { (&DAYS_FR, &MONTHS_FR) };
    let day: String = days[weekday_idx(d.weekday())].chars().take(3).collect();
    let month: String = months[d.month0() as usize].chars().take(4).collect();
    format!("{} {} {}", day, d.day(), month)
}

pub fn subject(d: NaiveDate, count: i64, en: bool) -> String {
    if en {
        format!("ai-note — Your day, {} ({} task{})", long_date(d, true), count, if count == 1 { "" } else { "s" })
    } else {
        format!("ai-note — Ta journée du {} ({} tâche{})", long_date(d, false), count, if count > 1 { "s" } else { "" })
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn safe_color(c: &str) -> &str {
    if c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit()) { c } else { "#6366f1" }
}

fn prio_label(p: i64, en: bool) -> &'static str {
    match (p, en) {
        (1, false) => "Urgente",
        (2, false) => "Haute",
        (3, false) => "Normale",
        (_, false) => "Faible",
        (1, true) => "Urgent",
        (2, true) => "High",
        (3, true) => "Normal",
        (_, true) => "Low",
    }
}

fn task_meta(t: &DTask, en: bool) -> String {
    let mut parts = vec![t.project.clone(), prio_label(t.priority, en).to_string()];
    if let Some(d) = &t.due {
        parts.push(short_date(d, en));
    }
    if let Some(m) = t.estimate_min {
        parts.push(format!("{m} min"));
    }
    parts.join(" · ")
}

/// Ligne affichee : (titre, sous-titre, couleur de projet ou vide).
type Row = (String, String, String);

struct Block {
    title: String,
    rows: Vec<Row>,
}

/// Sections non vides, dans l'ordre du PRD.
fn blocks(d: &DigestData) -> Vec<Block> {
    let en = d.english;
    let tr = |fr: &str, e: &str| if en { e.to_string() } else { fr.to_string() };
    let tasks = |v: &[DTask]| v.iter().map(|t| (t.title.clone(), task_meta(t, en), t.color.clone())).collect::<Vec<Row>>();
    let notes = |v: &[DNote], with_summary: bool| {
        v.iter()
            .map(|n| {
                let sub = if with_summary && !n.summary.is_empty() { format!("{} — {}", n.project, n.summary) } else { n.project.clone() };
                (n.title.clone(), sub, String::new())
            })
            .collect::<Vec<Row>>()
    };
    let mut out = Vec::new();
    let mut push = |title: String, rows: Vec<Row>| {
        if !rows.is_empty() {
            out.push(Block { title, rows });
        }
    };
    push(tr("Tâches en retard", "Overdue tasks"), tasks(&d.overdue));
    push(tr("Tâches du jour", "Today's tasks"), tasks(&d.today));
    push(tr("Échéances des 7 prochains jours", "Deadlines in the next 7 days"), tasks(&d.upcoming));
    push(tr("Tâches créées par l'IA", "Tasks created by AI"), tasks(&d.ai_created));
    push(tr("Notes capturées hier", "Notes captured yesterday"), notes(&d.notes_yesterday, true));
    push(tr("Notes en erreur IA à relancer", "Notes with AI errors to retry"), notes(&d.errors, false));
    if d.show_stats && (d.done_yesterday > 0 || d.notes_captured_yesterday > 0) {
        let line = if en {
            format!("{} task(s) completed · {} note(s) captured", d.done_yesterday, d.notes_captured_yesterday)
        } else {
            format!("{} tâche(s) terminée(s) · {} note(s) capturée(s)", d.done_yesterday, d.notes_captured_yesterday)
        };
        push(tr("Hier en chiffres", "Yesterday in numbers"), vec![(line, String::new(), String::new())]);
    }
    out
}

pub fn render(d: &DigestData) -> Rendered {
    let en = d.english;
    let count = d.task_count();
    let subject = subject(d.date, count, en);
    let bl = blocks(d);

    let mut html = String::new();
    html.push_str(&format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"></head>\
<body style=\"margin:0;padding:0;background:#f4f4f5;\">\
<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" style=\"background:#f4f4f5;\"><tr><td align=\"center\" style=\"padding:24px 12px;\">\
<table role=\"presentation\" width=\"600\" cellpadding=\"0\" cellspacing=\"0\" style=\"width:100%;max-width:600px;background:#ffffff;border:1px solid #e4e4e7;border-radius:12px;font-family:-apple-system,'Segoe UI',Roboto,Helvetica,Arial,sans-serif;color:#18181b;\">\
<tr><td style=\"padding:24px 28px 8px 28px;\"><div style=\"font-size:12px;font-weight:600;letter-spacing:.06em;text-transform:uppercase;color:#4f46e5;\">ai-note</div>\
<div style=\"font-size:22px;font-weight:600;margin-top:6px;\">{}</div>\
<div style=\"font-size:14px;color:#52525b;margin-top:4px;\">{}</div></td></tr>",
        if en { "en" } else { "fr" },
        if en { "Your day" } else { "Ta journée" },
        esc(&long_date(d.date, en)),
    ));
    if bl.is_empty() {
        html.push_str(&format!(
            "<tr><td style=\"padding:16px 28px;font-size:14px;color:#52525b;\">{}</td></tr>",
            if en { "Nothing planned for today." } else { "Rien de prévu aujourd'hui." }
        ));
    }
    for b in &bl {
        html.push_str(&format!(
            "<tr><td style=\"padding:20px 28px 4px 28px;font-size:13px;font-weight:600;color:#3f3f46;\">{} <span style=\"color:#a1a1aa;font-weight:500;\">({})</span></td></tr><tr><td style=\"padding:0 28px;\">\
<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\">",
            esc(&b.title),
            b.rows.len()
        ));
        for (title, sub, color) in &b.rows {
            let dot = if color.is_empty() {
                String::new()
            } else {
                format!("<span style=\"display:inline-block;width:8px;height:8px;border-radius:4px;background:{};margin-right:8px;\"></span>", safe_color(color))
            };
            let sub_html = if sub.is_empty() {
                String::new()
            } else {
                format!("<div style=\"font-size:12px;color:#71717a;margin-top:2px;\">{}</div>", esc(sub))
            };
            html.push_str(&format!(
                "<tr><td style=\"padding:8px 0;border-top:1px solid #f4f4f5;font-size:14px;line-height:20px;\">{dot}{}{sub_html}</td></tr>",
                esc(title),
            ));
        }
        html.push_str("</table></td></tr>");
    }
    html.push_str(&format!(
        "<tr><td style=\"padding:24px 28px;font-size:11px;color:#a1a1aa;\">{}</td></tr></table></td></tr></table></body></html>",
        if en { "Sent by ai-note. Change this digest in Settings → Notifications." } else { "Envoyé par ai-note. Réglages : Paramètres → Notifications." }
    ));

    let mut text = format!("{}\n{}\n", subject, "=".repeat(subject.chars().count().min(60)));
    if bl.is_empty() {
        text.push_str(if en { "\nNothing planned for today.\n" } else { "\nRien de prévu aujourd'hui.\n" });
    }
    for b in &bl {
        text.push_str(&format!("\n{} ({})\n", b.title.to_uppercase(), b.rows.len()));
        for (title, sub, _) in &b.rows {
            let sub = if sub.is_empty() { String::new() } else { format!(" [{sub}]") };
            text.push_str(&format!("- {title}{sub}\n"));
        }
    }

    Rendered { subject, html, text, task_count: count, is_empty: d.is_empty() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(title: &str) -> DTask {
        DTask { title: title.into(), project: "Perso".into(), color: "#ff0000".into(), priority: 2, due: Some("2026-10-22".into()), estimate_min: Some(30) }
    }

    fn data() -> DigestData {
        DigestData { date: NaiveDate::from_ymd_opt(2026, 10, 21).unwrap(), ..Default::default() }
    }

    #[test]
    fn french_subject() {
        let day = NaiveDate::from_ymd_opt(2026, 10, 21).unwrap();
        assert_eq!(subject(day, 5, false), "ai-note — Ta journée du mercredi 21 octobre 2026 (5 tâches)");
        assert!(subject(day, 1, false).ends_with("(1 tâche)"));
        assert_eq!(subject(day, 2, true), "ai-note — Your day, Wednesday 21 October 2026 (2 tasks)");
    }

    #[test]
    fn sections_ordered_and_hidden_when_empty() {
        let mut d = data();
        assert!(d.is_empty());
        d.today = vec![task("Appeler Marc <b>")];
        d.overdue = vec![task("Facture")];
        d.errors = vec![DNote { title: "Note X".into(), project: "Perso".into(), summary: String::new() }];
        let r = render(&d);
        assert!(!r.is_empty);
        assert_eq!(r.task_count, 2);
        let (a, b, c) = (r.text.find("TÂCHES EN RETARD"), r.text.find("TÂCHES DU JOUR"), r.text.find("NOTES EN ERREUR"));
        assert!(a.unwrap() < b.unwrap() && b.unwrap() < c.unwrap());
        assert!(!r.text.contains("ÉCHÉANCES"));
        assert!(r.html.contains("Appeler Marc &lt;b&gt;"));
        assert!(!r.html.contains("Échéances des 7"));
    }

    #[test]
    fn stats_only_is_not_empty() {
        let mut d = data();
        d.show_stats = true;
        assert!(d.is_empty());
        d.done_yesterday = 2;
        assert!(!d.is_empty());
        assert!(render(&d).text.contains("2 tâche(s) terminée(s)"));
    }
}
