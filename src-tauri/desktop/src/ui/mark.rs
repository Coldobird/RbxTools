//! Names the parts of a screen the alignment checks measure (`app/alignment.rs`).
//! Only builds with the `screenshot` feature act on them.

use std::fmt::Display;

#[cfg(not(feature = "screenshot"))]
pub fn mark<E: gpui::IntoElement>(_: impl Display, element: E) -> E {
    element
}

#[cfg(feature = "screenshot")]
pub use measured::*;

#[cfg(feature = "screenshot")]
mod measured {
    use super::Display;
    use gpui::{point, px, AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, Window};
    use std::{cell::RefCell, collections::HashMap};

    /// What the next frame does with its marked parts.
    #[derive(Default)]
    pub struct Marks {
        /// Where each part was laid out.
        pub boxes: HashMap<String, Bounds<Pixels>>,
        /// The part that keeps its room but paints nothing.
        pub hidden: Option<String>,
        /// A part to draw this many pixels too low.
        pub lowered: Option<(String, f32)>,
    }

    thread_local! {
        pub static MARKS: RefCell<Marks> = RefCell::default();
    }

    /// `element`, unchanged in layout, known to the alignment checks as `name`.
    pub fn mark(name: impl Display, element: impl IntoElement) -> Marked {
        Marked { name: name.to_string(), element: element.into_any_element() }
    }

    pub struct Marked {
        name: String,
        element: AnyElement,
    }

    impl Element for Marked {
        type RequestLayoutState = ();
        type PrepaintState = ();

        fn id(&self) -> Option<ElementId> {
            None
        }

        fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
            None
        }

        fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
            (self.element.request_layout(window, cx), ())
        }

        fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) {
            let lowered = MARKS.with_borrow_mut(|marks| {
                marks.boxes.insert(self.name.clone(), bounds);
                marks.lowered.as_ref().filter(|(name, _)| *name == self.name).map_or(0., |(_, by)| *by)
            });
            window.with_element_offset(point(px(0.), px(lowered)), |window| self.element.prepaint(window, cx));
        }

        fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
            if MARKS.with_borrow(|marks| marks.hidden.as_ref() != Some(&self.name)) {
                self.element.paint(window, cx);
            }
        }
    }
}
