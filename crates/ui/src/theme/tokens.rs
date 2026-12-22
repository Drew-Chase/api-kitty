use std::sync::LazyLock;

use gpui_kit::Hsla;
use serde::Deserialize;

const EMBEDDED: &str = include_str!("../../../../.design/tokens.json");

#[derive(Clone, Debug, Deserialize)]
pub struct Tokens {
    pub size: SizeTokens,
    pub font: FontTokens,
    pub color: Palettes,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SizeTokens {
    pub unit: f32,
    pub stroke: f32,
    pub icon: f32,
    pub control: f32,
    pub tab_bar: f32,
    pub title_bar: f32,
    pub status_bar: f32,
    pub rail: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FontTokens {
    pub pixel: String,
    pub mono: String,
    pub pixel_min: f32,
    pub code: f32,
    pub small: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Palettes {
    pub dark: Colors,
    pub light: Colors,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Colors {
    pub bg: Hsla,
    pub panel: Hsla,
    pub raised: Hsla,
    pub sunken: Hsla,
    pub hover: Hsla,
    pub selected: Hsla,
    pub border: Hsla,
    pub control: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub primary: Hsla,
    pub primary_shade: Hsla,
    pub on_primary: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub on_accent: Hsla,
    pub shadow: Hsla,
    pub get: Hsla,
    pub post: Hsla,
    pub put: Hsla,
    pub patch: Hsla,
    pub delete: Hsla,
    pub ok: Hsla,
    pub redirect: Hsla,
    pub client: Hsla,
    pub server: Hsla,
    pub syn_key: Hsla,
    pub syn_string: Hsla,
    pub syn_number: Hsla,
    pub syn_bool: Hsla,
    pub syn_comment: Hsla,
    pub cat_line: Hsla,
    pub cat_fur: Hsla,
    pub cat_stripe: Hsla,
    pub cat_muzzle: Hsla,
    pub cat_ear: Hsla,
    pub cat_eye: Hsla,
    pub cat_shine: Hsla,
    pub cat_nose: Hsla,
}

impl Tokens {
    pub fn embedded() -> &'static Self {
        static TOKENS: LazyLock<Tokens> =
            LazyLock::new(|| Tokens::parse(EMBEDDED).expect("the embedded tokens.json is valid"));
        &TOKENS
    }

    pub fn parse(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
}

#[cfg(test)]
#[path = "../../tests/theme/tokens.rs"]
mod tests;
