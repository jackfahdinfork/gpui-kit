//! Opt-in code chrome. The original Inline remains the sole selection owner.
#[cfg(test)]
mod tests;
use std::{cell::RefCell, ops::Range, rc::Rc};

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, ParentElement, Pixels, Styled, Window, div, point,
    px, size,
};

use super::inline::Inline;

/// Presentation around a code block, without replacing its selectable text.
/// The caller owns all styling and the semantics of any controls.
#[derive(Default)]
pub struct CodeBlockPresentation {
    pub(super) header: Option<AnyElement>,
    gutter_width: Pixels,
    decorations: Vec<CodeBlockDecoration>,
}

impl CodeBlockPresentation {
    pub fn new() -> Self {
        Self::default()
    }

    /// An in-flow, full-width header, replacing the corner actions/language.
    pub fn with_header(mut self, header: impl IntoElement) -> Self {
        self.header = Some(header.into_any_element());
        self
    }

    /// Space reserved to the left of the text for decoration controls.
    pub fn with_gutter_width(mut self, width: Pixels) -> Self {
        self.gutter_width = width.max(px(0.));
        self
    }

    pub fn with_decorations(mut self, decorations: Vec<CodeBlockDecoration>) -> Self {
        self.decorations = decorations;
        self
    }

    pub(super) fn body(self, inline: Inline, source: &str) -> CodeBlockBody {
        let mut previous_end = 0;
        let decorations = self
            .decorations
            .into_iter()
            .filter(|decoration| {
                let range = &decoration.range;
                let valid = range.start >= previous_end
                    && range.start < range.end
                    && range.end <= source.len()
                    && source.is_char_boundary(range.start)
                    && source.is_char_boundary(range.end)
                    && (range.start == 0 || source.as_bytes()[range.start - 1] == b'\n');
                if valid {
                    previous_end = range.end;
                }
                valid
            })
            .collect::<Vec<_>>();
        let geometry = Rc::new(RefCell::new(Vec::new()));
        let ranges = decorations
            .iter()
            .map(|decoration| decoration.range.clone())
            .collect();
        CodeBlockBody {
            text: div()
                .w_full()
                .min_w_0()
                .pl(self.gutter_width)
                .child(inline.code_decoration_geometry(ranges, geometry.clone()))
                .into_any_element(),
            decorations,
            geometry,
        }
    }
}

/// A full-width decoration covering the visual rows of a UTF-8 code range.
/// Ranges must be ordered, non-overlapping, and start at a logical line start.
/// Invalid ranges are ignored. Decoration text is never part of copied code.
pub struct CodeBlockDecoration {
    range: Range<usize>,
    element: AnyElement,
}

impl CodeBlockDecoration {
    pub fn new(range: Range<usize>, element: impl IntoElement) -> Self {
        Self {
            range,
            element: element.into_any_element(),
        }
    }
}

pub(super) type DecorationGeometry = Rc<RefCell<Vec<Option<Bounds<Pixels>>>>>;

pub(super) struct CodeBlockBody {
    text: AnyElement,
    decorations: Vec<CodeBlockDecoration>,
    geometry: DecorationGeometry,
}

impl Element for CodeBlockBody {
    type RequestLayoutState = ();
    type PrepaintState = Vec<AnyElement>;
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.text.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        self.text.prepaint(window, cx);
        let mut elements = Vec::new();
        for (decoration, geometry) in self
            .decorations
            .drain(..)
            .zip(self.geometry.borrow().iter())
        {
            let Some(geometry) = geometry else {
                continue;
            };
            // Styling stretches over the gutter and all wrapped visual rows.
            let mut element = div()
                .w(bounds.size.width)
                .h(geometry.size.height)
                .child(decoration.element)
                .into_any_element();
            element.layout_as_root(
                size(
                    AvailableSpace::Definite(bounds.size.width),
                    AvailableSpace::Definite(geometry.size.height),
                ),
                window,
                cx,
            );
            element.prepaint_at(point(bounds.left(), geometry.top()), window, cx);
            elements.push(element);
        }
        elements
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        decorations: &mut Vec<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        for element in decorations {
            element.paint(window, cx);
        }
        self.text.paint(window, cx);
    }
}
