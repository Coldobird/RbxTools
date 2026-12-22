# RBX Tools design system

Reuse these classes and components for every screen, tool and add-on. Document new shared values and components here in the same change.

**RBX Tools stays visually consistent everywhere.** No page or add-on may change the shared type sizes, fonts, weights, tracking or control sizes for itself. If something is hard to read or doesn't fit, change the shared value for the whole app (and this doc) or change the layout, never one page.

- `src/styles/base.css` defines layout. `pocket-theme.css` overrides the base theme at equal specificity.
- `typography.css` and `alignment.css` apply the final type and optical corrections. Add-on CSS may only add layout and new components built from the values below.
- Sizes use CSS pixels and `border-box` unless specified.

## Style

- Use GBA pixel art, stepped curves, square corners and hard shadows. Reuse existing gradients, landscape, orbit and backdrop effects.
- Reuse `src/ui/components/PixelIcons.tsx`. Wi-Fi, Wi-Fi off and Share are RBX glyphs on a 13×13 grid (sources in `src/ui/components/art/`, drawn with the `pixel-art` skill). Show them only at 13, 26 or 39px. Icons default to 16, inherit `currentColor` and use `crispEdges`. Match the 24×24 Pixelarticons grid for new glyphs. Use `image-rendering: pixelated` for bitmap marks.
- Icons are decorative by default. Give icon-only buttons an accessible name. Keep display and editable text selectable. Disable selection on button and link labels.

## Colors

| Token / use | Value |
|---|---|
| Page (`--ink`) / body and default heading text | `#28181e` / `#ffdbc9` |
| Accent (`--accent`) / soft (`--accent-soft`) | `#ed7b80` / `#ffd0bc` |
| Selection background / text | `#ffd0bc` / `#29151c` |
| Muted (`--muted`) / version and footnotes (`--version-color`) | `#d6a99f` / `#bf898a` |
| Border (`--border`) / field border | `#a8535c` / `#c56673` |
| Highlighted text (hover, your own name, current group) | `#fff0dc` |
| Control description / library summary and tags | `#f5d0c1` / `#f0c7bb` |
| Card border / background | `#ce6971` / `linear-gradient(120deg, #88424d, #65303d)` |
| Inset panel / sunken field / field shadow | `#512733` / `#351d28` / `#24121c` |
| Primary and secondary buttons | `#c75260`, hover `#de6670`, border `#ed9090`, text `#ffe1ca` |
| Amber action (`.primary-button.amber-button`) | `#97654a`, hover `#a36d50`, border `#f3c08b`, text `#fff1d4` |
| Invalid field / error hint | `#ff9485` / `#ffb5a1` |
| Send fill / ink / shade | `#ffb19c` / `#ffd0b5` / `#ce6971` |
| Receive fill / ink / shade | `#bed79e` / `#d9efb6` / `#9fbd7f` |

Keep this palette. Pair direction colors with up/down arrows and status colors with icons and text.

## Typography

Use role variables and selectors. Sizes below are font size/line height. Classic uses "RBX Cartridge", large (default) uses native 10, 18 and 26 faces.

| Role variable | Classic | Large | Used by |
|---|---|---|---|
| `--font-page-title` | 24/36 | 26/40 | `.page-heading h1`, shadow `3px 3px #1b1017` |
| `--font-card-title`, `--font-modal-title`, `--font-brand` | 16/24 | 18/28 | card, slot and dialog headings, brand |
| `--font-body`, `--font-navigation`, `--font-action`, `--font-description`, `--font-status`, `--font-caption`, `--font-field-label`, `--font-setting-title` | 8/16 | 10/20 | body, controls, descriptions, statuses, tags and labels |
| `--font-footnote`, `--font-version` | 8/16 | 8/16 | classic face in both modes |

- Only use sizes that are whole multiples of the face's native size (8, 16, 24 or 10, 18, 26), so design pixels land on screen pixels. Never use fractional sizes or bold below 16px.
- At ≤760px the page title becomes 16/24 or 18/28 and the brand 8/12 or 10/20 (classic or large).
- Use 600 for titles and brand, 400 for the narrow brand and shared small text. Keep `font-synthesis: none`. Tracking is 1px for body, 0 for headings and version, 0 classic / 1px large for controls.
- Apply `filter: url(#pixel-type)` only to transparent text wrappers. For a heading with a spinner, clear the heading filter and wrap just the text in `<span class="ui-label">`.
- Wrap button and icon labels in `.ui-label` (no default shift). Nav, art/control status, tag, text-button and toast labels shift down 1px, except offline control status. Modal headings shift down 1px and tool page headings 2px. Button labels round up to even widths where supported.

## Spacing and layout

- Keep the fixed sidebar and landscape in `.app-shell`. Center `main` (max-width 1180) in `.workspace`. Body min-width is 680. `html` reserves `scrollbar-gutter: stable` on every page.
- Sidebar width (`--sidebar-width`) / `main` padding are 260 / `36px 38px 64px`, 240 / `36px 25px 64px` at ≤1000px and 232 / `26px 20px 50px` at ≤760px.
- Both grids round two columns down to even widths where supported. `.tools-grid` uses equal-height rows and gap 22, switching to one column at ≤1000px. `.control-grid` uses gap 20 and stacks at ≤760px.
- `.library-page` has 8px top padding and a heading at least 56 high with 28 below. `.tool-page` has 2px top padding. Use `.page-heading.tool-page-heading` with gap 20 and margin `6px 0 28px`. Start with the 48×56 `.tool-back` (41px `IconBack`, right margin −14), then the 60×60 mark and `h1`.
- Content cards without a control icon (e.g. LoadShare) use min-height 0, padding 22, gap 16 (18 and 12 at ≤1050px), spaced 16 apart. Their paragraphs have no margin or min-height and a max-width of 72ch. LoadShare's group bar card shows its state in the border: receive shade `#9fbd7f` when connected, muted while joining, invalid `#ff9485` when joining failed. The group bar's Share code turns into Copied for 2 seconds without changing width. Saved-group rows connect on click anywhere; their Forget X shows on hover or keyboard focus (always on touch). Create and join forms close with an X at the top right. Members show as an online row and, when anyone is away, an offline row. A running download says so with its moving bar and the arrow's tooltip, not a status label; its bar spans the card and the percent follows the bytes below it. The item arrow box shows its status by color only, never animated: download statuses in greens with amber for checking and paused, upload statuses in peach and burgundy. Add-on settings (LoadShare name) sit in the Settings modal as setting rows with an inline input. Disconnect wraps at ≤800px. Inside a group at heights ≥560px, scroll the shared items in the remaining space. Below 560px, scroll the document.

## Components

**Tool marks** (each tool's own icon: Steamy Friends, LoadShare and any new tool)
- Draw each mark on a **20×20 grid** with the pixel-art skill and keep its source next to it.
- Show it at exactly two sizes: **20px** small (sidebar) and **60px** big (Tool Library card and page heading, 3×). Never use other sizes, since they blur.

**Sidebar** (`Sidebar.tsx`)
- Use `.nav-item` (min-height 52, padding `10px 12px`, gap 10, horizontal padding 8 and gap 6 at ≤1000px). Hover uses `#713640`. Active uses `#88434c`, text `#ffe1cf` and a 2px `#d46b76` border.
- Ellipsize `.nav-tool-name.ui-label`. Right-align status or `.nav-count` (21×21 classic, 22×21 large). Register add-ons in `src/addons/index.tsx` for both sidebar and library.

**Card** (`.control-card`, `.tool-card`, `.modal`)
- Use the 3px solid card border and shadow `inset 0 0 0 3px #994d57, inset 0 0 0 6px #763945, 0 0 0 3px #24131c, 5px 6px 0 #190e15`.
- `.control-card` uses a flex column, padding 26 (21 at ≤1000px), min-height 340 (320 at ≤760px). Follow `.control-icon` with `h2` and a direct `p` (9px above, min-height 48, max-width 39ch).
- `.control-icon` centers a 32px SVG in a 62×62 well, margin-bottom 20, `#ffd0b5` on `#351d28`, 3px field border, shadow `0 0 0 3px #24121c, inset 3px 3px #62303d`.
- Use `ToolCard` for all library tools. Art/body split 42%/58%, card and art min-height 284. Stack at ≤760px with art min-height 185. Use a 60px add-on mark, optional status, body padding `30px 28px` with its text top-aligned, summary ≤34ch and stacked tags with 13px icons. Hover uses `#87414b`, border `#ce515b` and shadow `0 17px 45px #0709094a`.

**Primary / secondary button** (`.primary-button`, `.secondary-button`)
- Full width, min-height 50, padding `10px 15px`, gap 9, 3px solid border. Use `width: auto` inline.
- Shadow `inset -3px -3px #963848, inset 2px 2px #f09a95, 0 0 0 3px #2c1520, 3px 5px #211019`.

**LoadShare item keys** (`.fast-send-toggle`) are 42px squares with centered glyphs. Pause uses peach `#ffb19c` and Resume uses green `#bed79e` with a play glyph. Show in folder uses a muted `#d6a99f` folder key and Stop sharing uses a soft red `#ed7b80` key with an X. Hover lightens the face and pressing insets the top edge without animation. All four accessible names include the item name. Tooltips show the action.

**Small button** (`.small-button`) is used for Download in item rows and Share code in LoadShare's group bar. Colors: `#ffe1cc` on `#a14856`, hover `#563038`, `2px solid #d97b82` and padding `9px 11px` (`5px 8px` for toast actions).

**Text button** (`.text-button`) uses `#f3b4ab` on transparent, gap 6 and margin `17px auto 0`. Reset margin inline.

**Interaction**
- Disabled buttons use `opacity: .62` and `cursor: not-allowed`. Enabled presses use `translateY(1px)`. The back button shifts left 2px on hover and 4px on press.
- Keep `:focus-visible`. Buttons and links use `2px solid var(--accent)` with offset 4; text inputs show focus with their typing underline instead. Scrolling regions use offset 0 so the outline isn't clipped. Modal close uses an accent underline.
- Hover hints (the web `title`) in the GPUI app use `ui/widgets/tooltip.rs`: body text in `#ffdac8` on `#512733` with a `2px solid #c56673` border and padding `3px 8px`, on one line.

**Text input**
- Use `.text-input` (base.css) for every text field: 50px height, padding `0 12px`, the inherited pixel font, `#ffe1ca` on `#512733`, no border, a 3px `#c56673` underline (`#ed7b80` on hover). While typing it turns `#351d28` with a 5px `#ffd0bc` underline, and invalid fields keep a 5px `#ff9485` one.
- Link the hint 8px below with `aria-describedby`. On error, set `aria-invalid="true"` on the input and `.is-wrong` on the hint. Keep generated codes selectable and break long codes anywhere.

**Status line** (`.control-status`) uses `#ffdac8` on `#512733`, margin `16px 0 20px`, padding 12, gap 9, min-height 43 and 5px clipped corners. Pass state and label to `StatusIcon` (17px, 19px in sidebar; the 13-grid Wi-Fi glyphs stay 13px). Omit the icon when state is absent.

| Status | Icon | Color |
|---|---|---|
| running / connected | play / wifi | `#bed79e` |
| connecting / restarting | spinner / rotating restart | `#ffd0bc` |
| offline | wifiOff | `#ffd294` |
| unknown | alert | `#efd0bd` |

**Toast** (`ToastStack.tsx`)
- Fix the stack 28 from right and 24 from bottom, width `min(440px, calc(100vw - 40px))`, gap 10. Toasts use padding `13px 14px`, gap 10, line-height 1.6, `2px solid #c56673` on `#512733` and shadow `inset 2px 2px #79404b, 4px 5px #190e15`.
- Errors (`role="alert"`) appear above notices (`role="status"`). Background / border / text are `#59303a` / `#df8c72` / `#ffe0cb` for errors and `#384031` / `#a5bd82` / `#e2efc7` for success and updates.

**Modal** (`ModalFrame` + `ModalHeading`)
- Keep focus trapping and restoration. `dismissible` governs Escape and backdrop clicks. `closeDisabled` governs the close button. Use the card frame with solid `#59303a`, width `min(540px, 100%)`, max-height 90vh, auto overflow and padding 24.
- Pair a 26px accent icon with the title, gap 12. Reserve 28px on the right for the 28×28 close button. Actions wrap right with margin-top 24, gap 14 and buttons at least 132×42. Modal secondary uses `#512733`, border `#a8535c` and shadow `inset 2px 2px #79404b, 2px 3px #190e15`.

**Setting row** uses `minmax(0, 1fr) auto`, gap 18, padding `21px 0`, 1px `#9b5661` divider and a small button up to 160 wide. Its label and form field labels are semibold (600). Descriptions use `#e2b6aa`. Wrap paths anywhere with `.path-label`.

**Empty states**
- Library `.empty-slot` uses padding 36, `1px dashed #a06368` and `#d3a59f` on `#362029cc`.
- LoadShare `.fast-send-empty` uses padding 16, `2px dashed #a8535c` and `#f0c7bb` on `#3f212d`.

**Connected badge** (LoadShare `ConnectedBadge`) is drawn on a 19×19 grid (`src/addons/fastSend/art/connected.txt`) in its own green palette and shown only at 38px (2×). The group bar shows it when connected, a spinner while connecting and `wifiOff` otherwise.

**Progress bar** (LoadShare) uses a 20px-high `#351d28` track, 2px field border, 2px `#24121c` outer ring and direction-colored 10px segments with 2px gaps. Label the `progressbar`, omit `aria-valuenow` while starting and show a right-aligned tabular percentage after starting, including paused and stopped downloads. Paused and stopped bars use the muted family: ink `#f0c7bb`, fill `#d6a99f`, shade `#bf898a`.

**Motion** uses `IconSpinner` for busy states and `steps()` for pixel animation. Sidebar running/connected icons fade for 1s after 4s. `prefers-reduced-motion: reduce` disables animations and transitions.

## Checking a new screen

1. Add the screen’s states to the UI test view (`?ui-test=1` or Ctrl+Shift+T).
2. Run `npm run test:ui`. Check visible ink alignment within 1 CSS pixel. Never widen the tolerance.
3. Capture both type scales on desktop and around 1000px and 760px. Check for clipping, overlap, overflow and console errors.
