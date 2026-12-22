//! Optional source metadata and geometry for Markdown navigation.

#[cfg(test)]
mod tests;

use std::{
    cell::RefCell,
    ops::Range,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId,
    Pixels, SharedString, Window,
};
use markdown::mdast::Node;

static NEXT_DOCUMENT_TOKEN: AtomicU64 = AtomicU64::new(1);

/// Source constructs produced by the same parser as the rendered document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MarkdownConstruct {
    Paragraph,
    Heading(u8),
    Bold,
    Italic,
    Strikethrough,
    InlineCode,
    CodeBlock,
    Blockquote,
    BulletItem,
    OrderedItem,
    TaskItem,
    Link,
    Image,
    Html,
    Table,
    TableRow,
    Rule,
    Other,
}

/// A construct's UTF-8 ranges in the original, unnormalized Markdown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkdownSourceNode {
    construct: MarkdownConstruct,
    source_range: Range<usize>,
    content_range: Range<usize>,
    marker_ranges: Vec<Range<usize>>,
    parent: Option<usize>,
}

impl MarkdownSourceNode {
    pub fn construct(&self) -> MarkdownConstruct {
        self.construct
    }
    pub fn source_range(&self) -> Range<usize> {
        self.source_range.clone()
    }
    pub fn content_range(&self) -> Range<usize> {
        self.content_range.clone()
    }
    pub fn marker_ranges(&self) -> &[Range<usize>] {
        &self.marker_ranges
    }
    pub fn parent(&self) -> Option<usize> {
        self.parent
    }
}

/// A parsed heading, including Setext headings and headings in containers.
#[derive(Clone, PartialEq, Eq)]
pub struct MarkdownHeading {
    level: u8,
    label: SharedString,
    source_range: Range<usize>,
}

impl MarkdownHeading {
    pub fn level(&self) -> u8 {
        self.level
    }
    pub fn label(&self) -> &SharedString {
        &self.label
    }
    pub fn source_range(&self) -> Range<usize> {
        self.source_range.clone()
    }
}

impl std::fmt::Debug for MarkdownHeading {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MarkdownHeading")
            .field("level", &self.level)
            .field("source_range", &self.source_range)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MarkdownSourceData {
    token: u64,
    nodes: Vec<MarkdownSourceNode>,
    headings: Vec<MarkdownHeading>,
}

/// Immutable metadata from one committed parse. Tokens compare parses, not edits.
#[derive(Clone)]
pub struct MarkdownSourceSnapshot {
    source: SharedString,
    data: Arc<MarkdownSourceData>,
}

impl MarkdownSourceSnapshot {
    pub(crate) fn new(source: SharedString, data: Arc<MarkdownSourceData>) -> Self {
        Self { source, data }
    }
    pub fn token(&self) -> u64 {
        self.data.token
    }
    pub fn source(&self) -> &str {
        &self.source
    }
    pub fn nodes(&self) -> &[MarkdownSourceNode] {
        &self.data.nodes
    }
    pub fn headings(&self) -> &[MarkdownHeading] {
        &self.data.headings
    }
}

impl std::fmt::Debug for MarkdownSourceSnapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MarkdownSourceSnapshot")
            .field("token", &self.token())
            .finish_non_exhaustive()
    }
}

impl MarkdownSourceData {
    pub(crate) fn parse(root: &Node, source: &str, offset: usize) -> Self {
        let mut data = Self {
            token: NEXT_DOCUMENT_TOKEN.fetch_add(1, Ordering::Relaxed),
            nodes: Vec::new(),
            headings: Vec::new(),
        };
        data.visit(root, source, offset, None);
        data
    }

    pub(crate) fn append(previous: Option<&Self>, mut next: Self, from: usize) -> Self {
        let Some(previous) = previous else {
            return next;
        };
        let mut nodes: Vec<_> = previous
            .nodes
            .iter()
            .filter(|node| node.source_range.end <= from)
            .cloned()
            .collect();
        let retained = nodes.len();
        // Incremental parsing restarts at a top-level block, so a retained node
        // never names a removed parent and a new fragment never names an old one.
        for node in &mut next.nodes {
            node.parent = node.parent.map(|parent| parent + retained);
        }
        nodes.extend(next.nodes);
        let mut headings: Vec<_> = previous
            .headings
            .iter()
            .filter(|heading| heading.source_range.end <= from)
            .cloned()
            .collect();
        headings.extend(next.headings);
        Self {
            token: next.token,
            nodes,
            headings,
        }
    }

    fn visit(&mut self, node: &Node, source: &str, offset: usize, parent: Option<usize>) {
        let mut next_parent = parent;
        if let Some(position) = node.position() {
            let local = position.start.offset..position.end.offset;
            if !matches!(node, Node::Root(_) | Node::Text(_)) && source.get(local.clone()).is_some()
            {
                let construct = match node {
                    Node::Paragraph(_) => MarkdownConstruct::Paragraph,
                    Node::Heading(heading) => MarkdownConstruct::Heading(heading.depth),
                    Node::Strong(_) => MarkdownConstruct::Bold,
                    Node::Emphasis(_) => MarkdownConstruct::Italic,
                    Node::Delete(_) => MarkdownConstruct::Strikethrough,
                    Node::InlineCode(_) => MarkdownConstruct::InlineCode,
                    Node::Code(_) => MarkdownConstruct::CodeBlock,
                    Node::Blockquote(_) => MarkdownConstruct::Blockquote,
                    Node::ListItem(item) if item.checked.is_some() => MarkdownConstruct::TaskItem,
                    Node::ListItem(_)
                        if source[local.clone()].starts_with(|c: char| c.is_ascii_digit()) =>
                    {
                        MarkdownConstruct::OrderedItem
                    }
                    Node::ListItem(_) => MarkdownConstruct::BulletItem,
                    Node::Link(_) | Node::LinkReference(_) => MarkdownConstruct::Link,
                    Node::Image(_) | Node::ImageReference(_) => MarkdownConstruct::Image,
                    Node::Html(_) => MarkdownConstruct::Html,
                    Node::Table(_) => MarkdownConstruct::Table,
                    Node::TableRow(_) => MarkdownConstruct::TableRow,
                    Node::ThematicBreak(_) => MarkdownConstruct::Rule,
                    _ => MarkdownConstruct::Other,
                };
                let children = node.children();
                let child_start = children
                    .and_then(|children| children.first())
                    .and_then(Node::position)
                    .map(|position| position.start.offset);
                let child_end = children
                    .and_then(|children| children.last())
                    .and_then(Node::position)
                    .map(|position| position.end.offset);
                let mut content = child_start
                    .zip(child_end)
                    .map_or(local.clone(), |(start, end)| start..end);
                if construct == MarkdownConstruct::InlineCode {
                    let ticks = source[local.clone()]
                        .bytes()
                        .take_while(|byte| *byte == b'`')
                        .count();
                    if ticks > 0 && local.len() >= ticks * 2 {
                        content = local.start + ticks..local.end - ticks;
                    }
                }
                let markers = if content != local {
                    [local.start..content.start, content.end..local.end]
                        .into_iter()
                        .filter(|range| !range.is_empty())
                        .map(|range| range.start + offset..range.end + offset)
                        .collect()
                } else {
                    Vec::new()
                };
                let range = local.start + offset..local.end + offset;
                if let Node::Heading(heading) = node {
                    self.headings.push(MarkdownHeading {
                        level: heading.depth,
                        label: plain_label(node).into(),
                        source_range: range.clone(),
                    });
                }
                next_parent = Some(self.nodes.len());
                self.nodes.push(MarkdownSourceNode {
                    construct,
                    source_range: range,
                    content_range: content.start + offset..content.end + offset,
                    marker_ranges: markers,
                    parent,
                });
            }
        }
        if let Some(children) = node.children() {
            for child in children {
                self.visit(child, source, offset, next_parent);
            }
        }
    }
}

fn plain_label(node: &Node) -> String {
    match node {
        Node::Text(text) => text.value.clone(),
        Node::InlineCode(code) => code.value.clone(),
        Node::Image(image) => image.alt.clone(),
        Node::ImageReference(image) => image.alt.clone(),
        Node::Break(_) => " ".into(),
        _ => node
            .children()
            .map(|children| children.iter().map(plain_label).collect::<String>())
            .unwrap_or_default(),
    }
}

/// Bounds of a source block in the current presentation, in window coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct MarkdownSourceBounds {
    source_range: Range<usize>,
    bounds: Bounds<Pixels>,
}
impl MarkdownSourceBounds {
    pub fn source_range(&self) -> Range<usize> {
        self.source_range.clone()
    }
    pub fn bounds(&self) -> Bounds<Pixels> {
        self.bounds
    }
}

/// Geometry collected for one opted-in rendering, never its offscreen clones.
#[derive(Clone, Debug)]
pub struct MarkdownSourceLayout {
    document: MarkdownSourceSnapshot,
    view_id: u64,
    bounds: Bounds<Pixels>,
    blocks: Arc<[MarkdownSourceBounds]>,
}
impl MarkdownSourceLayout {
    pub(crate) fn new(
        document: MarkdownSourceSnapshot,
        view_id: u64,
        bounds: Bounds<Pixels>,
        blocks: Vec<MarkdownSourceBounds>,
    ) -> Self {
        Self {
            document,
            view_id,
            bounds,
            blocks: blocks.into(),
        }
    }
    pub fn document(&self) -> &MarkdownSourceSnapshot {
        &self.document
    }
    pub fn view_id(&self) -> u64 {
        self.view_id
    }
    pub fn bounds(&self) -> Bounds<Pixels> {
        self.bounds
    }
    pub fn blocks(&self) -> &[MarkdownSourceBounds] {
        &self.blocks
    }
}

thread_local! { static GEOMETRY: RefCell<Option<Rc<RefCell<Vec<MarkdownSourceBounds>>>>> = const { RefCell::new(None) }; }

pub(super) fn collect_geometry(f: impl FnOnce()) -> Vec<MarkdownSourceBounds> {
    struct Restore(Option<Rc<RefCell<Vec<MarkdownSourceBounds>>>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            GEOMETRY.with(|current| {
                current.replace(self.0.take());
            });
        }
    }
    let geometry = Rc::new(RefCell::new(Vec::new()));
    let restore = Restore(GEOMETRY.with(|current| current.replace(Some(geometry.clone()))));
    f();
    drop(restore);
    let mut result = geometry.take();
    result.sort_by_key(|block| (block.source_range.start, block.source_range.end));
    result
}

pub(super) fn report_source_bounds(source_range: Range<usize>, bounds: Bounds<Pixels>) {
    GEOMETRY.with(|current| {
        if let Some(geometry) = current.borrow().as_ref() {
            geometry.borrow_mut().push(MarkdownSourceBounds {
                source_range,
                bounds,
            });
        }
    });
}

pub(super) struct SourceBlockElement {
    pub(super) element: AnyElement,
    pub(super) source_range: Range<usize>,
}
impl Element for SourceBlockElement {
    type RequestLayoutState = ();
    type PrepaintState = ();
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
        (self.element.request_layout(window, cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        report_source_bounds(self.source_range.clone(), bounds);
        self.element.prepaint(window, cx);
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.element.paint(window, cx);
    }
}
