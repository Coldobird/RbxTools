//! Layout shorthands for the few flex arrangements every screen repeats.

use gpui::{px, Styled};

pub trait Arrange: Styled {
    /// Covers the nearest positioned parent.
    fn cover(self) -> Self {
        self.absolute().top_0().left_0().size_full()
    }

    /// Children side by side, centred vertically.
    fn row(self) -> Self {
        self.flex().items_center()
    }

    /// Children stacked.
    fn column(self) -> Self {
        self.flex().flex_col()
    }

    /// Children centred both ways.
    fn centered(self) -> Self {
        self.row().justify_center()
    }

    /// Takes the spare width, down to less than its content needs.
    fn fill_width(self) -> Self {
        self.flex_1().min_w(px(0.))
    }

    /// A square its row never squeezes.
    fn square(self, side: f32) -> Self {
        self.size(px(side)).flex_shrink_0()
    }
}

impl<T: Styled> Arrange for T {}
