//! `--check-alignment`: measures whether icons and text look centred in the UI
//! test view, by the pixels they draw rather than their layout boxes.

use super::RbxApp;
use crate::{
    platform::window,
    ui::{mark::MARKS, tools::TOOLS},
};
use gpui::{px, size, AnyWindowHandle, AsyncApp, Bounds, Pixels, Point, WindowHandle};
use image::RgbaImage;
use std::time::Duration;

/// How far a part's drawn centre may sit from where it belongs, in layout pixels.
const TOLERANCE: f32 = 1.;
/// Colour difference, summed over the channels, below which a pixel counts as unchanged.
const INK_THRESHOLD: u32 = 24;
/// Each layout: wide, one library column, and stacked cards.
const WINDOW_SIZES: [(f32, f32); 3] = [(1212., 930.), (1000., 800.), (760., 800.)];

type Outcome<T> = Result<T, String>;

/// Runs every check and prints what is off. `false` if anything is.
pub async fn check(window: WindowHandle<RbxApp>, cx: &mut AsyncApp) -> bool {
    window::hold_animations();
    let mut passed = true;
    for (width, height) in WINDOW_SIZES {
        let mut report = Report::default();
        let outcome = check_size(window, (width, height), &mut report, cx).await;
        let failures = outcome.err().into_iter().chain(report.failures).collect::<Vec<_>>();
        println!("{width}x{height}: {} measured, {} off", report.measured, failures.len());
        for failure in &failures {
            println!("  {failure}");
        }
        passed &= failures.is_empty();
    }
    passed
}

async fn check_size(window: WindowHandle<RbxApp>, (width, height): (f32, f32), report: &mut Report, cx: &mut AsyncApp) -> Outcome<()> {
    let mut stage = Stage { app: window, window: window.into(), cx };
    stage.resize(width, height).await?;

    stage.set("toast", "none")?;
    stage.set("steam", "online")?;
    stage.set("page", "library")?;
    let slot = stage.ink("slot-icon")?;
    report.centred("slot-icon", slot, stage.middle("slot")?);
    // The check must notice a part that really is off.
    MARKS.with_borrow_mut(|marks| marks.lowered = Some(("slot-icon".into(), 4.)));
    let lowered = stage.ink("slot-icon");
    MARKS.with_borrow_mut(|marks| marks.lowered = None);
    if f32::from(lowered?.y - slot.y) < 3.5 {
        return Err("an icon drawn 4px too low was not noticed".into());
    }

    report.centred("nav-count", stage.ink("nav-count-label")?, stage.middle("nav-count")?);
    let tools = TOOLS.map(|tool| format!("nav-{}", tool.page as usize));
    for item in ["nav-library", "nav-settings"].into_iter().chain(tools.iter().map(String::as_str)) {
        report.level_with_label(&mut stage, item, true)?;
    }
    for (_, tag) in TOOLS.iter().flat_map(|tool| tool.tags) {
        report.level_with_label(&mut stage, tag, false)?;
    }

    stage.set("page", "steamy")?;
    for state in ["online", "offline", "connecting", "paused"] {
        stage.set("steam", state)?;
        for row in ["restart-status", "network-status"] {
            // A line without an icon has nothing to line up.
            if stage.shows(&format!("{row}-icon"))? {
                report.level_with_label(&mut stage, row, true)?;
            } else if row == "network-status" {
                return Err(format!("the network status has no icon while {state}"));
            }
        }
    }

    for (toast, button) in [("restart-error", "toast-restart"), ("update", "toast-update")] {
        stage.set("toast", toast)?;
        report.centred(button, stage.ink(&format!("{button}-label"))?, stage.middle(button)?);
    }
    Ok(())
}

/// The window under test.
struct Stage<'a> {
    app: WindowHandle<RbxApp>,
    window: AnyWindowHandle,
    cx: &'a mut AsyncApp,
}

impl Stage<'_> {
    async fn resize(&mut self, width: f32, height: f32) -> Outcome<()> {
        let wanted = size(px(width), px(height));
        self.window.update(self.cx, |_, window, _| window.resize(wanted)).map_err(|error| error.to_string())?;
        for _ in 0..100 {
            self.cx.background_executor().timer(Duration::from_millis(20)).await;
            if self.window.update(self.cx, |_, window, _| window.viewport_size() == wanted).unwrap_or(false) {
                return Ok(());
            }
        }
        Err("the window did not take this size".into())
    }

    /// Chooses an option of the UI test view.
    fn set(&mut self, name: &str, value: &str) -> Outcome<()> {
        self.app.update(self.cx, |app, _, _| app.apply_scene(name, value)).map_err(|error| error.to_string())??;
        self.frame().map(drop)
    }

    /// Draws a frame and returns its pixels, with the scale they are at.
    fn frame(&mut self) -> Outcome<(RgbaImage, f32)> {
        MARKS.with_borrow_mut(|marks| marks.boxes.clear());
        self.window
            .update(self.cx, |_, window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
                window.render_to_image().map(|image| (image, window.scale_factor()))
            })
            .and_then(|image| image)
            .map_err(|error| error.to_string())
    }

    fn shows(&mut self, name: &str) -> Outcome<bool> {
        self.frame()?;
        Ok(MARKS.with_borrow(|marks| marks.boxes.contains_key(name)))
    }

    fn bounds(&self, name: &str) -> Outcome<Bounds<Pixels>> {
        MARKS.with_borrow(|marks| marks.boxes.get(name).copied()).ok_or_else(|| format!("{name} is not on screen"))
    }

    fn middle(&self, name: &str) -> Outcome<Point<Pixels>> {
        self.bounds(name).map(|bounds| bounds.center())
    }

    /// The centre of the pixels `name` draws: those that change when it is hidden.
    fn ink(&mut self, name: &str) -> Outcome<Point<Pixels>> {
        self.frame()?;
        let bounds = self.bounds(name)?;
        self.app.update(self.cx, |app, _, _| app.page_scroll.reveal(bounds)).map_err(|error| error.to_string())?;
        let (shown, scale) = self.frame()?;
        let around = self.bounds(name)?.dilate(px(8.));
        MARKS.with_borrow_mut(|marks| marks.hidden = Some(name.to_owned()));
        let without = self.frame();
        MARKS.with_borrow_mut(|marks| marks.hidden = None);
        let (without, _) = without?;

        let edge = |at: Pixels, end: u32| ((f32::from(at) * scale).max(0.) as u32).min(end);
        let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0, 0);
        for y in edge(around.top(), shown.height())..edge(around.bottom(), shown.height()) {
            for x in edge(around.left(), shown.width())..edge(around.right(), shown.width()) {
                let (a, b) = (shown.get_pixel(x, y).0, without.get_pixel(x, y).0);
                if a.iter().zip(b).map(|(a, b)| a.abs_diff(b) as u32).sum::<u32>() >= INK_THRESHOLD {
                    (left, top, right, bottom) = (left.min(x), top.min(y), right.max(x + 1), bottom.max(y + 1));
                }
            }
        }
        if right == 0 {
            return Err(format!("{name} draws nothing"));
        }
        let middle = |from: u32, to: u32| px((from + to) as f32 / 2. / scale);
        Ok(gpui::point(middle(left, right), middle(top, bottom)))
    }
}

/// Every measurement, so one run names everything that is off.
#[derive(Default)]
struct Report {
    measured: usize,
    failures: Vec<String>,
}

impl Report {
    fn near(&mut self, what: &str, actual: Pixels, expected: Pixels) {
        self.measured += 1;
        let off = f32::from(actual - expected);
        if off.abs() > TOLERANCE {
            self.failures.push(format!("{what} is {off:+.2}px off (allowed: {TOLERANCE}px)"));
        }
    }

    fn centred(&mut self, name: &str, ink: Point<Pixels>, middle: Point<Pixels>) {
        self.near(&format!("{name}, across,"), ink.x, middle.x);
        self.near(&format!("{name}, down,"), ink.y, middle.y);
    }

    /// `name`'s icon beside its label, and `in_middle` of its own box.
    fn level_with_label(&mut self, stage: &mut Stage, name: &str, in_middle: bool) -> Outcome<()> {
        // The label first: once its row is scrolled into view, both sit still.
        stage.ink(&format!("{name}-label"))?;
        let icon = stage.ink(&format!("{name}-icon"))?;
        let label = stage.ink(&format!("{name}-label"))?;
        self.near(&format!("{name}: icon against label"), icon.y, label.y);
        if in_middle {
            self.near(&format!("{name}: icon in its row"), icon.y, stage.middle(name)?.y);
        }
        Ok(())
    }
}
