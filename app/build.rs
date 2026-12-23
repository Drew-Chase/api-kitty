use std::env;
use std::error::Error;
use std::path::PathBuf;

const ICON: &str = "../.design/assets/logo/app-icon.svg";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed={ICON}");
    println!("cargo:rerun-if-changed=build.rs");
    match env::var("CARGO_CFG_TARGET_OS")?.as_str() {
        "linux" => println!("cargo:rustc-link-arg-bins=-Wl,-rpath,$ORIGIN/../lib"),
        "windows" => {
            let icon = PathBuf::from(env::var("OUT_DIR")?).join("api-kitten.ico");
            packager::icons::write_ico(ICON.as_ref(), &icon)?;
            winresource::WindowsResource::new()
                .set_icon(icon.to_str().ok_or("the build folder path is not UTF-8")?)
                .set("ProductName", "API Kitten")
                .set("FileDescription", "API Kitten")
                .set("CompanyName", "Drew Chase")
                .set("LegalCopyright", "Copyright (c) 2026 Drew Chase. All rights reserved.")
                .compile()?;
        }
        _ => {}
    }
    Ok(())
}
