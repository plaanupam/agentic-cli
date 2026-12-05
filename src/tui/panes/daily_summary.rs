use chrono::{DateTime, Local};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use ratatui::Frame;

use crate::storage::DailySummaryRow;
use crate::summary::{collect_categories, group_emails_by_category, short_sender};

#[derive(Debug, Clone)]
pub struct CategoryTarget {
    pub rect: Rect,
    pub category: Option<String>,
}

#[derive(Debug, Default, Clone)]
pub struct DailySummaryHitboxes {
    pub targets: Vec<CategoryTarget>,
}

pub fn render(
    frame: &mut Frame,
    area: Rect,
    summaries: &[DailySummaryRow],
    selected_category: Option<&str>,
    scroll: usize,
    loading: bool,
    status_message: Option<&str>,
    tick: u64,
    focused: bool,
) -> DailySummaryHitboxes {
    let mut hitboxes = DailySummaryHitboxes::default();
    let spinner = ["|", "/", "-", "\\"][(tick / 2) as usize % 4];
    let title = build_title(summaries, selected_category, scroll, loading, spinner);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(if focused {
            Style::default().fg(Color::Cyan)
        } else {
            Style::default().fg(Color::Gray)
        })
        .title(title);

    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return hitboxes;
    }

    let categories = collect_categories(summaries);
    let total_emails: usize = summaries.iter().map(|row| row.emails.len()).sum();

    let (body_area, filter_targets) = if !categories.is_empty() && inner.height >= 4 {
        let (filter_lines, rel_targets) = build_filter_bar(
            inner.width,
            total_emails,
            &categories,
            selected_category,
        );
        let filter_rows = (filter_lines.len() as u16).min(inner.height.saturating_sub(2)).max(1);
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(filter_rows),
                Constraint::Length(1),
                Constraint::Min(1),
            ])
            .split(inner);

        frame.render_widget(Paragraph::new(filter_lines), chunks[0]);
        let divider = "─".repeat(chunks[1].width as usize);
        frame.render_widget(
            Paragraph::new(Line::styled(divider, Style::default().fg(Color::DarkGray))),
            chunks[1],
        );

        let abs_targets = rel_targets
            .into_iter()
            .filter(|t| t.rect.y < chunks[0].height)
            .map(|t| CategoryTarget {
                rect: Rect {
                    x: chunks[0].x + t.rect.x,
                    y: chunks[0].y + t.rect.y,
                    width: t.rect.width,
                    height: 1,
                },
                category: t.category,
            })
            .collect();
        (chunks[2], abs_targets)
    } else {
        (inner, Vec::new())
    };
    hitboxes.targets.extend(filter_targets);

    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut header_hits: Vec<(usize, String)> = Vec::new();
    let mut visual_row: usize = 0;
    let body_width = body_area.width.max(1) as usize;

    let push_line = |lines: &mut Vec<Line<'static>>, visual_row: &mut usize, line: Line<'static>| {
        let width = line.width();
        let rows = if width == 0 {
            1
        } else {
            width.div_ceil(body_width)
        };
        lines.push(line);
        *visual_row += rows;
    };

    if let Some(status) = status_message {
        push_line(
            &mut lines,
            &mut visual_row,
            Line::styled(format!("! {status}"), Style::default().fg(Color::Yellow)),
        );
    }

    if summaries.is_empty() {
        if loading {
            push_line(
                &mut lines,
                &mut visual_row,
                Line::styled(
                    format!("{spinner} Fetching today's emails and generating daily summary..."),
                    Style::default().fg(Color::Cyan),
                ),
            );
        } else {
            push_line(
                &mut lines,
                &mut visual_row,
                Line::styled(
                    "No daily email summaries yet. Press r (or Ctrl-R) to fetch today's emails.",
                    Style::default().fg(Color::DarkGray),
                ),
            );
        }
    } else {
        let mut rendered_days = 0usize;
        for row in summaries {
            let grouped = group_emails_by_category(&row.emails, selected_category);
            if selected_category.is_some() && grouped.is_empty() {
                continue;
            }
            if rendered_days > 0 {
                push_line(&mut lines, &mut visual_row, Line::from(""));
            }
            rendered_days += 1;

            let updated = format_local_time(&row.updated_at);
            let (shown_count, shown_unread) = if selected_category.is_some() {
                let count: usize = grouped.iter().map(|(_, items)| items.len()).sum();
                let unread: usize = grouped
                    .iter()
                    .flat_map(|(_, items)| items.iter())
                    .filter(|item| item.unread)
                    .count();
                (count, unread)
            } else {
                (row.email_count, row.unread_count)
            };
            let email_word = if shown_count == 1 { "email" } else { "emails" };
            let mut header_spans = vec![
                Span::styled(
                    row.date.clone(),
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("  {shown_count} {email_word}"),
                    Style::default().fg(Color::White),
                ),
                Span::styled(
                    format!(" ({shown_unread} unread)"),
                    Style::default().fg(if shown_unread > 0 {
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
            push_line(&mut lines, &mut visual_row, Line::from(header_spans));

            if selected_category.is_none() {
                for summary_line in row.summary.lines() {
                    let trimmed = summary_line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    push_line(
                        &mut lines,
                        &mut visual_row,
                        Line::styled(format!("  {trimmed}"), Style::default().fg(Color::White)),
                    );
                }
            }

            for (cat_name, items) in grouped {
                let cat_color = category_color(&cat_name);
                let is_filtered = selected_category
                    .map(|sel| sel.eq_ignore_ascii_case(&cat_name))
                    .unwrap_or(false);
                let mut cat_spans = vec![
                    Span::raw("  "),
                    Span::styled(
                        format!("▸ {cat_name} ({})", items.len()),
                        Style::default()
                            .fg(cat_color)
                            .add_modifier(Modifier::BOLD),
                    ),
                ];
                if is_filtered {
                    cat_spans.push(Span::styled(
                        "  [filtered - click to show all]",
                        Style::default().fg(Color::DarkGray),
                    ));
                }
                header_hits.push((visual_row, cat_name));
                push_line(&mut lines, &mut visual_row, Line::from(cat_spans));

                for email in items {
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
                    push_line(
                        &mut lines,
                        &mut visual_row,
                        Line::from(vec![
                            Span::raw("    "),
                            Span::styled(badge, badge_style),
                            Span::raw(" "),
                            Span::styled(
                                short_sender(&email.from),
                                Style::default().fg(Color::Green),
                            ),
                            Span::styled(" — ", Style::default().fg(Color::DarkGray)),
                            Span::styled(email.subject.clone(), Style::default().fg(Color::Gray)),
                        ]),
                    );
                }
            }
        }

        if rendered_days == 0 {
            if let Some(cat) = selected_category {
                push_line(
                    &mut lines,
                    &mut visual_row,
                    Line::styled(
                        format!("No emails in category \"{cat}\". Click [All] or press 0 to clear filter."),
                        Style::default().fg(Color::DarkGray),
                    ),
                );
            }
        }
    }

    for (row_idx, cat_name) in header_hits {
        if row_idx >= scroll {
            let rel_y = row_idx - scroll;
            if rel_y < body_area.height as usize {
                hitboxes.targets.push(CategoryTarget {
                    rect: Rect {
                        x: body_area.x,
                        y: body_area.y + rel_y as u16,
                        width: body_area.width,
                        height: 1,
                    },
                    category: Some(cat_name),
                });
            }
        }
    }

    let scroll_y = scroll.min(u16::MAX as usize) as u16;
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .scroll((scroll_y, 0)),
        body_area,
    );

    hitboxes
}

fn build_filter_bar(
    max_width: u16,
    total_emails: usize,
    categories: &[(String, usize)],
    selected: Option<&str>,
) -> (Vec<Line<'static>>, Vec<CategoryTarget>) {
    let width = max_width.max(1) as usize;
    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut targets: Vec<CategoryTarget> = Vec::new();

    let mut cur_spans: Vec<Span<'static>> = vec![Span::styled(
        "Filter: ",
        Style::default().fg(Color::DarkGray),
    )];
    let mut cur_x: usize = 8;
    let mut cur_y: u16 = 0;

    let mut pills: Vec<(Option<String>, String, Color, bool)> = Vec::new();
    pills.push((
        None,
        format!("[All ({total_emails})]"),
        Color::Cyan,
        selected.is_none(),
    ));
    for (name, count) in categories {
        let is_selected = selected
            .map(|s| s.eq_ignore_ascii_case(name))
            .unwrap_or(false);
        pills.push((
            Some(name.clone()),
            format!("[{name} ({count})]"),
            category_color(name),
            is_selected,
        ));
    }

    for (cat_opt, label, color, is_selected) in pills {
        let label_len = label.chars().count();
        let need_gap = cur_x > 8;
        let gap = if need_gap { 1 } else { 0 };
        if cur_x + gap + label_len > width && cur_x > 0 {
            lines.push(Line::from(cur_spans));
            cur_spans = Vec::new();
            cur_x = 0;
            cur_y += 1;
        } else if need_gap {
            cur_spans.push(Span::raw(" "));
            cur_x += 1;
        }
        let style = if is_selected {
            Style::default()
                .bg(color)
                .fg(Color::Black)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(color)
        };
        let pill_width = label_len.min(width.saturating_sub(cur_x)) as u16;
        if pill_width > 0 {
            targets.push(CategoryTarget {
                rect: Rect {
                    x: cur_x as u16,
                    y: cur_y,
                    width: pill_width,
                    height: 1,
                },
                category: cat_opt,
            });
        }
        cur_spans.push(Span::styled(label, style));
        cur_x += label_len;
    }

    if !cur_spans.is_empty() {
        lines.push(Line::from(cur_spans));
    }
    (lines, targets)
}

pub fn category_color(category: &str) -> Color {
    match category.to_ascii_lowercase().as_str() {
        "urgent" => Color::Red,
        "action" => Color::Yellow,
        "finance" => Color::Green,
        "work" => Color::Cyan,
        "updates" => Color::Blue,
        "promotions" => Color::Magenta,
        "personal" => Color::LightCyan,
        _ => Color::White,
    }
}

fn build_title(
    summaries: &[DailySummaryRow],
    selected_category: Option<&str>,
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
    if let Some(cat) = selected_category {
        title.push_str(&format!("  filter:{cat}"));
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_bar_builds_click_targets_for_all_and_categories() {
        let cats = vec![
            ("Urgent".to_string(), 1),
            ("Finance".to_string(), 2),
            ("Work".to_string(), 3),
        ];
        let (lines, targets) = build_filter_bar(100, 6, &cats, Some("Finance"));
        assert_eq!(lines.len(), 1);
        assert_eq!(targets.len(), 4);
        assert_eq!(targets[0].category, None);
        assert_eq!(targets[1].category.as_deref(), Some("Urgent"));
        assert_eq!(targets[2].category.as_deref(), Some("Finance"));
        assert_eq!(targets[3].category.as_deref(), Some("Work"));
        assert!(targets[0].rect.x < targets[1].rect.x);
        assert!(targets[1].rect.x < targets[2].rect.x);
    }
}
