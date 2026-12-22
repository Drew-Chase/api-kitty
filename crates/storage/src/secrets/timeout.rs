use std::sync::mpsc;
use std::thread;
use std::time::Duration;

pub(crate) fn run_within<T: Send + 'static>(limit: Duration, task: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (sender, receiver) = mpsc::channel();
    thread::Builder::new()
        .name("keychain-probe".to_owned())
        .spawn(move || sender.send(task()))
        .ok()?;
    receiver.recv_timeout(limit).ok()
}

#[cfg(test)]
#[path = "../../tests/secrets/timeout.rs"]
mod tests;
