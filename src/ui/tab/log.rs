use std::fmt::Display;

use anyhow::Result;
use ratatui::crossterm::event::Event;
use ratatui::crossterm::event::KeyEvent;
use ratatui::crossterm::event::KeyEventKind;
use ratatui::prelude::*;
use ratatui::widgets::*;
use ratatui_textarea::CursorMove;
use ratatui_textarea::TextArea;
use tracing::instrument;

use crate::app::TabId;
use crate::app::command;
use crate::app::command::ActsOn;
use crate::app::command::Command;
use crate::background_tasks::BackgroundTasks;
use crate::background_tasks::TaskResult;
use crate::background_tasks::TaskSlot;
use crate::commander::ids::CommitId;
use crate::commander::log::LOG_LINES_PER_ITEM;
use crate::commander::log::Relative;
use crate::commander::log::Revision;
use crate::commander::new_commander;
use crate::env::get_env;
use crate::event::Mouse;
use crate::keybinds::Binding;
use crate::keybinds::DetailsPanelEvent;
use crate::keybinds::DetailsPanelKeybinds;
use crate::keybinds::LogTabEvent;
use crate::keybinds::LogTabKeybinds;
use crate::keybinds::PopupEvent;
use crate::keybinds::PopupKeybinds;
use crate::keybinds::Relation;
use crate::selection::Selection;
use crate::theme::Role;
use crate::ui::AppAction;
use crate::ui::Component;
use crate::ui::ComponentInputResult;
use crate::ui::Scroll;
use crate::ui::Tab;
use crate::ui::dialog::MessagePopup;
use crate::ui::dialog::log_context_menu;
use crate::ui::dialog::push_menu;
use crate::ui::dialog::relative_select;
use crate::ui::panel::CommitShowPanel;
use crate::ui::panel::LogPanel;
use crate::ui::panel::MouseInput;
use crate::ui::panel::copy_marked;
use crate::ui::panel::route_mouse;
use crate::ui::styles::clear;
use crate::ui::utils::PaneDivider;
use crate::ui::utils::centered_rect_line_height;

/// How far the tab reads before it is asked for more. A revset that puts
/// every change of a long-lived repo in the log runs to thousands of them,
/// which take as many jj has to render.
const INITIAL_LIMIT: usize = 200;

/// Log tab. Shows `jj log` in main panel and shows selected change details of in details panel.
pub struct LogTab<'a> {
    /// The revset filter to apply to jj log
    log_revset: Option<String>,

    /// How many changes the tab reads
    limit: usize,

    /// Editor for the filter, up while it is being changed
    log_revset_textarea: Option<TextArea<'a>>,

    /// The list of changes shown to the left
    log_panel: LogPanel<'a, Revision>,

    /// The panel showing change content to the right
    revision_panel: CommitShowPanel,

    /// The currently selected change. It is a copy of `self.log_panel.selected`,
    /// so if these differ, we need to update `self.revision`
    revision: Revision,

    pane_divider: PaneDivider,
    keybinds: LogTabKeybinds,
    details_keybinds: DetailsPanelKeybinds,
    revset_keybinds: PopupKeybinds,

    stale: bool,
}

/**
# Supporting functions
Normally the event handling code would call
member functions on log_panel and revision_panel, but some operations
are a little more complex. They get a supporting function.

The main functions are:

* [set_revision](LogTab::set_revision) - Move the selection to a particular
  commit. Update panels.

* [refresh_log_output](LogTab::refresh_log_output) - Update the log panel
  by running `jj log`, and update the details panel.
  (called by refresh)

* [sync_revision_output](LogTab::sync_revision_output) - Make right panel show
  what left panel selected.
  (called by refresh_log_output)
*/
impl<'a> LogTab<'a> {
    #[instrument(level = "info", name = "Initializing log tab", parent = None, skip(background_tasks))]
    pub fn new(background_tasks: BackgroundTasks, revision: Revision) -> Self {
        let keybinds = LogTabKeybinds::new();
        let details_keybinds = DetailsPanelKeybinds::new();

        let pane_divider = PaneDivider::default();

        Self {
            log_revset: get_env().default_revset.clone(),
            log_revset_textarea: None,

            limit: INITIAL_LIMIT,

            log_panel: LogPanel::new(revision.clone(), LOG_LINES_PER_ITEM),

            revision,
            revision_panel: CommitShowPanel::new(TabId::Log, background_tasks),

            pane_divider,
            keybinds,
            details_keybinds,
            revset_keybinds: PopupKeybinds::text(),

            stale: true,
        }
    }

    /// The revset the log is showing, where it is showing one of its own
    /// rather than what jj lists by default.
    pub fn revset(&self) -> Option<&str> {
        self.log_revset.as_deref()
    }

    /// How many changes the log has marked.
    pub fn marks(&self) -> usize {
        self.log_panel.marked.len()
    }

    /// How many of the marked changes the log is not showing.
    pub fn hidden_marks(&self) -> usize {
        self.log_panel.hidden_marks()
    }

    /// Stop marking the changes that were marked, whatever they were
    /// marked for having been done to them.
    pub fn clear_marks(&mut self) {
        self.log_panel.marked.clear();
    }

    /// Hold the marked changes out to whatever comes next.
    fn hold_marks_out(&mut self) {
        self.log_panel.use_marks = true;
    }

    /// Stop holding the marks out, whatever has just been handed them.
    pub fn marks_taken(&mut self) {
        self.log_panel.use_marks = false;
    }

    /// Move the cursor, updating the details panel. The log itself is
    /// left as it was.
    pub fn set_revision(&mut self, revision: Revision) {
        self.log_panel.set_selected(revision);
        self.sync_revision_output();
    }

    /// Update the log panel and diff panel. This will also refresh
    /// the diff cache.
    fn refresh_log_output(&mut self) {
        let log = new_commander().get_log(&self.log_revset, self.limit);

        // Reading as many changes as were asked for says that there may
        // well be more, which is when the key that reads further is worth
        // mentioning.
        let more = log.as_ref().is_ok_and(|log| log.items.len() >= self.limit);
        let subject = match &self.log_revset {
            Some(log_revset) => format!("Log for: {log_revset}"),
            None => "Log".to_owned(),
        };
        let title = if more {
            format!(" {subject} (newest {}, m for more) ", self.limit)
        } else {
            format!(" {subject} ")
        };

        self.log_panel.show(log, title);
        self.revision_panel.set_active(self.log_panel.items());
        self.sync_revision_output();
    }

    /// Extract selection from log panel and update change details panel
    fn sync_revision_output(&mut self) {
        self.revision = self.log_panel.selected.clone();
        let title = format!(" Details for {} ", self.revision.change_id);
        self.revision_panel.show(Some(self.revision.clone()), title);
    }
}

impl Relation {
    /// The relatives of the commit in this direction, in the order to
    /// offer them in.
    fn of(self, commit_id: &CommitId) -> Result<Vec<Relative>> {
        let commander = new_commander();
        match self {
            Self::Parent => commander.get_commit_parents(commit_id),
            Self::Child => commander.get_commit_children(commit_id),
        }
    }

    /// The title of a popup saying why the move did not happen.
    fn goto_title(self) -> &'static str {
        match self {
            Self::Parent => "Go to parent",
            Self::Child => "Go to child",
        }
    }

    /// The title of the popup asking which relative to move to.
    fn select_title(self) -> &'static str {
        match self {
            Self::Parent => "Select parent",
            Self::Child => "Select child",
        }
    }
}

impl Display for Relation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Parent => write!(f, "parent"),
            Self::Child => write!(f, "child"),
        }
    }
}

/**
# Event handling
[`LogTab::handle_event`] turns an event into the request it stands for,
taking whatever that request acts on off the selection. The app runs it
from there.
*/
impl<'a> LogTab<'a> {
    /// What the operations in a menu or behind a key would act on: the
    /// marked changes once the prefix key has asked for them, and
    /// nothing otherwise, leaving every operation its own default.
    fn marked(&self) -> Vec<CommitId> {
        if self.log_panel.use_marks {
            self.log_panel.marked.iter().cloned().collect()
        } else {
            vec![]
        }
    }

    /// The menu of what can be done to the selected change, put at
    /// `anchor` or centered when there is nowhere to point at.
    fn context_menu(&mut self, anchor: Option<Position>) -> Result<Option<AppAction>> {
        let menu = log_context_menu(
            get_env().jj_config.clone(),
            anchor,
            &self.revision,
            &self.marked(),
        )?;
        self.marks_taken();

        Ok(Some(AppAction::SetPopup(Box::new(menu))))
    }

    /// Move the selection the way `relation` points, asking which
    /// relative to go to unless there is a single one.
    fn handle_goto(&mut self, relation: Relation) -> Result<Option<AppAction>> {
        let message = |text: String| {
            Ok(Some(AppAction::SetPopup(Box::new(MessagePopup::new(
                relation.goto_title(),
                text,
            )))))
        };

        let relatives = match relation.of(&self.revision.commit_id) {
            Ok(relatives) => relatives,
            Err(err) => return message(err.to_string()),
        };

        if relatives.is_empty() {
            return message(format!("This change has no {relation}"));
        }

        // Selecting a change the log does not hold would leave the list
        // without a highlight, and the next scroll would start over at its
        // first change.
        let (mut relatives, out_of_view): (Vec<_>, Vec<_>) = relatives
            .into_iter()
            .partition(|relative| self.log_panel.shows_item(&relative.revision));

        match relatives.len() {
            0 => message(format!("The log holds no {relation} of this change")),
            1 => {
                self.set_revision(relatives.remove(0).revision);
                Ok(None)
            }
            _ => Ok(Some(AppAction::SetPopup(Box::new(relative_select(
                relation.select_title(),
                &relatives,
                &out_of_view,
            ))))),
        }
    }

    /// What a key press asks of the tab, be it of the details panel or
    /// of the log itself.
    fn input_key(&mut self, key: KeyEvent) -> Result<ComponentInputResult> {
        match self.details_keybinds.match_event(key) {
            DetailsPanelEvent::Unbound => {}
            ev => {
                self.revision_panel.handle_event(ev);
                self.marks_taken();
                return Ok(ComponentInputResult::Handled);
            }
        }

        match self.keybinds.match_event(key) {
            // Whoever else wants the key is welcome to it, and to the
            // marks with it: the context menu and the command popup are
            // opened from outside the tab.
            LogTabEvent::Unbound => Ok(ComponentInputResult::NotHandled),
            LogTabEvent::UseMarks => {
                self.hold_marks_out();
                Ok(ComponentInputResult::Handled)
            }
            event => {
                // Held back so that the marks are given up even where
                // the operation could not be asked for.
                let result = self.handle_event(event);
                self.marks_taken();

                Ok(result?.into())
            }
        }
    }

    fn handle_event(&mut self, log_tab_event: LogTabEvent) -> Result<Option<AppAction>> {
        match log_tab_event {
            LogTabEvent::ToggleHeadMark => {
                self.log_panel.toggle_item_mark();
                self.sync_revision_output();
            }
            LogTabEvent::ClearMarks => {
                self.clear_marks();
                self.sync_revision_output();
            }
            LogTabEvent::Duplicate => {
                let acts_on = ActsOn::marked_or(&self.marked(), &self.revision.commit_id);
                return Ok(Some(AppAction::Run(Command::Duplicate(acts_on))));
            }

            LogTabEvent::Parallelize => {
                return Ok(Some(command::parallelize(&self.marked())));
            }

            LogTabEvent::CreateNew { describe } => {
                return Ok(Some(command::ask_new_change_from_selection(
                    &self.revision,
                    &self.marked(),
                    describe,
                )));
            }
            LogTabEvent::Rebase => {
                return Ok(Some(command::rebase(&self.marked(), &self.revision)?));
            }
            LogTabEvent::Squash { ignore_immutable } => {
                return Ok(Some(command::ask_squash(
                    &self.revision,
                    &self.marked(),
                    ignore_immutable,
                )?));
            }
            LogTabEvent::EditChange { ignore_immutable } => {
                return Ok(Some(command::ask_edit(
                    &self.revision,
                    format!("Change: {}", self.revision.change_id.as_str()),
                    ignore_immutable,
                )));
            }
            LogTabEvent::Abandon => {
                return Ok(Some(command::ask_abandon(&self.revision, self.marked())));
            }
            LogTabEvent::Absorb => {
                return Ok(Some(AppAction::Run(Command::Absorb(self.revision.clone()))));
            }
            LogTabEvent::Describe => {
                return Ok(Some(command::describe(&self.revision)?));
            }
            LogTabEvent::Commit => {
                return Ok(Some(command::commit()?));
            }
            LogTabEvent::EditRevset => {
                let mut textarea = TextArea::new(
                    self.log_revset
                        .as_ref()
                        .unwrap_or(&"".to_owned())
                        .lines()
                        .map(String::from)
                        .collect(),
                );
                textarea.move_cursor(CursorMove::End);
                self.log_revset_textarea = Some(textarea);
                return Ok(None);
            }
            LogTabEvent::SetBookmark => {
                return Ok(Some(command::set_bookmark(
                    get_env().jj_config.clone(),
                    &self.revision,
                )));
            }
            LogTabEvent::OpenFiles => {
                return Ok(Some(AppAction::ViewFiles(self.revision.clone())));
            }
            LogTabEvent::OpenEvolog => {
                return Ok(Some(AppAction::ViewEvolog(self.revision.clone())));
            }
            LogTabEvent::CopyChangeId => {
                return Ok(Some(AppAction::Run(Command::Copy(
                    self.revision.change_id.as_string(),
                ))));
            }
            LogTabEvent::CopyRev => {
                return Ok(Some(AppAction::Run(Command::Copy(
                    self.revision.commit_id.as_str().to_owned(),
                ))));
            }
            LogTabEvent::Push(scope) => {
                return Ok(Some(command::push(&self.revision, scope)));
            }
            LogTabEvent::PushMenu => {
                return Ok(Some(AppAction::SetPopup(Box::new(push_menu(
                    self.log_panel.selected_position(),
                    &self.revision,
                )))));
            }
            LogTabEvent::Fetch { all_remotes } => {
                return Ok(Some(AppAction::Run(Command::Fetch { all_remotes })));
            }
            LogTabEvent::Goto(relation) => {
                return self.handle_goto(relation);
            }
            LogTabEvent::LoadMore => {
                self.limit = self.limit.saturating_mul(2);
                self.refresh_log_output();
            }

            // Both are taken before an event is dispatched at all.
            LogTabEvent::UseMarks | LogTabEvent::Unbound => {}
        };
        Ok(None)
    }
}

impl Tab for LogTab<'_> {
    fn refresh(&mut self) -> Result<()> {
        // The log we are about to read leaves the working copy alone, so
        // following the selection has to as well, or the two disagree.
        let mut commander = new_commander();
        commander.ignore_working_copy();

        let latest_revision = commander.get_revision_latest(&self.revision)?;
        self.log_panel.set_selected(latest_revision);
        self.refresh_log_output();
        self.stale = false;

        Ok(())
    }

    fn mark_stale(&mut self) {
        self.stale = true;
    }

    fn config_changed(&mut self) {
        self.revision_panel.config_changed();
        self.keybinds = LogTabKeybinds::new();
        self.revset_keybinds = PopupKeybinds::text();
        self.details_keybinds = DetailsPanelKeybinds::new();
    }

    fn toggle_layout(&mut self) {
        self.pane_divider.toggle_layout();
    }

    fn is_stale(&self) -> bool {
        self.stale
    }

    fn drop_caches(&mut self) {
        self.revision_panel.mark_dirty();
    }

    fn scroll_main_panel(&mut self, scroll: Scroll) -> Result<()> {
        self.log_panel
            .scroll_relative(scroll.distance(self.log_panel.visible_items()));
        self.sync_revision_output();
        Ok(())
    }

    fn focus_current(&mut self) -> Result<()> {
        self.set_revision(new_commander().get_current_revision()?);
        Ok(())
    }

    fn open_context_menu(&mut self) -> Result<Option<AppAction>> {
        self.context_menu(self.log_panel.selected_position())
    }

    fn selection(&self) -> Selection {
        Selection::default()
            .revision(&self.revision, false)
            .marked(&self.marked())
    }

    fn main_panel_bindings(&self) -> Vec<Binding> {
        self.keybinds.bindings()
    }

    fn details_panel_bindings(&self) -> Vec<Binding> {
        self.details_keybinds.bindings()
    }
}

impl Component for LogTab<'_> {
    fn update(&mut self) -> Result<Option<AppAction>> {
        self.revision_panel.update();

        Ok(None)
    }

    fn task_done(&mut self, result: TaskResult) -> Result<Option<AppAction>> {
        if let TaskSlot::CommitShow(_, request) = result.slot {
            self.revision_panel.task_done(request, result.output);
        }
        Ok(None)
    }

    fn needs_periodic_redraw(&self) -> bool {
        self.revision_panel.needs_periodic_redraw()
    }

    fn draw(
        &mut self,
        f: &mut ratatui::prelude::Frame<'_>,
        area: ratatui::prelude::Rect,
    ) -> Result<()> {
        let chunks = self.pane_divider.split(area);

        // Draw log
        self.log_panel.draw(f, chunks[0])?;

        // Draw change details
        self.revision_panel.draw(f, chunks[1]);

        // Draw revset textarea
        {
            if let Some(log_revset_textarea) = self.log_revset_textarea.as_mut() {
                let block = Block::bordered()
                    .title(Span::styled(" Revset ", Role::PopupTitle.style()))
                    .title_alignment(Alignment::Center)
                    .border_type(BorderType::Rounded)
                    .border_style(Role::PopupBorder.style());
                let area = centered_rect_line_height(area, 30, 7);
                clear(f, area);
                f.render_widget(&block, area);

                let popup_chunks = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([Constraint::Fill(1), Constraint::Length(2)])
                    .split(block.inner(area));

                f.render_widget(&*log_revset_textarea, popup_chunks[0]);

                let help = Paragraph::new(vec![self.revset_keybinds.hint("accept").into()])
                    .style(Role::Hint.style())
                    .alignment(Alignment::Center)
                    .block(
                        Block::default()
                            .borders(Borders::TOP)
                            .border_type(BorderType::Rounded)
                            .border_style(Role::Separator.style()),
                    );

                f.render_widget(help, popup_chunks[1]);
            }
        }

        Ok(())
    }

    fn input(&mut self, event: Event) -> Result<ComponentInputResult> {
        if let Some(log_revset_textarea) = self.log_revset_textarea.as_mut() {
            if let Event::Key(key) = event {
                match self.revset_keybinds.match_event(key) {
                    PopupEvent::Accept => {
                        let log_revset = log_revset_textarea.lines().join("\n");
                        self.log_revset = if log_revset.trim().is_empty() {
                            None
                        } else {
                            Some(log_revset)
                        };
                        self.refresh_log_output();
                        self.log_revset_textarea = None;
                        return Ok(ComponentInputResult::Handled);
                    }
                    PopupEvent::Cancel => {
                        self.log_revset_textarea = None;
                        return Ok(ComponentInputResult::Handled);
                    }
                    _ => (),
                }
            }
            log_revset_textarea.input(event);
            return Ok(ComponentInputResult::Handled);
        }

        if let Event::Key(key) = &event {
            let key = *key;
            if key.kind != KeyEventKind::Press {
                return Ok(ComponentInputResult::Handled);
            }

            return self.input_key(key);
        }

        Ok(ComponentInputResult::Handled)
    }

    fn input_mouse(&mut self, mouse: Mouse) -> Result<ComponentInputResult> {
        if self.pane_divider.handle_mouse(mouse) {
            return Ok(ComponentInputResult::Handled);
        }
        // Acting on a change with the mouse gives the marks up the way a
        // key does; the menu is handed them as it is built.
        match route_mouse(mouse, &mut [&mut self.log_panel, &mut self.revision_panel]) {
            MouseInput::Scroll(delta) => {
                self.log_panel.scroll_relative(delta);
                self.marks_taken();
            }
            MouseInput::Select(index) => {
                if let Some(revision) = self.log_panel.item_at_log_line(index) {
                    self.log_panel.set_selected_in_place(revision);
                }
                self.marks_taken();
            }
            // The press before this one selected the change, so all that
            // is left to do is mark it.
            MouseInput::Activate => {
                self.log_panel.toggle_item_mark();
                self.marks_taken();
            }
            // The graph takes lines of its own, which name no change
            // for a menu to act on.
            MouseInput::Context(index) => {
                if let Some(revision) = self.log_panel.item_at_log_line(index) {
                    self.log_panel.set_selected_in_place(revision);
                    self.sync_revision_output();
                    return Ok(self.context_menu(Some(mouse.position()))?.into());
                }
            }
            MouseInput::Copy(text) => {
                self.marks_taken();
                return Ok(copy_marked(text));
            }
            MouseInput::Handled => {}
            MouseInput::NotHandled => return Ok(ComponentInputResult::NotHandled),
        }
        self.sync_revision_output();
        Ok(ComponentInputResult::Handled)
    }
}

#[cfg(test)]
mod tests {
    use ratatui::crossterm::event::KeyCode;

    use super::*;
    use crate::commander::ids::ChangeId;
    use crate::env::set_test_env;

    fn tab() -> LogTab<'static> {
        set_test_env();
        let (sender, _receiver) = std::sync::mpsc::channel();

        let revision = Revision {
            change_id: ChangeId(String::new()),
            commit_id: CommitId(String::new()),
            divergent: false,
            immutable: false,
            local_bookmarks: Vec::new(),
        };

        LogTab::new(BackgroundTasks::new(sender), revision)
    }

    #[test]
    fn the_marks_are_handed_to_the_key_after_the_prefix_only() -> Result<()> {
        let mut tab = tab();
        let marked = CommitId("abc".to_owned());
        tab.log_panel.marked.insert(marked.clone());

        assert!(tab.marked().is_empty());

        tab.input_key(KeyEvent::from(KeyCode::Char(';')))?;
        assert_eq!(tab.marked(), vec![marked]);

        tab.input_key(KeyEvent::from(KeyCode::Char('m')))?;
        assert!(tab.marked().is_empty());

        Ok(())
    }

    #[test]
    fn the_marks_wait_for_a_key_the_tab_does_not_act_on() -> Result<()> {
        let mut tab = tab();
        let marked = CommitId("abc".to_owned());
        tab.log_panel.marked.insert(marked.clone());

        tab.input_key(KeyEvent::from(KeyCode::Char(';')))?;
        // Whoever else takes the key may be the one opening the context
        // menu, which is offered the marks in turn.
        tab.input_key(KeyEvent::from(KeyCode::F(12)))?;
        assert_eq!(tab.marked(), vec![marked]);

        // Whatever it was that took the key says so once it has been
        // handed them.
        tab.marks_taken();
        assert!(tab.marked().is_empty());

        Ok(())
    }

    #[test]
    fn asking_for_more_changes_reads_further_back_every_time() -> Result<()> {
        let mut tab = tab();

        tab.handle_event(LogTabEvent::LoadMore)?;
        assert_eq!(tab.limit, INITIAL_LIMIT * 2);

        tab.handle_event(LogTabEvent::LoadMore)?;
        assert_eq!(tab.limit, INITIAL_LIMIT * 4);

        Ok(())
    }
}
