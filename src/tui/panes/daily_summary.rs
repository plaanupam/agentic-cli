use chrono::{DateTime, Local};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use ratatui::Frame;

use crate::storage::DailySummaryRow;
use crate::summary::short_sender;

pub fn render(
    frame: &mut Frame,
    area: Rect,
    summaries: &[DailySummaryRow],
    scroll: usize,
    loading: bool,
    status_message: Option<&str>,
    tick: u64,
    focused: bool,
) {
    let spinner = ["|", "/", "-", "\\"][(tick / 2) as usize % 4];
    let title = build_title(summaries, scroll, loading, spinner);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(if focused {
            Style::default().fg(Color::Cyan)
        } else {
            Style::default().fg(Color::Gray)
        })
        .title(title);

    let mut lines: Vec<Line> = Vec::new();
    if let Some(status) = status_message {
        lines.push(Line::styled(
            format!("! {status}"),
            Style::default().fg(Color::Yellow),
        ));
    }

    if summaries.is_empty() {
        if loading {
            lines.push(Line::styled(
                format!("{spinner} Fetching today's emails and generating daily summary..."),
                Style::default().fg(Color::Cyan),
            ));
        } else {
            lines.push(Line::styled(
                "No daily email summaries yet. Press r (or Ctrl-R) to fetch today's emails.",
                Style::default().fg(Color::DarkGray),
            ));
        }
    } else {
        for (idx, row) in summaries.iter().enumerate() {
            if idx > 0 {
                lines.push(Line::from(""));
            }
            let updated = format_local_time(&row.updated_at);
            let email_word = if row.email_count == 1 { "email" } else { "emails" };
            let mut header_spans = vec![
                Span::styled(
                    row.date.clone(),
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("  {} {email_word}", row.email_count),
                    Style::default().fg(Color::White),
                ),
                Span::styled(
                    format!(" ({} unread)", row.unread_count),
                    Style::default().fg(if row.unread_count > 0 {
                        Color::Yellow
                    } else {
                        Color::DarkGray
                    }),
                ),
            ];
            if !updated.is_empty() {
                header_spans.push(Span::styled(
                    format!("  updated {updated}"),
                    Style::default().fg(Color::DarkGray),
                ));
            }
            lines.push(Line::from(header_spans));

            for summary_line in row.summary.lines() {
                let trimmed = summary_line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                lines.push(Line::styled(
                    format!("  {trimmed}"),
                    Style::default().fg(Color::White),
                ));
            }

            if !row.emails.is_empty() {
                for email in &row.emails {
                    let (badge, badge_style) = if email.unread {
                        (
                            "[UNREAD]",
                            Style::default()
                                .fg(Color::Yellow)
                                .add_modifier(Modifier::BOLD),
                        )
                    } else {
                        ("[READ]  ", Style::default().fg(Color::DarkGray))
                    };
                    lines.push(Line::from(vec![
                        Span::raw("  "),
                        Span::styled(badge, badge_style),
                        Span::raw(" "),
                        Span::styled(
                            short_sender(&email.from),
                            Style::default().fg(Color::Green),
                        ),
                        Span::styled(" — ", Style::default().fg(Color::DarkGray)),
                        Span::styled(email.subject.clone(), Style::default().fg(Color::Gray)),
                    ]));
                }
            }
        }
    }

    let scroll_y = scroll.min(u16::MAX as usize) as u16;
    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .wrap(Wrap { trim: false })
            .scroll((scroll_y, 0)),
        area,
    );
}

fn build_title(
    summaries: &[DailySummaryRow],
    scroll: usize,
    loading: bool,
    spinner: &str,
) -> String {
    let mut title = if loading {
        format!("daily summary  {spinner} refreshing...")
    } else if let Some(latest) = summaries.first() {
        let email_word = if latest.email_count == 1 { "email" } else { "emails" };
        format!(
            "daily summary  {} ({} {email_word}, {} unread)  [r] refresh",
            latest.date, latest.email_count, latest.unread_count
        )
    } else {
        "daily summary  [r] refresh".into()
    };
    if scroll > 0 {
        title.push_str(&format!("  scroll {scroll}"));
    }
    title
}

fn format_local_time(rfc3339: &str) -> String {
    DateTime::parse_from_rfc3339(rfc3339)
        .map(|dt| dt.with_timezone(&Local).format("%H:%M").to_string())
        .unwrap_or_default()
}
