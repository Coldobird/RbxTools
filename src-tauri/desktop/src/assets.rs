//! Bundled fonts and pixel art.

use gpui::App;
use image::RgbaImage;
use std::{borrow::Cow, sync::OnceLock};

/// Every font in `assets/fonts/ttf`, deflated by build.rs.
const FONTS: &[&[u8]] = include!(concat!(env!("OUT_DIR"), "/fonts.rs"));

pub fn load_fonts(cx: &mut App) {
    let fonts = FONTS
        .iter()
        .map(|packed| Cow::Owned(miniz_oxide::inflate::decompress_to_vec(packed).expect("bundled font is corrupt")))
        .collect();
    cx.text_system().add_fonts(fonts).expect("bundled fonts failed to load");
}

macro_rules! png {
    ($name:ident, $file:literal) => {
        pub fn $name() -> &'static RgbaImage {
            static IMAGE: OnceLock<RgbaImage> = OnceLock::new();
            IMAGE.get_or_init(|| {
                image::load_from_memory(include_bytes!(concat!("../../../assets/", $file)))
                    .expect("bundled image is corrupt")
                    .to_rgba8()
            })
        }
    };
}

png!(app_logo, "app-logo.png");
png!(steamy_friends_mark, "steamy-friends-20.png");
png!(landscape, "pocket-landscape-384x256.png");
