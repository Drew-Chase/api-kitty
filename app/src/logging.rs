use tracing::level_filters::LevelFilter;
use tracing_subscriber::filter::Targets;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

const LEVEL_VARIABLE: &str = "API_KITTEN_LOG";
const OWN_TARGETS: [&str; 6] = [
    "api_kitten",
    "kitten_spec",
    "kitten_contract",
    "kitten_http",
    "kitten_storage",
    "kitten_ui",
];

pub fn start() {
    let requested = std::env::var(LEVEL_VARIABLE).ok();
    let output = tracing_subscriber::fmt::layer().with_writer(std::io::stderr);
    let started = tracing_subscriber::registry()
        .with(output)
        .with(targets(requested.as_deref()))
        .try_init();
    if let Err(error) = started {
        eprintln!("Logging could not start: {error}");
    }
}

fn targets(requested: Option<&str>) -> Targets {
    let own_level = requested
        .and_then(|level| level.parse::<LevelFilter>().ok())
        .unwrap_or(LevelFilter::INFO);
    Targets::new()
        .with_default(LevelFilter::WARN)
        .with_targets(OWN_TARGETS.map(|target| (target, own_level)))
}

#[cfg(test)]
#[path = "../tests/logging.rs"]
mod tests;
