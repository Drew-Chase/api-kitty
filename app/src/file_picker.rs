use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;

use kitten_spec::Format;
use rfd::AsyncFileDialog;

pub type Choice = Pin<Box<dyn Future<Output = Option<PathBuf>>>>;

pub trait FilePicker {
    fn choose_spec(&self) -> Choice;
    fn choose_file(&self) -> Choice;
    fn choose_collection(&self) -> Choice;
    fn choose_folder(&self) -> Choice;
    fn choose_save_path(&self, file_name: &str, format: Format) -> Choice;
}

pub struct SystemFilePicker;

impl FilePicker for SystemFilePicker {
    fn choose_spec(&self) -> Choice {
        let choosing = AsyncFileDialog::new()
            .set_title("Open a spec")
            .add_filter("OpenAPI specs", &["yaml", "yml", "json"])
            .add_filter("All files", &["*"])
            .pick_file();
        Box::pin(async move { choosing.await.map(|file| file.path().to_owned()) })
    }

    fn choose_file(&self) -> Choice {
        let choosing = AsyncFileDialog::new().set_title("Choose a file").pick_file();
        Box::pin(async move { choosing.await.map(|file| file.path().to_owned()) })
    }

    fn choose_collection(&self) -> Choice {
        let choosing = AsyncFileDialog::new()
            .set_title("Choose a collection")
            .add_filter("Collections", &["json", "yaml", "yml", "bru"])
            .add_filter("All files", &["*"])
            .pick_file();
        Box::pin(async move { choosing.await.map(|file| file.path().to_owned()) })
    }

    fn choose_folder(&self) -> Choice {
        let choosing = AsyncFileDialog::new()
            .set_title("Choose a collection's folder")
            .pick_folder();
        Box::pin(async move { choosing.await.map(|folder| folder.path().to_owned()) })
    }

    fn choose_save_path(&self, file_name: &str, format: Format) -> Choice {
        let (kind, extensions) = file_kind(format);
        let choosing = AsyncFileDialog::new()
            .set_title("Save the spec")
            .set_file_name(file_name)
            .add_filter(kind, extensions)
            .save_file();
        Box::pin(async move { choosing.await.map(|file| file.path().to_owned()) })
    }
}

fn file_kind(format: Format) -> (&'static str, &'static [&'static str]) {
    match format {
        Format::Yaml => ("YAML", &["yaml", "yml"]),
        Format::Json => ("JSON", &["json"]),
    }
}

pub(crate) fn suggested_file_name(title: &str, format: Format) -> String {
    let (_, extensions) = file_kind(format);
    let words = title.split(|character: char| !character.is_alphanumeric());
    let words: Vec<_> = words.filter(|word| !word.is_empty()).map(str::to_lowercase).collect();
    let stem = if words.is_empty() {
        "openapi".to_owned()
    } else {
        words.join("-")
    };
    format!("{stem}.{}", extensions[0])
}

#[cfg(test)]
#[path = "../tests/file_picker.rs"]
mod tests;
