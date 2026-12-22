use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{AppContext, Context, EventEmitter, Task};
use kitten_http::Secret;
use kitten_storage::{SecretKey, SpecKey, Storage, StorageError};

use crate::request::{CredentialField, CredentialSlot};
use crate::services::Services;

const SAVE_DELAY: Duration = Duration::from_millis(500);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VaultEvent {
    Changed,
    Failed(String),
}

pub struct Vault {
    services: Services,
    spec: Option<PathBuf>,
    values: HashMap<CredentialSlot, Secret>,
    unsaved: HashSet<CredentialSlot>,
    forgotten: u64,
    save_timer: Option<Task<()>>,
}

impl EventEmitter<VaultEvent> for Vault {}

impl Vault {
    pub(super) fn new(services: Services, spec: Option<PathBuf>) -> Self {
        Self {
            services,
            spec,
            values: HashMap::new(),
            unsaved: HashSet::new(),
            forgotten: 0,
            save_timer: None,
        }
    }

    pub fn keeps_secrets(&self) -> bool {
        self.services.keeps_secrets && self.spec.is_some()
    }

    pub fn get(&self, slot: &CredentialSlot) -> Option<&Secret> {
        self.values.get(slot).filter(|secret| !secret.is_empty())
    }

    pub fn load(&mut self, slots: Vec<CredentialSlot>, cx: &mut Context<Self>) {
        let loading = self.fetch(slots, cx);
        cx.spawn(async move |vault, cx| {
            if let Err(message) = loading.await {
                let _ = vault.update(cx, |_, cx| cx.emit(VaultEvent::Failed(message)));
            }
        })
        .detach();
    }

    pub fn set(&mut self, slot: CredentialSlot, secret: impl Into<Secret>, cx: &mut Context<Self>) {
        self.unsaved.insert(slot.clone());
        self.values.insert(slot, secret.into());
        self.save_soon(cx);
        cx.emit(VaultEvent::Changed);
        cx.notify();
    }

    pub fn clear(&mut self, slots: Vec<CredentialSlot>, cx: &mut Context<Self>) {
        for slot in slots {
            self.values.insert(slot.clone(), Secret::default());
            self.unsaved.insert(slot);
        }
        self.save(cx);
        cx.emit(VaultEvent::Changed);
        cx.notify();
    }

    pub fn filled_slots(&self) -> impl Iterator<Item = &CredentialSlot> {
        let filled = self.values.iter().filter(|(_, secret)| !secret.is_empty());
        filled.map(|(slot, _)| slot)
    }

    pub fn indexed_slots(&mut self, cx: &mut Context<Self>) -> Task<Result<Vec<CredentialSlot>, String>> {
        let reading = self.spec.clone().map(|spec| {
            self.services
                .secrets
                .run(move |storage| storage.saved_secrets(&SpecKey::for_path(&spec)))
        });
        cx.background_spawn(async move {
            let keys = match reading {
                Some(reading) => reading.wait().await.unwrap_or_else(|| Ok(Vec::new())),
                None => Ok(Vec::new()),
            };
            let keys = keys.map_err(|error| format!("The list of saved secrets can't be read: {error}"))?;
            Ok(keys.into_iter().filter_map(slot_of).collect())
        })
    }

    pub(super) fn forget(&mut self, reachable: Vec<CredentialSlot>, cx: &mut Context<Self>) {
        self.save_timer = None;
        self.unsaved.clear();
        self.forgotten += 1;
        let mut slots: HashSet<_> = self.values.keys().cloned().collect();
        slots.extend(reachable);
        let blanks = slots.iter().map(|slot| (slot.clone(), Secret::default()));
        self.values.extend(blanks);
        if let Some(spec) = self.spec.clone() {
            self.delete_saved(spec, slots, cx);
        }
        cx.emit(VaultEvent::Changed);
        cx.notify();
    }

    fn delete_saved(&self, spec: PathBuf, slots: HashSet<CredentialSlot>, cx: &mut Context<Self>) {
        let deleted = self.services.secrets.run(move |storage| {
            let spec = SpecKey::for_path(&spec);
            let keys: Vec<_> = slots.iter().map(|slot| secret_key(&spec, slot)).collect();
            storage.forget_secrets(&spec, &keys)
        });
        cx.spawn(async move |vault, cx| {
            if let Some(Err(error)) = deleted.wait().await {
                let failed = VaultEvent::Failed(format!("Not every saved secret was deleted: {error}"));
                let _ = vault.update(cx, |_, cx| cx.emit(failed));
            }
        })
        .detach();
    }

    pub(super) fn known_secrets(&self) -> impl Iterator<Item = &Secret> {
        self.values.values()
    }

    pub(super) fn fetch(
        &mut self,
        slots: Vec<CredentialSlot>,
        cx: &mut Context<Self>,
    ) -> Task<Result<HashMap<CredentialSlot, Secret>, String>> {
        let forgotten = self.forgotten;
        let unknown: Vec<_> = slots
            .iter()
            .filter(|slot| !self.values.contains_key(slot))
            .cloned()
            .collect();
        let reading = match &self.spec {
            Some(spec) if !unknown.is_empty() => {
                let spec = spec.clone();
                Some(
                    self.services
                        .secrets
                        .run(move |storage| read_all(storage, &spec, unknown)),
                )
            }
            _ => None,
        };
        cx.spawn(async move |vault, cx| {
            let found = match reading {
                Some(reading) => reading.wait().await.unwrap_or_else(|| Ok(Vec::new())),
                None => Ok(Vec::new()),
            };
            let found = found.map_err(|error| format!("Saved secrets can't be read: {error}"))?;
            let values = vault.update(cx, |vault, cx| {
                if vault.forgotten == forgotten {
                    vault.remember(found, cx);
                }
                vault.values_of(&slots)
            });
            Ok(values.unwrap_or_default())
        })
    }

    fn remember(&mut self, found: Vec<(CredentialSlot, Secret)>, cx: &mut Context<Self>) {
        if found.is_empty() {
            return;
        }
        for (slot, secret) in found {
            self.values.entry(slot).or_insert(secret);
        }
        cx.emit(VaultEvent::Changed);
        cx.notify();
    }

    fn values_of(&self, slots: &[CredentialSlot]) -> HashMap<CredentialSlot, Secret> {
        slots
            .iter()
            .filter_map(|slot| Some((slot.clone(), self.get(slot)?.clone())))
            .collect()
    }

    pub(super) fn move_to(&mut self, spec: PathBuf, cx: &mut Context<Self>) {
        self.spec = Some(spec);
        let filled = self.values.iter().filter(|(_, secret)| !secret.is_empty());
        self.unsaved.extend(filled.map(|(slot, _)| slot.clone()));
        self.save(cx);
    }

    fn save_soon(&mut self, cx: &mut Context<Self>) {
        let delay = cx.background_executor().timer(SAVE_DELAY);
        self.save_timer = Some(cx.spawn(async move |vault, cx| {
            delay.await;
            let _ = vault.update(cx, |vault, cx| vault.save(cx));
        }));
    }

    pub(super) fn save(&mut self, cx: &mut Context<Self>) {
        let Some(spec) = self.spec.clone() else { return };
        if self.unsaved.is_empty() {
            return;
        }
        let changes: Vec<_> = self
            .unsaved
            .drain()
            .map(|slot| {
                let secret = self.values.get(&slot).cloned().unwrap_or_default();
                (slot, secret)
            })
            .collect();
        let saved = self
            .services
            .secrets
            .run(move |storage| write_all(storage, &spec, changes));
        cx.spawn(async move |vault, cx| {
            if let Some(Err(error)) = saved.wait().await {
                let failed = VaultEvent::Failed(format!("The secret was not saved: {error}"));
                let _ = vault.update(cx, |_, cx| cx.emit(failed));
            }
        })
        .detach();
    }
}

fn secret_key(spec: &SpecKey, slot: &CredentialSlot) -> SecretKey {
    SecretKey {
        spec: spec.clone(),
        scheme: slot.scheme.clone(),
        field: format!("{} {}", slot.field.key(), slot.server),
    }
}

fn slot_of(key: SecretKey) -> Option<CredentialSlot> {
    let (field, server) = key.field.split_once(' ')?;
    let fields = [
        CredentialField::Token,
        CredentialField::Username,
        CredentialField::Password,
        CredentialField::Key,
    ];
    Some(CredentialSlot {
        field: fields.into_iter().find(|known| known.key() == field)?,
        server: server.to_owned(),
        scheme: key.scheme,
    })
}

fn read_all(
    storage: &Arc<Storage>,
    spec: &Path,
    slots: Vec<CredentialSlot>,
) -> Result<Vec<(CredentialSlot, Secret)>, StorageError> {
    let spec = SpecKey::for_path(spec);
    slots
        .into_iter()
        .map(|slot| {
            let value = storage.secrets().get(&secret_key(&spec, &slot))?;
            Ok((slot, Secret::new(value.unwrap_or_default())))
        })
        .collect()
}

fn write_all(storage: &Arc<Storage>, spec: &Path, changes: Vec<(CredentialSlot, Secret)>) -> Result<(), StorageError> {
    let spec = SpecKey::for_path(spec);
    for (slot, secret) in changes {
        let key = secret_key(&spec, &slot);
        if secret.is_empty() {
            storage.remove_secret(&key)?;
        } else {
            storage.save_secret(&key, secret.expose())?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/state/vault.rs"]
mod tests;
