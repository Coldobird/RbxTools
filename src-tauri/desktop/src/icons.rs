//! Pixel glyphs, generated from src/ui/components/PixelIcons.tsx and the add-on marks.
//! Pixelarticons 2.4.1 (MIT, Gerrit Halfmann) on a 24 grid, except the RBX
//! glyphs noted with their own grid.
#![allow(dead_code)] // The tool pages, modals and toasts use the rest.

use crate::paint::Glyph;

pub const UPLOAD: Glyph = Glyph { grid: 24, path: "M11 20h2V8h2V6h-2V4h-2v2H9v2h2v12zM7 10V8h2v2H7zm0 0v2H5v-2h2zm10 0V8h-2v2h2zm0 0v2h2v-2h-2z" };
pub const DOWNLOAD: Glyph = Glyph { grid: 24, path: "M11 4h2v12h2v2h-2v2h-2v-2H9v-2h2V4zM7 14v2h2v-2H7zm0 0v-2H5v2h2zm10 0v2h-2v-2h2zm0 0v-2h2v2h-2z" };
pub const SHARE: Glyph = Glyph { grid: 13, path: "M10 0h3v2h-3zM9 2h4v1h-4zM7 3h2v1h-2zM5 4h2v1h-2zM0 5h5v1h-5zM0 6h3v1h-3zM0 7h5v1h-5zM5 8h2v1h-2zM7 9h2v1h-2zM9 10h4v1h-4zM10 11h3v2h-3z" };
pub const PLUS: Glyph = Glyph { grid: 24, path: "M10 4h4v6h6v4h-6v6h-4v-6H4v-4h6z" };
pub const PLAY: Glyph = Glyph { grid: 16, path: "M3 1h2v14H3z M5 2h1v1H5z M5 3h2v1H5z M6 4h2v1H6z M7 5h2v1H7z M8 6h2v1H8z M9 7h2v2H9z M8 9h2v1H8z M7 10h2v1H7z M6 11h2v1H6z M5 12h2v1H5z M5 13h1v1H5z" };
pub const PAUSE: Glyph = Glyph { grid: 24, path: "M10 20H4V4h6v16Zm8-16v16h-6V4h6Zm-4 2v12h2V6h-2ZM6 18h2V6H6v12Z" };
pub const CHECK: Glyph = Glyph { grid: 24, path: "M10 18H8v-2h2v2Zm-2-2H6v-2h2v2Zm4-2v2h-2v-2h2Zm-6 0H4v-2h2v2Zm8 0h-2v-2h2v2Zm2-2h-2v-2h2v2Zm2-2h-2V8h2v2Zm2-2h-2V6h2v2Z" };
pub const RESTART: Glyph = Glyph { grid: 24, path: "M13 20H9V18H13V20ZM19 16H21V18H19V20H17V18H15V16H17V8H19V16ZM9 18H7V16H9V18ZM7 6H9V8H7V16H5V8H3V6H5V4H7V6ZM15 16H13V14H15V16ZM23 16H21V14H23V16ZM3 10H1V8H3V10ZM11 10H9V8H11V10ZM17 8H15V6H17V8ZM15 6H11V4H15V6Z" };
pub const LIBRARY: Glyph = Glyph { grid: 24, path: "M3 4h2v17H3zm4 4h2v13H7zm4-2h2v15h-2zm4 0h2v5h-2zm2 5h2v5h-2zm2 5h2v5h-2z" };
pub const SETTINGS: Glyph = Glyph { grid: 24, path: "M8 14H7v6H5v-6H2v-2h6v2Zm5 6h-2V10h2v10Zm9-2h-3v2h-2v-2h-1v-2h6v2Zm-3-4h-2V4h2v10ZM7 10H5V4h2v6Zm6-4h2v2H9V6h2V4h2v2Z" };
pub const FOLDER: Glyph = Glyph { grid: 24, path: "M2 4h10v2H2zm0 14h20v2H2zM20 6h2v12h-2zM2 6h2v12H2zm8 0h10v2H10z" };
pub const WIFI: Glyph = Glyph { grid: 13, path: "M3 1h7v1h-7zM2 2h1v1h-1zM10 2h1v1h-1zM1 3h1v1h-1zM11 3h1v1h-1zM0 4h1v1h-1zM4 4h5v1h-5zM12 4h1v1h-1zM3 5h1v1h-1zM9 5h1v1h-1zM2 6h1v1h-1zM10 6h1v1h-1zM5 7h3v1h-3zM4 8h1v1h-1zM8 8h1v1h-1zM6 10h1v1h-1z" };
pub const BACK: Glyph = Glyph { grid: 24, path: "M8 13v-2h2v2H8Zm2-2V9h2v2h-2Zm0 4v-2h2v2h-2Zm2-6V7h2v2h-2Zm0 8v-2h2v2h-2Zm2-10V5h2v2h-2Zm0 12v-2h2v2h-2Z" };
pub const ALERT: Glyph = Glyph { grid: 24, path: "M4 2h16v2H4zm0 18h16v2H4zM20 4h2v16h-2zM2 4h2v16H2zm9 2h2v8h-2zm0 10h2v2h-2z" };
pub const PREVIEW: Glyph = Glyph { grid: 24, path: "M4 2h16v2H4zm0 18h16v2H4zM2 4h2v16H2zm18 0h2v16h-2zm-9 5h2V7h-2zm0 8h2v-6h-2z" };
pub const CLOSE: Glyph = Glyph { grid: 24, path: "M7 19H5V17H7V19ZM19 19H17V17H19V19ZM9 15V17H7V15H9ZM17 17H15V15H17V17ZM11 15H9V13H11V15ZM15 15H13V13H15V15ZM13 13H11V11H13V13ZM11 11H9V9H11V11ZM15 11H13V9H15V11ZM9 9H7V7H9V9ZM17 9H15V7H17V9ZM7 7H5V5H7V7ZM19 7H17V5H19V7Z" };
pub const WIFI_OFF: Glyph = Glyph { grid: 13, path: "M0 0h1v1h-1zM1 1h1v1h-1zM3 1h7v1h-7zM2 2h1v1h-1zM10 2h1v1h-1zM1 3h1v1h-1zM3 3h1v1h-1zM11 3h1v1h-1zM0 4h1v1h-1zM4 4h5v1h-5zM12 4h1v1h-1zM3 5h1v1h-1zM5 5h1v1h-1zM9 5h1v1h-1zM2 6h1v1h-1zM6 6h1v1h-1zM10 6h1v1h-1zM5 7h3v1h-3zM4 8h1v1h-1zM8 8h1v1h-1zM9 9h1v1h-1zM6 10h1v1h-1zM10 10h1v1h-1zM11 11h1v1h-1zM12 12h1v1h-1z" };
/// LoadShare's mark: a two-way folder on a 20 grid (src/addons/fastSend/art/mark.txt).
pub const LOADSHARE: Glyph = Glyph { grid: 20, path: "M2 2h6v1h-6zM1 3h8v1h-8zM1 4h17v1h-17zM1 5h18v1h-18zM12 6h7v1h-7zM1 6h10v2h-10zM13 7h6v1h-6zM1 8h4v1h-4zM14 8h5v1h-5zM13 9h6v1h-6zM1 9h10v2h-10zM12 10h7v1h-7zM1 11h7v1h-7zM9 11h10v2h-10zM1 12h6v1h-6zM1 13h5v1h-5zM15 13h4v1h-4zM1 14h6v1h-6zM9 14h10v2h-10zM1 15h7v1h-7zM1 16h18v1h-18zM2 17h16v1h-16z" };

/// LoadShare's connected badge (`art/connected.txt`), one glyph per colour, shown at 2x.
pub const CONNECTED_BADGE: [(Glyph, u32); 4] = [
    (Glyph { grid: 19, path: "M0 0h19v1h-19zM0 1h5v1h-5zM0 2h2v3h-2zM0 5h1v13h-1z" }, 0xd9efb6),
    (Glyph { grid: 19, path: "M5 1h13v1h-13zM2 2h16v2h-16zM2 4h4v1h-4zM13 4h5v1h-5zM1 5h4v1h-4zM6 5h7v1h-7zM14 5h4v1h-4zM1 6h3v1h-3zM5 6h9v1h-9zM15 6h3v1h-3zM1 7h2v1h-2zM4 7h3v1h-3zM12 7h3v1h-3zM16 7h2v1h-2zM1 8h5v1h-5zM7 8h5v1h-5zM13 8h5v1h-5zM1 9h4v1h-4zM6 9h7v1h-7zM14 9h4v1h-4zM1 10h7v1h-7zM11 10h7v1h-7zM1 11h6v1h-6zM8 11h3v1h-3zM12 11h6v1h-6zM1 12h17v1h-17zM1 13h8v1h-8zM10 13h8v1h-8zM1 14h16v3h-16zM1 17h13v1h-13z" }, 0xbed79e),
    (Glyph { grid: 19, path: "M18 1h1v13h-1zM17 14h2v3h-2zM14 17h5v1h-5zM0 18h19v1h-19z" }, 0x9fbd7f),
    (Glyph { grid: 19, path: "M6 4h7v1h-7zM5 5h1v1h-1zM13 5h1v1h-1zM4 6h1v1h-1zM14 6h1v1h-1zM3 7h1v1h-1zM7 7h5v1h-5zM15 7h1v1h-1zM6 8h1v1h-1zM12 8h1v1h-1zM5 9h1v1h-1zM13 9h1v1h-1zM8 10h3v1h-3zM7 11h1v1h-1zM11 11h1v1h-1zM9 13h1v1h-1z" }, 0x351d28),
];
