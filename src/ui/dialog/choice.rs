/*! A popup that lists labelled choices, each standing for an action the
app is to take, and raises the one picked.
*/

use anyhow::Result;
use ratatui::Frame;
use ratatui::crossterm::event::Event;
use ratatui::crossterm::event::KeyCode;
use ratatui::crossterm::event::MouseButton;
use ratatui::crossterm::event::MouseEventKind;
use ratatui::layout::Alignment;
use ratatui::layout::Constraint;
use ratatui::layout::Direction;
use ratatui::layout::Layout;
use ratatui::layout::Position;
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::Block;
use ratatui::widgets::BorderType;
use ratatui::widgets::Borders;
use ratatui::widgets::List;
use ratatui::widgets::ListState;
use ratatui::widgets::Paragraph;

use crate::event::Mouse;
use crate::keybinds::PopupEvent;
use crate::keybinds::PopupKeybinds;
use crate::theme::Role;
use crate::ui::AppAction;
use crate::ui::Component;
use crate::ui::ComponentInputResult;
use crate::ui::styles::clear;
use crate::ui::styles::create_popup_block;
use crate::ui::utils::anchored_rect_fixed;
use crate::ui::utils::centered_rect;
use crate::ui::utils::centered_rect_fixed;
use crate::ui::utils::chrome;

/// The help line and the border it sits under
const HELP_HEIGHT: u16 = 2;

/// One of the choices a popup lists: what it says, what it stands for,
/// and the key that picks it without walking the list first.
pub struct Choice {
    label: Line<'static>,
    action: AppAction,
    key: Option<char>,
}

impl Choice {
    pub fn new(label: impl Into<Line<'static>>, action: AppAction) -> Self {
        Self {
            label: label.into(),
            action,
            key: None,
        }
    }

    /// Pick this choice on `key`. Marking the key is up to the label, the
    /// way the (Y)es and (N)o buttons of a question do it.
    pub fn key(mut self, key: char) -> Self {
        self.key = Some(key);
        self
    }
}

impl From<(Line<'static>, AppAction)> for Choice {
    fn from((label, action): (Line<'static>, AppAction)) -> Self {
        let (parsed_label, shortcut_key) = extract_shortcut(label);
        let mut choice = Self::new(parsed_label, action);
        if let Some(k) = shortcut_key {
            choice = choice.key(k);
        }
        choice
    }
}

/// Parses Turbo Vision-style `&x` shortcuts from a `Line`:
/// - `&x` sets shortcut `x`, removes `&`, and underlines `x`.
/// - `&&` renders a literal `&` without setting a shortcut.
/// - Only the first unescaped `&<char>` becomes the shortcut key.
fn extract_shortcut(line: Line<'static>) -> (Line<'static>, Option<char>) {
    use ratatui::prelude::Modifier;
    use ratatui::prelude::Span;
    use ratatui::prelude::Style;

    fn valid_shortcut(ch: char) -> bool {
        ch.is_ascii_digit() || ch.is_ascii_uppercase() || ch.is_ascii_lowercase()
    }

    fn flush_buf(buf: &mut String, style: Style, out: &mut Vec<Span<'static>>) {
        if !buf.is_empty() {
            out.push(Span::styled(std::mem::take(buf), style));
        }
    }

    let mut shortcut: Option<char> = None;
    let mut new_spans: Vec<Span<'static>> = Vec::with_capacity(line.spans.len());

    let mut pending_amp = false;

    for span in line.spans {
        let base_style = span.style;
        let mut buf = String::with_capacity(span.content.len());
        let mut span_out: Vec<Span<'static>> = Vec::new();

        for ch in span.content.chars() {
            if pending_amp {
                pending_amp = false;
                if shortcut.is_none() && valid_shortcut(ch) {
                    shortcut = Some(ch.to_ascii_lowercase());
                    flush_buf(&mut buf, base_style, &mut span_out);
                    span_out.push(Span::styled(
                        ch.to_string(),
                        base_style.add_modifier(Modifier::UNDERLINED),
                    ));
                } else {
                    // Not a valid shortcut, so keep the "&"
                    buf.push('&');
                    buf.push(ch);
                }
            } else if ch == '&' {
                pending_amp = true;
            } else {
                buf.push(ch);
            }
        }

        flush_buf(&mut buf, base_style, &mut span_out);
        new_spans.extend(span_out);
    }

    // Trailing "&" at the very end of the line
    if pending_amp {
        new_spans.push(Span::raw("&"));
    }

    let mut new_line = Line::from(new_spans);
    new_line.style = line.style;
    new_line.alignment = line.alignment;
    (new_line, shortcut)
}

pub struct ChoicePopup {
    title: &'static str,
    items: Vec<Choice>,
    /// Rows listed under the choices that cannot be picked
    footnote: Vec<Line<'static>>,
    list_state: ListState,
    /// Top-left of the popup. When `None`, the popup is centered.
    anchor: Option<Position>,
    /// Whole popup area, updated on every draw
    popup_area: Rect,
    /// List area inside the popup, updated on every draw
    list_area: Rect,
    keybinds: PopupKeybinds,
    /// The line under the choices, saying what the popup answers to
    hint: String,
}

impl ChoicePopup {
    pub fn new(
        anchor: Option<Position>,
        title: &'static str,
        items: impl IntoIterator<Item: Into<Choice>>,
    ) -> Self {
        let keybinds = PopupKeybinds::dialog();
        Self {
            hint: keybinds.scroll_hint("select"),
            title,
            items: items.into_iter().map(Into::into).collect(),
            footnote: vec![],
            list_state: ListState::default().with_selected(Some(0)),
            anchor,
            popup_area: Rect::ZERO,
            list_area: Rect::ZERO,
            keybinds,
        }
    }

    pub fn footnote(mut self, footnote: Vec<Line<'static>>) -> Self {
        self.footnote = footnote;
        self
    }

    /// Open with this choice under the cursor rather than the first,
    /// for a list of what something can be where one of them is what it
    /// already is.
    pub fn selected(mut self, index: usize) -> Self {
        if index < self.items.len() {
            self.list_state.select(Some(index));
        }
        self
    }

    fn scroll(&mut self, delta: isize) {
        self.list_state.select(Some(
            self.list_state
                .selected()
                .map(|selected| selected.saturating_add_signed(delta))
                .unwrap_or(0)
                .min(self.items.len().saturating_sub(1)),
        ));
    }

    /// Every row the list holds, pickable or not
    fn rows(&self) -> impl Iterator<Item = &Line<'static>> {
        self.items
            .iter()
            .map(|item| &item.label)
            .chain(self.footnote.iter())
    }

    /// Where to put the popup in `area`: at its anchor or centered, and
    /// no larger than the list needs, up to the share of the screen we
    /// are willing to take.
    fn popup_rect(&self, area: Rect, block: &Block) -> Rect {
        let max = centered_rect(area, 50, 60);
        let [extra_width, extra_height] = chrome(block, max);

        let rows_width = self.rows().map(Line::width).max().unwrap_or(0) as u16;
        // The title sits in the top border, padded by a space on either
        // side and between the two corners.
        let title_width = Line::raw(self.title).width() as u16 + 4;
        let width = rows_width
            .max(Line::raw(&self.hint).width() as u16)
            .saturating_add(extra_width)
            .max(title_width)
            .min(max.width);
        let height = (self.rows().count() as u16 + HELP_HEIGHT)
            .saturating_add(extra_height)
            .min(max.height);

        match self.anchor {
            Some(anchor) => anchored_rect_fixed(area, anchor, width, height),
            None => centered_rect_fixed(area, width, height),
        }
    }

    /// The choice `pos` points at, if it points at one at all. The
    /// footnote rows are listed below the choices and cannot be picked.
    fn item_at(&self, pos: Position) -> Option<usize> {
        if !self.list_area.contains(pos) {
            return None;
        }
        let row = (pos.y - self.list_area.y) as usize;
        let index = self.list_state.offset() + row;

        (index < self.items.len()).then_some(index)
    }

    /// The choices which `key` picks, if it picks one at all.
    fn items_with_key(&self, key: char) -> Vec<usize> {
        self.items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                if item.key == Some(key.to_ascii_lowercase()) {
                    Some(index)
                } else {
                    None
                }
            })
            .collect()
    }

    fn close() -> Result<ComponentInputResult> {
        Ok(ComponentInputResult::HandledAction(AppAction::ClosePopup))
    }

    /// Take the popup down and raise what the selection stands for.
    fn confirm(&mut self) -> Result<ComponentInputResult> {
        let index = self
            .list_state
            .selected()
            .filter(|index| *index < self.items.len());
        let Some(index) = index else {
            return Self::close();
        };

        self.pick(index)
    }

    /// Take the popup down and raise what the choice at `index` stands
    /// for.
    fn pick(&mut self, index: usize) -> Result<ComponentInputResult> {
        let chosen = self.items.remove(index).action;

        Ok(ComponentInputResult::HandledAction(AppAction::Multiple(
            vec![AppAction::ClosePopup, chosen],
        )))
    }
}

impl Component for ChoicePopup {
    fn draw(&mut self, f: &mut Frame<'_>, area: Rect) -> Result<()> {
        let block = create_popup_block(self.title);
        let area = self.popup_rect(area, &block);
        self.popup_area = area;
        clear(f, area);
        f.render_widget(&block, area);

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Fill(1), Constraint::Length(HELP_HEIGHT)])
            .split(block.inner(area));
        self.list_area = chunks[0];

        let rows: Vec<Line<'static>> = self.rows().cloned().collect();
        let list = List::new(rows)
            .scroll_padding(3)
            .highlight_style(Role::Highlight.style());

        f.render_stateful_widget(list, chunks[0], &mut self.list_state);

        let help = Paragraph::new(vec![self.hint.clone().into()])
            .style(Role::Hint.style())
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .borders(Borders::TOP)
                    .border_type(BorderType::Rounded)
                    .border_style(Role::Separator.style()),
            );

        f.render_widget(help, chunks[1]);
        Ok(())
    }

    fn input(&mut self, event: Event) -> Result<ComponentInputResult> {
        if let Event::Key(key) = event {
            match self.keybinds.match_event(key) {
                PopupEvent::ScrollDown => self.scroll(1),
                PopupEvent::ScrollUp => self.scroll(-1),
                PopupEvent::ScrollDownHalf => self.scroll(self.list_area.height as isize / 2),
                PopupEvent::ScrollUpHalf => {
                    self.scroll((self.list_area.height as isize / 2).saturating_neg())
                }
                PopupEvent::ScrollDownPage => self.scroll(self.list_area.height as isize),
                PopupEvent::ScrollUpPage => {
                    self.scroll((self.list_area.height as isize).saturating_neg())
                }
                PopupEvent::Accept => return self.confirm(),
                PopupEvent::Cancel => return Self::close(),
                // The keys the popup itself answers to come first, so a
                // choice cannot take one of them over.
                PopupEvent::Unbound => {
                    // Handle choice keys
                    if let KeyCode::Char(key) = key.code {
                        let choice_index = self.items_with_key(key);

                        if choice_index.len() == 1 {
                            // Pick the choice right away
                            let index = choice_index[0];
                            return self.pick(index);
                        } else if choice_index.len() > 1 {
                            // Select the next of multiple choices.
                            // The user must press enter tp pick it.
                            let choice_count = self.items.len();
                            let start_index =
                                self.list_state.selected().unwrap_or(choice_count - 1);
                            let dist =
                                |index| (index + choice_count - (start_index + 1)) % choice_count;
                            let mut next_index: usize = start_index;
                            for ci in choice_index {
                                if dist(ci) < dist(next_index) {
                                    next_index = ci;
                                }
                            }
                            self.list_state.select(Some(next_index));
                        }
                    }
                }
            }
        }
        Ok(ComponentInputResult::Handled)
    }

    fn input_mouse(&mut self, mouse: Mouse) -> Result<ComponentInputResult> {
        // Where the popup sits is only known once it has been drawn, and
        // events are handled in batches without a draw between them, so
        // the one that opened us may be in this very batch.
        if self.popup_area.is_empty() {
            return Ok(ComponentInputResult::Handled);
        }

        let pos = mouse.position();
        match mouse.kind() {
            MouseEventKind::ScrollUp => self.scroll(-1),
            MouseEventKind::ScrollDown => self.scroll(1),
            MouseEventKind::Down(MouseButton::Left) => {
                if !self.popup_area.contains(pos) {
                    return Self::close();
                }
                if let Some(index) = self.item_at(pos) {
                    self.list_state.select(Some(index));
                    return self.confirm();
                }
            }
            // A right click outside still names what it hit, so we let
            // it through rather than only taking it as a dismissal.
            MouseEventKind::Down(MouseButton::Right) => {
                if self.popup_area.contains(pos) {
                    return Self::close();
                }
                return Ok(ComponentInputResult::Dismissed);
            }
            _ => {}
        }
        Ok(ComponentInputResult::Handled)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::KeyCode;

    use super::*;
    use crate::commander::ids::ChangeId;
    use crate::commander::ids::CommitId;
    use crate::commander::log::Revision;

    /// An action naming the choice it belongs to, so that a test can tell
    /// which one the popup raised.
    fn action(index: u8) -> AppAction {
        AppAction::ViewLog(Revision {
            change_id: ChangeId(index.to_string()),
            commit_id: CommitId(index.to_string()),
            divergent: false,
            immutable: false,
            local_bookmarks: Vec::new(),
        })
    }

    /// The change the choice the popup raised stands for, or None when it
    /// raised no choice.
    pub(in crate::ui::dialog) fn picked(result: ComponentInputResult) -> Option<ChangeId> {
        let ComponentInputResult::HandledAction(AppAction::Multiple(actions)) = result else {
            return None;
        };
        let [AppAction::ClosePopup, AppAction::ViewLog(revision)] = actions.as_slice() else {
            return None;
        };
        Some(revision.change_id.clone())
    }

    /// The choice the popup raised, or None when it raised none.
    fn chosen(result: ComponentInputResult) -> Option<u8> {
        picked(result).and_then(|change_id| change_id.0.parse().ok())
    }

    fn popup(count: u8, footnote: usize) -> ChoicePopup {
        let items = (0..count).map(|i| (Line::raw(format!("item {i}")), action(i)));

        ChoicePopup::new(None, "Choose", items).footnote(vec![Line::raw("footnote"); footnote])
    }

    fn press(popup: &mut ChoicePopup, key: KeyCode) -> ComponentInputResult {
        popup
            .input(Event::Key(key.into()))
            .expect("the popup handles key presses")
    }

    #[test]
    fn scrolling_is_clamped_to_the_choices() {
        let mut popup = popup(3, 2);

        for _ in 0..5 {
            press(&mut popup, KeyCode::Char('j'));
        }
        assert_eq!(popup.list_state.selected(), Some(2));

        for _ in 0..5 {
            press(&mut popup, KeyCode::Char('k'));
        }
        assert_eq!(popup.list_state.selected(), Some(0));
    }

    #[test]
    fn enter_raises_the_selected_choice() {
        let mut popup = popup(3, 0);

        press(&mut popup, KeyCode::Char('j'));

        assert_eq!(chosen(press(&mut popup, KeyCode::Enter)), Some(1));
    }

    /// Three choices, the middle one picked by its own key
    fn popup_with_key() -> ChoicePopup {
        let items = (0..3).map(|i| {
            let choice = Choice::new(Line::raw(format!("item {i}")), action(i));
            if i == 1 { choice.key('x') } else { choice }
        });

        ChoicePopup::new(None, "Choose", items)
    }

    #[test]
    fn a_choices_own_key_raises_it_wherever_the_selection_is() {
        let mut popup = popup_with_key();

        assert_eq!(chosen(press(&mut popup, KeyCode::Char('x'))), Some(1));
    }

    #[test]
    fn a_key_no_choice_asked_for_raises_nothing() {
        let mut popup = popup_with_key();

        assert!(matches!(
            press(&mut popup, KeyCode::Char('z')),
            ComponentInputResult::Handled
        ));
    }

    /// The keys of the popup answer first, so a choice asking for one of
    /// them does not get it.
    #[test]
    fn a_choice_cannot_take_over_a_key_of_the_popup() {
        let items = (0..3).map(|i| Choice::new(Line::raw(format!("item {i}")), action(i)).key('j'));
        let mut popup = ChoicePopup::new(None, "Choose", items);

        press(&mut popup, KeyCode::Char('j'));

        assert_eq!(popup.list_state.selected(), Some(1));
    }

    fn mouse(
        popup: &mut ChoicePopup,
        kind: MouseEventKind,
        column: u16,
        row: u16,
    ) -> ComponentInputResult {
        popup
            .input_mouse(Mouse::new(kind, Position::new(column, row), 1))
            .expect("the popup handles mouse events")
    }

    fn click(popup: &mut ChoicePopup, column: u16, row: u16) -> ComponentInputResult {
        mouse(popup, MouseEventKind::Down(MouseButton::Left), column, row)
    }

    /// A wheel notch over the middle of a popup drawn by `draw`
    fn wheel(popup: &mut ChoicePopup, kind: MouseEventKind) -> ComponentInputResult {
        mouse(popup, kind, 50, 20)
    }

    /// Put the popup on a 100x40 screen, so that it knows where it is
    fn draw(popup: &mut ChoicePopup) {
        Terminal::new(TestBackend::new(100, 40))
            .expect("the test backend")
            .draw(|f| popup.draw(f, f.area()).expect("the popup draws"))
            .expect("the frame is drawn");
    }

    #[test]
    fn the_hit_test_looks_where_the_popup_was_drawn() {
        let mut popup = popup(3, 2);

        draw(&mut popup);

        // Five rows and the help line under its own border, centered
        assert_eq!(popup.popup_area, Rect::new(27, 15, 45, 9));
        // Inside the popup border and its padding, above the help line
        assert_eq!(popup.list_area, Rect::new(29, 16, 41, 5));
    }

    #[test]
    fn clicking_a_choice_raises_it() {
        let mut popup = popup(3, 2);
        draw(&mut popup);

        // The third row of the list
        assert_eq!(chosen(click(&mut popup, 30, 18)), Some(2));
    }

    #[test]
    fn clicking_a_choice_in_a_scrolled_list_raises_it() {
        let mut popup = popup(30, 0);
        draw(&mut popup);
        for _ in 0..29 {
            press(&mut popup, KeyCode::Char('j'));
        }
        // The list is scrolled only when it is drawn again
        draw(&mut popup);
        assert_eq!(popup.list_state.offset(), 10);

        // The topmost row on show, which is the eleventh choice
        let top = popup.list_area.y;
        assert_eq!(chosen(click(&mut popup, 30, top)), Some(10));
    }

    #[test]
    fn clicking_the_footnote_raises_nothing() {
        let mut popup = popup(3, 2);
        draw(&mut popup);

        // The first row below the three choices
        assert!(matches!(
            click(&mut popup, 30, 19),
            ComponentInputResult::Handled
        ));
    }

    #[test]
    fn clicking_the_help_line_raises_nothing_and_stays_open() {
        let mut popup = popup(3, 2);
        draw(&mut popup);

        // Below the list, inside the popup
        assert!(matches!(
            click(&mut popup, 30, 21),
            ComponentInputResult::Handled
        ));
    }

    #[test]
    fn clicking_outside_the_popup_cancels() {
        let mut popup = popup(3, 0);
        draw(&mut popup);

        assert!(matches!(
            click(&mut popup, 0, 0),
            ComponentInputResult::HandledAction(AppAction::ClosePopup)
        ));
    }

    fn right_click(popup: &mut ChoicePopup, column: u16, row: u16) -> ComponentInputResult {
        mouse(popup, MouseEventKind::Down(MouseButton::Right), column, row)
    }

    #[test]
    fn right_clicking_a_choice_cancels_without_raising_it() {
        let mut popup = popup(3, 2);
        draw(&mut popup);

        assert!(matches!(
            right_click(&mut popup, 30, 18),
            ComponentInputResult::HandledAction(AppAction::ClosePopup)
        ));
    }

    #[test]
    fn right_clicking_outside_the_popup_dismisses_it_and_leaves_the_event_to_others() {
        let mut popup = popup(3, 0);
        draw(&mut popup);

        assert!(matches!(
            right_click(&mut popup, 0, 0),
            ComponentInputResult::Dismissed
        ));
    }

    #[test]
    fn the_wheel_moves_the_selection_over_the_choices() {
        let mut popup = popup(3, 2);
        draw(&mut popup);

        for _ in 0..5 {
            wheel(&mut popup, MouseEventKind::ScrollDown);
        }
        assert_eq!(popup.list_state.selected(), Some(2));

        for _ in 0..5 {
            wheel(&mut popup, MouseEventKind::ScrollUp);
        }
        assert_eq!(popup.list_state.selected(), Some(0));
    }

    #[test]
    fn clicking_before_the_popup_is_drawn_does_not_cancel_it() {
        let mut popup = popup(3, 0);

        assert!(matches!(
            click(&mut popup, 0, 0),
            ComponentInputResult::Handled
        ));
    }

    #[test]
    fn the_popup_is_no_larger_than_the_list() {
        let popup = popup(3, 2);
        let block = create_popup_block("Choose");

        let rect = popup.popup_rect(Rect::new(0, 0, 100, 40), &block);

        // The five rows, plus the popup border around them
        assert_eq!(rect.height, 5 + HELP_HEIGHT + 2);
        // The help line is wider than any row, and the popup borders and
        // pads around it
        assert_eq!(rect.width, Line::raw(&popup.hint).width() as u16 + 4);
    }

    #[test]
    fn a_row_wider_than_the_help_line_widens_the_popup() {
        let label = "x".repeat(Line::raw(&popup(0, 0).hint).width() + 10);
        let popup = ChoicePopup::new(None, "Choose", vec![(Line::raw(label.clone()), action(0))]);

        let rect = popup.popup_rect(Rect::new(0, 0, 200, 40), &create_popup_block("Choose"));

        assert_eq!(rect.width, label.len() as u16 + 4);
    }

    #[test]
    fn a_long_list_stops_at_the_share_of_the_screen_we_take() {
        let popup = popup(200, 0);

        let rect = popup.popup_rect(Rect::new(0, 0, 100, 40), &create_popup_block("Choose"));

        assert_eq!(rect.height, 24);
    }

    #[test]
    fn a_wide_row_stops_at_the_share_of_the_screen_we_take() {
        let popup = ChoicePopup::new(
            None,
            "Choose",
            vec![(Line::raw("x".repeat(200)), action(0))],
        );

        let rect = popup.popup_rect(Rect::new(0, 0, 100, 40), &create_popup_block("Choose"));

        assert_eq!(rect.width, 50);
    }

    #[test]
    fn a_title_wider_than_the_rows_still_fits_between_the_corners() {
        let title = "A rather wordy popup title that outgrows its help line";
        let popup = ChoicePopup::new(None, title, vec![(Line::raw("x"), action(0))]);

        let rect = popup.popup_rect(Rect::new(0, 0, 200, 40), &create_popup_block(title));

        assert_eq!(rect.width, title.len() as u16 + 4);
    }

    #[test]
    fn cancelling_raises_no_choice() {
        let mut popup = popup(3, 0);

        assert!(matches!(
            press(&mut popup, KeyCode::Esc),
            ComponentInputResult::HandledAction(AppAction::ClosePopup)
        ));
    }
}
