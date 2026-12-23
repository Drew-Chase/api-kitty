pub mod commands;
pub mod file_picker;
mod launch;
mod logging;
pub mod request;
pub mod response;
pub mod screens;
pub mod services;
mod startup;
pub mod state;
mod window_frame;
mod window_placement;
mod worker;

use std::ffi::OsString;
use std::process::ExitCode;

use launch::Launch;

pub const APP_ID: &str = if cfg!(debug_assertions) {
    "api-kitten-dev"
} else {
    "io.github.drew_chase.ApiKitten"
};

pub fn run(arguments: impl Iterator<Item = OsString>) -> ExitCode {
    match Launch::from_arguments(arguments) {
        Launch::ShowVersion => {
            println!("api-kitten {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Launch::ShowUsage => {
            println!("{}", launch::USAGE);
            ExitCode::SUCCESS
        }
        Launch::Refuse(reason) => {
            eprintln!("{reason}\n\n{}", launch::USAGE);
            ExitCode::from(2)
        }
        Launch::Open(spec) => {
            logging::start();
            startup::open_app(spec)
        }
    }
}

#[cfg(test)]
#[path = "../tests/support/mod.rs"]
mod support;
