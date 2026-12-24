use std::cmp::max;
use std::fmt::Display;

use anyhow::Result;
use ratatui::Frame;
use ratatui::crossterm::event::Event;
use ratatui::crossterm::event::KeyEventKind;
use ratatui::layout::Alignment;
use ratatui::layout::Constraint;
use ratatui::layout::Direction;
use ratatui::layout::Layout;
use ratatui::layout::Rect;
use ratatui::text::Span;
use ratatui::widgets::Block;
use ratatui::widgets::BorderType;
use ratatui::widgets::Borders;
use ratatui::widgets::Paragraph;
use ratatui_textarea::CursorMove;
use ratatui_textarea::TextArea;

use crate::app::command::Command;
use crate::commander::log::Revision;
use crate::commander::new_commander;
use crate::env::DescribeMode;
use crate::env::get_env;
use crate::keybinds::PopupEvent;
use crate::keybinds::PopupKeybinds;
use crate::theme::Role;
use crate::ui::AppAction;
use crate::ui::Component;
use crate::ui::ComponentInputResult;
use crate::ui::Interactive;
use crate::ui::styles::clear;
use crate::ui::styles::refusal;
use crate::ui::utils::centered_rect_fixed;

/// What a description is written for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DescribeFor {
    /// Describing the change, and nothing more.
    Describe,
    /// Committing the change, which has to be the working copy.
    Commit,
}

/// Put the user in front of an editor for `revision`'s description, in whichever
/// way `blazingjj.describe-mode` asks for. `seed` gives the text the in-app
/// editor starts out with, and is only asked for when that is the editor in
/// use.
pub fn describe_action(
    revision: &Revision,
    purpose: DescribeFor,
    seed: impl FnOnce() -> Result<Vec<String>>,
) -> Result<AppAction> {
    Ok(match get_env().jj_config.describe_mode() {
        DescribeMode::Popup => AppAction::SetPopup(Box::new(DescribePopup::new(
            revision.clone(),
            purpose,
            seed()?,
        ))),
        DescribeMode::Jj => {
            let (args, on_success) = match purpose {
                DescribeFor::Describe => (vec!["describe", revision.commit_id.as_str()], vec![]),
                DescribeFor::Commit => (vec!["commit"], vec![AppAction::ViewWorkingCopy]),
            };
            AppAction::RunInteractive(Interactive {
                program: new_commander().jj(args).foreground(),
                hold_screen: false,
                on_success,
            })
        }
    })
}

pub struct DescribePopup<'a> {
    revision: Revision,
    purpose: DescribeFor,
    textarea: TextArea<'a>,
    error: Option<String>,
    keybinds: PopupKeybinds,
}

impl DescribePopup<'_> {
    fn new(revision: Revision, purpose: DescribeFor, lines: Vec<String>) -> DescribePopup<'static> {
        let mut textarea = TextArea::new(lines);
        textarea.move_cursor(CursorMove::End);
        DescribePopup {
            revision,
            purpose,
            textarea,
            error: None,
            keybinds: PopupKeybinds::text(),
        }
    }

    /// The editor again with the description that was refused and what
    /// was said about it, so that it is not lost to a failed describe.
    pub fn refused(
        revision: Revision,
        purpose: DescribeFor,
        description: String,
        err: impl Display,
    ) -> DescribePopup<'static> {
        DescribePopup {
            error: Some(format!("{err:#}")),
            ..Self::new(
                revision,
                purpose,
                description.split('\n').map(str::to_owned).collect(),
            )
        }
    }
}

impl Component for DescribePopup<'_> {
    fn draw(&mut self, f: &mut Frame<'_>, area: Rect) -> Result<()> {
        let title = match self.purpose {
            DescribeFor::Describe => " Describe ",
            DescribeFor::Commit => " Commit @ ",
        };
        let block = Block::bordered()
            .title(Span::styled(title, Role::PopupTitle.style()))
            .title_alignment(Alignment::Center)
            .border_type(BorderType::Rounded)
            .border_style(Role::PopupBorder.style());

        const MAX_COMMIT_WIDTH: u16 = 72;
        const MIN_COMMIT_HEIGHT: u16 = 5;
        let width = (MAX_COMMIT_WIDTH + 2).min(area.width);
        let error = self
            .error
            .as_ref()
            .map(|error| refusal(error, width.saturating_sub(2)));
        let error_height = error.as_ref().map_or(0, |(_, height)| *height);

        let area = centered_rect_fixed(
            area,
            width,
            max(MIN_COMMIT_HEIGHT + 4 + error_height, area.height / 2),
        );
        clear(f, area);
        f.render_widget(&block, area);

        let popup_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Fill(1),
                Constraint::Length(error_height),
                Constraint::Length(2),
            ])
            .split(block.inner(area));

        f.render_widget(&self.textarea, popup_chunks[0]);

        if let Some((error, _)) = error {
            f.render_widget(error, popup_chunks[1]);
        }

        let help = Paragraph::new(vec![self.keybinds.hint("accept").into()])
            .style(Role::Hint.style())
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .borders(Borders::TOP)
                    .border_type(BorderType::Rounded)
                    .border_style(Role::Separator.style()),
            );
        f.render_widget(help, popup_chunks[2]);

        Ok(())
    }

    fn input(&mut self, event: Event) -> Result<ComponentInputResult> {
        if let Event::Key(key) = event
            && key.kind == KeyEventKind::Press
        {
            match self.keybinds.match_event(key) {
                // The popup stays up until the operation has gone
                // through, so that a refused description is not lost.
                PopupEvent::Accept => {
                    let revision = self.revision.clone();
                    let description = self.textarea.lines().join("\n");
                    let command = match self.purpose {
                        DescribeFor::Describe => Command::Describe {
                            revision,
                            description,
                        },
                        DescribeFor::Commit => Command::Commit {
                            revision,
                            description,
                        },
                    };
                    return Ok(ComponentInputResult::HandledAction(AppAction::Run(command)));
                }
                PopupEvent::Cancel => {
                    return Ok(ComponentInputResult::HandledAction(AppAction::ClosePopup));
                }
                _ => {}
            }
        }
        self.textarea.input(event);
        Ok(ComponentInputResult::Handled)
    }
}
