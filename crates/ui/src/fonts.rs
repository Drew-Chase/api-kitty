use std::borrow::Cow;

use gpui_kit::App;

pub(crate) const MONO: &str = "JetBrains Mono";
pub(crate) const PIXEL: &str = "Pixelify Sans";
pub(crate) const SYSTEM: &str = ".SystemUIFont";

pub(crate) const DRAWS_ONLY_DEFAULT_WEIGHT: bool = cfg!(any(target_os = "linux", target_os = "freebsd"));

const FILES: [&[u8]; 2] = [
    include_bytes!("../../../.design/assets/fonts/PixelifySans.ttf"),
    include_bytes!("../../../.design/assets/fonts/JetBrainsMono.ttf"),
];

pub(crate) fn load(cx: &App) {
    cx.text_system()
        .add_fonts(FILES.map(Cow::Borrowed).to_vec())
        .expect("the embedded fonts are valid");
}
