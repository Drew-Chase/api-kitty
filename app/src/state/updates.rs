use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::Duration;

use gpui_kit::{Context, Entity, EventEmitter, Subscription, Task};
use kitten_update::{Finish, Installation, Release, ReleaseSource, Releases, UpdateError, Version};

use super::{AppSettings, Workspace};

const OWNER: &str = "drew-chase";
const REPOSITORY: &str = "api-kitty";
const NOWHERE: &str = "http://127.0.0.1:1";
const SOURCE_OVERRIDE: &str = "API_KITTEN_RELEASES";
const TIME_BETWEEN_CHECKS: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdatesEvent {
    ReadyToRestart,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UpdateStep {
    UpToDate,
    Available,
    Installing(f32),
    ReadyToRestart,
}

pub struct Updates {
    workspace: Entity<Workspace>,
    source: ReleaseSource,
    current: Version,
    installation: Installation,
    releases: Arc<Releases>,
    list_error: Option<String>,
    checking: Option<Task<()>>,
    progress: Option<f32>,
    finish: Option<Finish>,
    is_restarting: bool,
    _on_quit: Subscription,
}

enum Installing {
    Progress(f32),
    Done(Result<Finish, UpdateError>),
}

impl EventEmitter<UpdatesEvent> for Updates {}

impl Updates {
    pub(super) fn new(workspace: Entity<Workspace>, cx: &mut Context<Self>) -> Self {
        let on_quit = cx.on_app_quit(|updates, _| {
            updates.finish_if_restarting();
            async {}
        });
        Self {
            workspace,
            source: release_source(),
            current: Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Version::new(0, 0, 0)),
            installation: Installation::Unmanaged,
            releases: Arc::default(),
            list_error: None,
            checking: None,
            progress: None,
            finish: None,
            is_restarting: false,
            _on_quit: on_quit,
        }
    }

    pub fn current(&self) -> &Version {
        &self.current
    }

    pub fn releases(&self) -> &Arc<Releases> {
        &self.releases
    }

    pub fn list_error(&self) -> Option<&str> {
        self.list_error.as_deref()
    }

    pub fn is_checking(&self) -> bool {
        self.checking.is_some()
    }

    pub fn available(&self) -> Option<&Release> {
        self.releases.update_for(&self.current)
    }

    pub fn can_install(&self) -> bool {
        self.installation.can_update()
    }

    pub fn page(&self) -> String {
        self.source.page()
    }

    pub fn step(&self) -> UpdateStep {
        if let Some(share) = self.progress {
            UpdateStep::Installing(share)
        } else if self.finish.is_some() {
            UpdateStep::ReadyToRestart
        } else if self.available().is_some() {
            UpdateStep::Available
        } else {
            UpdateStep::UpToDate
        }
    }

    pub fn check_regularly(&self, settings: Entity<AppSettings>, cx: &mut Context<Self>) {
        cx.spawn(async move |updates, cx| {
            loop {
                let checked = updates.update(cx, |updates, cx| {
                    if settings.read(cx).current().check_for_updates {
                        updates.check(cx);
                    }
                });
                if checked.is_err() {
                    return;
                }
                cx.background_executor().timer(TIME_BETWEEN_CHECKS).await;
            }
        })
        .detach();
    }

    pub fn check(&mut self, cx: &mut Context<Self>) {
        if self.checking.is_some() {
            return;
        }
        let source = self.source.clone();
        let (sender, answer) = async_channel::bounded(1);
        thread::spawn(move || {
            let _ = sender.send_blocking((source.fetch(), Installation::detect()));
        });
        self.checking = Some(cx.spawn(async move |updates, cx| {
            let answer = answer.recv().await;
            let _ = updates.update(cx, |updates, cx| {
                updates.checking = None;
                if let Ok((releases, installation)) = answer {
                    updates.installation = installation;
                    updates.keep(releases);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    #[cfg(test)]
    pub(crate) fn pretend(&mut self, current: Version, releases: Releases, cx: &mut Context<Self>) {
        self.current = current;
        self.keep(Ok(releases));
        cx.notify();
    }

    fn keep(&mut self, releases: Result<Releases, UpdateError>) {
        match releases {
            Ok(releases) => {
                self.releases = Arc::new(releases);
                self.list_error = None;
            }
            Err(error) => {
                tracing::info!("releases were not listed: {error:?}");
                self.list_error = Some(error.to_string());
            }
        }
    }

    pub fn install(&mut self, cx: &mut Context<Self>) {
        match self.step() {
            UpdateStep::UpToDate | UpdateStep::Installing(_) => {}
            UpdateStep::ReadyToRestart => cx.emit(UpdatesEvent::ReadyToRestart),
            UpdateStep::Available => match self.available().cloned() {
                Some(release) if self.can_install() => self.install_release(release, cx),
                Some(release) => cx.open_url(&release.page.unwrap_or_else(|| self.page())),
                None => {}
            },
        }
    }

    fn install_release(&mut self, release: Release, cx: &mut Context<Self>) {
        self.progress = Some(0.);
        cx.notify();
        let (source, installation) = (self.source.clone(), self.installation.clone());
        let (sender, news) = async_channel::unbounded();
        thread::spawn(move || {
            let progress = sender.clone();
            let last_percent = AtomicU32::new(0);
            let result = kitten_update::install(&source, &release, &installation, move |share| {
                let percent = (share * 100.) as u32;
                if last_percent.swap(percent, Ordering::Relaxed) != percent {
                    let _ = progress.send_blocking(Installing::Progress(share));
                }
            });
            let _ = sender.send_blocking(Installing::Done(result));
        });
        cx.spawn(async move |updates, cx| {
            while let Ok(news) = news.recv().await {
                if updates.update(cx, |updates, cx| updates.hear(news, cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    fn hear(&mut self, news: Installing, cx: &mut Context<Self>) {
        match news {
            Installing::Progress(share) => self.progress = Some(share),
            Installing::Done(Ok(finish)) => {
                self.progress = None;
                self.finish = Some(finish);
                cx.emit(UpdatesEvent::ReadyToRestart);
            }
            Installing::Done(Err(error)) => {
                tracing::warn!("the update was not installed: {error:?}");
                self.progress = None;
                let message = error.to_string();
                self.workspace
                    .update(cx, |workspace, cx| workspace.notify_error(message, cx));
            }
        }
        cx.notify();
    }

    pub fn restart(&mut self, cx: &mut Context<Self>) {
        if self.finish.is_some() {
            self.is_restarting = true;
            self.workspace.update(cx, Workspace::request_quit);
        }
    }

    pub fn cancel_restart(&mut self) {
        self.is_restarting = false;
    }

    fn finish_if_restarting(&mut self) {
        let Some(finish) = self.finish.take_if(|_| self.is_restarting) else {
            return;
        };
        if let Err(error) = finish.start() {
            tracing::error!("{error}");
        }
    }
}

fn release_source() -> ReleaseSource {
    let github = ReleaseSource::github(OWNER, REPOSITORY);
    if cfg!(test) {
        return github.at(NOWHERE);
    }
    if !cfg!(any(debug_assertions, feature = "driver")) {
        return github;
    }
    match std::env::var(SOURCE_OVERRIDE) {
        Ok(address) => github.at(address),
        Err(_) => github,
    }
}

#[cfg(test)]
#[path = "../../tests/state/updates.rs"]
mod tests;
