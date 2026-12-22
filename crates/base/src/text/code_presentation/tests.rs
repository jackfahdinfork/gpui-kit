use crate::text::{CodeBlockDecoration, CodeBlockPresentation, TextView, TextViewState};
use gpui::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, Styled as _, TestAppContext, Window, div, px,
};

struct Fixture {
    state: Entity<TextViewState>,
    width: f32,
}

impl Render for Fixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(self.width)).child(
            TextView::new(&self.state)
                .selectable(true)
                .code_block_presentation(|block, _, _| {
                    let code = block.code();
                    let last = code.rfind("pwd").unwrap();
                    Some(
                        CodeBlockPresentation::new()
                            .with_header(
                                div()
                                    .debug_selector(|| "code-header".into())
                                    .child("Run all"),
                            )
                            .with_gutter_width(px(28.))
                            .with_decorations(vec![
                                CodeBlockDecoration::new(
                                    0..last - 1,
                                    div().size_full().debug_selector(|| "first-command".into()),
                                ),
                                CodeBlockDecoration::new(
                                    last..last + 3,
                                    div().size_full().debug_selector(|| "last-command".into()),
                                ),
                                CodeBlockDecoration::new(
                                    usize::MAX..usize::MAX,
                                    div().debug_selector(|| "invalid-command".into()),
                                ),
                            ]),
                    )
                }),
        )
    }
}

#[gpui::test]
fn decorations_follow_wrapping_without_replacing_copy_source(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let source = "```bash\necho 'a long command with 中文 that must wrap at narrow widths' \\\n  continued\npwd\n```";
    let (fixture, cx) = cx.add_window_view(|_, cx| Fixture {
        state: cx.new(|cx| TextViewState::markdown(source, cx)),
        width: 180.,
    });
    let mut heights = Vec::new();
    for width in [180., 700.] {
        fixture.update(cx, |fixture, cx| {
            fixture.width = width;
            cx.notify();
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        let header = cx.debug_bounds("code-header").unwrap();
        let first = cx.debug_bounds("first-command").unwrap();
        let last = cx.debug_bounds("last-command").unwrap();
        assert!(first.top() >= header.bottom());
        assert!(first.bottom() <= last.top());
        assert_eq!(first.left(), last.left());
        assert_eq!(first.size.width, last.size.width);
        assert!(cx.debug_bounds("invalid-command").is_none());
        heights.push(first.size.height);
        fixture.update(cx, |fixture, cx| {
            fixture.state.update(cx, |state, cx| state.select_all(cx))
        });
        let selected = fixture.read_with(cx, |fixture, cx| fixture.state.read(cx).selected_text());
        assert!(selected.contains("continued\npwd"));
        assert!(!selected.contains("Run all"));
    }
    assert!(
        heights[0] > heights[1],
        "narrow wrapping must increase the decoration height"
    );
}
