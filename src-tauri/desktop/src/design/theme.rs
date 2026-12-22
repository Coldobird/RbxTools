//! The shared design values from docs/design-system.md, as the web UI computes
//! them at the default (large) type scale.

pub use super::arrange::Arrange;
use gpui::{px, FontFeatures, FontWeight, Rgba, Styled};
use std::sync::{Arc, LazyLock};

/// `#rrggbb`. GPUI's `rgb` isn't `const`, which the palette needs.
pub const fn color(hex: u32) -> Rgba {
    color_alpha(hex << 8 | 0xff)
}

/// `#rrggbbaa`.
pub const fn color_alpha(hex: u32) -> Rgba {
    let [r, g, b, a] = hex.to_be_bytes();
    Rgba { r: r as f32 / 255., g: g as f32 / 255., b: b as f32 / 255., a: a as f32 / 255. }
}

/// The palette of docs/design-system.md. A colour used once stays where it is used.
pub mod colors {
    use super::{color, Rgba};

    // Page and text
    pub const PAGE: Rgba = color(0x28181e);
    pub const TEXT: Rgba = color(0xffdbc9);
    pub const ACCENT: Rgba = color(0xed7b80);
    pub const ACCENT_SOFT: Rgba = color(0xffd0bc);
    pub const MUTED: Rgba = color(0xd6a99f);
    pub const VERSION: Rgba = color(0xbf898a);
    pub const BORDER: Rgba = color(0xa8535c);
    pub const TITLE_SHADOW: Rgba = color(0x1b1017);
    pub const SELECTED_TEXT: Rgba = color(0x29151c);

    // Sidebar
    pub const NAV_TEXT: Rgba = color(0xf0c3b5);
    pub const NAV_ACTIVE_TEXT: Rgba = color(0xffe1cf);
    pub const NAV_HOVER: Rgba = color(0x713640);
    pub const NAV_ACTIVE: Rgba = color(0x88434c);

    // Cards and what sits in them
    pub const CARD_BORDER: Rgba = color(0xce6971);
    pub const CARD_TEXT: Rgba = color(0xf0c7bb);
    pub const DESCRIPTION: Rgba = color(0xf5d0c1);
    pub const HIGHLIGHT: Rgba = color(0xfff0dc);
    pub const EMPTY_TEXT: Rgba = color(0xd3a59f);
    pub const INSET: Rgba = color(0x512733);
    pub const NOTE_TEXT: Rgba = color(0xffdac8);
    pub const SUNKEN: Rgba = color(0x351d28);
    pub const FIELD_BORDER: Rgba = color(0xc56673);
    pub const FIELD_SHADOW: Rgba = color(0x24121c);
    pub const DROP_SHADOW: Rgba = color(0x190e15);
    pub const BEVEL: Rgba = color(0x79404b);

    // Buttons
    pub const BUTTON_TEXT: Rgba = color(0xffe1ca);
    pub const BUTTON_LIGHT: Rgba = color(0xed9090);
    pub const SMALL_TEXT: Rgba = color(0xffe1cc);
    pub const SMALL_BORDER: Rgba = color(0xd97b82);
    pub const CLOSE: Rgba = color(0xffcfbc);
    pub const CLOSE_HOVER: Rgba = color(0xfff1d4);

    // Dialogs and notices
    pub const DIALOG: Rgba = color(0x59303a);
    pub const DIALOG_TEXT: Rgba = color(0xe2b6aa);
    pub const SUCCESS: Rgba = color(0x384031);
    pub const SUCCESS_TEXT: Rgba = color(0xe2efc7);

    // States
    pub const INVALID: Rgba = color(0xff9485);
    pub const ERROR_HINT: Rgba = color(0xffb5a1);
    pub const AMBER: Rgba = color(0xffd294);

    // What you send, and what you receive
    pub const SEND_FILL: Rgba = color(0xffb19c);
    pub const SEND_INK: Rgba = color(0xffd0b5);
    pub const RECEIVE_FILL: Rgba = color(0xbed79e);
    pub const RECEIVE_INK: Rgba = color(0xd9efb6);
    pub const RECEIVE_SHADE: Rgba = color(0x9fbd7f);
    pub const SEND_SHADE: Rgba = CARD_BORDER;

    // Tool marks
    /// The Steamy Friends mark: its PNG under the web UI's CSS recolor filter.
    pub const STEAM_MARK: Rgba = color(0xffcfc3);
    pub const LOADSHARE_MARK: Rgba = SEND_INK;
}

/// A text role: family, size, line height and weight together.
#[derive(Clone, Copy)]
pub struct Type {
    pub family: &'static str,
    pub size: f32,
    pub line_height: f32,
    pub weight: f32,
}

impl Type {
    /// Body, controls, descriptions, statuses and tags: 10/20 with 1px tracking.
    pub const BODY: Type = Type { family: "RBX Cartridge 10 Tracked", size: 10., line_height: 20., weight: 400. };
    /// Card, slot and dialog headings and the brand: 18/28 semibold, no tracking.
    pub const CARD_TITLE: Type = Type { family: "RBX Cartridge 18", size: 18., line_height: 28., weight: 600. };
    /// Page titles: 26/40 semibold.
    pub const PAGE_TITLE: Type = Type { family: "RBX Cartridge 26", size: 26., line_height: 40., weight: 600. };
    /// The sidebar version: the classic 8/16 face, untracked.
    pub const VERSION: Type = Type { family: "RBX Cartridge", size: 8., line_height: 16., weight: 400. };
    /// Dialog footnotes: the classic 8/16 face with the shared 1px tracking.
    pub const FOOTNOTE: Type = Type { family: "RBX Cartridge Tracked", size: 8., line_height: 16., weight: 400. };
    /// A form field's label (`.fast-send-field label`): the body face at semibold.
    pub const FIELD_LABEL: Type = Type { weight: 600., ..Type::BODY };
    /// Toast messages: body type on a 16px line (`line-height: 1.6`).
    pub const TOAST: Type = Type { line_height: 16., ..Type::BODY };
}

/// The pair spacing stored in each font's GPOS `kern` feature, which the web UI
/// enables with `font-kerning: normal`. GPUI hands DirectWrite an explicit
/// feature list, which leaves `kern` off unless it is named.
static KERNING: LazyLock<FontFeatures> = LazyLock::new(|| FontFeatures(Arc::new(vec![("kern".into(), 1)])));

/// Applies a text role to an element.
// shortcut: letters outside the pixel fonts (accents, Greek, Cyrillic) show in a system font; GPUI takes
// fallbacks only from installed fonts, so drawing them in pixels means adding them to assets/fonts/ttf.
pub fn text<T: Styled>(element: T, role: Type) -> T {
    element
        .font_family(role.family)
        .font_features(KERNING.clone())
        .text_size(px(role.size))
        .line_height(px(role.line_height))
        .font_weight(FontWeight(role.weight))
}
