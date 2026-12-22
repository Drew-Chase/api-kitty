use gpui_kit::{
    AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, component::input::EditorState,
    div, px,
};
use kitten_ui::{
    code_editor::{LineMarks, editor_state},
    prelude::*,
    text_view::{TextDocument, TextView},
};

const YAML: &str = "openapi: 3.1.0
info:
  title: Whisker Cafe API # shown in the docs
  version: 2.0.0
paths:
  /orders:
    get:
      operationId: listOrders
      deprecated: false
      parameters:
        - name: limit
          in: query
          schema:
            type: integer
            maximum: 100
";
const JSON: &str = "{
  \"id\": 1042,
  \"cat\": \"Biscuit\",
  \"price\": 4.5,
  \"paid\": true,
  \"table\": null,
  \"items\": [\"latte\", \"tuna \\\"melt\\\"\"]
}
";
const BIG_BODY_ITEMS: usize = 20_000;

pub struct Editors {
    yaml: Entity<EditorState>,
    json: Entity<EditorState>,
    body: Entity<TextView>,
    _marks: LineMarks,
}

impl Editors {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let yaml = editor_state(CodeLanguage::Yaml, YAML, window, cx);
        let marks = LineMarks::new(&yaml, cx);
        marks.set(&[9], Some(6), cx);
        Self {
            yaml,
            json: editor_state(CodeLanguage::Json, JSON, window, cx),
            body: cx.new(|cx| TextView::new(TextDocument::new(big_body(), CodeLanguage::Json), cx)),
            _marks: marks,
        }
    }
}

fn big_body() -> String {
    let long_text = "purr ".repeat(200);
    let items = (0..BIG_BODY_ITEMS)
        .map(|id| {
            format!(
                "  {{ \"id\": {id}, \"cat\": \"Biscuit\", \"open\": true, \"total\": {}.5 }}",
                id % 90
            )
        })
        .collect::<Vec<_>>()
        .join(",\n");
    format!("[\n  \"{long_text}\",\n{items}\n]\n")
}

impl Render for Editors {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let titled = |title: &'static str, cx: &Context<Self>| {
            card(cx)
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .child(toolbar().line_below(cx).child(subheading(title)))
        };
        div()
            .flex()
            .size_full()
            .gap(px(16.))
            .p(px(16.))
            .child(
                titled("YAML, line 9 wrong, line 6 current", cx)
                    .child(div().flex_1().min_h_0().child(CodeEditor::new(&self.yaml))),
            )
            .child(
                column()
                    .flex_1()
                    .h_full()
                    .gap(px(16.))
                    .child(
                        titled("JSON, read only", cx).child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .child(CodeEditor::new(&self.json).read_only(true)),
                        ),
                    )
                    .child(titled("Large body", cx).child(div().flex_1().min_h_0().child(self.body.clone()))),
            )
    }
}
