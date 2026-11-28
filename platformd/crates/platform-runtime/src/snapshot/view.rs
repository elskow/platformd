use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct Snapshot {
    pub generation: u64,
    pub apps: Vec<SnapshotApp>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SnapshotApp {
    pub name: String,
    pub lifecycle: String,
    pub port: u16,
    pub since: u64,
}

impl Snapshot {
    pub fn new(generation: u64, apps: Vec<SnapshotApp>) -> Self {
        Snapshot { generation, apps }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("snapshot contains only serialisable fields")
    }
}
