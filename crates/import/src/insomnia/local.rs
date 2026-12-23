use std::{collections::HashMap, path::Path};

use serde_json::Value;

use super::records::Records;
use crate::{
    ImportError, Listed, Listing, Loaded, Origin, files,
    json::{flag, text},
};

const CONTENTS: [&str; 9] = [
    "Workspace",
    "RequestGroup",
    "Request",
    "Environment",
    "ApiSpec",
    "GrpcRequest",
    "WebSocketRequest",
    "SocketIORequest",
    "McpRequest",
];

pub(crate) fn find(data: &Path) -> Result<Listing, ImportError> {
    if !data.join("insomnia.Workspace.db").is_file() {
        return Ok(Listing::default());
    }
    let projects: HashMap<String, String> = read_table(data, "Project")?
        .iter()
        .map(|project| (text(project, "_id"), text(project, "name")))
        .collect();
    let records = read_records(data)?;
    let listed = records.workspaces.iter().filter_map(|workspace| {
        let id = text(workspace, "_id");
        let has_spec = records.spec_text(&id).is_some();
        let requests = records.requests_in(&id);
        if !has_spec && requests == 0 {
            return None;
        }
        let project = projects
            .get(&text(workspace, "parentId"))
            .filter(|name| !name.is_empty());
        let project = project.map_or("Insomnia", String::as_str);
        let contents = match requests {
            _ if has_spec => "OpenAPI document".to_owned(),
            1 => "1 request".to_owned(),
            several => format!("{several} requests"),
        };
        Some(Listed {
            name: text(workspace, "name"),
            detail: format!("{project} · {contents}"),
            origin: Origin::InsomniaData {
                folder: data.to_owned(),
                workspace: id,
            },
        })
    });
    let mut collections: Vec<Listed> = listed.collect();
    collections.sort_by_key(|collection| collection.name.to_lowercase());
    Ok(Listing {
        is_installed: true,
        collections,
        missing: 0,
    })
}

pub(crate) fn load(data: &Path, workspace: &str) -> Result<Loaded, ImportError> {
    let records = read_records(data)?;
    let found = records
        .workspaces
        .iter()
        .find(|record| text(record, "_id") == workspace);
    let found = found.ok_or_else(|| ImportError::Gone("The collection".to_owned()))?;
    Ok(records.load(found))
}

fn read_records(data: &Path) -> Result<Records, ImportError> {
    let mut records = Vec::new();
    for table in CONTENTS {
        records.extend(read_table(data, table)?);
    }
    Ok(Records::new(records))
}

fn read_table(data: &Path, table: &str) -> Result<Vec<Value>, ImportError> {
    let path = data.join(format!("insomnia.{table}.db"));
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let mut records: Vec<Option<Value>> = Vec::new();
    let mut positions: HashMap<String, usize> = HashMap::new();
    let contents = files::read(&path)?;
    for record in contents
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
    {
        let id = text(&record, "_id");
        if id.is_empty() {
            continue;
        }
        let record = (!flag(&record, "$$deleted")).then_some(record);
        match positions.get(&id) {
            Some(position) => records[*position] = record,
            None => {
                positions.insert(id, records.len());
                records.push(record);
            }
        }
    }
    Ok(records.into_iter().flatten().collect())
}
