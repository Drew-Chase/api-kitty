use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;

use crate::{SecretKey, SecretStore, SessionStore, SpecKey, Storage, StorageError};

#[derive(Default)]
struct Keychain {
    values: Mutex<HashMap<SecretKey, String>>,
    stuck: Mutex<HashSet<String>>,
}

impl Keychain {
    fn count(&self) -> usize {
        self.values.lock().unwrap().len()
    }

    fn check(&self, key: &SecretKey) -> Result<(), StorageError> {
        match self.stuck.lock().unwrap().contains(&key.scheme) {
            true => Err(StorageError::Keychain("it is locked".to_owned())),
            false => Ok(()),
        }
    }
}

impl SecretStore for Keychain {
    fn get(&self, key: &SecretKey) -> Result<Option<String>, StorageError> {
        Ok(self.values.lock().unwrap().get(key).cloned())
    }

    fn set(&self, key: &SecretKey, value: &str) -> Result<(), StorageError> {
        self.check(key)?;
        self.values.lock().unwrap().insert(key.clone(), value.to_owned());
        Ok(())
    }

    fn remove(&self, key: &SecretKey) -> Result<(), StorageError> {
        self.check(key)?;
        self.values.lock().unwrap().remove(key);
        Ok(())
    }

    fn persists(&self) -> bool {
        true
    }
}

fn open(root: &Path, keychain: &Arc<Keychain>) -> Storage {
    Storage::open_at(root.to_path_buf(), Arc::clone(keychain) as Arc<dyn SecretStore>).unwrap()
}

fn spec() -> SpecKey {
    SpecKey::for_path(Path::new("spec.yaml"))
}

fn key(scheme: &str) -> SecretKey {
    SecretKey {
        spec: spec(),
        scheme: scheme.to_owned(),
        field: "token https://old.example".to_owned(),
    }
}

fn index_text(root: &Path) -> String {
    fs::read_to_string(root.join("secrets").join(format!("{}.json", spec()))).unwrap_or_default()
}

fn listed(storage: &Storage) -> Vec<String> {
    let keys = storage.saved_secrets(&spec()).unwrap();
    keys.into_iter().map(|key| key.scheme).collect()
}

#[test]
fn the_index_lists_names_and_never_values() {
    let folder = tempfile::tempdir().unwrap();
    let storage = open(folder.path(), &Arc::default());

    storage.save_secret(&key("cafe"), "hunter2").unwrap();

    assert_eq!(listed(&storage), ["cafe"]);
    assert!(index_text(folder.path()).contains("https://old.example"));
    assert!(!index_text(folder.path()).contains("hunter2"));
    storage.remove_secret(&key("cafe")).unwrap();
    assert!(listed(&storage).is_empty());
    assert_eq!(index_text(folder.path()), "");
}

#[test]
fn an_entry_is_written_even_when_the_keychain_write_fails() {
    let folder = tempfile::tempdir().unwrap();
    let keychain = Arc::new(Keychain::default());
    let storage = open(folder.path(), &keychain);
    keychain.stuck.lock().unwrap().insert("cafe".to_owned());

    assert!(storage.save_secret(&key("cafe"), "hunter2").is_err());

    assert_eq!(listed(&storage), ["cafe"]);
}

#[test]
fn forgetting_removes_listed_and_unlisted_secrets() {
    let folder = tempfile::tempdir().unwrap();
    let keychain = Arc::new(Keychain::default());
    let storage = open(folder.path(), &keychain);
    storage.save_secret(&key("removed"), "one").unwrap();
    keychain.set(&key("older"), "two").unwrap();

    storage.forget_secrets(&spec(), &[key("older")]).unwrap();

    assert_eq!(keychain.count(), 0);
    assert_eq!(index_text(folder.path()), "");
}

#[test]
fn a_secret_that_cannot_be_removed_stays_listed_and_is_reported() {
    let folder = tempfile::tempdir().unwrap();
    let keychain = Arc::new(Keychain::default());
    let storage = open(folder.path(), &keychain);
    storage.save_secret(&key("stuck"), "one").unwrap();
    storage.save_secret(&key("free"), "two").unwrap();
    keychain.stuck.lock().unwrap().insert("stuck".to_owned());

    assert!(storage.forget_secrets(&spec(), &[]).is_err());
    assert_eq!(listed(&storage), ["stuck"]);
    assert_eq!(keychain.count(), 1);
    assert!(storage.remove_secret(&key("stuck")).is_err());
    assert_eq!(listed(&storage), ["stuck"]);
}

#[test]
fn a_damaged_index_is_moved_aside() {
    let folder = tempfile::tempdir().unwrap();
    let storage = open(folder.path(), &Arc::default());
    storage.save_secret(&key("cafe"), "one").unwrap();
    let file = folder.path().join("secrets").join(format!("{}.json", spec()));
    fs::write(&file, "nonsense").unwrap();

    assert!(listed(&storage).is_empty());
    assert!(file.with_extension("json.bad").exists());
}

#[test]
fn an_unreadable_index_stops_new_secrets_and_is_reported() {
    let folder = tempfile::tempdir().unwrap();
    let keychain = Arc::new(Keychain::default());
    let storage = open(folder.path(), &keychain);
    fs::create_dir_all(folder.path().join("secrets").join(format!("{}.json", spec()))).unwrap();
    keychain.set(&key("older"), "two").unwrap();

    assert!(storage.save_secret(&key("cafe"), "one").is_err());
    assert!(storage.forget_secrets(&spec(), &[key("older")]).is_err());
    assert_eq!(keychain.count(), 0);
}

#[test]
fn a_store_that_forgets_by_itself_gets_no_index() {
    let folder = tempfile::tempdir().unwrap();
    let storage = Storage::open_at(folder.path().to_path_buf(), Arc::new(SessionStore::new())).unwrap();

    storage.save_secret(&key("cafe"), "one").unwrap();

    assert!(!folder.path().join("secrets").exists());
    storage.forget_secrets(&spec(), &[key("cafe")]).unwrap();
    assert_eq!(storage.secrets().get(&key("cafe")).unwrap(), None);
}

#[test]
fn saves_from_two_instances_are_all_listed() {
    let folder = tempfile::tempdir().unwrap();
    let keychain = Arc::new(Keychain::default());

    thread::scope(|scope| {
        for number in 0..16 {
            let (root, keychain) = (folder.path(), &keychain);
            scope.spawn(move || {
                open(root, keychain)
                    .save_secret(&key(&number.to_string()), "value")
                    .unwrap();
            });
        }
    });

    assert_eq!(listed(&open(folder.path(), &keychain)).len(), 16);
}
