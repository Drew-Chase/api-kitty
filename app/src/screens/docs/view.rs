use gpui_kit::{AnyElement, Context, IntoElement, ParentElement, SharedString, Styled, div, px};
use kitten_ui::prelude::*;

use super::DocsPanel;
use super::blocks::Block;

impl DocsPanel {
    pub(super) fn render_block(&mut self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(block) = self.blocks.get(index) else {
            return div().into_any_element();
        };
        let muted = cx.colors().muted;
        let row = div().w_full().px(px(12.)).pb(px(8.));
        match block {
            Block::Title {
                method,
                path,
                summary,
                deprecated,
            } => row
                .pt(px(12.))
                .child(
                    column()
                        .gap(px(6.))
                        .children(summary.clone().map(|summary| heading(summary).wrap()))
                        .child(
                            line()
                                .flex_wrap()
                                .child(MethodLabel::new(method.to_string()))
                                .child(div().min_w_0().child(code(path.clone()).wrap()))
                                .children(deprecated.then(|| Chip::new("Deprecated").icon(Icon::Warn))),
                        ),
                )
                .into_any_element(),
            Block::Section(title) => row
                .pt(px(10.))
                .line_above(cx)
                .child(subheading(*title))
                .into_any_element(),
            Block::Paragraph(text) => row.child(code(text.clone()).wrap().color(muted)).into_any_element(),
            Block::Parameter {
                name,
                location,
                kind,
                required,
                schemas,
            } => {
                let links = self.schema_links(index, schemas.clone(), cx);
                row.child(
                    line()
                        .flex_wrap()
                        .child(div().min_w_0().child(code(name.clone()).bold().wrap()))
                        .child(note(*location).color(muted))
                        .children(is_news(kind, schemas).then(|| note(kind.clone()).color(muted)))
                        .children(required.then(|| required_mark(cx)))
                        .children(links),
                )
                .into_any_element()
            }
            Block::Content { media, kind, schemas } => {
                let links = self.schema_links(index, schemas.clone(), cx);
                row.child(
                    line()
                        .flex_wrap()
                        .child(div().min_w_0().child(code(media.clone()).wrap()))
                        .children(is_news(kind, schemas).then(|| note(kind.clone()).color(muted)))
                        .children(links),
                )
                .into_any_element()
            }
            Block::Response { status } => row.child(StatusLabel::new(status.clone())).into_any_element(),
        }
    }

    fn schema_links(&self, block: usize, names: Vec<String>, cx: &mut Context<Self>) -> Vec<Chip> {
        names
            .into_iter()
            .enumerate()
            .map(|(position, name)| {
                let name = SharedString::from(name);
                let target = name.clone();
                Chip::new(name).icon(Icon::Braces).on_click(
                    ("schema", block * 16 + position),
                    cx.listener(move |panel, _, _, cx| panel.open_schema(target.clone(), cx)),
                )
            })
            .collect()
    }
}

fn is_news(kind: &str, links: &[String]) -> bool {
    !links.iter().any(|link| link == kind)
}
