//! Read-only terminal view of the same scoped historical models as CLI/MCP.
use crate::snapshots::Snapshot;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::terminal::{self, EnterAlternateScreen, LeaveAlternateScreen};
use ratatui::backend::{CrosstermBackend, TestBackend};
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph};
use ratatui::{Frame, Terminal};
use serde_json::Value;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

const TABS: [&str; 7] = [
    "Inventory",
    "Changes",
    "Groups",
    "Knowledge",
    "Releases",
    "Attention",
    "Backup",
];

/// Control characters and non-ASCII formatting are never emitted to the terminal.
fn inert(value: &str) -> String {
    value
        .chars()
        .take(512)
        .map(|c| {
            if c.is_ascii_graphic() || c == ' ' {
                c
            } else {
                '?'
            }
        })
        .collect()
}

fn json_rows(value: Option<&Value>, field: &str) -> Vec<String> {
    value
        .and_then(|report| report[field].as_array())
        .map(|rows| {
            rows.iter()
                .take(1000)
                .map(|row| inert(&row.to_string()))
                .collect()
        })
        .unwrap_or_else(|| vec!["UNKNOWN: no selected historical evidence".into()])
}

fn release_rows(value: Option<&Value>, scope: &crate::inventory::Scope) -> Vec<String> {
    let Some(report) = value else {
        return vec!["UNKNOWN: no selected historical release evidence".into()];
    };
    if !crate::obligations::historical_queue_matches_scope(report, scope) {
        return vec!["UNKNOWN: historical release scope or provenance mismatch".into()];
    }
    let Some(rows) = report["rows"].as_array() else {
        return vec!["UNKNOWN: no selected historical release evidence".into()];
    };
    if rows.is_empty() {
        return vec!["UNKNOWN: no release observations in selected scope".into()];
    }
    let mut rendered: Vec<_> = rows
        .iter()
        .take(1000)
        .map(|row| {
            let field = |value: &Value| inert(value.as_str().unwrap_or("unknown"));
            let decision = &row["decision"];
            format!(
                "HISTORICAL {} {} {} | {} / {} | actor {} | observed {}",
                field(&decision["state"]),
                field(&row["channel"]),
                field(&row["package"]),
                field(&row["version"]),
                field(&decision["reason"]),
                field(&decision["actor"]),
                decision["observed_at"]
                    .as_u64()
                    .map_or_else(|| "unknown".into(), |at| at.to_string()),
            )
        })
        .collect();
    if rows.len() > 1000 || report["truncated"] == true {
        rendered.push("PARTIAL: release list truncated; not absence proof".into());
    }
    rendered
}

fn historical_count(report: &Value, field: &str) -> String {
    report[field]
        .as_u64()
        .map_or_else(|| "UNKNOWN".into(), |count| count.to_string())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Contrast {
    #[default]
    Terminal,
    Dark,
    Light,
}

impl Contrast {
    fn next(self) -> Self {
        match self {
            Self::Terminal => Self::Dark,
            Self::Dark => Self::Light,
            Self::Light => Self::Terminal,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Terminal => "auto",
            Self::Dark => "dark",
            Self::Light => "lite",
        }
    }

    fn style(self) -> Option<Style> {
        let black = Color::Rgb(0, 0, 0);
        let white = Color::Rgb(255, 255, 255);
        match self {
            Self::Terminal => None,
            Self::Dark => Some(Style::default().fg(white).bg(black)),
            Self::Light => Some(Style::default().fg(black).bg(white)),
        }
    }
}

pub struct Dashboard {
    heading: String,
    snapshot: Snapshot,
    refresh_status: Option<&'static str>,
    rows: [Vec<String>; 7],
    tab: usize,
    cursor: usize,
    query: String,
    searching: bool,
    focused: bool,
    contrast: Contrast,
}

impl Dashboard {
    pub fn new(
        snapshot: &Snapshot,
        changes: Option<&Value>,
        knowledge: Option<&Value>,
        releases: Option<&Value>,
    ) -> Self {
        let mut repos: Vec<_> = snapshot.repositories.iter().collect();
        repos.sort_by(|a, b| a.id.cmp(&b.id));
        let inventory = repos
            .into_iter()
            .map(|repo| {
                format!(
                    "{}  #{}  {} {}",
                    inert(&repo.path),
                    repo.id.provider_id(),
                    if repo.fork { "FORK" } else { "ORIGINAL" },
                    if repo.archived { "ARCHIVED" } else { "ACTIVE" }
                )
            })
            .collect();
        let groups = snapshot.group_summary();
        let group_rows = json_rows(Some(&groups), "groups");
        let change_rows = match changes {
            Some(report) => {
                let mut rows = vec![format!(
                    "Changed: {} | Newly observed: {} | Not observed: {}",
                    historical_count(report, "changed_count"),
                    historical_count(report, "newly_observed_count"),
                    historical_count(report, "not_observed_count")
                )];
                for field in ["changed", "newly_observed", "not_observed"] {
                    rows.extend(
                        json_rows(Some(report), field)
                            .into_iter()
                            .map(|row| format!("{field}: {row}")),
                    );
                }
                if report["truncated"] == true {
                    rows.push("PARTIAL: change list truncated".into());
                }
                rows
            }
            None => vec!["UNKNOWN: two historical observations required".into()],
        };
        Self {
            heading: format!(
                "HISTORICAL / STALE | {} | actor {} selection {} | observed {}",
                if snapshot.failure.is_none() {
                    "source complete then"
                } else {
                    "PARTIAL source"
                },
                snapshot.scope.actor.provider_id(),
                snapshot.scope.selection,
                snapshot.observed_at
            ),
            snapshot: snapshot.clone(),
            refresh_status: None,
            rows: [
                inventory,
                change_rows,
                group_rows,
                json_rows(knowledge, "upstreams"),
                release_rows(releases, &snapshot.scope),
                vec!["UNKNOWN: no persisted attention queue supplied; no live scan".into()],
                vec!["UNKNOWN: no authenticated recovery manifest supplied".into()],
            ],
            tab: 0,
            cursor: 0,
            query: String::new(),
            searching: false,
            focused: true,
            contrast: Contrast::default(),
        }
    }

    /// Explicit imported observations are rendered as stale, never current tasks.
    pub fn with_attention(mut self, report: &Value) -> Self {
        self.rows[5] = vec!["UNVERIFIED IMPORT: current actor UNKNOWN".into()];
        if report["scope"] != serde_json::json!(self.snapshot.scope)
            || report["completeness"] != "historical"
            || report["live_authority"] != false
            || report["remote_mutation"] != false
        {
            self.rows[5].push("UNKNOWN: historical scope or provenance mismatch".into());
            return self;
        }
        if let Some(rows) = report["rows"].as_array() {
            for row in rows.iter().take(1000) {
                let field = |name: &str| inert(row[name].as_str().unwrap_or("unknown"));
                let mut line = format!(
                    "Historical {} | {} | {} #{} | observed {}",
                    field("historical_actor"),
                    field("historical_action"),
                    field("path"),
                    historical_count(row, "number"),
                    historical_count(row, "observed_at_unix")
                );
                if row.get("historical_action_source").is_some() {
                    use std::fmt::Write;
                    let _ = write!(
                        line,
                        " | {} @{}",
                        field("historical_action_source"),
                        historical_count(row, "historical_action_observed_at_unix")
                    );
                }
                self.rows[5].push(line);
            }
            if rows.len() > 1000 {
                self.rows[5].push("PARTIAL: attention list truncated".into());
            }
        } else {
            self.rows[5].push("UNKNOWN: no selected historical evidence".into());
        }
        self
    }

    pub fn with_journal(mut self, report: &Value) -> Self {
        self.rows[6] = vec![
            "UNAUTHENTICATED JOURNAL: restore UNKNOWN".into(),
            format!(
                "State: {}",
                inert(report["journal_state"].as_str().unwrap_or("unknown"))
            ),
            "No retention or retry authority".into(),
        ];
        self
    }

    /// Explicit presentation preference; never grants evidence or mutation authority.
    pub fn select_theme(&mut self, name: &str) -> bool {
        self.contrast = match name {
            "auto" => Contrast::Terminal,
            "dark" => Contrast::Dark,
            "lite" | "light" => Contrast::Light,
            _ => return false,
        };
        true
    }

    pub fn select_view(&mut self, name: &str) -> bool {
        let Some(tab) = TABS.iter().position(|tab| tab.eq_ignore_ascii_case(name)) else {
            return false;
        };
        self.tab = tab;
        self.cursor = 0;
        self.query.clear();
        true
    }

    fn accept_refresh(&mut self, snapshot: Snapshot) -> bool {
        if snapshot.scope != self.snapshot.scope
            || snapshot.observed_at <= self.snapshot.observed_at
            || snapshot.failure.is_some()
            || snapshot.pages == 0
        {
            return false;
        }
        let Ok(changes) = snapshot.changes_since(&self.snapshot) else {
            return false;
        };
        let selected_id = if self.tab == 0 {
            self.filtered_inventory_ids()
                .get(self.cursor)
                .map(|id| (**id).clone())
        } else {
            None
        };
        let fresh = Self::new(&snapshot, Some(&changes), None, None);
        for (old, new) in self.rows.iter_mut().take(3).zip(fresh.rows.into_iter()) {
            *old = new;
        }
        self.snapshot = snapshot;
        self.heading = format!(
            "SESSION OBSERVATION | actor {} selection {} | observed {}",
            self.snapshot.scope.actor.provider_id(),
            self.snapshot.scope.selection,
            self.snapshot.observed_at
        );
        let retained = selected_id.and_then(|id| {
            self.filtered_inventory_ids()
                .iter()
                .position(|candidate| **candidate == id)
        });
        self.cursor = retained
            .unwrap_or(self.cursor)
            .min(self.filtered().len().saturating_sub(1));
        true
    }

    // Inventory rows are rendered in provider-ID order in Self::new.
    fn filtered_inventory_ids(&self) -> Vec<&crate::inventory::RepoId> {
        let mut ids: Vec<_> = self
            .snapshot
            .repositories
            .iter()
            .map(|repo| &repo.id)
            .collect();
        ids.sort();
        let query = self.query.to_ascii_lowercase();
        ids.into_iter()
            .zip(&self.rows[0])
            .filter(|(_, row)| query.is_empty() || row.to_ascii_lowercase().contains(&query))
            .map(|(id, _)| id)
            .collect()
    }

    fn filtered(&self) -> Vec<&str> {
        let query = self.query.to_ascii_lowercase();
        self.rows[self.tab]
            .iter()
            .filter(|row| query.is_empty() || row.to_ascii_lowercase().contains(&query))
            .map(String::as_str)
            .collect()
    }

    fn key(&mut self, key: KeyEvent) -> bool {
        if key.kind == KeyEventKind::Release {
            return false;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return true;
        }
        if self.searching {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => self.searching = false,
                KeyCode::Backspace => {
                    self.query.pop();
                    self.cursor = 0;
                }
                KeyCode::Char(c) if c.is_ascii_graphic() || c == ' ' => {
                    if self.query.len() < 100 {
                        self.query.push(c);
                        self.cursor = 0;
                    }
                }
                _ => {}
            }
            return false;
        }
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => return true,
            KeyCode::Tab | KeyCode::Right => {
                self.tab = (self.tab + 1) % TABS.len();
                self.cursor = 0;
                self.query.clear();
            }
            KeyCode::BackTab | KeyCode::Left => {
                self.tab = (self.tab + TABS.len() - 1) % TABS.len();
                self.cursor = 0;
                self.query.clear();
            }
            KeyCode::Char('/') => self.searching = true,
            KeyCode::Char('h') if key.modifiers.is_empty() => {
                self.contrast = self.contrast.next();
            }
            KeyCode::Char('x') => {
                self.query.clear();
                self.cursor = 0;
            }
            KeyCode::Up => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Down => self.cursor = self.cursor.saturating_add(1),
            KeyCode::PageUp => self.cursor = self.cursor.saturating_sub(10),
            KeyCode::PageDown => self.cursor = self.cursor.saturating_add(10),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = self.filtered().len().saturating_sub(1),
            _ => {}
        }
        self.cursor = self.cursor.min(self.filtered().len().saturating_sub(1));
        false
    }

    // Focus changes affect presentation only. Historical data is never
    // implicitly refreshed from a provider or promoted to live evidence.
    fn handle_event(&mut self, event: Event) -> bool {
        match event {
            Event::Key(key) => self.key(key),
            Event::FocusGained => {
                self.focused = true;
                false
            }
            Event::FocusLost => {
                self.focused = false;
                false
            }
            _ => false,
        }
    }

    fn draw(&self, frame: &mut Frame<'_>) {
        self.draw_content(frame);
        if let Some(style) = self.contrast.style() {
            let area = frame.area();
            frame.buffer_mut().set_style(area, style);
        }
    }

    fn draw_content(&self, frame: &mut Frame<'_>) {
        let area = frame.area();
        if area.width < 20 || area.height < 8 {
            frame.render_widget(Paragraph::new("Resize terminal. q: quit"), area);
            return;
        }
        let areas = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(1),
                Constraint::Length(2),
            ])
            .split(area);
        let compact = area.width < 60;
        let heading = if compact {
            format!(
                "{} [{}]\nNOT LIVE AUTHORITY",
                if self.refresh_status.is_some()
                    && self.tab < 3
                    && self.heading.starts_with("SESSION OBSERVATION")
                {
                    "SESSION"
                } else {
                    "STALE"
                },
                TABS[self.tab]
            )
        } else {
            format!(
                "{}\n[{}]  {}/{}{}",
                self.heading,
                TABS[self.tab],
                self.tab + 1,
                TABS.len(),
                if self.refresh_status.is_some() && self.tab >= 3 {
                    " | HISTORICAL / STALE"
                } else {
                    ""
                }
            )
        };
        frame.render_widget(
            Paragraph::new(heading).block(Block::default().borders(Borders::BOTTOM)),
            areas[0],
        );
        let rows = self.filtered();
        let visible = usize::from(areas[1].height.saturating_sub(2)).max(1);
        let first = self.cursor.saturating_sub(visible.saturating_sub(1));
        let items: Vec<_> = if rows.is_empty() {
            vec![ListItem::new(if compact {
                "Not absence proof"
            } else {
                "No matching rows (not absence proof)"
            })]
        } else {
            rows.iter()
                .enumerate()
                .skip(first)
                .take(visible)
                .map(|(index, row)| {
                    let selected = index == self.cursor;
                    let marker = if selected { "> " } else { "  " };
                    let item = ListItem::new(format!("{marker}{row}"));
                    if selected {
                        item.style(Style::default().add_modifier(Modifier::BOLD))
                    } else {
                        item
                    }
                })
                .collect()
        };
        let title = if compact {
            if self.tab == 5 {
                "ACTOR UNKNOWN".into()
            } else {
                format!("{} of {}", rows.len(), self.rows[self.tab].len())
            }
        } else {
            format!(
                "{} of {} | NOT LIVE AUTHORITY{}",
                rows.len(),
                self.rows[self.tab].len(),
                if self.tab == 5 {
                    " | CURRENT ACTOR UNKNOWN"
                } else {
                    ""
                }
            )
        };
        frame.render_widget(
            List::new(items).block(Block::default().borders(Borders::ALL).title(title)),
            areas[1],
        );
        frame.render_widget(
            Paragraph::new(format!(
                "{} / theme: {} / search: {}\n{}",
                if !self.focused {
                    "UNFOCUSED"
                } else if self.searching {
                    "EDIT"
                } else {
                    "READ ONLY"
                },
                self.contrast.label(),
                inert(&self.query),
                self.refresh_status
                    .unwrap_or("Tab/←/→ view | ↑↓ scroll | h contrast | x clear | q quit")
            )),
            areas[2],
        );
    }
}

/// Actual Ratatui buffer rendering, deterministic and independent of TTY.
pub fn render_text(dashboard: &Dashboard, width: u16, height: u16) -> io::Result<String> {
    if !(1..=200).contains(&width) || !(1..=100).contains(&height) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "terminal dimensions",
        ));
    }
    let mut terminal = Terminal::new(TestBackend::new(width, height))
        .expect("bounded in-memory terminal initialization");
    terminal
        .draw(|frame| dashboard.draw(frame))
        .expect("bounded in-memory terminal rendering");
    let mut text = String::new();
    for row in terminal
        .backend()
        .buffer()
        .content
        .chunks(usize::from(width))
    {
        for cell in row {
            text.push_str(cell.symbol());
        }
        text.push('\n');
    }
    Ok(text)
}

// Crossterm's Windows cooked-mode restoration need not preserve a
// caller's custom input flags or the original output processing mode.
// Keep a separate exact snapshot, dropped after the screen cleanup.
#[cfg(windows)]
struct WindowsModes {
    input: crossterm_winapi::ConsoleMode,
    output: crossterm_winapi::ConsoleMode,
    input_mode: u32,
    output_mode: u32,
    restored: bool,
}

#[cfg(windows)]
impl WindowsModes {
    fn capture() -> io::Result<Self> {
        use crossterm_winapi::{ConsoleMode, Handle};
        let input = ConsoleMode::from(Handle::current_in_handle()?);
        let output = ConsoleMode::from(Handle::current_out_handle()?);
        let input_mode = input.mode()?;
        let output_mode = output.mode()?;
        Ok(Self {
            input,
            output,
            input_mode,
            output_mode,
            restored: false,
        })
    }

    fn restore(&mut self) -> io::Result<()> {
        let input = self.input.set_mode(self.input_mode);
        let output = self.output.set_mode(self.output_mode);
        input.and(output)?;
        if self.input.mode()? != self.input_mode || self.output.mode()? != self.output_mode {
            return Err(io::Error::other("console mode restoration mismatch"));
        }
        self.restored = true;
        Ok(())
    }
}

#[cfg(windows)]
impl Drop for WindowsModes {
    fn drop(&mut self) {
        if !self.restored {
            let _ = self.restore();
        }
    }
}

struct Restore(bool);

impl Restore {
    fn restore(&mut self) -> io::Result<()> {
        // Attempt every cleanup step even if an earlier one fails.
        let raw = terminal::disable_raw_mode();
        let focus = crossterm::execute!(io::stdout(), event::DisableFocusChange);
        let screen = crossterm::execute!(io::stdout(), LeaveAlternateScreen);
        let cursor = crossterm::execute!(io::stdout(), crossterm::cursor::Show);
        raw.and(focus).and(screen).and(cursor)?;
        self.0 = true;
        Ok(())
    }
}

impl Drop for Restore {
    fn drop(&mut self) {
        if !self.0 {
            let _ = self.restore();
        }
    }
}

/// The real terminal is entered only by explicit CLI selection, never by MCP.
pub fn run(dashboard: Dashboard) -> io::Result<()> {
    run_inner(dashboard, None, false)
}

type RefreshCallback =
    dyn Fn(&AtomicBool) -> Result<Snapshot, crate::inventory::Failure> + Send + Sync;

struct RefreshJob {
    cancel: Arc<AtomicBool>,
    result: mpsc::Receiver<Result<Snapshot, crate::inventory::Failure>>,
}

impl Drop for RefreshJob {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}

impl RefreshJob {
    fn start(callback: Arc<RefreshCallback>) -> Self {
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&cancel);
        let (sender, result) = mpsc::channel();
        std::thread::spawn(move || {
            let observation = callback(&flag);
            let _ = sender.send(observation);
        });
        Self { cancel, result }
    }
}

/// Explicit opt-in only. No startup, focus, timer or automatic retry refresh.
/// Cancellation discards late results and prevents subsequent provider pages;
/// a request already in flight remains subject to the provider timeout.
pub fn run_live(
    dashboard: Dashboard,
    callback: impl Fn(&AtomicBool) -> Result<Snapshot, crate::inventory::Failure>
        + Send
        + Sync
        + 'static,
) -> io::Result<()> {
    run_inner(dashboard, Some(Arc::new(callback)), false)
}

/// A separate explicit opt-in permits a bounded refresh on a genuine focus
/// regain. Never refresh on initial focus, periodic ticks, or repeated events.
pub fn run_live_on_focus(
    dashboard: Dashboard,
    callback: impl Fn(&AtomicBool) -> Result<Snapshot, crate::inventory::Failure>
        + Send
        + Sync
        + 'static,
) -> io::Result<()> {
    run_inner(dashboard, Some(Arc::new(callback)), true)
}

#[derive(Default)]
struct FocusRefresh {
    lost_focus: bool,
    automatic_attempts: u8,
    last_start: Option<std::time::Instant>,
}

impl FocusRefresh {
    fn observe(&mut self, event: &Event, idle: bool, now: std::time::Instant) -> bool {
        match event {
            Event::FocusLost => {
                self.lost_focus = true;
                false
            }
            Event::FocusGained => {
                let regained = std::mem::take(&mut self.lost_focus);
                if regained
                    && idle
                    && self.automatic_attempts < 6
                    && self.last_start.is_none_or(|last| {
                        now.saturating_duration_since(last) >= std::time::Duration::from_secs(60)
                    })
                {
                    self.automatic_attempts += 1;
                    self.last_start = Some(now);
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }
}

fn run_inner(
    mut dashboard: Dashboard,
    callback: Option<Arc<RefreshCallback>>,
    refresh_on_focus: bool,
) -> io::Result<()> {
    let mut job: Option<RefreshJob> = None;
    let mut focus_refresh = FocusRefresh::default();
    if callback.is_some() {
        dashboard.refresh_status = Some(if refresh_on_focus {
            "Focus refresh on | r refresh | c cancel | q quit"
        } else {
            "r refresh | c cancel | Tab view | / search | q quit"
        });
    }
    #[cfg(windows)]
    let mut windows_modes = WindowsModes::capture()?;
    terminal::enable_raw_mode()?;
    let mut restore = Restore(false);
    let mut stdout = io::stdout();
    crossterm::execute!(
        stdout,
        EnterAlternateScreen,
        crossterm::cursor::Hide,
        event::EnableFocusChange
    )?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;
    loop {
        // Ratatui samples the backend again during draw. A pre-draw size
        // can differ from the actual frame if a resize arrives between calls.
        let area = terminal.draw(|frame| dashboard.draw(frame))?.area;
        let size = (area.width, area.height);
        loop {
            if let Some(active) = &job {
                let result = active.result.try_recv();
                if !matches!(result, Err(mpsc::TryRecvError::Empty)) {
                    let cancelled = active.cancel.load(Ordering::Acquire);
                    dashboard.refresh_status = Some(if cancelled {
                        "Refresh cancelled | r retry | q quit"
                    } else {
                        match result {
                            Ok(Ok(snapshot)) if dashboard.accept_refresh(snapshot.clone()) => {
                                "Inventory refreshed | other views stale | r refresh | q quit"
                            }
                            _ => "Refresh failed or partial; prior data kept | r retry | q quit",
                        }
                    });
                    job = None;
                    break;
                }
            }
            if event::poll(std::time::Duration::from_millis(250))? {
                let event = event::read()?;
                let now = std::time::Instant::now();
                if refresh_on_focus
                    && focus_refresh.observe(&event, job.is_none() && !dashboard.searching, now)
                {
                    if let Some(callback) = &callback {
                        job = Some(RefreshJob::start(Arc::clone(callback)));
                        dashboard.refresh_status = Some("Focus refresh | c cancel | q quit");
                    }
                }
                if let (Some(callback), Event::Key(key)) = (&callback, &event) {
                    if !dashboard.searching
                        && dashboard.focused
                        && key.kind == KeyEventKind::Press
                        && key.modifiers.is_empty()
                    {
                        match key.code {
                            KeyCode::Char('r') if job.is_none() => {
                                job = Some(RefreshJob::start(Arc::clone(callback)));
                                focus_refresh.last_start = Some(now);
                                dashboard.refresh_status = Some("Refreshing | c cancel | q quit");
                            }
                            KeyCode::Char('c') => {
                                if let Some(active) = &job {
                                    active.cancel.store(true, Ordering::Release);
                                    dashboard.refresh_status =
                                        Some("Cancelling; prior data kept | q quit");
                                }
                            }
                            _ => {}
                        }
                    }
                }
                if dashboard.handle_event(event) {
                    drop(job);
                    drop(terminal);
                    let cleanup = restore.restore();
                    // Drop retries failed screen cleanup before restoring
                    // the exact original Windows console modes.
                    drop(restore);
                    #[cfg(windows)]
                    let cleanup = cleanup.and(windows_modes.restore());
                    return cleanup;
                }
                break;
            }
            // Some terminals coalesce or omit resize events. Check geometry
            // without busy-looping, refreshing providers or redrawing unchanged data.
            if terminal::size()? != size {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_refresh_requires_regain_cooldown_idle_and_has_session_cap() {
        use std::time::{Duration, Instant};
        let start = Instant::now();
        let mut gate = FocusRefresh::default();
        assert!(!gate.observe(&Event::FocusGained, true, start));
        assert!(!gate.observe(&Event::FocusLost, true, start));
        assert!(!gate.observe(&Event::FocusGained, false, start));
        assert!(!gate.observe(&Event::FocusLost, true, start));
        assert!(gate.observe(&Event::FocusGained, true, start));
        assert!(!gate.observe(&Event::FocusGained, true, start));
        assert!(!gate.observe(&Event::FocusLost, true, start));
        assert!(!gate.observe(&Event::FocusGained, true, start + Duration::from_secs(59)));
        for attempt in 1..6 {
            let at = start + Duration::from_secs(attempt * 60);
            assert!(!gate.observe(&Event::FocusLost, true, at));
            assert!(gate.observe(&Event::FocusGained, true, at));
        }
        let end = start + Duration::from_secs(600);
        assert!(!gate.observe(&Event::FocusLost, true, end));
        assert!(!gate.observe(&Event::FocusGained, true, end));
        assert_eq!(gate.automatic_attempts, 6);
    }

    #[test]
    fn refresh_rejects_old_wrong_scope_and_partial_observations() {
        let initial = crate::report::demo();
        let mut dashboard = Dashboard::new(&initial, None, None, None);
        assert!(!dashboard.accept_refresh(initial.clone()));
        let mut newer = initial.clone();
        newer.observed_at += 1;
        newer.scope.selection += 1;
        assert!(!dashboard.accept_refresh(newer.clone()));
        newer.scope = initial.scope.clone();
        newer.failure = Some(crate::inventory::Failure::PageBudget);
        assert!(!dashboard.accept_refresh(newer.clone()));
        newer.failure = None;
        newer.pages = 1;
        assert!(dashboard.accept_refresh(newer));
        let rendered = render_text(&dashboard, 100, 18).unwrap();
        assert!(rendered.contains("SESSION OBSERVATION"));
        assert!(rendered.contains("NOT LIVE AUTHORITY"));
    }

    #[test]
    fn refresh_preserves_selected_inventory_identity_after_insertion_and_rename() {
        let initial = crate::report::demo();
        let mut dashboard = Dashboard::new(&initial, None, None, None);
        dashboard.query = "fixture/".into();
        dashboard.cursor = 1;
        assert!(!dashboard.handle_event(Event::FocusLost));
        let selected = initial.repositories[1].id.clone();
        let mut newer = initial.clone();
        newer.observed_at += 1;
        newer.failure = None;
        newer.repositories[1].path = "fixture/renamed-project".into();
        let mut inserted = newer.repositories[0].clone();
        inserted.id = crate::inventory::RepoId::new("github.com", 1).unwrap();
        inserted.path = "fixture/added-project".into();
        newer.repositories.push(inserted);

        assert!(dashboard.accept_refresh(newer));
        assert_eq!(dashboard.cursor, 2);
        assert_eq!(
            dashboard.filtered_inventory_ids()[dashboard.cursor],
            &selected
        );
        assert!(dashboard.filtered()[dashboard.cursor].contains("fixture/renamed-project"));
        assert_eq!(dashboard.query, "fixture/");
        assert!(!dashboard.focused);
        assert_eq!(dashboard.tab, 0);
    }

    #[test]
    fn focus_changes_never_refresh_or_promote_historical_evidence() {
        let snapshot = crate::report::demo();
        let mut dashboard = Dashboard::new(&snapshot, None, None, None);
        let before = render_text(&dashboard, 100, 18).unwrap();
        assert!(!dashboard.handle_event(Event::FocusLost));
        let unfocused = render_text(&dashboard, 100, 18).unwrap();
        assert!(unfocused.contains("UNFOCUSED"));
        assert!(unfocused.contains("NOT LIVE AUTHORITY"));
        assert!(!dashboard.handle_event(Event::FocusGained));
        assert_eq!(render_text(&dashboard, 100, 18).unwrap(), before);
        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert!(dashboard.handle_event(Event::Key(ctrl_c)));
    }

    #[test]
    fn resize_preserves_historical_selection_filter_and_focus() {
        let snapshot = crate::report::demo();
        let mut dashboard = Dashboard::new(&snapshot, None, None, None);
        assert!(dashboard.select_view("Changes"));
        let key = |code| Event::Key(KeyEvent::new(code, KeyModifiers::NONE));
        assert!(!dashboard.handle_event(key(KeyCode::Char('/'))));
        assert!(!dashboard.handle_event(key(KeyCode::Char('z'))));
        assert!(!dashboard.handle_event(key(KeyCode::Enter)));
        assert!(!dashboard.handle_event(Event::FocusLost));
        let before = render_text(&dashboard, 100, 24).unwrap();
        assert!(before.contains("not absence proof"));
        assert!(before.contains("UNFOCUSED"));
        assert!(!dashboard.handle_event(Event::Resize(100, 6)));
        assert!(render_text(&dashboard, 100, 6)
            .unwrap()
            .contains("Resize terminal"));
        assert!(!dashboard.handle_event(Event::Resize(100, 24)));
        assert_eq!(render_text(&dashboard, 100, 24).unwrap(), before);
        assert!(!dashboard.handle_event(Event::FocusGained));
        let after = render_text(&dashboard, 100, 24).unwrap();
        assert!(after.contains("READ ONLY"));
        assert!(after.contains("not absence proof"));
        assert!(after.contains("NOT LIVE AUTHORITY"));
    }

    #[test]
    fn historical_attention_keeps_unknown_visible_during_search() {
        let snapshot = crate::report::demo();
        let report = serde_json::json!({
            "scope":snapshot.scope,"completeness":"historical",
            "live_authority":false,"remote_mutation":false,
            "rows":[
                {"historical_actor":"contributor","historical_action":"review_requested",
                 "path":"fixture/repo","number":7,"observed_at_unix":10},
                {"historical_actor":"unknown","historical_action":"insufficient_evidence",
                 "path":"fixture/other","number":8,"observed_at_unix":11}
            ]
        });
        let changes = serde_json::json!({
            "changed_count":"\u{202e}untrusted", "newly_observed_count":1
        });
        let mut dashboard =
            Dashboard::new(&snapshot, Some(&changes), None, None).with_attention(&report);
        assert!(dashboard.select_view("Changes"));
        let rendered = render_text(&dashboard, 100, 18).unwrap();
        assert!(rendered.contains("Changed: UNKNOWN"));
        assert!(!rendered.contains("untrusted"));
        assert!(dashboard.select_view("Attention"));
        let rendered = render_text(&dashboard, 100, 18).unwrap();
        assert!(rendered.contains("Historical contributor | review_requested"));
        assert!(rendered.contains("fixture/repo #7"));
        assert!(rendered.contains("CURRENT ACTOR UNKNOWN"));
        dashboard.query = "contributor".into();
        let filtered = render_text(&dashboard, 100, 18).unwrap();
        assert!(filtered.contains("CURRENT ACTOR UNKNOWN"));
        assert!(filtered.contains("NOT LIVE AUTHORITY"));
        assert!(filtered.contains("Historical contributor"));
        assert!(!filtered.contains("fixture/other"));
        assert_eq!(dashboard.rows[5].len(), 3);
        assert_eq!(report["rows"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn release_renderer_refuses_other_scope_and_asserted_authority() {
        let snapshot = crate::report::demo();
        let report = serde_json::json!({
            "scope":snapshot.scope,"completeness":"partial","live_authority":false,
            "installation_verified":false,"submission_authorized":false,
            "remote_mutation":false,"truncated":true,
            "rows":[{"channel":"scoop","package":"fixture-private","version":"1",
                     "decision":{"state":"unknown","actor":"unknown","reason":"unknown"}}]
        });
        let rows = release_rows(Some(&report), &snapshot.scope);
        assert!(rows[0].contains("fixture-private"));
        assert!(rows[1].contains("not absence proof"));
        for field in [
            "scope",
            "live_authority",
            "installation_verified",
            "submission_authorized",
            "remote_mutation",
        ] {
            let mut changed = report.clone();
            changed[field] = serde_json::json!(true);
            let rows = release_rows(Some(&changed), &snapshot.scope);
            assert_eq!(rows.len(), 1);
            assert!(rows[0].contains("UNKNOWN"));
            assert!(!rows[0].contains("fixture-private"));
        }
    }

    #[test]
    fn attention_renderer_refuses_other_scope_and_asserted_authority() {
        let snapshot = crate::report::demo();
        let original = serde_json::json!({
            "scope":snapshot.scope,"completeness":"historical",
            "live_authority":false,"remote_mutation":false,
            "rows":[{"path":"fixture/private-other-scope","number":7,
                     "historical_action":"review_requested","historical_actor":"contributor"}]
        });
        for (field, value) in [
            ("scope", serde_json::json!(null)),
            ("completeness", serde_json::json!("complete")),
            ("live_authority", serde_json::json!(true)),
            ("remote_mutation", serde_json::json!(true)),
        ] {
            let mut changed = original.clone();
            changed[field] = value;
            let mut dashboard =
                Dashboard::new(&snapshot, None, None, None).with_attention(&changed);
            assert!(dashboard.select_view("Attention"));
            let rendered = render_text(&dashboard, 100, 18).unwrap();
            assert!(rendered.contains("UNKNOWN"));
            assert!(!rendered.contains("private-other-scope"));
        }
    }

    #[test]
    fn explicit_theme_rejects_unknown_without_changing_state() {
        let snapshot = crate::report::demo();
        let mut dashboard = Dashboard::new(&snapshot, None, None, None);
        assert!(dashboard.select_theme("dark"));
        assert_eq!(dashboard.contrast, Contrast::Dark);
        assert!(!dashboard.select_theme("invalid"));
        assert_eq!(dashboard.contrast, Contrast::Dark);
        assert!(dashboard.select_theme("light"));
        assert_eq!(dashboard.contrast, Contrast::Light);
        assert!(dashboard.select_theme("auto"));
        assert_eq!(dashboard.contrast, Contrast::Terminal);
    }

    #[test]
    fn contrast_palettes_preserve_content_selection_and_unknowns() {
        let snapshot = crate::report::demo();
        let mut dashboard = Dashboard::new(&snapshot, None, None, None);
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        let black = Color::Rgb(0, 0, 0);
        let white = Color::Rgb(255, 255, 255);
        for tab in TABS {
            assert!(dashboard.select_view(tab));
            let original = render_text(&dashboard, 100, 18).unwrap();
            assert!(original.contains("NOT LIVE AUTHORITY"));
            for (contrast, fg, bg) in [
                (Contrast::Dark, white, black),
                (Contrast::Light, black, white),
            ] {
                assert!(!dashboard.key(key(KeyCode::Char('h'))));
                assert_eq!(dashboard.contrast, contrast);
                let rendered = render_text(&dashboard, 100, 18).unwrap();
                assert!(rendered.contains(&format!("theme: {}", contrast.label())));
                assert_eq!(
                    rendered.replace(&format!("theme: {}", contrast.label()), "theme: auto"),
                    original
                );
                for (width, height) in [(100, 18), (10, 4)] {
                    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
                    terminal.draw(|frame| dashboard.draw(frame)).unwrap();
                    let cells = &terminal.backend().buffer().content;
                    assert!(cells.iter().all(|cell| cell.fg == fg && cell.bg == bg));
                    if width == 100 && !dashboard.filtered().is_empty() {
                        assert!(cells
                            .iter()
                            .any(|cell| cell.modifier.contains(Modifier::BOLD)));
                    }
                }
            }
            assert!(!dashboard.key(key(KeyCode::Char('h'))));
            assert_eq!(dashboard.contrast, Contrast::Terminal);
            assert_eq!(render_text(&dashboard, 100, 18).unwrap(), original);
        }
        assert!(dashboard.select_view("Attention"));
        assert!(!dashboard.key(key(KeyCode::Char('/'))));
        assert!(!dashboard.key(key(KeyCode::Char('h'))));
        assert_eq!(dashboard.query, "h");
        assert_eq!(dashboard.contrast, Contrast::Terminal);
        assert!(!dashboard.key(key(KeyCode::Enter)));
        let before = render_text(&dashboard, 100, 18).unwrap();
        assert!(!dashboard.key(key(KeyCode::Char('h'))));
        assert_eq!(dashboard.query, "h");
        assert_eq!(
            render_text(&dashboard, 100, 18)
                .unwrap()
                .replace("theme: dark", "theme: auto"),
            before
        );
    }

    #[test]
    fn rendered_geometry_detects_coalesced_resize_back_to_original_size() {
        use ratatui::backend::Backend;

        let snapshot = crate::report::demo();
        let dashboard = Dashboard::new(&snapshot, None, None, None);
        let mut terminal = Terminal::new(TestBackend::new(100, 24)).unwrap();
        let before = terminal.backend().size().unwrap();
        // A resize after the old pre-draw sample but before autoresize.
        terminal.backend_mut().resize(100, 6);
        let rendered = terminal.draw(|frame| dashboard.draw(frame)).unwrap().area;
        assert_eq!((rendered.width, rendered.height), (100, 6));
        // The second resize returns to the original size without an event.
        terminal.backend_mut().resize(100, 24);
        let current = terminal.backend().size().unwrap();
        assert_eq!(before, current);
        assert_ne!(
            (rendered.width, rendered.height),
            (current.width, current.height)
        );
        let restored = terminal.draw(|frame| dashboard.draw(frame)).unwrap().area;
        assert_eq!((restored.width, restored.height), (100, 24));
        let content: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(content.contains("NOT LIVE AUTHORITY"));
    }

    #[test]
    fn compact_terminal_keeps_authority_and_actor_warnings_visible() {
        let snapshot = crate::report::demo();
        let mut dashboard = Dashboard::new(&snapshot, None, None, None);
        for tab in TABS {
            assert!(dashboard.select_view(tab));
            dashboard.query = "no-such-fixture-row".into();
            for width in 20..60 {
                for height in [8, 18] {
                    let rendered = render_text(&dashboard, width, height).unwrap();
                    assert!(rendered.contains("NOT LIVE AUTHORITY"));
                    assert!(rendered.contains("STALE"));
                    assert!(rendered.contains("Not absence proof"));
                    if tab == "Attention" {
                        assert!(rendered.contains("ACTOR UNKNOWN"));
                    }
                }
            }
        }
    }

    #[test]
    fn terminal_buffer_navigation_search_and_unknowns() {
        let snapshot = crate::report::demo();
        let mut dashboard = Dashboard::new(&snapshot, None, None, None);
        let before = render_text(&dashboard, 100, 18).unwrap();
        assert!(before.contains("HISTORICAL"));
        assert!(before.contains("NOT LIVE AUTHORITY"));
        assert!(render_text(&dashboard, 10, 4).unwrap().contains("Resize"));
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        assert!(!dashboard.key(key(KeyCode::Tab)));
        assert!(render_text(&dashboard, 100, 18)
            .unwrap()
            .contains("two historical observations"));
        for _ in 0..4 {
            dashboard.key(key(KeyCode::Tab));
        }
        assert!(render_text(&dashboard, 100, 18)
            .unwrap()
            .contains("UNKNOWN"));
        dashboard.key(key(KeyCode::Char('/')));
        dashboard.key(key(KeyCode::Char('z')));
        dashboard.key(key(KeyCode::Enter));
        assert!(render_text(&dashboard, 100, 18)
            .unwrap()
            .contains("not absence proof"));
        assert!(dashboard.key(key(KeyCode::Char('q'))));
        assert_eq!(inert("abc\u{1b}[31m"), "abc?[31m");
    }
}
