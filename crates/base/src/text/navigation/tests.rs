use std::{cell::RefCell, rc::Rc, sync::Arc};

use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, Window, div, px,
};

use crate::text::{
    CodeBlockPresentation, MarkdownConstruct, MarkdownExtensions, MarkdownSourceLayout, TextView,
    TextViewState,
    format::markdown,
    navigation::{MarkdownSourceData, collect_geometry, report_source_bounds},
    node::NodeContext,
};

fn parse(source: &str, offset: usize) -> MarkdownSourceData {
    let mut context = NodeContext {
        offset,
        markdown_extensions: Arc::new(MarkdownExtensions::default().source_tracking(true)),
        ..Default::default()
    };
    markdown::parse(source, &mut context).expect("valid Markdown");
    context.source_syntax.expect("tracking enabled")
}

#[test]
fn source_metadata_uses_parsed_syntax_and_preserves_unicode_and_crlf_offsets() {
    let source = "# 中文 **bold** &amp; `code`\r\n\r\nSetext\r\n------\r\n\r\n```md\r\n# not a heading\r\n```\r\n\r\n- [ ] task\r\n";
    let data = parse(source, 0);
    assert_eq!(data.headings.len(), 2);
    assert_eq!(data.headings[0].label(), "中文 bold & code");
    assert_eq!(data.headings[1].level(), 2);
    let bold = data
        .nodes
        .iter()
        .find(|node| node.construct() == MarkdownConstruct::Bold)
        .unwrap();
    assert_eq!(&source[bold.source_range()], "**bold**");
    assert_eq!(&source[bold.content_range()], "bold");
    assert_eq!(
        bold.marker_ranges()
            .iter()
            .map(|range| &source[range.clone()])
            .collect::<Vec<_>>(),
        ["**", "**"]
    );
    let task = data
        .nodes
        .iter()
        .find(|node| node.construct() == MarkdownConstruct::TaskItem)
        .unwrap();
    assert!(source[task.marker_ranges()[0].clone()].contains("[ ]"));
    for node in &data.nodes {
        assert!(source.get(node.source_range()).is_some());
        assert!(source.get(node.content_range()).is_some());
    }
}

#[test]
fn incremental_metadata_replaces_the_reparsed_tail_and_remaps_parents() {
    let prefix = "# First\n\n";
    let initial = parse(&format!("{prefix}- **old**"), 0);
    let tail = parse("- *new*\n\n## Second", prefix.len());
    let appended = MarkdownSourceData::append(Some(&initial), tail, prefix.len());
    assert_eq!(appended.headings.len(), 2);
    assert!(
        !appended
            .nodes
            .iter()
            .any(|node| node.construct() == MarkdownConstruct::Bold)
    );
    let italic = appended
        .nodes
        .iter()
        .position(|node| node.construct() == MarkdownConstruct::Italic)
        .unwrap();
    assert_eq!(
        appended.nodes[appended.nodes[italic].parent().unwrap()].construct(),
        MarkdownConstruct::Paragraph
    );
    assert_ne!(appended.token, initial.token);
}

#[test]
fn ordinary_markdown_parsing_does_not_collect_navigation_metadata() {
    let mut context = NodeContext::default();
    markdown::parse("# Heading", &mut context).unwrap();
    assert!(context.source_syntax.is_none());
}

#[test]
fn nested_render_geometry_is_isolated_and_untracked_renders_do_not_leak() {
    report_source_bounds(0..1, Default::default());
    let outer = collect_geometry(|| {
        report_source_bounds(1..2, Default::default());
        let inner = collect_geometry(|| {
            report_source_bounds(10..20, Default::default());
        });
        assert_eq!(inner.len(), 1);
        assert_eq!(inner[0].source_range(), 10..20);
        report_source_bounds(2..3, Default::default());
    });
    assert_eq!(
        outer
            .iter()
            .map(|block| block.source_range())
            .collect::<Vec<_>>(),
        [1..2, 2..3]
    );
    report_source_bounds(30..40, Default::default());
    assert!(collect_geometry(|| {}).is_empty());
}

struct GeometryFixture {
    state: Entity<TextViewState>,
    layouts: Rc<RefCell<Vec<MarkdownSourceLayout>>>,
    width: f32,
}

impl Render for GeometryFixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let layouts = self.layouts.clone();
        div().w(px(self.width)).child(
            TextView::new(&self.state)
                .markdown_extensions(MarkdownExtensions::default().source_tracking(true))
                .on_source_layout(41, move |layout, _, _| layouts.borrow_mut().push(layout))
                .code_block_presentation(|_, _, _| {
                    Some(CodeBlockPresentation::new().with_header(div().h(px(37.)).child("Run")))
                }),
        )
    }
}

#[gpui::test]
fn source_geometry_tracks_code_lines_and_table_rows_after_reflow(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let source = "# Heading\n\n```sh\necho 'long line 中文 that wraps over several displayed rows'\npwd\n```\n\n| a | b |\n|---|---|\n| c | d |";
    let layouts = Rc::new(RefCell::new(Vec::new()));
    let (fixture, cx) = cx.add_window_view(|_, cx| GeometryFixture {
        state: cx.new(|cx| {
            let mut state = TextViewState::markdown(source, cx);
            state.set_source_tracking(true, cx);
            state
        }),
        layouts: layouts.clone(),
        width: 180.,
    });
    let mut line_heights = Vec::new();
    for width in [180., 700.] {
        fixture.update(cx, |fixture, cx| {
            fixture.width = width;
            cx.notify();
        });
        cx.run_until_parked();
        layouts.borrow_mut().clear();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let layout = layouts.borrow().last().cloned().expect("visible geometry");
        assert_eq!(layout.document().source(), source);
        assert_eq!(layout.view_id(), 41);
        let first = layout
            .blocks()
            .iter()
            .find(|block| source[block.source_range()].starts_with("echo"))
            .unwrap();
        let last = layout
            .blocks()
            .iter()
            .find(|block| source[block.source_range()].starts_with("pwd"))
            .unwrap();
        let code = layout
            .blocks()
            .iter()
            .find(|block| source[block.source_range()].starts_with("```sh"))
            .unwrap();
        assert!(first.bounds().top() >= code.bounds().top() + px(37.));
        assert!(first.bounds().bottom() <= last.bounds().top() + px(1.));
        assert!(
            layout
                .blocks()
                .iter()
                .any(|block| source[block.source_range()].contains("c | d")
                    && !source[block.source_range()].contains("---"))
        );
        line_heights.push(first.bounds().size.height);
    }
    assert!(line_heights[0] > line_heights[1]);
}
