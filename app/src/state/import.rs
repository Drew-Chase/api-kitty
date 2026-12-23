use std::collections::HashSet;
use std::path::{Path, PathBuf};

use gpui_kit::{AppContext, AsyncApp, Context, Entity, Task, WeakEntity};
use kitten_http::Secret;
use kitten_import::{Imported, Listed, Listing, Loaded, Origin, PostmanClient, PostmanRegion, Report};
use kitten_spec::Format;

use super::{Snapshot, Workspace};
use crate::file_picker::Choice;
use crate::services::Services;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportSource {
    Bruno,
    Postman,
    Insomnia,
}

impl ImportSource {
    pub const ALL: [Self; 3] = [Self::Bruno, Self::Postman, Self::Insomnia];

    pub fn name(self) -> &'static str {
        match self {
            Self::Bruno => "Bruno",
            Self::Postman => "Postman",
            Self::Insomnia => "Insomnia",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Search {
    NotStarted,
    Unavailable,
    Running,
    Failed(String),
    Found(Listing),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportStep {
    Choosing,
    Importing { done: usize, total: usize },
    Finished,
}

#[derive(Debug)]
pub struct ImportResult {
    pub name: String,
    pub outcome: Result<Report, String>,
}

struct Ready {
    name: String,
    outcome: Result<(Box<Snapshot>, Report), String>,
}

pub struct Import {
    workspace: Entity<Workspace>,
    services: Services,
    source: ImportSource,
    search: Search,
    chosen: HashSet<Origin>,
    postman: Option<PostmanClient>,
    step: ImportStep,
    results: Vec<ImportResult>,
    searching: Option<Task<()>>,
    importing: Option<Task<()>>,
}

impl Import {
    pub(super) fn new(workspace: Entity<Workspace>, services: Services, cx: &mut Context<Self>) -> Self {
        let mut import = Self {
            workspace,
            services,
            source: ImportSource::Bruno,
            search: Search::NotStarted,
            chosen: HashSet::new(),
            postman: None,
            step: ImportStep::Choosing,
            results: Vec::new(),
            searching: None,
            importing: None,
        };
        import.look(cx);
        import
    }

    pub fn source(&self) -> ImportSource {
        self.source
    }

    pub fn search(&self) -> &Search {
        &self.search
    }

    pub fn step(&self) -> ImportStep {
        self.step
    }

    pub fn results(&self) -> &[ImportResult] {
        &self.results
    }

    pub fn collections(&self) -> &[Listed] {
        match &self.search {
            Search::Found(listing) => &listing.collections,
            _ => &[],
        }
    }

    pub fn is_chosen(&self, origin: &Origin) -> bool {
        self.chosen.contains(origin)
    }

    pub fn chosen_count(&self) -> usize {
        self.chosen.len()
    }

    pub fn choose(&mut self, origins: impl IntoIterator<Item = Origin>, chosen: bool, cx: &mut Context<Self>) {
        for origin in origins {
            if chosen {
                self.chosen.insert(origin);
            } else {
                self.chosen.remove(&origin);
            }
        }
        cx.notify();
    }

    pub fn show(&mut self, source: ImportSource, cx: &mut Context<Self>) {
        if self.source != source {
            self.source = source;
            self.forget_search(cx);
            self.look(cx);
        }
    }

    pub fn forget_search(&mut self, cx: &mut Context<Self>) {
        self.searching = None;
        self.postman = None;
        self.chosen.clear();
        self.search = Search::NotStarted;
        cx.notify();
    }

    pub fn look(&mut self, cx: &mut Context<Self>) {
        let find = match self.source {
            ImportSource::Bruno => |config: &Path| Ok(kitten_import::find_bruno(config)),
            ImportSource::Insomnia => kitten_import::find_insomnia,
            ImportSource::Postman => return,
        };
        let Some(config) = self.services.other_apps.clone() else {
            self.search = Search::Unavailable;
            cx.notify();
            return;
        };
        self.follow_search(cx.background_spawn(async move { find(&config) }), cx);
    }

    pub fn look_in_postman(&mut self, key: &str, region: PostmanRegion, cx: &mut Context<Self>) {
        let client = PostmanClient::new(self.services.http.clone(), region, Secret::new(key.trim()));
        let client = match &self.services.postman_address {
            Some(address) => client.at(address.clone()),
            None => client,
        };
        self.postman = Some(client.clone());
        self.follow_search(cx.background_spawn(async move { client.list().await }), cx);
    }

    fn follow_search(&mut self, finding: Task<Result<Listing, kitten_import::ImportError>>, cx: &mut Context<Self>) {
        self.chosen.clear();
        self.search = Search::Running;
        self.searching = Some(cx.spawn(async move |import, cx| {
            let found = finding.await;
            let _ = import.update(cx, |import, cx| {
                import.search = match found {
                    Ok(listing) => Search::Found(listing),
                    Err(error) => Search::Failed(error.to_string()),
                };
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub fn import_chosen(&mut self, format: Format, cx: &mut Context<Self>) {
        let chosen = self.collections().iter();
        let chosen = chosen.filter(|listed| self.chosen.contains(&listed.origin));
        let chosen = chosen
            .map(|listed| (listed.name.clone(), listed.origin.clone()))
            .collect();
        self.import(chosen, format, cx);
    }

    pub fn choose_file(&mut self, format: Format, cx: &mut Context<Self>) {
        let choosing = self.workspace.read(cx).choose_collection();
        self.import_choice(choosing, Origin::File, format, cx);
    }

    pub fn choose_folder(&mut self, format: Format, cx: &mut Context<Self>) {
        let choosing = self.workspace.read(cx).choose_folder();
        self.import_choice(choosing, Origin::BrunoFolder, format, cx);
    }

    fn import_choice(
        &mut self,
        choosing: Choice,
        origin: fn(PathBuf) -> Origin,
        format: Format,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |import, cx| {
            let Some(path) = choosing.await else { return };
            let name = path.file_name().unwrap_or(path.as_os_str());
            let name = name.to_string_lossy().into_owned();
            let _ = import.update(cx, |import, cx| import.import(vec![(name, origin(path))], format, cx));
        })
        .detach();
    }

    fn import(&mut self, chosen: Vec<(String, Origin)>, format: Format, cx: &mut Context<Self>) {
        if chosen.is_empty() || self.step != ImportStep::Choosing {
            return;
        }
        let total = chosen.len();
        let postman = self.postman.clone();
        self.results.clear();
        self.step = ImportStep::Importing { done: 0, total };
        self.importing = Some(cx.spawn(async move |import, cx| {
            for (index, (name, origin)) in chosen.into_iter().enumerate() {
                let reading = read(name, origin, postman.clone(), format);
                let ready = cx.background_spawn(reading).await;
                if open(&import, ready, cx).is_err() {
                    return;
                }
                let _ = import.update(cx, |import, cx| {
                    import.step = ImportStep::Importing { done: index + 1, total };
                    cx.notify();
                });
            }
            let _ = import.update(cx, |import, cx| import.finish(cx));
        }));
        cx.notify();
    }

    fn finish(&mut self, cx: &mut Context<Self>) {
        self.step = ImportStep::Finished;
        self.chosen.clear();
        cx.notify();
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.importing = None;
        self.step = if self.results.is_empty() {
            ImportStep::Choosing
        } else {
            ImportStep::Finished
        };
        cx.notify();
    }

    pub fn start_again(&mut self, cx: &mut Context<Self>) {
        self.importing = None;
        self.results.clear();
        self.step = ImportStep::Choosing;
        cx.notify();
    }
}

fn open(import: &WeakEntity<Import>, ready: Vec<Ready>, cx: &mut AsyncApp) -> gpui_kit::Result<()> {
    let workspace = import.read_with(cx, |import, _| import.workspace.clone())?;
    for Ready { name, outcome } in ready {
        let outcome = outcome.map(|(snapshot, report)| {
            workspace.update(cx, |workspace, cx| workspace.add_imported(*snapshot, cx));
            report
        });
        import.update(cx, |import, _| import.results.push(ImportResult { name, outcome }))?;
    }
    Ok(())
}

async fn read(name: String, origin: Origin, postman: Option<PostmanClient>, format: Format) -> Vec<Ready> {
    let loaded = match (&origin, postman) {
        (Origin::Postman(uid), Some(client)) => client.fetch(uid).await.map(|loaded| vec![loaded]),
        _ => kitten_import::load(&origin),
    };
    match loaded {
        Ok(loaded) => loaded.iter().map(|loaded| convert(loaded, format)).collect(),
        Err(error) => vec![Ready {
            name,
            outcome: Err(error.to_string()),
        }],
    }
}

fn convert(loaded: &Loaded, format: Format) -> Ready {
    match loaded.convert(format) {
        Ok(Imported { name, document, report }) => Ready {
            name,
            outcome: Ok((Box::new(Snapshot::new(document, 0)), report)),
        },
        Err(error) => Ready {
            name: loaded.name().to_owned(),
            outcome: Err(error.to_string()),
        },
    }
}

#[cfg(test)]
#[path = "../../tests/state/import.rs"]
mod tests;
