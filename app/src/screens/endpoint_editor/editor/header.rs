use gpui_kit::{Context, IntoElement, ParentElement, Styled, Window, div, px};
use kitten_spec::Method;
use kitten_ui::{method::method_color, prelude::*};

use super::{EndpointEditorPanel, Section};
use crate::screens::endpoint_editor::field::FieldId;
use crate::screens::endpoint_editor::model::FormModel;

impl EndpointEditorPanel {
    pub(super) fn header(
        &self,
        model: &FormModel,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = cx.colors();
        let methods = Method::ALL.map(|method| {
            let name = method.to_string();
            let color = method_color(&name, colors);
            SelectOption::new(name).color(color)
        });
        let current = Method::ALL.iter().position(|method| *method == model.key.method);
        let method = Select::new("method", "Method", current)
            .options(methods)
            .disabled(self.is_locked())
            .on_select(cx.listener(|panel, index: &usize, _, cx| panel.change_method(Method::ALL[*index], cx)));
        let path = self.fields.get(&FieldId::Path);
        let problem = path.and_then(|field| field.problem.clone());
        let path = path.map(|field| field.element("Path", self.is_locked(), window, cx));
        let try_it = Button::new("try-it", "Try it")
            .primary()
            .icon(Icon::Send)
            .on_click(cx.listener(|panel, _, _, cx| panel.try_it(cx)));
        div()
            .flex_none()
            .px(px(10.))
            .py(px(8.))
            .line_below(cx)
            .child(
                line()
                    .child(method)
                    .child(div().flex_1().min_w_0().children(path))
                    .child(try_it),
            )
            .children(problem.map(|problem| {
                let text = note(problem).wrap().color(cx.colors().server);
                div().pt(px(6.)).child(text)
            }))
    }

    fn change_method(&mut self, method: Method, cx: &mut Context<Self>) {
        self.commit_all(cx);
        let Some(key) = self.key.clone().filter(|key| key.method != method) else {
            return;
        };
        let moved = self.move_endpoint(key.clone(), key.path, method, cx);
        self.show_outcome(Section::General, moved, cx);
    }
}
