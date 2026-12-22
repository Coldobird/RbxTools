//! Wrapping text laid out as CSS does it.
//!
//! GPUI's line wrapper sums single-character widths (so it ignores kerning) and
//! counts the space after a line's last word. CSS measures each line as shaped
//! text and lets trailing spaces hang, so its lines break and centre differently.
//! [`Paragraph`] breaks greedily at spaces on shaped widths, like CSS
//! `white-space: normal`, and draws each line from a whole pixel.

use gpui::{
    point, px, size, App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId, InspectorElementId,
    LayoutId, Pixels, Refineable, SharedString, Style, StyleRefinement, Styled, TextAlign, TextStyle, Window,
};
use std::{cell::RefCell, rc::Rc};

/// Text in the inherited text style, wrapped and aligned as CSS would.
pub fn paragraph(text: impl Into<SharedString>) -> Paragraph {
    Paragraph { text: text.into(), style: StyleRefinement::default(), lines: Rc::default(), even: false, tail: false }
}

/// A path on one line that, when too long, keeps its end flush right behind
/// an ellipsis at the left (`direction: rtl; text-overflow: ellipsis`).
pub fn path(text: impl Into<SharedString>) -> Paragraph {
    Paragraph { tail: true, ..paragraph(text) }
}

/// A control's label: its box rounds up to an even width and its text sits at
/// the left, so centring it never puts the text on a half pixel
/// (`width: calc-size(max-content, round(up, size, 2px)); text-align: left`).
pub fn label(text: impl Into<SharedString>) -> Paragraph {
    Paragraph { even: true, ..paragraph(text) }
}

pub struct Paragraph {
    text: SharedString,
    style: StyleRefinement,
    lines: Rc<RefCell<Vec<SharedString>>>,
    even: bool,
    tail: bool,
}

/// Breaks `text` into lines no wider than `max`, where `width` measures a
/// candidate line without its trailing space. A word wider than a whole line
/// breaks inside (`overflow-wrap: anywhere`); a `max` of 0 asks for the widest word.
fn break_lines(text: &str, max: Option<f32>, width: impl Fn(&str) -> f32) -> Vec<String> {
    let words: Vec<&str> = text.split(' ').filter(|word| !word.is_empty()).collect();
    // Most text fits on one line: measure it whole before trying each break.
    let whole = words.join(" ");
    let Some(max) = max.filter(|max| width(&whole) > *max) else { return vec![whole] };
    let mut lines: Vec<String> = Vec::new();
    for mut word in words {
        if let Some(line) = lines.last_mut() {
            let candidate = format!("{line} {word}");
            if width(&candidate) <= max {
                *line = candidate;
                continue;
            }
        }
        while max > 0. && width(word) > max {
            // At least one letter goes on each line, however narrow.
            let ends: Vec<usize> = word.char_indices().map(|(at, _)| at).skip(1).collect();
            let Some(&end) = ends.get(ends.partition_point(|&end| width(&word[..end]) <= max).saturating_sub(1)) else { break };
            lines.push(word[..end].to_owned());
            word = &word[end..];
        }
        lines.push(word.to_owned());
    }
    lines
}

/// `text` shaped on one line in `style`.
fn shape(text: SharedString, style: &TextStyle, window: &Window) -> gpui::ShapedLine {
    let font_size = style.font_size.to_pixels(window.rem_size());
    window.text_system().shape_line(text.clone(), font_size, &[style.to_run(text.len())], None)
}

/// [`shape`]'s width, without copying `text`.
fn line_width(text: &str, style: &TextStyle, window: &Window) -> Pixels {
    let font_size = style.font_size.to_pixels(window.rem_size());
    window.text_system().layout_line(text, font_size, &[style.to_run(text.len())], None).width
}

impl Element for Paragraph {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.refine(&self.style);
        let text_style = window.text_style();
        let (text, lines, even, tail) = (self.text.clone(), self.lines.clone(), self.even, self.tail);
        let layout = window.request_measured_layout(style, move |known, available, window, _| {
            if tail {
                *lines.borrow_mut() = vec![text.clone()];
                let width = match available.width {
                    AvailableSpace::MinContent => px(0.),
                    _ => line_width(&text, &text_style, window),
                };
                return size(known.width.unwrap_or(width), text_style.line_height_in_pixels(window.rem_size()));
            }
            let max = known.width.or(match available.width {
                AvailableSpace::Definite(width) => Some(width),
                AvailableSpace::MinContent => Some(px(0.)),
                AvailableSpace::MaxContent => None,
            });
            let broken = break_lines(&text, max.map(f32::from), |line| f32::from(line_width(line, &text_style, window)));
            let widest = broken.iter().map(|line| line_width(line, &text_style, window)).max().unwrap_or_default();
            let line_height = text_style.line_height_in_pixels(window.rem_size());
            *lines.borrow_mut() = broken.into_iter().map(SharedString::from).collect();
            let width = known.width.unwrap_or(if even { px((f32::from(widest) / 2.).ceil() * 2.) } else { widest });
            size(width, line_height * lines.borrow().len() as f32)
        });
        (layout, ())
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), _: &mut Window, _: &mut App) {}

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let style = window.text_style();
        let line_height = style.line_height_in_pixels(window.rem_size());
        let scale = window.scale_factor();
        let snap = |x: Pixels| px((f32::from(x) * scale).round() / scale);
        if self.tail && line_width(&self.text, &style, window) > bounds.size.width {
            let ellipsis = shape("\u{2026}".into(), &style, window);
            let room = bounds.size.width - ellipsis.width;
            let text = self.text.as_ref();
            // Ends only get narrower as they start later, so search for the longest that fits.
            let starts: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
            let first = starts.partition_point(|&i| line_width(&text[i..], &style, window) > room);
            let start = starts.get(first).copied().unwrap_or(text.len());
            let shaped = shape(text[start..].to_owned().into(), &style, window);
            // The ellipsis leads the kept end, which sits flush right.
            let x = bounds.right() - shaped.width;
            let _ = ellipsis.paint(point(snap(x - ellipsis.width), bounds.top()), line_height, TextAlign::Left, None, window, cx);
            let _ = shaped.paint(point(snap(x), bounds.top()), line_height, TextAlign::Left, None, window, cx);
            return;
        }
        for (index, line) in self.lines.borrow().iter().enumerate() {
            let shaped = shape(line.clone(), &style, window);
            let free = bounds.size.width - shaped.width;
            let x = bounds.left()
                + match if self.even { TextAlign::Left } else { style.text_align } {
                    TextAlign::Center => free / 2.,
                    TextAlign::Right => free,
                    TextAlign::Left => px(0.),
                };
            // Whole device pixels keep the pixel font's strokes whole.
            let x = snap(x);
            let origin = point(x, bounds.top() + line_height * index as f32);
            let _ = shaped.paint(origin, line_height, TextAlign::Left, None, window, cx);
        }
    }
}

impl Styled for Paragraph {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[cfg(test)]
mod tests {
    use super::break_lines;

    /// Four pixels per character, like a monospace face.
    fn width(line: &str) -> f32 {
        line.len() as f32 * 4.
    }

    #[test]
    fn a_word_that_fits_without_its_trailing_space_stays_on_the_line() {
        // "ab cd" is 20 wide; with the space after it, 24. CSS lets that space hang.
        assert_eq!(break_lines("ab cd ef", Some(20.), width), ["ab cd", "ef"]);
    }

    #[test]
    fn long_words_break_inside_and_no_limit_keeps_one_line() {
        assert_eq!(break_lines("ab abcdefgh ij", Some(12.), width), ["ab", "abc", "def", "gh", "ij"]);
        assert_eq!(break_lines("abcd", Some(2.), width), ["a", "b", "c", "d"]);
        assert_eq!(break_lines("ab cd ef", None, width), ["ab cd ef"]);
        // Measuring the narrowest box keeps words whole.
        assert_eq!(break_lines("abc de", Some(0.), width), ["abc", "de"]);
    }
}
