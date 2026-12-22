//! A single-line text field, adapted from GPUI's `examples/input.rs`.

use crate::{design::theme::*, paint::painted, ui::focus};
use gpui::{
    actions, canvas, div, fill, point, prelude::*, px, size, Action, App, Bounds, ClipboardItem, ContentMask, Context, CursorStyle, Div, ElementInputHandler,
    Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable, KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad,
    Pixels, Point, Rgba, ShapedLine, SharedString, UTF16Selection, Window,
};
use std::ops::Range;

actions!(text_input, [SelectAll, Paste, Cut, Copy, Submit]);

/// Somewhere the caret can go.
#[derive(Clone, Copy, PartialEq)]
enum To {
    Previous,
    Next,
    PreviousWord,
    NextWord,
    Start,
    End,
}

#[derive(Clone, PartialEq, Action)]
#[action(namespace = text_input, no_json)]
struct Move(To);

/// Moves the caret, extending the selection.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = text_input, no_json)]
struct Select(To);

/// Deletes the selection, or else from the caret to there.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = text_input, no_json)]
struct Erase(To);

const CONTEXT: &str = "TextInput";
/// `.app-shell ::selection` in typography.css.
const SELECTION_BACKGROUND: Rgba = colors::ACCENT_SOFT;
const SELECTION_TEXT: Rgba = colors::SELECTED_TEXT;

/// Keys the fields understand, bound once for the app.
pub fn bind_keys(cx: &mut App) {
    fn key(keys: &'static str, action: impl Action) -> KeyBinding {
        KeyBinding::new(keys, action, Some(CONTEXT))
    }
    let carets = [
        ("left", "shift-left", To::Previous),
        ("right", "shift-right", To::Next),
        ("ctrl-left", "ctrl-shift-left", To::PreviousWord),
        ("ctrl-right", "ctrl-shift-right", To::NextWord),
        ("home", "shift-home", To::Start),
        ("end", "shift-end", To::End),
    ];
    cx.bind_keys(carets.into_iter().flat_map(|(keys, shifted, to)| [key(keys, Move(to)), key(shifted, Select(to))]));
    cx.bind_keys([
        key("backspace", Erase(To::Previous)),
        key("shift-backspace", Erase(To::Previous)),
        key("delete", Erase(To::Next)),
        key("ctrl-backspace", Erase(To::PreviousWord)),
        key("ctrl-delete", Erase(To::NextWord)),
        key("ctrl-a", SelectAll),
        key("ctrl-v", Paste),
        key("shift-insert", Paste),
        key("ctrl-c", Copy),
        key("ctrl-insert", Copy),
        key("ctrl-x", Cut),
        key("shift-delete", Cut),
        key("enter", Submit),
    ]);
}

/// `input`, recorded in tab order where it is placed.
pub fn placed(input: &Entity<TextInput>, cx: &mut App) -> Div {
    let place = focus::register(&input.focus_handle(cx), cx);
    div().relative().child(input.clone()).child(painted(move |bounds, _| place.set(bounds)).cover())
}

pub enum InputEvent {
    Changed(String),
    Submit,
    Blur,
}

pub struct TextInput {
    focus: FocusHandle,
    content: SharedString,
    /// The most characters it holds, like the web input's `maxLength`.
    max_chars: usize,
    selected: Range<usize>,
    reversed: bool,
    marked: Option<Range<usize>>,
    last_line: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    /// How far the text is scrolled left to keep the caret in view.
    scroll: Pixels,
    selecting: bool,
    hovered: bool,
    /// Shows the field's hint as an error.
    invalid: bool,
}

impl EventEmitter<InputEvent> for TextInput {}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TextInput {
    pub fn new(max_chars: usize, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        cx.on_blur(&focus, window, |_, _, cx| cx.emit(InputEvent::Blur)).detach();
        // Tabbing into a field selects what it holds.
        cx.on_focus(&focus, window, |input, window, cx| {
            if window.last_input_was_keyboard() {
                input.select_all(&SelectAll, window, cx);
            }
        })
        .detach();
        Self {
            focus,
            content: SharedString::default(),
            max_chars,
            selected: 0..0,
            reversed: false,
            marked: None,
            last_line: None,
            last_bounds: None,
            scroll: px(0.),
            selecting: false,
            hovered: false,
            invalid: false,
        }
    }

    /// Shows `text` without announcing a change, for values set by the app.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.content.as_ref() != text {
            self.content = text.to_owned().into();
            self.selected = text.len()..text.len();
            self.marked = None;
            cx.notify();
        }
    }

    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }

    pub fn set_invalid(&mut self, invalid: bool, cx: &mut Context<Self>) {
        if self.invalid != invalid {
            self.invalid = invalid;
            cx.notify();
        }
    }

    fn move_caret(&mut self, Move(to): &Move, window: &mut Window, cx: &mut Context<Self>) {
        // A plain arrow collapses a selection to its edge.
        let at = match to {
            To::Previous if !self.selected.is_empty() => self.selected.start,
            To::Next if !self.selected.is_empty() => self.selected.end,
            to => self.offset(*to),
        };
        self.move_to(at, window, cx);
    }

    fn select(&mut self, Select(to): &Select, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.offset(*to), window, cx);
    }

    fn erase(&mut self, Erase(to): &Erase, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            self.select_to(self.offset(*to), window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
        self.select_to(self.content.len(), window, cx);
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.replace_text_in_range(None, &text.replace(['\r', '\n'], ""), window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.content[self.selected.clone()].to_owned()));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        self.copy(&Copy, window, cx);
        if !self.selected.is_empty() {
            self.replace_text_in_range(None, "", window, cx);
        }
    }

    fn submit(&mut self, _: &Submit, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(InputEvent::Submit);
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.selecting = true;
        let at = self.index_at(event.position);
        if event.modifiers.shift { self.select_to(at, window, cx) } else { self.move_to(at, window, cx) }
    }

    fn mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.selecting = false;
    }

    fn mouse_move(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.selecting {
            self.select_to(self.index_at(event.position), window, cx);
        }
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.selected = offset..offset;
        self.reversed = false;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        if self.reversed { self.selected.start = offset } else { self.selected.end = offset }
        if self.selected.end < self.selected.start {
            self.reversed = !self.reversed;
            self.selected = self.selected.end..self.selected.start;
        }
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn cursor(&self) -> usize {
        if self.reversed { self.selected.start } else { self.selected.end }
    }

    fn index_at(&self, position: Point<Pixels>) -> usize {
        match (&self.last_bounds, &self.last_line) {
            (Some(bounds), Some(line)) if !self.content.is_empty() => line.closest_index_for_x(position.x - bounds.left() + self.scroll),
            _ => 0,
        }
    }

    /// Where `to` is from the caret.
    fn offset(&self, to: To) -> usize {
        offset(&self.content, self.cursor(), to)
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf16 = 0;
        for (i, c) in self.content.char_indices() {
            if utf16 >= offset {
                return i;
            }
            utf16 += c.len_utf16();
        }
        self.content.len()
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        self.content[..offset].encode_utf16().count()
    }

    fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range.start)..self.offset_from_utf16(range.end)
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    /// The bytes an edit replaces: its own range, else the text being composed, else the selection.
    fn edited(&self, range: Option<Range<usize>>) -> Range<usize> {
        range.map(|range| self.range_from_utf16(&range)).or(self.marked.clone()).unwrap_or(self.selected.clone())
    }

    fn changed(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.reversed = false;
        window.notify_text_input_changed(&self.focus);
        cx.emit(InputEvent::Changed(self.content.to_string()));
        cx.notify();
    }

    /// Replaces `range` with as much of `new` as fits, and says how much went in.
    fn splice(&mut self, range: Range<usize>, new: &str) -> usize {
        let room = self.max_chars.saturating_sub(self.content.chars().count() - self.content[range.clone()].chars().count());
        let new = new.char_indices().nth(room).map_or(new, |(cut, _)| &new[..cut]);
        self.content = format!("{}{new}{}", &self.content[..range.start], &self.content[range.end..]).into();
        new.len()
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(&mut self, range: Range<usize>, actual: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        let range = self.range_from_utf16(&range);
        actual.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_owned())
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: self.range_to_utf16(&self.selected), reversed: self.reversed })
    }

    fn set_selected_text_range(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = self.range_from_utf16(&range);
        self.reversed = false;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn replace_text_in_range(&mut self, range: Option<Range<usize>>, new: &str, window: &mut Window, cx: &mut Context<Self>) {
        let range = self.edited(range);
        let inserted = self.splice(range.clone(), new);
        self.selected = range.start + inserted..range.start + inserted;
        self.marked = None;
        self.changed(window, cx);
    }

    fn replace_and_mark_text_in_range(&mut self, range: Option<Range<usize>>, new: &str, selected: Option<Range<usize>>, window: &mut Window, cx: &mut Context<Self>) {
        let range = self.edited(range);
        let inserted = self.splice(range.clone(), new);
        self.marked = (inserted > 0).then(|| range.start..range.start + inserted);
        let start = self.offset_to_utf16(range.start);
        let length = self.content[range.start..range.start + inserted].encode_utf16().count();
        self.selected = selected
            .map(|s| self.range_from_utf16(&(start + s.start.min(length)..start + s.end.min(length))))
            .unwrap_or(range.start + inserted..range.start + inserted);
        self.changed(window, cx);
    }

    fn bounds_for_range(&mut self, range: Range<usize>, bounds: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let line = self.last_line.as_ref()?;
        let range = self.range_from_utf16(&range);
        let left = bounds.left() - self.scroll;
        Some(Bounds::from_corners(point(left + line.x_for_index(range.start), bounds.top()), point(left + line.x_for_index(range.end), bounds.bottom())))
    }

    fn character_index_for_point(&mut self, at: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        let local = self.last_bounds?.localize(&at)?;
        let index = self.last_line.as_ref()?.closest_index_for_x(local.x + self.scroll);
        Some(self.offset_to_utf16(index))
    }
}

/// Where `to` is in `text` from the byte offset `from`. Words end where Windows' own fields end them: after their spaces.
fn offset(text: &str, from: usize, to: To) -> usize {
    let (before, after) = text.split_at(from);
    match to {
        To::Previous => before.char_indices().next_back().map_or(0, |(at, _)| at),
        To::Next => after.chars().next().map_or(from, |c| from + c.len_utf8()),
        To::PreviousWord => before.trim_end().rfind(char::is_whitespace).map_or(0, |space| before[space..].len() - before[space..].trim_start().len() + space),
        To::NextWord => after.find(char::is_whitespace).map_or(text.len(), |space| text.len() - after[space..].trim_start().len()),
        To::Start => 0,
        To::End => text.len(),
    }
}

/// The line of text as shaped for one frame.
struct Shaped {
    line: ShapedLine,
    caret: Option<PaintQuad>,
    selection: Option<PaintQuad>,
    scroll: Pixels,
}

impl Shaped {
    fn new(input: &Entity<TextInput>, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> Self {
        let input = input.read(cx);
        let style = window.text_style();
        let content = input.content.clone();
        let run = style.to_run(content.len());
        // Marked (composing) text is underlined; selected text takes the app's
        // `::selection` colours, peach behind dark ink.
        let mut cuts = vec![0, content.len()];
        cuts.extend(input.marked.iter().flat_map(|r| [r.start, r.end]));
        cuts.extend([input.selected.start, input.selected.end]);
        cuts.sort_unstable();
        cuts.dedup();
        let runs = cuts
            .windows(2)
            .map(|pair| {
                let (start, end) = (pair[0], pair[1]);
                let selected = input.selected.start <= start && end <= input.selected.end && !input.selected.is_empty();
                let marked = input.marked.as_ref().is_some_and(|r| r.start <= start && end <= r.end);
                gpui::TextRun {
                    len: end - start,
                    color: if selected { SELECTION_TEXT.into() } else { run.color },
                    underline: marked.then(|| gpui::UnderlineStyle { color: Some(run.color), thickness: px(1.), wavy: false }),
                    ..run.clone()
                }
            })
            .filter(|run| run.len > 0)
            .collect::<Vec<_>>();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window.text_system().shape_line(content, font_size, &runs, None);
        let caret_x = line.x_for_index(input.cursor());
        // Keep the caret in view, scrolling no further than the text needs.
        let width = bounds.size.width - px(1.);
        let mut scroll = input.scroll.min((line.width - width).max(px(0.)));
        if caret_x - scroll > width {
            scroll = caret_x - width;
        } else if caret_x < scroll {
            scroll = caret_x;
        }
        let left = bounds.left() - scroll;
        let (caret, selection) = if input.selected.is_empty() {
            (Some(fill(Bounds::new(point(left + caret_x, bounds.top()), size(px(1.), bounds.size.height)), style.color)), None)
        } else {
            let from = point(left + line.x_for_index(input.selected.start), bounds.top());
            let to = point(left + line.x_for_index(input.selected.end), bounds.bottom());
            (None, Some(fill(Bounds::from_corners(from, to), SELECTION_BACKGROUND)))
        };
        Self { line, caret, selection, scroll }
    }

    /// Paints the line, caret and selection, and remembers where they went for the mouse.
    fn paint(self, input: &Entity<TextInput>, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let focus = input.read(cx).focus.clone();
        window.handle_input(&focus, ElementInputHandler::new(bounds, input.clone()), cx);
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            if let Some(selection) = self.selection {
                window.paint_quad(selection);
            }
            let origin = point(bounds.left() - self.scroll, bounds.top());
            let _ = self.line.paint(origin, window.line_height(), gpui::TextAlign::Left, None, window, cx);
            if let Some(caret) = self.caret.filter(|_| focus.is_focused(window)) {
                window.paint_quad(caret);
            }
        });
        input.update(cx, |input, _| {
            input.last_line = Some(self.line);
            input.last_bounds = Some(bounds);
            input.scroll = self.scroll;
        });
    }
}

impl Render for TextInput {
    /// The field's look, from `.text-input` in base.css.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.is_focused(window);
        let (shaping, painting) = (cx.entity(), cx.entity());
        let line = canvas(
            move |bounds, window, cx| Shaped::new(&shaping, bounds, window, cx),
            move |bounds, shaped, window, cx| shaped.paint(&painting, bounds, window, cx),
        );
        let (underline, depth) = match () {
            _ if self.invalid => (colors::INVALID, 5.),
            _ if focused => (colors::ACCENT_SOFT, 5.),
            _ if self.hovered => (colors::ACCENT, 3.),
            _ => (colors::FIELD_BORDER, 3.),
        };
        text(div(), Type::BODY)
            .id("text-input")
            .relative()
            .h(px(50.))
            .min_w(px(0.))
            .px(px(12.))
            .row()
            .text_color(colors::BUTTON_TEXT)
            .bg(if focused { colors::SUNKEN } else { colors::INSET })
            .cursor(CursorStyle::IBeam)
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.hovered = *hovered;
                cx.notify();
            }))
            .child(div().absolute().left_0().right_0().bottom_0().h(px(depth)).bg(underline))
            .child(line.w_full().h(px(Type::BODY.line_height)))
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::move_caret))
            .on_action(cx.listener(Self::select))
            .on_action(cx.listener(Self::erase))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::submit))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_move(cx.listener(Self::mouse_move))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_caret_moves_by_letters_and_words() {
        let text = "café  del mar";
        assert_eq!([0, 7, 11].map(|from| offset(text, from, To::NextWord)), [7, 11, 14]);
        assert_eq!([14, 11, 7].map(|from| offset(text, from, To::PreviousWord)), [11, 7, 0]);
        // é takes two bytes.
        assert_eq!((offset(text, 3, To::Next), offset(text, 5, To::Previous)), (5, 3));
        assert_eq!((offset(text, 0, To::Previous), offset(text, 14, To::Next)), (0, 14));
        assert_eq!((offset(text, 5, To::Start), offset(text, 5, To::End)), (0, 14));
    }
}
