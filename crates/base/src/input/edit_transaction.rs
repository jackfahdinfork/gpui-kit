use std::ops::Range;

use gpui::SharedString;

/// A selection in UTF-8 bytes, including which end holds the caret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorSelection {
    range: Range<usize>,
    reversed: bool,
}

impl EditorSelection {
    pub fn new(range: Range<usize>) -> Self {
        Self {
            range,
            reversed: false,
        }
    }

    pub fn with_reversed(mut self, reversed: bool) -> Self {
        self.reversed = reversed;
        self
    }

    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }
    pub fn reversed(&self) -> bool {
        self.reversed
    }
}

/// One explicit replacement and the selection to restore when it is redone.
/// Replacement offsets refer to the old document; selection offsets to the result.
#[derive(Clone)]
pub struct EditorEdit {
    range: Range<usize>,
    replacement: SharedString,
    selection_after: EditorSelection,
}

impl EditorEdit {
    pub fn new(
        range: Range<usize>,
        replacement: impl Into<SharedString>,
        selection_after: EditorSelection,
    ) -> Self {
        Self {
            range,
            replacement: replacement.into(),
            selection_after,
        }
    }

    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }
    pub fn replacement(&self) -> &str {
        &self.replacement
    }
    pub fn selection_after(&self) -> &EditorSelection {
        &self.selection_after
    }
}

/// A rejected edit leaves text, selection and history unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EditorEditError {
    NotEditable,
    CompositionActive,
    InvalidRange,
    InvalidSelection,
}

impl std::fmt::Display for EditorEditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NotEditable => "the editor is not editable",
            Self::CompositionActive => "text composition is active",
            Self::InvalidRange => "the replacement range is invalid",
            Self::InvalidSelection => "the resulting selection is invalid",
        })
    }
}
impl std::error::Error for EditorEditError {}

/// Emitted after a tracked editor commits different viewport geometry.
#[derive(Clone, Copy, Debug)]
pub struct EditorViewportChanged;

/// The source position at the top of a laid-out editor viewport.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditorViewportAnchor {
    offset: usize,
    row_fraction: f32,
    layout_version: usize,
}

impl EditorViewportAnchor {
    pub(crate) fn new(offset: usize, row_fraction: f32, layout_version: usize) -> Self {
        Self {
            offset,
            row_fraction,
            layout_version,
        }
    }
    pub fn offset(&self) -> usize {
        self.offset
    }
    pub fn row_fraction(&self) -> f32 {
        self.row_fraction
    }
    pub fn layout_version(&self) -> usize {
        self.layout_version
    }
}
