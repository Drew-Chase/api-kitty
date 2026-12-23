use serde_json::{Value, json};

use crate::{
    Document, Method, Pointer, SpecError,
    edit::{Change, Draft},
    model::{entries, items},
    references::{self, is_schema_name, schema_pointer},
};

impl Document {
    pub fn rename_schema(&mut self, from: &str, to: &str) -> Result<(), SpecError> {
        let old = schema_pointer(from);
        let new = schema_pointer(to);
        if self.get(&old).is_none() {
            return Err(SpecError::NotFound(old));
        }
        if from == to {
            return Ok(());
        }
        if !is_schema_name(to) {
            return Err(SpecError::InvalidSchemaName(to.to_owned()));
        }
        if self.get(&new).is_some() {
            return Err(SpecError::AlreadyExists(new));
        }
        self.edit(|draft| {
            let mut changes = redirect_references(&draft.parsed.value, &[(&old, &new)]);
            changes.push(Change::Rename {
                at: old,
                key: to.to_owned(),
            });
            draft.apply_to_shared(&changes)
        })
    }

    pub fn add_operation(&mut self, path: &str, method: Method) -> Result<Pointer, SpecError> {
        check_path(path)?;
        let path_item = path_pointer(path);
        let at = path_item.child(method.key());
        self.check_unused(&at)?;
        self.check_owns_operations(path)?;
        let declared = self.shared_parameter_names(&path_item);
        let parameters: Vec<_> = template_parameters(path)
            .filter(|name| !declared.contains(name))
            .map(path_parameter)
            .collect();
        let mut operation = json!({});
        if !parameters.is_empty() {
            operation["parameters"] = Value::Array(parameters);
        }
        operation["responses"] = json!({ "200": { "description": "OK" } });
        self.set(&at, operation)?;
        Ok(at)
    }

    pub fn move_operation(&mut self, at: &Pointer, path: &str, method: Method) -> Result<Pointer, SpecError> {
        check_path(path)?;
        let (old_path, old_method) = self.operation_at(at)?;
        let target = path_pointer(path).child(method.key());
        if target == *at {
            return Ok(target);
        }
        self.check_unused(&target)?;
        if old_path != path {
            self.check_owns_operations(path)?;
        }
        self.edit(|draft| {
            if old_path == path {
                redirect(draft, &[(at, &target)])?;
                return draft.apply_all(vec![rename_method(at.clone(), method)]);
            }
            let old_item = path_pointer(&old_path);
            let is_only_operation = operation_count(&draft.parsed.value, &old_item) == 1;
            let is_new_path = path_pointer(path).lookup(&draft.parsed.value).is_none();
            if is_only_operation && is_new_path {
                let new_item = path_pointer(path);
                redirect(draft, &[(at, &target), (&old_item, &new_item)])?;
                rename_path(draft, old_item, path, old_method, method)
            } else {
                redirect(draft, &[(at, &target)])?;
                move_between_paths(draft, at, path, method, is_only_operation)
            }
        })?;
        Ok(target)
    }

    fn check_unused(&self, operation: &Pointer) -> Result<(), SpecError> {
        if self.get(operation).is_some() {
            return Err(SpecError::AlreadyExists(operation.clone()));
        }
        match self.resolve(operation) {
            Some((shared, _)) => Err(SpecError::AlreadyExists(shared)),
            None => Ok(()),
        }
    }

    fn check_owns_operations(&self, path: &str) -> Result<(), SpecError> {
        let reference = self.get(&path_pointer(path).child("$ref"));
        match reference.and_then(Value::as_str) {
            Some(reference) => Err(SpecError::SharedPath {
                path: path.to_owned(),
                reference: reference.to_owned(),
            }),
            None => Ok(()),
        }
    }

    fn operation_at(&self, at: &Pointer) -> Result<(String, Method), SpecError> {
        let not_an_operation = || SpecError::NotAnOperation(at.clone());
        let [paths, path, key] = at.segments() else {
            return Err(not_an_operation());
        };
        let method = Method::from_key(key).filter(|_| paths == "paths");
        let method = method.ok_or_else(not_an_operation)?;
        match self.get(at) {
            Some(_) => Ok((path.clone(), method)),
            None => Err(SpecError::NotFound(at.clone())),
        }
    }

    fn shared_parameter_names(&self, path_item: &Pointer) -> Vec<&str> {
        let list = path_item.child("parameters");
        let count = items(self.get(&list)).len();
        (0..count)
            .filter_map(|index| self.resolve(&list.child(index)))
            .filter(|(_, parameter)| parameter.get("in").and_then(Value::as_str) == Some("path"))
            .filter_map(|(_, parameter)| parameter.get("name")?.as_str())
            .collect()
    }
}

fn check_path(path: &str) -> Result<(), SpecError> {
    if path.starts_with('/') {
        Ok(())
    } else {
        Err(SpecError::InvalidPath(path.to_owned()))
    }
}

fn path_pointer(path: &str) -> Pointer {
    Pointer::root().child("paths").child(path)
}

pub(crate) fn template_parameters(path: &str) -> impl Iterator<Item = &str> {
    path.split('{')
        .skip(1)
        .filter_map(|rest| rest.split_once('}'))
        .map(|(name, _)| name)
        .filter(|name| !name.is_empty())
}

pub(crate) fn path_parameter(name: &str) -> Value {
    json!({ "name": name, "in": "path", "required": true, "schema": { "type": "string" } })
}

fn redirect(draft: &mut Draft, moves: &[(&Pointer, &Pointer)]) -> Result<(), SpecError> {
    let changes = redirect_references(&draft.parsed.value, moves);
    draft.apply_to_shared(&changes)
}

fn redirect_references(root: &Value, moves: &[(&Pointer, &Pointer)]) -> Vec<Change> {
    references::collect(root)
        .into_iter()
        .filter_map(|reference| {
            let target = reference.target()?;
            let (old, new) = moves.iter().find(|(old, _)| target.starts_with(old))?;
            let inside = &target.segments()[old.segments().len()..];
            let redirected = inside.iter().fold((*new).clone(), |at, segment| at.child(segment));
            Some(Change::Replace {
                value: Value::String(reference.with_target(&redirected)),
                at: reference.written_at,
            })
        })
        .collect()
}

fn rename_method(at: Pointer, method: Method) -> Change {
    Change::Rename {
        at,
        key: method.key().to_owned(),
    }
}

fn operation_count(root: &Value, path_item: &Pointer) -> usize {
    entries(path_item.lookup(root))
        .filter(|(key, _)| Method::from_key(key).is_some())
        .count()
}

fn rename_path(
    draft: &mut Draft,
    old_item: Pointer,
    path: &str,
    old_method: Method,
    method: Method,
) -> Result<(), SpecError> {
    let mut changes = Vec::new();
    if old_method != method {
        changes.push(rename_method(old_item.child(old_method.key()), method));
    }
    changes.push(Change::Rename {
        at: old_item,
        key: path.to_owned(),
    });
    draft.apply_all(changes)
}

fn move_between_paths(
    draft: &mut Draft,
    at: &Pointer,
    path: &str,
    method: Method,
    is_only_operation: bool,
) -> Result<(), SpecError> {
    let root = &draft.parsed.value;
    let target_item = path_pointer(path);
    let copy_into_new_path = |from: &Pointer, key: &str| Change::Copy {
        from: from.clone(),
        parent: Pointer::root().child("paths"),
        keys: vec![path.to_owned(), key.to_owned()],
    };
    let copy_into_path = Change::Copy {
        from: at.clone(),
        parent: target_item.clone(),
        keys: vec![method.key().to_owned()],
    };
    let parameters = at.parent().unwrap_or_default().child("parameters");
    let mut changes = if target_item.lookup(root).is_some() {
        vec![copy_into_path]
    } else if parameters.lookup(root).is_some() {
        vec![copy_into_new_path(&parameters, "parameters"), copy_into_path]
    } else {
        vec![copy_into_new_path(at, method.key())]
    };
    let old_item = at.parent().filter(|_| is_only_operation).filter(|item| {
        let others = entries(item.lookup(&draft.parsed.value)).count();
        others == 1
    });
    let removed = old_item.unwrap_or_else(|| at.clone());
    changes.push(Change::Remove { at: removed });
    draft.apply_all(changes)
}

#[cfg(test)]
#[path = "../tests/refactor.rs"]
mod tests;
