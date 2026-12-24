/*! A details panel showing the output of a jj command.

The panel keeps what it is to show, and has the output for it produced by
a background task, so that a command jj takes a while to answer leaves the
UI responsive. What it has rendered goes into a
[cache](super::output_cache), so that coming back to it is instant.
*/

use ratatui::layout::Rect;
use ratatui::prelude::Frame;
use ratatui::text::Line;
use ratatui::text::Text;
use tracing::error;

use super::DetailsPanel;
use super::LargeStringContent;
use super::MouseInput;
use super::PanelMouseInput;
use super::TextContent;
use super::output_cache::OutputCache;
use super::output_cache::OutputKey;
use super::output_cache::OutputRequest;
use crate::app::TabId;
use crate::background_tasks::BackgroundTasks;
use crate::background_tasks::TaskOutput;
use crate::env::DiffFormat;
use crate::env::get_env;
use crate::event::Mouse;
use crate::keybinds::DetailsPanelEvent;
use crate::theme::Role;
use crate::ui::styles::panel_title;
use crate::ui::utils::PanelWait;
use crate::ui::utils::error_text;

/// How many of the documents just after the one on screen are produced
/// before the user asks for them.
const PREFETCH_AHEAD: usize = 5;

/// What the panel renders, and the title it renders it under. The title
/// travels with the content, so that what is left on screen while the
/// next thing is produced keeps the title it went up with.
#[derive(Clone)]
struct Shown<K> {
    key: K,
    title: String,
}

/// A details panel showing jj output, as described in the [module
/// documentation](self).
pub struct OutputPanel<K: OutputKey> {
    /// The tab this panel belongs to, so that the results of the tasks it
    /// submits find their way back to it
    owner: TabId,

    /// The panel the output is rendered into
    panel: DetailsPanel,

    /// What to show, if there is anything
    subject: Option<K::Subject>,

    /// What the panel may come to show, in the order the tab lists it in.
    /// The ones just after `subject` are produced ahead of being asked for.
    active: Vec<K::Subject>,

    /// The title to show `subject` under
    title: String,

    /// What the panel renders. This lags behind `subject` while we wait
    /// for the command
    shown: Option<Shown<K>>,

    /// Cached output
    cache: OutputCache<K>,

    /// The output the panel wants, as it wants it rendered
    request: Option<OutputRequest<K>>,

    /// The wait for the output of `request`
    wait: PanelWait,

    /// The format changes are rendered in
    diff_format: DiffFormat,

    /// The format the configuration asks for, which the panel goes back
    /// to when it changes rather than whenever anything else does.
    configured_format: DiffFormat,

    /// Where the command is run, so it does not block the UI thread
    background_tasks: BackgroundTasks,
}

impl<K: OutputKey> OutputPanel<K> {
    /// An empty panel, showing nothing yet.
    pub fn new(owner: TabId, background_tasks: BackgroundTasks) -> Self {
        Self {
            owner,
            panel: DetailsPanel::new(),
            subject: None,
            active: Vec::new(),
            title: String::new(),
            shown: None,
            cache: OutputCache::new(),
            request: None,
            wait: PanelWait::default(),
            diff_format: get_env().jj_config.diff_format(),
            configured_format: get_env().jj_config.diff_format(),
            background_tasks,
        }
    }

    /// Show `subject` under `title`. Without a subject the panel stays
    /// empty under the title.
    pub fn show(&mut self, subject: Option<K::Subject>, title: String) {
        self.subject = subject;
        self.title = title;
        // A tab syncs its panels after the main loop has called
        // [Self::update], so waiting for the next one would leave the
        // panel a frame behind.
        self.update();
    }

    /// Make sure what the panel is to show is on its way. This is where
    /// the width the panel got in the last frame enters the request, and
    /// asking is a no-op once the output is cached or already being
    /// produced.
    pub fn update(&mut self) {
        let panel_width = self.panel.columns() as usize;
        let request = self.subject.clone().map(|subject| {
            OutputRequest::new(K::new(subject, self.diff_format.clone()), panel_width)
        });

        if request != self.request {
            // The request we were waiting for is for a panel that has
            // since changed size, so there is nothing left for it to fill.
            if let Some(stale) = &self.request
                && request
                    .as_ref()
                    .is_some_and(|request| request.differs_only_in_width(stale))
            {
                self.background_tasks
                    .cancel(&K::slot(self.owner, stale.clone()));
            }
            self.request = request;
            self.wait.end();
        }

        self.submit_shown(panel_width);
        self.prefetch_ahead(panel_width);
    }

    /// Have the output the panel is to show produced, unless the cache can
    /// already serve it.
    fn submit_shown(&mut self, panel_width: usize) {
        let Some(request) = self.request.clone() else {
            return;
        };
        if self.cache.is_fresh(&request) {
            self.wait.end();
            return;
        }

        self.wait.begin();

        // The panel reports the width it was drawn at last, so before the
        // first frame there is no width to produce for yet. The wait keeps
        // the main loop coming back until there is.
        if panel_width == 0 {
            return;
        }

        self.submit(request);
    }

    /// Have the document after the one on screen produced, so that moving
    /// the selection onto it finds it already there. Only one runs at a
    /// time, and only once the panel has what it shows, so what the user
    /// is waiting for never queues behind a document nobody asked for.
    fn prefetch_ahead(&mut self, panel_width: usize) {
        if panel_width == 0 || self.wait.is_waiting() {
            return;
        }

        let Some(shown) = &self.subject else {
            return;
        };
        let Some(request) = ahead_of(&self.active, shown, PREFETCH_AHEAD)
            .iter()
            .map(|subject| {
                let key = K::new(subject.clone(), self.diff_format.clone());
                OutputRequest::new(key, panel_width)
            })
            .find(|request| !self.cache.is_fresh(request))
        else {
            return;
        };

        self.submit(request);
    }

    /// Run `request` in the background. A request already in flight is
    /// left to finish, so re-submitting the one we are still waiting for
    /// costs nothing.
    fn submit(&self, request: OutputRequest<K>) {
        self.background_tasks
            .submit(K::slot(self.owner, request.clone()), move |cancel| {
                request.run(cancel)
            });
    }

    /// Take the output of a finished command into the cache.
    ///
    /// A result for something the user has already moved on from is cached
    /// too: it is what makes coming back to it instant.
    pub fn task_done(&mut self, request: OutputRequest<K>, output: TaskOutput) {
        // A rendering at a width the panel has since left would replace
        // the one it is waiting for.
        if self
            .request
            .as_ref()
            .is_some_and(|wanted| wanted.differs_only_in_width(&request))
        {
            return;
        }

        // A failing command has nothing useful to display, so the error is
        // cached in place of the output and shown instead of it.
        if let Err(err) = &output {
            error!("'{}' failed: {err}", K::COMMAND);
        }

        if self.request.as_ref() == Some(&request) {
            self.wait.end();
        }
        self.cache.insert_document(request.into_value(output));
    }

    /// Whether what the panel shows changes without anything happening,
    /// because it is waiting for output it wants or is saying something
    /// that goes away on its own.
    pub fn needs_periodic_redraw(&self) -> bool {
        self.wait.is_waiting() || self.panel.is_flashing()
    }

    /// Declare what is worth keeping in the cache. Whatever the panel may
    /// come to show belongs here, so that the output for a change that has
    /// been rewritten stands in for it until the new one is ready.
    pub fn set_active(&mut self, subjects: Vec<K::Subject>) {
        self.active = subjects.clone();
        self.cache.set_active(subjects, &self.diff_format);
    }

    /// Produce everything the panel comes to show again, the repo having
    /// moved on since it was last rendered.
    pub fn mark_dirty(&mut self) {
        self.cache.mark_dirty();
    }

    /// Render in the format the configuration now asks for, whatever the
    /// panel was toggled to before it said so. A format it still asks
    /// for leaves the panel toggled where it is.
    pub fn config_changed(&mut self) {
        let configured = get_env().jj_config.diff_format();
        if configured != self.configured_format {
            self.configured_format = configured.clone();
            self.diff_format = configured;
        }
    }

    pub fn handle_event(&mut self, event: DetailsPanelEvent) {
        match event {
            // The next update asks for the output in the new format
            DetailsPanelEvent::ToggleDiffFormat => {
                self.diff_format = self.diff_format.get_next(&get_env().jj_config)
            }
            event => self.panel.handle_event(event),
        }
    }

    pub fn draw(&mut self, f: &mut Frame<'_>, area: Rect) {
        let shown = self.to_render();
        let title = match &shown {
            Some(shown) => shown.title.clone(),
            None => self.title.clone(),
        };
        // The format of what is on screen, which while we wait for a
        // toggle to take effect is still the one it went up in
        let format = match &shown {
            Some(shown) => shown.key.format(),
            None => &self.diff_format,
        };
        let format = Line::styled(format!(" {format} "), Role::Hint.style());

        if let Some(shown) = shown
            && let Some(value) = self.cache.get(&shown.key)
        {
            // Read new content from its top, but stay put while what is
            // on screen is only being produced again
            let on_screen = self.shown.as_ref().map(|shown| &shown.key);
            if !stands_in_for(on_screen, &shown.key) {
                self.panel.scroll_to(0);
            }

            match value.output() {
                Ok(document) => self
                    .panel
                    .render_context::<LargeStringContent>(document)
                    .title(panel_title(title))
                    .title_right(format)
                    .draw(f, area),
                Err(message) => {
                    let failed = format!("'{}' failed", K::COMMAND);
                    let text = error_text(&failed, &message)
                        .unwrap_or_else(|_| Text::raw(message.to_owned()));
                    self.panel
                        .render_context::<TextContent>(text)
                        .title(panel_title(title))
                        .title_right(format)
                        .draw(f, area);
                }
            }
            self.shown = Some(shown);
            return;
        }

        // Say that we are waiting, once the wait is worth saying
        self.panel
            .render_context::<TextContent>(self.wait.message(K::COMMAND))
            .title(panel_title(title))
            .title_right(format)
            .draw(f, area);
    }

    /// The content to render: what the panel is to show as soon as the
    /// cache can serve it, and what it already renders while we briefly
    /// wait for the command.
    fn to_render(&self) -> Option<Shown<K>> {
        let key = self.request.as_ref()?.key();
        if self.cache.get(key).is_some() {
            return Some(Shown {
                key: key.clone(),
                title: self.title.clone(),
            });
        }
        if self.wait.within_grace() {
            return self.shown.clone();
        }
        None
    }
}

/// The `count` subjects following `shown` in `active`. A subject the tab
/// no longer lists has nothing after it, so it yields none at all.
fn ahead_of<'a, S: PartialEq>(active: &'a [S], shown: &S, count: usize) -> &'a [S] {
    let Some(position) = active.iter().position(|subject| subject == shown) else {
        return &[];
    };
    let start = position + 1;
    &active[start..(start + count).min(active.len())]
}

/// Whether what is on screen is the same content as `wanted`, only
/// produced again.
fn stands_in_for<K: OutputKey>(on_screen: Option<&K>, wanted: &K) -> bool {
    on_screen.is_some_and(|on_screen| on_screen.identity() == wanted.identity())
}

impl<K: OutputKey> PanelMouseInput for OutputPanel<K> {
    fn input_mouse(&mut self, mouse: Mouse) -> MouseInput {
        self.panel.input_mouse(mouse)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::super::CommitShowKey;
    use super::*;
    use crate::commander::ids::ChangeId;
    use crate::commander::ids::CommitId;
    use crate::commander::log::Revision;
    use crate::env::set_test_env;

    const ACTIVE: [u32; 5] = [1, 2, 3, 4, 5];

    #[test]
    fn the_documents_ahead_are_the_ones_the_selection_moves_onto() {
        assert_eq!(ahead_of(&ACTIVE, &1, 2), [2, 3]);
        assert_eq!(ahead_of(&ACTIVE, &3, 2), [4, 5]);
    }

    #[test]
    fn there_is_nothing_ahead_of_the_last_document() {
        assert!(ahead_of(&ACTIVE, &5, 2).is_empty());
    }

    #[test]
    fn asking_for_more_than_is_left_yields_what_is_left() {
        assert_eq!(ahead_of(&ACTIVE, &4, 3), [5]);
    }

    /// The panel may still show a change the log has since dropped, and
    /// its neighbours then say nothing about where the selection can go.
    #[test]
    fn a_document_that_is_no_longer_active_has_nothing_ahead_of_it() {
        assert!(ahead_of(&ACTIVE, &6, 2).is_empty());
    }

    fn divergent_revision(commit_id: &str) -> Revision {
        Revision {
            change_id: ChangeId("abc".to_owned()),
            commit_id: CommitId(commit_id.to_owned()),
            divergent: true,
            immutable: false,
            local_bookmarks: Vec::new(),
        }
    }

    fn draw_panel<K: OutputKey>(panel: &mut OutputPanel<K>) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(40, 6)).expect("the test backend");
        terminal
            .draw(|f| panel.draw(f, f.area()))
            .expect("the frame is drawn");

        let buffer = terminal.backend().buffer().clone();
        (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect()
            })
            .collect()
    }

    fn panel_with_divergent(commit_id: &str, content: &str) -> OutputPanel<CommitShowKey> {
        set_test_env();
        let (sender, _receiver) = mpsc::channel();
        let mut panel = OutputPanel::<CommitShowKey>::new(TabId::Log, BackgroundTasks::new(sender));
        let revision = divergent_revision(commit_id);
        let key = CommitShowKey::new(revision.clone(), panel.diff_format.clone());
        let request = OutputRequest::new(key, 40);
        panel.task_done(request, Ok(content.to_owned()));
        panel.show(Some(revision), " Details ".to_owned());
        panel
    }

    #[test]
    fn scrolling_a_divergent_commit_survives_redraws() {
        let content = (1..=20)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let mut panel = panel_with_divergent("111", &content);

        let before = draw_panel(&mut panel);
        assert!(before[1].contains("line 1"));

        panel.handle_event(DetailsPanelEvent::ScrollDown);
        panel.handle_event(DetailsPanelEvent::ScrollDown);

        let after = draw_panel(&mut panel);
        assert!(
            after[1].contains("line 3"),
            "expected scrolled top line to be 'line 3', got: {:?}",
            after[1]
        );
    }

    #[test]
    fn toggling_diff_format_on_a_divergent_commit_keeps_scroll_position() {
        let content = (1..=20)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let mut panel = panel_with_divergent("111", &content);

        draw_panel(&mut panel);
        panel.handle_event(DetailsPanelEvent::ScrollDown);
        panel.handle_event(DetailsPanelEvent::ScrollDown);
        draw_panel(&mut panel);

        panel.handle_event(DetailsPanelEvent::ToggleDiffFormat);
        let key = CommitShowKey::new(divergent_revision("111"), panel.diff_format.clone());
        let toggled_content = (1..=20)
            .map(|i| format!("toggled {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        panel.task_done(OutputRequest::new(key, 40), Ok(toggled_content));
        panel.update();

        let after = draw_panel(&mut panel);
        assert!(
            after[1].contains("toggled 3"),
            "expected scroll position to survive diff format toggle, got: {:?}",
            after[1]
        );
    }

    #[test]
    fn switching_to_a_divergent_sibling_resets_scroll_to_top() {
        let first = (1..=20)
            .map(|i| format!("first {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let second = (1..=20)
            .map(|i| format!("second {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let mut panel = panel_with_divergent("111", &first);

        draw_panel(&mut panel);
        panel.handle_event(DetailsPanelEvent::ScrollDown);
        panel.handle_event(DetailsPanelEvent::ScrollDown);
        draw_panel(&mut panel);

        let sibling = divergent_revision("222");
        let key = CommitShowKey::new(sibling.clone(), panel.diff_format.clone());
        panel.task_done(OutputRequest::new(key, 40), Ok(second));
        panel.show(Some(sibling), " Details ".to_owned());

        let after = draw_panel(&mut panel);
        assert!(
            after[1].contains("second 1"),
            "expected switching to a divergent sibling to start at top, got: {:?}",
            after[1]
        );
    }
}
