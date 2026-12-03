//! Rendering of the dashboard. Pure over `App`; no terminal handling.

use std::time::Instant;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::ui::app::{App, Cached, Report, RowId, Screen};

mod dashboard;
mod feature;
mod overlay;
use dashboard::{SPINNER, render_list, render_status};

pub const MIN_WIDTH: u16 = 60;
pub const MIN_HEIGHT: u16 = 12;

/// Key legends as `(key, description)` pairs; `legend_line` styles the key
/// bold and the description dim. The rendered text is exactly the
/// pairs joined by two spaces, with one leading space. These show only the
/// frequent keys so both fit the minimum width; `?` lists them all.
const LEGEND: &[(&str, &str)] = &[
    ("↑↓/jk", "select"),
    ("⏎", "open"),
    ("n", "new"),
    ("?", "help"),
    ("q", "quit"),
];
const FEATURE_LEGEND: &[(&str, &str)] = &[
    ("↑↓/jk", "role"),
    ("c", "copy"),
    ("z", "freeze"),
    ("f", "finish"),
    ("?", "help"),
    ("Esc", "back"),
];
/// The feature legend with the cursor on a change in review: `V` acts, and
/// takes the place of `z` to fit the minimum width.
const REVIEW_LEGEND: &[(&str, &str)] = &[
    ("↑↓/jk", "role"),
    ("c", "copy"),
    ("V", "viewed"),
    ("f", "finish"),
    ("?", "help"),
    ("Esc", "back"),
];
/// The feature legend with the cursor on a frozen row (`frozen_sha` set),
/// where `u` and `Z` act. It trades `↑↓/jk` and `f` for them to fit the
/// minimum width; `?` still lists every key.
const FROZEN_LEGEND: &[(&str, &str)] = &[
    ("c", "copy"),
    ("z", "freeze"),
    ("u", "unfreeze"),
    ("Z", "refreeze"),
    ("?", "help"),
    ("Esc", "back"),
];

/// ` k desc  k desc …`: keys bold, descriptions dim. Shared with the
/// overlay key lines.
pub(super) fn legend_line<K: AsRef<str>, D: AsRef<str>>(entries: &[(K, D)]) -> Line<'static> {
    let mut spans = vec![Span::raw(" ")];
    for (i, (key, desc)) in entries.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw("  "));
        }
        spans.push(Span::styled(
            key.as_ref().to_string(),
            Style::new().add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(
            format!(" {}", desc.as_ref()),
            Style::new().add_modifier(Modifier::DIM),
        ));
    }
    Line::from(spans)
}

pub fn render(app: &App, frame: &mut Frame) {
    let area = frame.area();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        frame.render_widget(Paragraph::new("terminal too small"), area);
        return;
    }
    let [header, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(area);

    render_header(app, frame, header);
    match &app.screen {
        Screen::Dashboard => {
            let list_width = (area.width / 3).clamp(20, 36);
            let [list, status] =
                Layout::horizontal([Constraint::Length(list_width), Constraint::Min(0)])
                    .areas(body);
            render_list(app, frame, list);
            render_status(app, frame, status);
        }
        Screen::Feature { .. } => feature::render_feature(app, frame, body),
    }
    render_footer(app, frame, footer);
    overlay::render_overlay(app, frame, area);
}

fn render_header(app: &App, frame: &mut Frame, area: Rect) {
    let (left, right) = match &app.screen {
        Screen::Feature { name, .. } => {
            let checkout = app
                .feature_report()
                .map(|(_, report)| report.checkout.clone())
                .or_else(|| {
                    app.rows
                        .iter()
                        .find(|r| r.id == RowId::Feature(name.clone()))
                        .and_then(|r| r.summary.as_ref())
                        .map(|s| s.checkout.clone())
                })
                .unwrap_or_default();
            (format!(" hub: {}  ▸ {name}", app.hub_name), checkout)
        }
        Screen::Dashboard => {
            let branch = match app.cache.get(&RowId::Base) {
                Some(Cached {
                    report: Report::Base(base),
                    ..
                }) => base
                    .rows
                    .first()
                    .map(|hub| hub.branch.clone())
                    .unwrap_or_default(),
                _ => String::new(),
            };
            (format!(" hub: {}", app.hub_name), branch)
        }
    };
    let [left_area, right_area] = Layout::horizontal([
        Constraint::Min(0),
        Constraint::Length(right.chars().count() as u16 + 1),
    ])
    .areas(area);
    let bold = Style::new().add_modifier(Modifier::BOLD);
    frame.render_widget(Paragraph::new(left).style(bold), left_area);
    frame.render_widget(Paragraph::new(right).style(bold), right_area);
}

fn render_footer(app: &App, frame: &mut Frame, area: Rect) {
    let now = Instant::now();
    let line = match &app.footer {
        Some(f) if f.visible(now) => {
            let style = if f.is_error {
                Style::new().fg(Color::Red)
            } else {
                Style::new().fg(Color::Green)
            };
            Line::styled(format!(" {}", f.text.replace('\n', "; ")), style)
        }
        _ => match &app.running {
            Some(action) => Line::styled(
                format!(
                    " running: {action}… {}",
                    SPINNER[app.spinner % SPINNER.len()]
                ),
                Style::new().add_modifier(Modifier::DIM),
            ),
            None if app.reviews_in_flight => Line::styled(
                format!(
                    " reading review state… {}",
                    SPINNER[app.spinner % SPINNER.len()]
                ),
                Style::new().add_modifier(Modifier::DIM),
            ),
            None => match &app.screen {
                Screen::Dashboard => legend_line(LEGEND),
                Screen::Feature { .. }
                    if app
                        .selected_role_row()
                        .is_some_and(|r| r.frozen_sha.is_some()) =>
                {
                    legend_line(FROZEN_LEGEND)
                }
                Screen::Feature { .. }
                    if app
                        .selected_role_row()
                        .is_some_and(|r| r.stage == "review" && r.review_url.is_some()) =>
                {
                    legend_line(REVIEW_LEGEND)
                }
                Screen::Feature { .. } => legend_line(FEATURE_LEGEND),
            },
        },
    };
    frame.render_widget(Paragraph::new(line), area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    use crate::ui::app::{Action, Event, Footer, Overlay, Preview, Tone};
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use hub::error::HubError;
    use hub::feature::{Feature, FeatureStatus, Stage};
    use hub::ops::list::{FeatureSummary, RoleSummary};
    use hub::ops::status::{BaseStatusReport, StatusReport, StatusRow};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn lines(width: u16, height: u16, app: &App) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|f| render(app, f)).unwrap();
        let buffer = terminal.backend().buffer();
        buffer
            .content
            .chunks(width as usize)
            .map(|row| {
                row.iter()
                    .map(|c| c.symbol())
                    .collect::<String>()
                    .trim_end()
                    .to_string()
            })
            .collect()
    }

    fn joined(lines: &[String]) -> String {
        lines.join("\n")
    }

    /// The rendered buffer as one whitespace-collapsed string, with the box
    /// glyphs dropped, so a sentence that wrapped over several rows can be
    /// matched whole.
    fn flatten(lines: &[String]) -> String {
        lines
            .iter()
            .map(|l| l.replace(['│', '┌', '┐', '└', '┘', '─'], " "))
            .collect::<Vec<_>>()
            .join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The style of the first cell of the first occurrence of `needle` in
    /// the rendered buffer, scanning row by row.
    fn find_style(width: u16, height: u16, app: &App, needle: &str) -> Style {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|f| render(app, f)).unwrap();
        let buffer = terminal.backend().buffer();
        for row in buffer.content.chunks(width as usize) {
            let text: String = row.iter().map(|c| c.symbol()).collect();
            if let Some(byte_idx) = text.find(needle) {
                let char_idx = text[..byte_idx].chars().count();
                return row[char_idx].style();
            }
        }
        panic!("substring {needle:?} not found in the rendered buffer");
    }

    fn row(role: &str, branch: &str, stage: &str, dirty: bool, hint: Option<&str>) -> StatusRow {
        StatusRow {
            role: role.into(),
            branch: branch.into(),
            stage: stage.into(),
            path: PathBuf::from(format!("/wt/{role}/{branch}")),
            exists: true,
            registered: true,
            branch_matches: true,
            dirty,
            ahead: Some(0),
            behind: Some(0),
            base: None,
            custom_base: false,
            base_behind: None,
            base_ahead: None,
            hint: hint.map(str::to_string),
            review_url: None,
            review: None,
            frozen_sha: None,
            base_moved: None,
            drift: dirty,
        }
    }

    fn summary(name: &str, status: FeatureStatus) -> FeatureSummary {
        FeatureSummary {
            name: name.into(),
            checkout: format!("acme-{name}"),
            status,
            highlighted: false,
            roles: vec![
                RoleSummary {
                    role: "api".into(),
                    branch: "x".into(),
                    stage: Stage::Review,
                    review: None,
                    viewed_quiet: false,
                },
                RoleSummary {
                    role: "ui".into(),
                    branch: "y".into(),
                    stage: Stage::Working,
                    review: None,
                    viewed_quiet: false,
                },
            ],
            frozen: Vec::new(),
        }
    }

    fn app() -> App {
        let mut a = App::new(
            "acme",
            vec![
                summary("suspense", FeatureStatus::Open),
                summary("old", FeatureStatus::Finished),
            ],
        );
        a.show_finished = true;
        a.rebuild_rows(None);
        a
    }

    #[test]
    fn features_pane_omits_roles_whose_last_change_is_merged() {
        let mut s = summary("suspense", FeatureStatus::Open);
        s.roles.push(RoleSummary {
            role: "bff".into(),
            branch: "z".into(),
            stage: Stage::Merged,
            review: None,
            viewed_quiet: false,
        });
        let a = App::new("acme", vec![s]);
        let rows = lines(100, 30, &a);
        let text = joined(&rows);
        // List pane is 33 wide at 100 columns: the stage ends at its right border.
        assert!(
            rows.iter()
                .any(|l| l.contains("  api ") && l.contains("review│")),
            "{text}"
        );
        assert!(
            rows.iter()
                .any(|l| l.contains("  ui ") && l.contains("working│")),
            "{text}"
        );
        assert!(!text.contains("bff"), "merged role listed: {text}");
    }

    fn deliver(app: &mut App, row: RowId, report: Report) {
        let effects = app.request_selected();
        let r#gen = match &effects[..] {
            [crate::ui::app::Effect::Request { r#gen, .. }] => *r#gen,
            other => panic!("unexpected effects {other:?}"),
        };
        app.update(Event::Report {
            row,
            r#gen,
            result: Ok(report),
        });
    }

    #[test]
    fn base_selected_with_a_report_shows_header_list_and_table() {
        let mut a = app();
        deliver(
            &mut a,
            RowId::Base,
            Report::Base(BaseStatusReport {
                hub: "acme".into(),
                rows: vec![
                    row("hub", "main", "-", false, None),
                    row("api", "master", "-", true, None),
                ],
                warnings: vec!["fetch failed for ui".into()],
                fetched: true,
                drift: true,
            }),
        );
        let out = lines(100, 30, &a);
        let text = joined(&out);
        assert!(out[0].contains("hub: acme"), "{}", out[0]);
        assert!(
            out[0].contains("main"),
            "header shows the hub branch: {}",
            out[0]
        );
        assert!(text.contains("features"));
        assert!(text.contains("▸ base"));
        assert!(text.contains("suspense"));
        assert!(
            out.iter()
                .any(|l| l.contains("  api ") && l.contains("review│"))
        );
        assert!(text.contains("old  finished"));
        assert!(text.contains("status: base"));
        assert!(text.contains("ROLE"));
        assert!(text.contains("dirty"));
        assert!(text.contains("warning: fetch failed for ui"));
        assert!(text.contains("refreshed 0s ago"));
        assert!(out.last().unwrap().contains("q quit"));
    }

    #[test]
    fn feature_selected_shows_hints_attach_line_and_spinner_while_refreshing() {
        let mut a = app();
        a.update(Event::Key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('j'),
            crossterm::event::KeyModifiers::NONE,
        )));
        // The move already requested gen 1; deliver it directly.
        a.update(Event::Report {
            row: RowId::Feature("suspense".into()),
            r#gen: 1,
            result: Ok(Report::Feature {
                feature: Feature::new("suspense", "acme-suspense"),
                report: StatusReport {
                    feature: "suspense".into(),
                    checkout: "acme-suspense".into(),
                    status: FeatureStatus::Open,
                    rows: vec![row(
                        "api",
                        "feature/x",
                        "review",
                        false,
                        Some("looks merged"),
                    )],
                    warnings: vec![],
                    fetched: true,
                    drift: false,
                },
            }),
        });
        let text = joined(&lines(100, 30, &a));
        assert!(text.contains("status: suspense"));
        assert!(text.contains("! api: looks merged"));
        assert!(text.contains("Attach with: tmux attach -t acme-suspense"));
        assert!(!text.contains("refreshing"));
        a.request_selected();
        let text = joined(&lines(100, 30, &a));
        assert!(
            text.contains("refreshing…"),
            "spinner while in flight: {text}"
        );
        assert!(text.contains("ROLE"), "cached table still shown");
    }

    #[test]
    fn tmux_off_hides_the_attach_line() {
        let mut a = app();
        a.tmux_on = false;
        a.update(Event::Key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('j'),
            crossterm::event::KeyModifiers::NONE,
        )));
        a.update(Event::Report {
            row: RowId::Feature("suspense".into()),
            r#gen: 1,
            result: Ok(Report::Feature {
                feature: Feature::new("suspense", "acme-suspense"),
                report: StatusReport {
                    feature: "suspense".into(),
                    checkout: "acme-suspense".into(),
                    status: FeatureStatus::Open,
                    rows: vec![row(
                        "api",
                        "feature/x",
                        "review",
                        false,
                        Some("looks merged"),
                    )],
                    warnings: vec![],
                    fetched: true,
                    drift: false,
                },
            }),
        });
        let text = joined(&lines(100, 30, &a));
        assert!(text.contains("status: suspense"), "{text}");
        assert!(!text.contains("Attach with"), "{text}");
    }

    #[test]
    fn no_cache_shows_only_the_spinner_and_errors_replace_the_table() {
        let mut a = app();
        a.request_selected();
        let text = joined(&lines(100, 30, &a));
        assert!(text.contains("refreshing…"));
        assert!(!text.contains("ROLE"));
        a.update(Event::Report {
            row: RowId::Base,
            r#gen: 1,
            result: Err(HubError::Precondition(
                "clone for role 'api' is missing".into(),
            )),
        });
        let text = joined(&lines(100, 30, &a));
        assert!(text.contains("clone for role 'api' is missing"));
        assert!(!text.contains("ROLE"));
    }

    #[test]
    fn footer_shows_a_message_then_the_legend() {
        let mut a = app();
        a.footer = Some(Footer {
            text: "Opened /w/x.code-workspace".into(),
            is_error: false,
            at: Instant::now(),
        });
        let out = lines(100, 30, &a);
        assert!(out.last().unwrap().contains("Opened /w/x.code-workspace"));
        a.footer.as_mut().unwrap().at = Instant::now() - std::time::Duration::from_secs(5);
        let out = lines(100, 30, &a);
        assert!(out.last().unwrap().contains("q quit"));
    }

    #[test]
    fn footer_shows_the_running_action() {
        let mut a = app();
        a.running = Some(Action::Finish {
            feature: "suspense".into(),
            force: false,
        });
        let out = lines(100, 30, &a);
        assert!(
            out.last().unwrap().contains("running: finish suspense…"),
            "{}",
            out.last().unwrap()
        );
    }

    #[test]
    fn footer_shows_a_running_review_read_with_a_spinner() {
        let mut a = app();
        a.reviews_in_flight = true;
        let out = lines(100, 30, &a);
        let footer = out.last().unwrap();
        assert!(
            footer.contains(&format!("reading review state… {}", SPINNER[0])),
            "{footer}"
        );
    }

    #[test]
    fn feature_view_shows_roles_review_url_and_its_legend() {
        let mut a = crate::ui::app::feature::tests::on_feature();
        let Report::Feature {
            mut feature,
            report,
        } = crate::ui::app::feature::tests::suspense()
        else {
            unreachable!()
        };
        feature.changes[0].review_url = Some("https://gitlab.example/mr/1".into());
        a.update(Event::Report {
            row: RowId::Feature("suspense".into()),
            r#gen: 2,
            result: Ok(Report::Feature { feature, report }),
        });
        let out = lines(100, 30, &a);
        let text = joined(&out);
        assert!(out[0].contains("hub: acme  ▸ suspense"), "{}", out[0]);
        assert!(out[0].contains("acme-suspense"), "{}", out[0]);
        assert!(text.contains(" roles "), "{text}");
        assert!(
            text.contains("▸ api"),
            "cursor on the first change row: {text}"
        );
        assert!(text.contains("hub"), "hub row still listed: {text}");
        assert!(
            text.contains("review: https://gitlab.example/mr/1"),
            "{text}"
        );
        assert!(
            text.contains("Attach with: tmux attach -t acme-suspense"),
            "{text}"
        );
        assert!(
            out.last().unwrap().contains("Esc back"),
            "{}",
            out.last().unwrap()
        );
        assert!(
            !text.contains("features"),
            "no list pane on the feature view: {text}"
        );
    }

    #[test]
    fn feature_view_lists_open_changes_above_merged_with_the_cursor_on_the_open_one() {
        let a =
            crate::ui::app::feature::tests::on_report(crate::ui::app::feature::tests::reopened());
        let out = lines(100, 30, &a);
        let open = out.iter().position(|l| l.contains("feature/x")).unwrap();
        let merged = out.iter().position(|l| l.contains("old-api")).unwrap();
        assert!(open < merged, "open row above merged: {}", joined(&out));
        assert!(
            out[open].contains("▸"),
            "cursor on the open row: {}",
            out[open]
        );
        assert!(!out[merged].contains("▸"), "{}", out[merged]);
    }

    #[test]
    fn dashboard_status_pane_lists_open_changes_above_merged() {
        let mut a = App::new(
            "acme",
            vec![crate::ui::app::feature::tests::summary_of("suspense")],
        );
        a.update(Event::Key(KeyEvent::new(
            KeyCode::Char('j'),
            KeyModifiers::NONE,
        )));
        a.update(Event::Report {
            row: RowId::Feature("suspense".into()),
            r#gen: 1,
            result: Ok(crate::ui::app::feature::tests::reopened()),
        });
        let out = lines(100, 30, &a);
        let open = out.iter().position(|l| l.contains("feature/x")).unwrap();
        let merged = out.iter().position(|l| l.contains("old-api")).unwrap();
        assert!(open < merged, "{}", joined(&out));
    }

    #[test]
    fn feature_view_renders_a_long_branch_whole() {
        let mut a = crate::ui::app::feature::tests::on_feature();
        let Report::Feature {
            mut feature,
            mut report,
        } = crate::ui::app::feature::tests::suspense()
        else {
            unreachable!()
        };
        let branch = "acmeOrders/field-feedback-9_13-10-fix"; // 37 chars, over the old cap
        feature.changes[0].branch = branch.into();
        report.rows[1].branch = branch.into();
        a.update(Event::Report {
            row: RowId::Feature("suspense".into()),
            r#gen: 2,
            result: Ok(Report::Feature { feature, report }),
        });
        let text = joined(&lines(100, 30, &a));
        assert!(text.contains(branch), "branch truncated: {text}");
    }

    #[test]
    fn legend_keys_are_bold_and_descriptions_dim() {
        let a = app();
        let out = lines(100, 30, &a);
        assert_eq!(
            out.last().unwrap(),
            " ↑↓/jk select  ⏎ open  n new  ? help  q quit"
        );
        assert!(
            find_style(100, 30, &a, "q quit")
                .add_modifier
                .contains(Modifier::BOLD)
        );
        assert!(
            !find_style(100, 30, &a, "q quit")
                .add_modifier
                .contains(Modifier::DIM)
        );
        assert!(
            find_style(100, 30, &a, "quit")
                .add_modifier
                .contains(Modifier::DIM)
        );
        assert!(
            !find_style(100, 30, &a, "quit")
                .add_modifier
                .contains(Modifier::BOLD)
        );
    }

    #[test]
    fn footers_fit_the_minimum_width_verbatim() {
        let a = app();
        let out = lines(MIN_WIDTH, 30, &a);
        assert_eq!(
            out.last().unwrap(),
            " ↑↓/jk select  ⏎ open  n new  ? help  q quit"
        );
        let a = crate::ui::app::feature::tests::on_feature();
        let out = lines(MIN_WIDTH, 30, &a);
        assert_eq!(
            out.last().unwrap(),
            " ↑↓/jk role  c copy  z freeze  f finish  ? help  Esc back"
        );
    }

    #[test]
    fn help_overlay_lists_every_key_for_the_screen() {
        let mut a = app();
        a.update(Event::Key(KeyEvent::new(
            KeyCode::Char('?'),
            KeyModifiers::NONE,
        )));
        let text = flatten(&lines(100, 30, &a));
        assert!(text.contains("keys"), "title: {text}");
        assert!(text.contains("a show or hide finished features"), "{text}");
        assert!(text.contains("? this help"), "{text}");
        assert!(text.contains("? close Esc close"), "{text}");
        let mut a = crate::ui::app::feature::tests::on_feature();
        a.update(Event::Key(KeyEvent::new(
            KeyCode::Char('?'),
            KeyModifiers::NONE,
        )));
        let text = flatten(&lines(100, 30, &a));
        assert!(
            text.contains("c copy the branch or pinned commit, path, or review URL"),
            "{text}"
        );
        assert!(text.contains("+ add a role"), "{text}");
        assert!(
            text.contains(
                "V mark the review viewed; flag it when the other side pushes or replies"
            ),
            "{text}"
        );
        assert!(
            text.contains("z freeze a role: pin its open change, or check out its local base tip"),
            "{text}"
        );
        assert!(
            text.contains("u unfreeze the role under the cursor"),
            "{text}"
        );
        assert!(
            text.contains("Z move the pin of the role under the cursor to its local base tip"),
            "{text}"
        );
        assert!(
            text.contains("? close Esc close"),
            "help overlay clipped: {text}"
        );
    }

    #[test]
    fn too_small_terminal_shows_one_line() {
        let a = app();
        let out = lines(40, 8, &a);
        assert!(out.iter().any(|l| l.contains("terminal too small")));
        assert!(!joined(&out).contains("features"));
    }

    #[test]
    fn too_small_terminal_full_buffer_snapshot() {
        let a = app();
        let out = lines(40, 8, &a);
        assert_eq!(
            out,
            vec![
                "terminal too small".to_string(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
            ]
        );
    }

    #[test]
    fn multi_line_errors_render_on_separate_lines() {
        let mut a = app();
        a.request_selected();
        a.update(Event::Report {
            row: RowId::Base,
            r#gen: 1,
            result: Err(HubError::Command {
                command: "git fetch origin".into(),
                stderr: "fatal: could not read".into(),
            }),
        });
        let out = lines(100, 30, &a);
        let first = out
            .iter()
            .position(|l| l.contains("command failed: git fetch origin"));
        let second = out.iter().position(|l| l.contains("fatal: could not read"));
        assert!(first.is_some(), "command line missing: {out:?}");
        assert!(second.is_some(), "stderr line missing: {out:?}");
        assert_ne!(
            first, second,
            "each line of a multi-line error renders separately: {out:?}"
        );
    }

    #[test]
    fn state_colours_and_dim_rows_are_styled() {
        let mut a = app();
        deliver(
            &mut a,
            RowId::Base,
            Report::Base(BaseStatusReport {
                hub: "acme".into(),
                rows: vec![
                    row("hub", "main", "-", false, None),
                    row("api", "feature/x", "working", true, None),
                    row("ui", "feature/y", "merged", false, None),
                ],
                warnings: vec![],
                fetched: true,
                drift: false,
            }),
        );
        let dirty_style = find_style(100, 30, &a, "dirty");
        assert_eq!(dirty_style.fg, Some(Color::Yellow));
        let merged_style = find_style(100, 30, &a, "merged");
        assert!(
            merged_style.add_modifier.contains(Modifier::DIM),
            "merged row is dim: {merged_style:?}"
        );
    }

    #[test]
    fn a_dropped_row_is_dim_and_absent_from_the_list_panes_role_lines() {
        let mut a = app();
        deliver(
            &mut a,
            RowId::Base,
            Report::Base(BaseStatusReport {
                hub: "acme".into(),
                rows: vec![
                    row("hub", "main", "-", false, None),
                    row("ui", "feature/y", "dropped", false, None),
                ],
                warnings: vec![],
                fetched: true,
                drift: false,
            }),
        );
        let dropped_style = find_style(100, 30, &a, "dropped");
        assert!(
            dropped_style.add_modifier.contains(Modifier::DIM),
            "dropped row is dim: {dropped_style:?}"
        );
        let mut s = summary("suspense", FeatureStatus::Open);
        s.roles.push(RoleSummary {
            role: "bff".into(),
            branch: "z".into(),
            stage: Stage::Dropped,
            review: None,
            viewed_quiet: false,
        });
        let text = joined(&lines(100, 30, &App::new("acme", vec![s])));
        assert!(!text.contains("bff"), "dropped role listed: {text}");
    }

    #[test]
    fn status_table_shortens_paths_under_home() {
        let rows = [row("api", "feature/x", "working", false, None)];
        let rows: Vec<&StatusRow> = rows.iter().collect();
        let mut terminal = Terminal::new(TestBackend::new(80, 3)).unwrap();
        terminal
            .draw(|f| {
                f.render_widget(
                    dashboard::status_table(&rows, Some(Path::new("/wt"))),
                    f.area(),
                )
            })
            .unwrap();
        let text: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(text.contains("~/api/feature/x"), "{text}");
        assert!(!text.contains("/wt/api"), "{text}");
    }

    #[test]
    fn base_lag_shows_in_the_state_cell_in_yellow() {
        let mut a = app();
        let mut lagging = row("api", "feature/x", "working", false, None);
        lagging.base = Some("feature/canonical".into());
        lagging.base_behind = Some(1);
        deliver(
            &mut a,
            RowId::Base,
            Report::Base(BaseStatusReport {
                hub: "acme".into(),
                rows: vec![lagging],
                warnings: vec![],
                fetched: true,
                drift: false,
            }),
        );
        let text = joined(&lines(120, 30, &a));
        assert!(
            text.contains("behind base feature/canonical by 1"),
            "{text}"
        );
        assert_eq!(
            find_style(120, 30, &a, "behind base").fg,
            Some(Color::Yellow)
        );
    }

    #[test]
    fn overlays_render_centred_over_a_dimmed_screen() {
        let mut a = app();
        a.overlay = Some(Overlay::select(
            "Branch for api".into(),
            vec!["feature/x  new".into(), "main  local".into()],
        ));
        let out = lines(100, 30, &a);
        let text = joined(&out);
        assert!(text.contains(" Branch for api "), "{text}");
        assert!(text.contains("▸ feature/x  new"), "{text}");
        assert!(text.contains("main  local"), "{text}");
        assert!(text.contains("hub: acme"), "screen still visible: {text}");
        assert!(
            find_style(100, 30, &a, "hub: acme")
                .add_modifier
                .contains(Modifier::DIM)
        );

        a.overlay = Some(
            Overlay::input(
                "New feature".into(),
                "suspense".into(),
                Some(Preview::Checkout {
                    template: "acme-{feature}".into(),
                    hub: "acme".into(),
                }),
            )
            .with_error("feature 'suspense' already exists".into()),
        );
        let text = joined(&lines(100, 30, &a));
        assert!(text.contains("> suspense"), "{text}");
        assert!(text.contains("checkout: acme-suspense"), "{text}");
        assert!(text.contains("feature 'suspense' already exists"), "{text}");
        assert_eq!(
            find_style(100, 30, &a, "feature 'suspense' already").fg,
            Some(Color::Red)
        );

        a.overlay = Some(Overlay::confirm(
            "Finish suspense".into(),
            vec![
                ("Kill tmux session acme-suspense".into(), Tone::Plain),
                ("! still open: api (working)".into(), Tone::Warn),
            ],
            true,
        ));
        let text = joined(&lines(100, 30, &a));
        assert!(
            text.contains("⏎ finish  F finish with force  Esc cancel"),
            "{text}"
        );
        assert!(
            find_style(100, 30, &a, "F finish with force")
                .add_modifier
                .contains(Modifier::BOLD),
            "key bold"
        );
        assert_eq!(
            find_style(100, 30, &a, "! still open").fg,
            Some(Color::Yellow)
        );
        // The real blocker, built the way `flow::finish` builds it: one
        // 159-character sentence that only reads at 80 columns if it wraps.
        if let Some(Overlay::Confirm { blocked, .. }) = &mut a.overlay {
            *blocked = Some(format!(
                "running inside tmux session {}, which finish would kill along with this dashboard; \
                 run it from another terminal: hub feature finish --feature {}",
                "acme-suspense", "suspense"
            ));
        }
        let out = lines(80, 30, &a);
        let text = joined(&out);
        assert!(
            text.contains("running inside tmux session acme-suspense"),
            "{text}"
        );
        assert!(
            flatten(&out)
                .contains("run it from another terminal: hub feature finish --feature suspense"),
            "blocker truncated: {text}"
        );
        assert!(text.contains("Esc cancel"), "no way out offered: {text}");
        assert!(!text.contains("⏎ finish"), "{text}");

        a.overlay = Some(Overlay::multi(
            "Roles for x".into(),
            vec!["api  clone-a".into(), "ui  clone-b".into()],
            "space toggles".into(),
        ));
        if let Some(Overlay::MultiSelect { chosen, .. }) = &mut a.overlay {
            chosen[1] = true;
        }
        let text = joined(&lines(100, 30, &a));
        assert!(text.contains("[ ] api  clone-a"), "{text}");
        assert!(text.contains("[x] ui  clone-b"), "{text}");

        a.overlay = Some(Overlay::loading("Branch for ui".into()));
        let text = joined(&lines(100, 30, &a));
        assert!(text.contains("loading…"), "{text}");
        assert!(text.contains("Esc cancel"), "no way out offered: {text}");
        assert!(!text.contains("filter:"), "nothing to filter yet: {text}");

        a.overlay = Some(Overlay::result(
            "finish suspense".into(),
            vec![
                "Killed tmux session acme-suspense".into(),
                "Feature 'suspense' finished".into(),
            ],
            false,
        ));
        let text = joined(&lines(100, 30, &a));
        assert!(text.contains("Killed tmux session acme-suspense"), "{text}");
        assert!(text.contains("⏎ close"), "{text}");
    }

    #[test]
    fn too_small_terminal_keeps_the_overlay_state() {
        let mut a = app();
        a.overlay = Some(Overlay::result("x".into(), vec!["a".into()], false));
        let out = lines(40, 8, &a);
        assert_eq!(out[0].trim(), "terminal too small");
        assert!(a.overlay.is_some());
    }

    #[test]
    fn zero_row_report_renders_header_only() {
        let mut a = app();
        deliver(
            &mut a,
            RowId::Base,
            Report::Base(BaseStatusReport {
                hub: "acme".into(),
                rows: vec![],
                warnings: vec![],
                fetched: true,
                drift: false,
            }),
        );
        let text = joined(&lines(100, 30, &a));
        assert!(text.contains("ROLE"));
    }
    #[test]
    fn overlay_height_grows_for_wrapped_lines_and_keeps_the_key_line() {
        let mut a = app();
        // 25 + 100 columns: a per-line estimate says 2 rows at width 76, but
        // word wrapping breaks before the path and needs 3. Two such lines
        // undercount by two rows, more than the result's blank spacer absorbs.
        let long = format!("Remove worktrees    api  /{}", "x".repeat(99));
        a.overlay = Some(Overlay::result(
            "finish suspense".into(),
            vec![
                long.clone(),
                long,
                "Feature 'suspense' finished".into(),
                "no branches were deleted".into(),
            ],
            false,
        ));
        let text = joined(&lines(80, 24, &a));
        assert!(text.contains("Feature 'suspense' finished"), "{text}");
        assert!(
            text.contains("no branches were deleted"),
            "last body line clipped: {text}"
        );
        assert!(text.contains("⏎ close"), "key line clipped: {text}");
    }

    #[test]
    fn feature_view_shows_frozen_rows_with_their_pin_and_base_movement() {
        use crate::ui::app::feature::tests::{frozen_ui, on_report};
        let mut a = on_report(frozen_ui());
        let out = lines(120, 30, &a);
        let text = joined(&out);
        let frozen = out
            .iter()
            .position(|l| l.contains("frozen @0123456"))
            .unwrap_or_else(|| panic!("{text}"));
        assert!(
            out[frozen].contains(" ui ") && out[frozen].contains("main +3 since pin"),
            "{}",
            out[frozen]
        );
        let merged = out.iter().position(|l| l.contains("old-ui")).unwrap();
        assert!(frozen < merged, "frozen above merged: {text}");
        a.update(Event::Key(KeyEvent::new(
            KeyCode::Char('j'),
            KeyModifiers::NONE,
        )));
        let out = lines(120, 30, &a);
        assert!(
            out[frozen].contains("▸"),
            "cursor on the frozen row: {}",
            out[frozen]
        );
    }

    #[test]
    fn a_dirty_pinned_change_shows_its_whole_state() {
        use crate::ui::app::feature::tests::{on_report, pinned_api};
        let Report::Feature {
            feature,
            mut report,
        } = pinned_api()
        else {
            unreachable!()
        };
        report.rows[1].dirty = true;
        let a = on_report(Report::Feature { feature, report });
        let text = joined(&lines(120, 30, &a));
        assert!(
            text.contains("dirty, frozen @0123456, main +3 since pin"),
            "{text}"
        );
    }

    #[test]
    fn a_pinned_change_behind_its_pin_shows_its_whole_state() {
        use crate::ui::app::feature::tests::{on_report, pinned_api};
        let Report::Feature {
            feature,
            mut report,
        } = pinned_api()
        else {
            unreachable!()
        };
        // EW-97 measures a pinned change against its pin, not origin/<base>.
        report.rows[1].base_behind = Some(2);
        let a = on_report(Report::Feature { feature, report });
        let text = joined(&lines(120, 30, &a));
        assert!(
            text.contains("behind pin 0123456 by 2, main +3 since pin"),
            "{text}"
        );
    }

    #[test]
    fn a_long_pinned_state_never_truncates_the_branch() {
        use crate::ui::app::feature::tests::{on_report, pinned_api};
        let Report::Feature {
            feature,
            mut report,
        } = pinned_api()
        else {
            unreachable!()
        };
        report.rows[1].dirty = true;
        report.rows[1].base_behind = Some(2);
        let a = on_report(Report::Feature { feature, report });
        for width in [80, 100] {
            let out = lines(width, 30, &a);
            let api = out
                .iter()
                .find(|l| l.contains(" api "))
                .unwrap_or_else(|| panic!("{}", joined(&out)));
            assert!(api.contains("feature/x"), "at {width}: {api}");
        }
        let text = joined(&lines(120, 30, &a));
        assert!(
            text.contains("dirty, behind pin 0123456 by 2, main +3 since pin"),
            "{text}"
        );
    }

    #[test]
    fn the_feature_footer_adds_unfreeze_and_refreeze_only_on_a_frozen_row() {
        use crate::ui::app::feature::tests::{frozen_ui, on_report, pinned_api};
        let mut a = on_report(frozen_ui());
        let out = lines(MIN_WIDTH, 30, &a);
        assert_eq!(
            out.last().unwrap(),
            " ↑↓/jk role  c copy  z freeze  f finish  ? help  Esc back",
            "the cursor is on the open api change"
        );
        assert_eq!(a.selected_role_row().unwrap().branch, "feature/x");
        a.update(Event::Key(KeyEvent::new(
            KeyCode::Char('j'),
            KeyModifiers::NONE,
        ))); // ui, frozen
        let row = a.selected_role_row().unwrap();
        assert_eq!((row.role.as_str(), row.stage.as_str()), ("ui", "frozen"));
        let out = lines(MIN_WIDTH, 30, &a);
        assert_eq!(
            out.last().unwrap(),
            " c copy  z freeze  u unfreeze  Z refreeze  ? help  Esc back"
        );
        let a = on_report(pinned_api());
        let out = lines(MIN_WIDTH, 30, &a);
        assert_eq!(
            out.last().unwrap(),
            " c copy  z freeze  u unfreeze  Z refreeze  ? help  Esc back",
            "a pinned open change is a frozen row too"
        );
    }

    #[test]
    fn the_feature_footer_adds_viewed_only_on_a_review_row() {
        use crate::ui::app::feature::tests::{api_in_review, on_report};
        let a = on_report(api_in_review());
        let out = lines(MIN_WIDTH, 30, &a);
        assert_eq!(
            out.last().unwrap(),
            " ↑↓/jk role  c copy  V viewed  f finish  ? help  Esc back"
        );
        let a = crate::ui::app::feature::tests::on_feature();
        let out = lines(MIN_WIDTH, 30, &a);
        assert_eq!(
            out.last().unwrap(),
            " ↑↓/jk role  c copy  z freeze  f finish  ? help  Esc back",
            "a working row keeps the usual legend"
        );
    }

    #[test]
    fn the_unfreeze_preview_keeps_its_key_line_under_a_long_wrapped_path() {
        use crate::ui::app::feature::tests::{frozen_ui, on_report};
        let Report::Feature {
            feature,
            mut report,
        } = frozen_ui()
        else {
            unreachable!()
        };
        report.rows[3].path = PathBuf::from(format!("/{}/ui/suspense-frozen", "x".repeat(90)));
        report.rows[3].dirty = true;
        let mut a = on_report(Report::Feature { feature, report });
        for c in ['j', 'u'] {
            a.update(Event::Key(KeyEvent::new(
                KeyCode::Char(c),
                KeyModifiers::NONE,
            )));
        }
        let out = lines(80, 24, &a);
        assert!(
            flatten(&out).contains("! ui is dirty; unfreeze will refuse without force"),
            "{}",
            joined(&out)
        );
        assert!(
            joined(&out).contains("⏎ unfreeze  F unfreeze with force  Esc cancel"),
            "key line clipped: {}",
            joined(&out)
        );
    }

    #[test]
    fn the_feature_list_shows_frozen_roles_as_read_only() {
        let mut s = summary("suspense", FeatureStatus::Open);
        s.frozen.push(hub::ops::list::FrozenSummary {
            role: "bff".into(),
            sha: "0123456789abcdef0123456789abcdef01234567".into(),
        });
        let a = App::new("acme", vec![s]);
        let rows = lines(100, 30, &a);
        assert!(
            rows.iter()
                .any(|l| l.contains("  bff ") && l.contains("frozen│")),
            "{}",
            joined(&rows)
        );
        let style = find_style(100, 30, &a, "frozen│");
        assert!(
            style.add_modifier.contains(Modifier::ITALIC)
                && style.add_modifier.contains(Modifier::DIM),
            "{style:?}"
        );
        let member = find_style(100, 30, &a, "working│");
        assert!(
            !member.add_modifier.contains(Modifier::ITALIC),
            "{member:?}"
        );
    }

    #[test]
    fn frozen_rows_in_the_feature_view_are_read_only_and_say_so_under_the_cursor() {
        use crate::ui::app::feature::tests::{frozen_ui, on_report};
        let mut a = on_report(frozen_ui());
        let style = find_style(120, 30, &a, "ui/suspense-frozen");
        assert!(
            style.add_modifier.contains(Modifier::ITALIC)
                && style.add_modifier.contains(Modifier::DIM),
            "{style:?}"
        );
        assert!(
            !joined(&lines(120, 30, &a)).contains("read-only reference checkout"),
            "only shown with the cursor on the frozen row"
        );
        a.update(Event::Key(KeyEvent::new(
            KeyCode::Char('j'),
            KeyModifiers::NONE,
        )));
        let text = joined(&lines(120, 30, &a));
        assert!(
            text.contains("ui: read-only reference checkout at 0123456; u unfreezes"),
            "{text}"
        );
    }

    #[test]
    fn a_pinned_open_change_keeps_member_styling() {
        use crate::ui::app::feature::tests::{on_report, pinned_api};
        let mut a = on_report(pinned_api());
        a.update(Event::Key(KeyEvent::new(
            KeyCode::Char('j'),
            KeyModifiers::NONE,
        ))); // cursor off api, so its row has no highlight style
        let text = joined(&lines(120, 30, &a));
        assert!(text.contains("frozen @0123456"), "the pin marker: {text}");
        assert!(!text.contains("read-only"), "{text}");
        let style = find_style(120, 30, &a, "feature/x");
        assert!(!style.add_modifier.contains(Modifier::ITALIC), "{style:?}");
        assert!(!style.add_modifier.contains(Modifier::DIM), "{style:?}");
    }

    #[test]
    fn the_features_pane_dims_a_viewed_quiet_role_name() {
        use hub::ops::review_state::ReviewWord;
        let pane = |quiet: bool, word: ReviewWord| {
            let mut s = summary("suspense", FeatureStatus::Open);
            s.roles[0].viewed_quiet = quiet;
            s.roles[0].review = Some(word);
            App::new("acme", vec![s])
        };
        let dim = |a: &App, needle: &str| {
            find_style(100, 30, a, needle)
                .add_modifier
                .contains(Modifier::DIM)
        };
        let quiet = pane(true, ReviewWord::Approved);
        assert!(dim(&quiet, "api"), "viewed and quiet");
        assert!(!dim(&quiet, "approved"), "the word keeps its style");
        assert!(!dim(&quiet, "review│"), "the stage keeps its style");
        assert!(
            !dim(&pane(false, ReviewWord::Approved), "api"),
            "never marked"
        );
        assert!(
            !dim(&pane(false, ReviewWord::Pushed), "api"),
            "marked, moved"
        );
    }

    #[test]
    fn the_feature_view_dims_the_role_cell_of_a_viewed_quiet_review() {
        use crate::ui::app::feature::tests::{api_in_review, on_report};
        use hub::review_state::Viewed;
        let view = |viewed_head: Option<&str>| {
            let Report::Feature {
                feature,
                mut report,
            } = api_in_review()
            else {
                unreachable!()
            };
            let mut state = review_row(true).review.unwrap();
            state.fields.head = Some("a".into());
            state.fields.comments = Some(3);
            state.viewed = viewed_head.map(|head| Viewed {
                at: 1,
                head: Some(head.into()),
                comments: Some(3),
            });
            report.rows[1].review = Some(state);
            on_report(Report::Feature { feature, report })
        };
        let dim = |a: &App, needle: &str| {
            find_style(120, 30, a, needle)
                .add_modifier
                .contains(Modifier::DIM)
        };
        let quiet = view(Some("a"));
        assert!(dim(&quiet, "api"), "viewed and quiet");
        assert!(!dim(&quiet, "feature/x"), "only the ROLE cell");
        // `api` is shorter than the ROLE column; the padding is not dim, so
        // the selected row's bar is not broken beside the name.
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
        terminal.draw(|f| render(&quiet, f)).unwrap();
        let buffer = terminal.backend().buffer();
        let padding = buffer
            .content
            .chunks(120)
            .find_map(|row| {
                let text: String = row.iter().map(|c| c.symbol()).collect();
                let at = text[..text.find("api ")?].chars().count();
                Some(row[at + 3].style())
            })
            .unwrap();
        assert!(!padding.add_modifier.contains(Modifier::DIM), "{padding:?}");
        assert!(!dim(&view(None), "api"), "never marked");
        assert!(!dim(&view(Some("b")), "api"), "marked, moved");
    }

    const MR: &str = "https://gitlab.example.com/g/proj/-/merge_requests/412";

    /// An api row in review on `MR`, with state read now when `state`.
    fn review_row(state: bool) -> StatusRow {
        use hub::review_state::{Approval, Fields, Pipeline, RequestStatus, ReviewState};
        let mut r = row("api", "feature/x", "review", false, None);
        r.review_url = Some(MR.into());
        r.review = state.then(|| ReviewState {
            url: MR.into(),
            read_at: hub::ops::review_state::now_secs(),
            fields: Fields {
                status: Some(RequestStatus::Open),
                approved: Some(Approval::No),
                pipeline: Some(Pipeline::Failed),
                threads: Some(2),
                threads_more: false,
                conflicts: Some(false),
                head: None,
                comments: None,
            },
            viewed: None,
        });
        r
    }

    /// The dashboard with `suspense` selected and this report delivered.
    fn preview(status: FeatureStatus, rows: Vec<StatusRow>) -> App {
        let mut a = App::new("acme", vec![summary("suspense", status)]);
        a.show_finished = true;
        a.rebuild_rows(None);
        a.update(Event::Key(KeyEvent::new(
            KeyCode::Char('j'),
            KeyModifiers::NONE,
        )));
        a.update(Event::Report {
            row: RowId::Feature("suspense".into()),
            r#gen: 1,
            result: Ok(Report::Feature {
                feature: Feature::new("suspense", "acme-suspense"),
                report: StatusReport {
                    feature: "suspense".into(),
                    checkout: "acme-suspense".into(),
                    status,
                    rows,
                    warnings: vec![],
                    fetched: true,
                    drift: false,
                },
            }),
        });
        a
    }

    #[test]
    fn word_line_puts_the_word_left_of_the_stage() {
        let line = dashboard::word_line("api", Some("ci failed"), "review", 29);
        assert_eq!(line, "  api       ci failed  review");
        assert_eq!(line.chars().count(), 29);
    }

    #[test]
    fn word_line_drops_the_word_when_the_pane_is_too_narrow() {
        assert_eq!(
            dashboard::word_line("api", Some("ci failed"), "review", 14),
            dashboard::role_line("api", "review", 14)
        );
    }

    #[test]
    fn features_pane_shows_the_review_word() {
        let mut s = summary("suspense", FeatureStatus::Open);
        s.roles[0].review = Some(hub::ops::review_state::ReviewWord::CiFailed);
        let a = App::new("acme", vec![s]);
        let rows = lines(100, 30, &a);
        assert!(
            rows.iter()
                .any(|l| l.contains("  api ") && l.contains("ci failed") && l.contains("review│")),
            "{}",
            joined(&rows)
        );
        assert_eq!(
            find_style(100, 30, &a, "ci failed").fg,
            Some(Color::Red),
            "the word takes its colour"
        );
    }

    #[test]
    fn the_preview_shows_the_review_section_under_the_role_table() {
        let a = preview(FeatureStatus::Open, vec![review_row(true)]);
        let out = lines(100, 30, &a);
        let text = joined(&out);
        for needle in ["REVIEW", "!412", "failed", "review state read"] {
            assert!(text.contains(needle), "{needle}: {text}");
        }
        let at = |n: &str| out.iter().position(|l| l.contains(n)).unwrap();
        assert!(at("ROLE") < at("REVIEW"), "{text}");
        assert_eq!(at("REVIEW"), at("ROLE") + 3, "one blank row: {text}");
        assert_eq!(find_style(100, 30, &a, "failed").fg, Some(Color::Red));
    }

    #[test]
    fn the_preview_keeps_the_whole_request_number_at_80_columns() {
        let mut r = review_row(true);
        let url = MR.replace("412", "12345");
        r.review_url = Some(url.clone());
        r.review.as_mut().unwrap().url = url;
        let a = preview(FeatureStatus::Open, vec![r]);
        let text = joined(&lines(80, 30, &a));
        assert!(text.contains("!12345"), "{text}");
    }

    /// api on GitLab !12345 (failed, 2 threads) and ui on GitHub #31
    /// (changes, running, 14 threads, conflicts).
    fn two_review_rows() -> Vec<StatusRow> {
        use hub::review_state::{Approval, Pipeline};
        let mut api = review_row(true);
        let url = MR.replace("412", "12345");
        api.review_url = Some(url.clone());
        api.review.as_mut().unwrap().url = url;
        let mut ui = review_row(true);
        ui.role = "ui".into();
        let url = "https://github.com/o/r/pull/31".to_string();
        ui.review_url = Some(url.clone());
        let state = ui.review.as_mut().unwrap();
        state.url = url;
        state.fields.approved = Some(Approval::Changes);
        state.fields.pipeline = Some(Pipeline::Running);
        state.fields.threads = Some(14);
        state.fields.conflicts = Some(true);
        vec![api, ui]
    }

    #[test]
    fn the_preview_keeps_review_values_whole_at_80_columns() {
        let a = preview(FeatureStatus::Open, two_review_rows());
        let text = joined(&lines(80, 24, &a));
        for needle in [
            "!12345", "failed", "changes", "running", "14 open", "2 open",
        ] {
            assert!(text.contains(needle), "{needle}: {text}");
        }
        assert!(!text.contains("CONFLICTS"), "headers clip: {text}");
    }

    #[test]
    fn the_preview_keeps_full_review_headers_when_the_table_fits() {
        let a = preview(FeatureStatus::Open, two_review_rows());
        let text = joined(&lines(100, 30, &a));
        for needle in ["APPROVED", "PIPELINE", "THREADS", "CONFLICTS"] {
            assert!(text.contains(needle), "{needle}: {text}");
        }
    }

    #[test]
    fn the_preview_has_no_review_section_without_a_review_row() {
        let a = preview(
            FeatureStatus::Open,
            vec![row("api", "feature/x", "review", false, None)],
        );
        let text = joined(&lines(100, 30, &a));
        assert!(text.contains("ROLE"), "{text}");
        assert!(!text.contains("REVIEW"), "{text}");
    }

    #[test]
    fn the_preview_of_a_finished_feature_has_no_review_section() {
        let a = preview(FeatureStatus::Finished, vec![review_row(true)]);
        let text = joined(&lines(100, 30, &a));
        assert!(text.contains("ROLE"), "{text}");
        assert!(!text.contains("REVIEW"), "{text}");
        assert!(!text.contains("review state read"), "{text}");
    }

    #[test]
    fn the_feature_view_shows_the_review_section() {
        use crate::ui::app::feature::tests::{on_report, suspense};
        let Report::Feature {
            feature,
            mut report,
        } = suspense()
        else {
            unreachable!()
        };
        report.rows[1] = review_row(true);
        let a = on_report(Report::Feature { feature, report });
        let out = lines(100, 30, &a);
        let text = joined(&out);
        assert!(text.contains(" roles "), "the feature view: {text}");
        for needle in ["REVIEW", "!412", "2 open", "review state read"] {
            assert!(text.contains(needle), "{needle}: {text}");
        }
        let at = |n: &str| out.iter().position(|l| l.contains(n)).unwrap();
        assert!(at("ROLE") < at("REVIEW"), "{text}");
    }

    #[test]
    fn a_review_row_without_state_shows_question_marks() {
        let a = preview(FeatureStatus::Open, vec![review_row(false)]);
        let out = lines(100, 30, &a);
        let line = out.iter().find(|l| l.contains("!412")).unwrap();
        assert_eq!(line.matches('?').count(), 5, "{line}");
        assert!(!joined(&out).contains("review state read"));
    }
}
