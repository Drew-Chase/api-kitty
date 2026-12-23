use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;

use kitten_spec::Format;
use rfd::AsyncFileDialog;

pub type Choice = Pin<Box<dyn Future<Output = Option<PathBuf>>>>;

const LONGEST_STEM: usize = 80;

pub trait FilePicker {
    fn choose_spec(&self) -> Choice;
    fn choose_file(&self) -> Choice;
    fn choose_collection(&self) -> Choice;
    fn choose_folder(&self) -> Choice;
    fn choose_destination(&self) -> Choice;
    fn choose_save_path(&self, folder: Option<&Path>, file_name: &str, format: Format) -> Choice;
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

    fn choose_destination(&self) -> Choice {
        let choosing = AsyncFileDialog::new()
            .set_title("Choose where to save the specs")
            .pick_folder();
        Box::pin(async move { choosing.await.map(|folder| folder.path().to_owned()) })
    }

    fn choose_save_path(&self, folder: Option<&Path>, file_name: &str, format: Format) -> Choice {
        let (kind, extensions) = file_kind(format);
        let mut dialog = AsyncFileDialog::new();
        if let Some(folder) = folder.filter(|folder| folder.is_dir()) {
            dialog = dialog.set_directory(folder);
        }
        let choosing = dialog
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
    let stem: String = words.join("-").chars().take(LONGEST_STEM).collect();
    let stem = match stem.trim_end_matches('-') {
        "" => "openapi".to_owned(),
        reserved if is_reserved_on_windows(reserved) => format!("{reserved}-api"),
        stem => stem.to_owned(),
    };
    format!("{stem}.{}", extensions[0])
}

fn is_reserved_on_windows(stem: &str) -> bool {
    let numbered = |prefix| {
        let number = stem.strip_prefix(prefix);
        number.is_some_and(|number| number.chars().count() == 1 && number.chars().all(char::is_numeric))
    };
    matches!(stem, "con" | "prn" | "aux" | "nul") || numbered("com") || numbered("lpt")
}

pub(crate) fn fits_format(path: &Path, format: Format) -> bool {
    let other = match format {
        Format::Yaml => Format::Json,
        Format::Json => Format::Yaml,
    };
    let extension = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    !file_kind(other).1.contains(&extension.as_str())
}

#[cfg(test)]
#[path = "../tests/file_picker.rs"]
mod tests;
