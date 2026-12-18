//! The shared design values from docs/design-system.md, as the web UI computes
//! them at the default (large) type scale.

use gpui::{px, rgb, rgba, Div, FontFeatures, FontWeight, Hsla, Styled};
use std::sync::{Arc, LazyLock};

pub fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// `0xRRGGBBAA`.
pub fn color_alpha(hex: u32) -> Hsla {
    rgba(hex).into()
}

pub mod colors {
    pub const PAGE: u32 = 0x28181e;
    pub const TEXT: u32 = 0xffdbc9;
    pub const ACCENT_SOFT: u32 = 0xffd0bc;
    pub const VERSION: u32 = 0xbf898a;
    pub const NAV_TEXT: u32 = 0xf0c3b5;
    pub const NAV_ACTIVE_TEXT: u32 = 0xffe1cf;
    pub const NAV_HOVER: u32 = 0x713640;
    pub const CARD_TEXT: u32 = 0xf0c7bb;
    pub const TITLE_SHADOW: u32 = 0x1b1017;
    pub const EMPTY_TEXT: u32 = 0xd3a59f;
    /// The Steamy Friends mark: its PNG under the web UI's CSS recolor filter.
    pub const STEAM_MARK: u32 = 0xffcfc3;
    pub const LOADSHARE_MARK: u32 = 0xffd0b5;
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
    /// Toast messages: body type on a 16px line (`line-height: 1.6`).
    /// A form field's label (`.fast-send-field label`): the body face at semibold.
    pub const FIELD_LABEL: Type = Type { weight: 600., ..Type::BODY };
    pub const TOAST: Type = Type { line_height: 16., ..Type::BODY };
}

/// The pair spacing stored in each font's GPOS `kern` feature, which the web UI
/// enables with `font-kerning: normal`. GPUI hands DirectWrite an explicit
/// feature list, which leaves `kern` off unless it is named.
static KERNING: LazyLock<FontFeatures> = LazyLock::new(|| FontFeatures(Arc::new(vec![("kern".into(), 1)])));

/// Applies a text role to an element.
pub fn text(div: Div, role: Type) -> Div {
    div.font_family(role.family)
        .font_features(KERNING.clone())
        .text_size(px(role.size))
        .line_height(px(role.line_height))
        .font_weight(FontWeight(role.weight))
}
