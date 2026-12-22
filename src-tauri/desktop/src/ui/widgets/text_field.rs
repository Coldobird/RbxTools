//! A single-line text field, adapted from GPUI's `examples/input.rs`.

use std::ops::Range;

use gpui::{
    actions, div, fill, point, prelude::*, px, relative, size, App, Bounds, ClipboardItem, Context, ContentMask, CursorStyle,
    ElementId, ElementInputHandler, Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable, GlobalElementId, KeyBinding,
    LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point, ShapedLine, SharedString, Style,
    UTF16Selection, Window,
};

use crate::design::theme::{color, text, Type};

actions!(text_input, [Backspace, Delete, Left, Right, SelectLeft, SelectRight, SelectAll, Home, End, Paste, Cut, Copy, Submit]);

const CONTEXT: &str = "TextInput";
/// `.app-shell ::selection` in typography.css.
const SELECTION_BACKGROUND: u32 = 0xffd0bc;
const SELECTION_TEXT: u32 = 0x29151c;

/// Keys the fields understand, bound once for the app.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, Some(CONTEXT)),
        KeyBinding::new("delete", Delete, Some(CONTEXT)),
        KeyBinding::new("left", Left, Some(CONTEXT)),
        KeyBinding::new("right", Right, Some(CONTEXT)),
        KeyBinding::new("shift-left", SelectLeft, Some(CONTEXT)),
        KeyBinding::new("shift-right", SelectRight, Some(CONTEXT)),
        KeyBinding::new("ctrl-a", SelectAll, Some(CONTEXT)),
        KeyBinding::new("ctrl-v", Paste, Some(CONTEXT)),
        KeyBinding::new("shift-insert", Paste, Some(CONTEXT)),
        KeyBinding::new("ctrl-c", Copy, Some(CONTEXT)),
        KeyBinding::new("ctrl-x", Cut, Some(CONTEXT)),
        KeyBinding::new("home", Home, Some(CONTEXT)),
        KeyBinding::new("end", End, Some(CONTEXT)),
        KeyBinding::new("enter", Submit, Some(CONTEXT)),
    ]);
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

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        let to = if self.selected.is_empty() { self.previous_boundary(self.cursor()) } else { self.selected.start };
        self.move_to(to, window, cx);
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        let to = if self.selected.is_empty() { self.next_boundary(self.cursor()) } else { self.selected.end };
        self.move_to(to, window, cx);
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor()), window, cx);
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor()), window, cx);
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
        self.select_to(self.content.len(), window, cx);
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.content.len(), window, cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            self.select_to(self.previous_boundary(self.cursor()), window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            self.select_to(self.next_boundary(self.cursor()), window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.replace_text_in_range(None, &text.replace(['\r', '\n'], " "), window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.content[self.selected.clone()].to_owned()));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.content[self.selected.clone()].to_owned()));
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

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content[..offset].char_indices().next_back().map_or(0, |(i, _)| i)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content[offset..].chars().next().map_or(offset, |c| offset + c.len_utf8())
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
        let range = range.map(|r| self.range_from_utf16(&r)).or(self.marked.clone()).unwrap_or(self.selected.clone());
        let inserted = self.splice(range.clone(), new);
        self.selected = range.start + inserted..range.start + inserted;
        self.reversed = false;
        self.marked = None;
        window.notify_text_input_changed(&self.focus);
        cx.emit(InputEvent::Changed(self.content.to_string()));
        cx.notify();
    }

    fn replace_and_mark_text_in_range(&mut self, range: Option<Range<usize>>, new: &str, selected: Option<Range<usize>>, window: &mut Window, cx: &mut Context<Self>) {
        let range = range.map(|r| self.range_from_utf16(&r)).or(self.marked.clone()).unwrap_or(self.selected.clone());
        let inserted = self.splice(range.clone(), new);
        self.marked = (inserted > 0).then(|| range.start..range.start + inserted);
        let start = self.offset_to_utf16(range.start);
        let length = self.content[range.start..range.start + inserted].encode_utf16().count();
        self.selected = selected
            .map(|s| self.range_from_utf16(&(start + s.start.min(length)..start + s.end.min(length))))
            .unwrap_or(range.start + inserted..range.start + inserted);
        self.reversed = false;
        window.notify_text_input_changed(&self.focus);
        cx.emit(InputEvent::Changed(self.content.to_string()));
        cx.notify();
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

/// Paints the line, caret and selection inside the field's padding.
struct TextLine {
    input: Entity<TextInput>,
}

struct Painted {
    line: ShapedLine,
    caret: Option<PaintQuad>,
    selection: Option<PaintQuad>,
    scroll: Pixels,
}

impl Element for TextLine {
    type RequestLayoutState = ();
    type PrepaintState = Painted;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&gpui::InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&gpui::InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) -> Painted {
        let input = self.input.read(cx);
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
                    color: if selected { color(SELECTION_TEXT) } else { run.color },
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
            (None, Some(fill(Bounds::from_corners(from, to), color(SELECTION_BACKGROUND))))
        };
        Painted { line, caret, selection, scroll }
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&gpui::InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), painted: &mut Painted, window: &mut Window, cx: &mut App) {
        let focus = self.input.read(cx).focus.clone();
        window.handle_input(&focus, ElementInputHandler::new(bounds, self.input.clone()), cx);
        let scroll = painted.scroll;
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            if let Some(selection) = painted.selection.take() {
                window.paint_quad(selection);
            }
            let origin = point(bounds.left() - scroll, bounds.top());
            let _ = painted.line.paint(origin, window.line_height(), gpui::TextAlign::Left, None, window, cx);
            if focus.is_focused(window) {
                if let Some(caret) = painted.caret.take() {
                    window.paint_quad(caret);
                }
            }
        });
        let line = painted.line.clone();
        self.input.update(cx, |input, _| {
            input.last_line = Some(line);
            input.last_bounds = Some(bounds);
            input.scroll = scroll;
        });
    }
}

impl Render for TextInput {
    /// The field's look, from `.text-input` in base.css.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.is_focused(window);
        let (underline, depth) = match () {
            _ if self.invalid => (0xff9485, 5.),
            _ if focused => (0xffd0bc, 5.),
            _ if self.hovered => (0xed7b80, 3.),
            _ => (0xc56673, 3.),
        };
        text(div(), Type::BODY)
            .id("text-input")
            .relative()
            .h(px(50.))
            .min_w(px(0.))
            .px(px(12.))
            .flex()
            .items_center()
            .text_color(color(0xffe1ca))
            .bg(color(if focused { 0x351d28 } else { 0x512733 }))
            .cursor(CursorStyle::IBeam)
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.hovered = *hovered;
                cx.notify();
            }))
            .child(div().absolute().left_0().right_0().bottom_0().h(px(depth)).bg(color(underline)))
            .child(TextLine { input: cx.entity() })
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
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
