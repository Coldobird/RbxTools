//! The add-ons, in the order the sidebar and the Tool Library list them.
//! A new one needs an entry here, a [`Page`] and its page module.

use crate::{
    design::{assets, icons, theme::*},
    model::state::Page,
    paint::{bitmap, current_icon, shadow, shadowed_icon, Glyph, Shadow},
};
use gpui::{AnyElement, IntoElement, Rgba};
use image::RgbaImage;

pub struct Tool {
    pub page: Page,
    pub name: &'static str,
    pub summary: &'static str,
    pub tags: &'static [(Glyph, &'static str)],
    pub mark: Mark,
    /// The mark's shadow on its library card.
    pub card_shadow: Shadow,
}

/// A tool's own icon, drawn on a 20 grid and shown only at 20px and 60px.
pub enum Mark {
    Bitmap(fn() -> &'static RgbaImage, Rgba),
    Glyph(Glyph, Rgba),
}

impl Mark {
    /// The sidebar's size; a glyph takes the label's colour.
    pub fn small(&self) -> AnyElement {
        match *self {
            Self::Bitmap(image, tint) => bitmap(image(), 20., 20., Some(tint), None).into_any_element(),
            Self::Glyph(glyph, _) => current_icon(glyph, 20.).into_any_element(),
        }
    }

    pub fn large(&self, shadow: Shadow) -> AnyElement {
        match *self {
            Self::Bitmap(image, tint) => bitmap(image(), 60., 60., Some(tint), Some(shadow)).into_any_element(),
            Self::Glyph(glyph, ink) => shadowed_icon(glyph, 60., ink, shadow).into_any_element(),
        }
    }
}

pub const STEAMY: Tool = Tool {
    page: Page::Steamy,
    name: "Steamy Friends",
    summary: "Restart Steam or briefly pause its network connection.",
    tags: &[(icons::RESTART, "Restart Steam"), (icons::WIFI, "Network control")],
    mark: Mark::Bitmap(assets::steamy_friends_mark, colors::STEAM_MARK),
    card_shadow: shadow(3., 3., 0., colors::SELECTED_TEXT),
};

pub const LOADSHARE: Tool = Tool {
    page: Page::LoadShare,
    name: "LoadShare",
    summary: "Share huge files with a group straight over IPv6. Everyone picks what to download.",
    tags: &[(icons::SHARE, "Share files")],
    mark: Mark::Glyph(icons::LOADSHARE, colors::LOADSHARE_MARK),
    card_shadow: shadow(4., 5., 0., color(0x271418)),
};

pub const TOOLS: [&Tool; 2] = [&STEAMY, &LOADSHARE];
