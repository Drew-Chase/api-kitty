use gpui_kit::{Bounds, Hsla, IntoElement, Pixels, Rgba, Styled, canvas, fill, point, px, size};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Block {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    color: Option<Hsla>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Sprite {
    width: f32,
    height: f32,
    blocks: Vec<Block>,
}

impl Sprite {
    pub(crate) fn parse(svg: &str) -> Option<Self> {
        let (header, shapes) = svg.split_once('>')?;
        let mut view = attribute(header, "viewBox")?.split(' ').skip(2);
        let width = view.next()?.parse().ok()?;
        let height = view.next()?.parse().ok()?;
        let blocks = shapes
            .split("<rect ")
            .skip(1)
            .map(Block::parse)
            .collect::<Option<Vec<_>>>()?;
        Some(Self { width, height, blocks })
    }

    pub(crate) fn embedded(svg: &str) -> Self {
        Self::parse(svg).expect("the embedded drawing is made of rectangles")
    }

    pub(crate) fn element(&'static self, scale: f32, tint: Option<Hsla>) -> impl IntoElement {
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                for block in &self.blocks {
                    if let Some(color) = block.color.or(tint) {
                        window.paint_quad(fill(block.placed_in(bounds, scale), color));
                    }
                }
            },
        )
        .flex_none()
        .w(px(self.width * scale))
        .h(px(self.height * scale))
    }

    #[cfg(test)]
    pub(crate) fn dimensions(&self) -> (f32, f32) {
        (self.width, self.height)
    }

    #[cfg(test)]
    pub(crate) fn is_blank(&self) -> bool {
        self.blocks.is_empty()
    }
}

impl Block {
    fn parse(rect: &str) -> Option<Self> {
        let number = |name| attribute(rect, name)?.parse::<f32>().ok();
        let color = match attribute(rect, "fill")? {
            "currentColor" => None,
            hex => Some(Rgba::try_from(hex).ok()?.into()),
        };
        Some(Self {
            x: number("x")?,
            y: number("y")?,
            width: number("width")?,
            height: number("height")?,
            color,
        })
    }

    fn placed_in(&self, bounds: Bounds<Pixels>, scale: f32) -> Bounds<Pixels> {
        Bounds::new(
            bounds.origin + point(px(self.x * scale), px(self.y * scale)),
            size(px(self.width * scale), px(self.height * scale)),
        )
    }
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let opening = format!("{name}=\"");
    let start = tag
        .match_indices(&opening)
        .find(|(at, _)| *at == 0 || tag[..*at].ends_with(' '))
        .map(|(at, _)| at + opening.len())?;
    tag[start..].split_once('"').map(|(value, _)| value)
}

#[cfg(test)]
#[path = "../tests/sprite.rs"]
mod tests;
