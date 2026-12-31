use platform_domain::Name;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tokio::sync::broadcast;

use super::cache::{fingerprint, Fingerprint};

static BUILD_WRITES: AtomicU64 = AtomicU64::new(0);

const MAX_LOG_LINE_BYTES: usize = 4096;
const MIN_LOG_BYTES: usize = 4096;
const BROADCAST_CAP: usize = 1024;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum BuildState {
    #[default]
    Idle,
    Building,
    Succeeded,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct BuildRecord {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub state: BuildState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(default)]
    pub started_at: u64,
    #[serde(default)]
    pub finished_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BuildKey {
    Project(Name),
}

impl BuildKey {
    pub fn file_stem(&self) -> String {
        match self {
            BuildKey::Project(name) => format!("projects/{name}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildEvent {
    Line { seq: u64, line: String },
    Done(BuildRecord),
}

#[derive(Debug)]
pub struct BuildSubscription {
    pub record: BuildRecord,
    pub lines: Vec<(u64, String)>,
    pub live: Option<broadcast::Receiver<BuildEvent>>,
}

#[derive(Debug, Clone)]
pub struct LogSink {
    builds: Arc<BuildStore>,
    key: BuildKey,
    id: String,
}

impl LogSink {
    pub fn line(&self, line: impl Into<String>) {
        let raw = line.into();
        self.builds.push_line(&self.key, &self.id, &raw);
    }
}

#[derive(Debug)]
struct Stream {
    record: BuildRecord,
    lines: VecDeque<(u64, String)>,
    bytes: usize,
    next_seq: u64,
    tx: broadcast::Sender<BuildEvent>,
    finished: bool,
}

#[derive(Debug)]
pub struct BuildStore {
    root: PathBuf,
    max_log_bytes: AtomicUsize,
    streams: Mutex<BTreeMap<BuildKey, Stream>>,
    serial: AtomicU64,
    revision: AtomicU64,
}

impl BuildStore {
    pub fn new(root: PathBuf, max_log_bytes: usize) -> Self {
        BuildStore {
            root,
            max_log_bytes: AtomicUsize::new(max_log_bytes.max(MIN_LOG_BYTES)),
            streams: Mutex::new(BTreeMap::new()),
            serial: AtomicU64::new(1),
            revision: AtomicU64::new(0),
        }
    }

    fn note_write(&self) {
        self.revision.fetch_add(1, Ordering::Relaxed);
        BUILD_WRITES.fetch_add(1, Ordering::Relaxed);
    }

    pub fn revision(&self) -> u64 {
        self.revision
            .load(Ordering::Relaxed)
            .wrapping_add(BUILD_WRITES.load(Ordering::Relaxed))
    }

    pub fn set_max_log_bytes(&self, bytes: usize) {
        self.max_log_bytes
            .store(bytes.max(MIN_LOG_BYTES), Ordering::Release);
    }

    pub fn gcroots_dir(&self) -> PathBuf {
        self.root.join(".gcroots")
    }

    pub fn gc_stamp_path(&self) -> PathBuf {
        self.root.join(".last-nix-gc")
    }

    pub fn gc_record_path(&self) -> PathBuf {
        self.root.join("nix-gc.json")
    }

    pub fn record(&self, key: &BuildKey) -> BuildRecord {
        if let Some(stream) = self.lock_streams().get(key) {
            return stream.record.clone();
        }
        read_record(&self.json_path(key)).unwrap_or_default()
    }

    pub fn start(
        self: &Arc<Self>,
        key: &BuildKey,
        commit: Option<&str>,
        now: u64,
    ) -> Result<(String, LogSink), String> {
        let short = short_commit(commit);
        let serial = self.serial.fetch_add(1, Ordering::Relaxed);
        let id = format!("{now}-{short}-{serial}");
        let record = BuildRecord {
            id: id.clone(),
            state: BuildState::Building,
            commit: commit.map(str::to_string),
            started_at: now,
            finished_at: 0,
            error: None,
        };
        let (tx, _) = broadcast::channel(BROADCAST_CAP);
        {
            let mut streams = self.lock_streams();
            if let Some(prev) = streams.insert(
                key.clone(),
                Stream {
                    record: record.clone(),
                    lines: VecDeque::new(),
                    bytes: 0,
                    next_seq: 0,
                    tx,
                    finished: false,
                },
            ) {
                if !prev.finished && prev.record.state == BuildState::Building {
                    let superseded = BuildRecord {
                        state: BuildState::Failed,
                        finished_at: now,
                        error: Some("superseded".to_string()),
                        ..prev.record
                    };
                    let _ = prev.tx.send(BuildEvent::Done(superseded));
                }
            }
        }
        write_record(&self.json_path(key), &record)?;
        self.note_write();
        Ok((
            id.clone(),
            LogSink {
                builds: Arc::clone(self),
                key: key.clone(),
                id,
            },
        ))
    }

    fn push_line(&self, key: &BuildKey, id: &str, raw: &str) {
        let line = normalize_log_line(raw);
        let mut streams = self.lock_streams();
        let Some(stream) = streams.get_mut(key) else {
            return;
        };
        if stream.finished || stream.record.id != id {
            return;
        }
        let seq = stream.next_seq;
        stream.next_seq = stream.next_seq.saturating_add(1);
        stream.bytes = stream.bytes.saturating_add(line.len().saturating_add(1));
        stream.lines.push_back((seq, line.clone()));
        let max_log_bytes = self.max_log_bytes.load(Ordering::Acquire);
        while stream.bytes > max_log_bytes && stream.lines.len() > 1 {
            if let Some((_, dropped)) = stream.lines.pop_front() {
                stream.bytes = stream.bytes.saturating_sub(dropped.len().saturating_add(1));
            }
        }
        let _ = stream.tx.send(BuildEvent::Line { seq, line });
    }

    pub fn finish(
        &self,
        key: &BuildKey,
        id: &str,
        state: BuildState,
        error: Option<&str>,
        now: u64,
    ) -> Result<BuildRecord, String> {
        let (record, log_bytes) = {
            let mut streams = self.lock_streams();
            let Some(stream) = streams.get_mut(key) else {
                return Ok(read_record(&self.json_path(key)).unwrap_or_default());
            };
            if stream.record.id != id {
                return Ok(stream.record.clone());
            }
            stream.record.state = state;
            stream.record.finished_at = now;
            stream.record.error = if state == BuildState::Failed {
                error.map(str::to_string)
            } else {
                None
            };
            stream.finished = true;
            let mut log = String::with_capacity(stream.bytes);
            for (_, line) in &stream.lines {
                log.push_str(line);
                log.push('\n');
            }
            let record = stream.record.clone();
            let _ = stream.tx.send(BuildEvent::Done(record.clone()));
            (record, log.into_bytes())
        };
        write_record(&self.json_path(key), &record)?;
        crate::runtime::atomic::write_atomic(&self.log_path(key), &log_bytes)
            .map_err(|err| format!("{}: {err}", self.log_path(key).display()))?;
        self.note_write();
        Ok(record)
    }

    pub fn abort_and_remove(&self, key: &BuildKey, id: &str) {
        {
            let mut streams = self.lock_streams();
            let matches = streams
                .get(key)
                .is_some_and(|stream| stream.record.id == id);
            if matches {
                if let Some(prev) = streams.remove(key) {
                    if !prev.finished {
                        let aborted = BuildRecord {
                            state: BuildState::Failed,
                            finished_at: crate::unix_now(),
                            error: Some("removed".to_string()),
                            ..prev.record
                        };
                        let _ = prev.tx.send(BuildEvent::Done(aborted));
                    }
                }
            }
        }
        remove_if_exists(&self.json_path(key));
        remove_if_exists(&self.log_path(key));
        self.note_write();
    }

    pub fn mark_reused(&self, key: &BuildKey, commit: &str, now: u64) {
        let mut streams = self.lock_streams();
        let current = streams
            .get(key)
            .map(|stream| stream.record.clone())
            .or_else(|| read_record(&self.json_path(key)));
        let already_ok = current.as_ref().is_some_and(|record| {
            record.state == BuildState::Succeeded && record.commit.as_deref() == Some(commit)
        });
        if already_ok {
            return;
        }
        let mut updated = current.unwrap_or_default();
        if updated.id.is_empty() {
            updated.id = format!("reuse-{}", short_commit(Some(commit)));
            updated.started_at = now;
        }
        updated.state = BuildState::Succeeded;
        updated.commit = Some(commit.to_string());
        updated.finished_at = now;
        updated.error = None;
        if let Some(stream) = streams.get_mut(key) {
            stream.record = updated.clone();
            stream.finished = true;
        }
        drop(streams);
        let _ = write_record(&self.json_path(key), &updated);
        self.note_write();
    }

    pub fn subscribe(&self, key: &BuildKey, build_id: &str) -> Option<BuildSubscription> {
        {
            let streams = self.lock_streams();
            if let Some(stream) = streams.get(key) {
                if stream.record.id == build_id {
                    let live = if !stream.finished && stream.record.state == BuildState::Building {
                        Some(stream.tx.subscribe())
                    } else {
                        None
                    };
                    return Some(BuildSubscription {
                        record: stream.record.clone(),
                        lines: stream.lines.iter().cloned().collect(),
                        live,
                    });
                }
            }
        }
        let record = read_record(&self.json_path(key))?;
        if record.id != build_id {
            return None;
        }
        let raw_log = std::fs::read_to_string(self.log_path(key)).unwrap_or_default();
        let lines = raw_log
            .lines()
            .enumerate()
            .map(|(index, line)| (u64::try_from(index).unwrap_or(u64::MAX), line.to_string()))
            .collect();
        Some(BuildSubscription {
            record,
            lines,
            live: None,
        })
    }

    pub fn remove(&self, key: &BuildKey) {
        if let Some(prev) = self.lock_streams().remove(key) {
            if !prev.finished {
                let removed = BuildRecord {
                    state: BuildState::Failed,
                    finished_at: crate::unix_now(),
                    error: Some("removed".to_string()),
                    ..prev.record
                };
                let _ = prev.tx.send(BuildEvent::Done(removed));
            }
        }
        remove_if_exists(&self.json_path(key));
        remove_if_exists(&self.log_path(key));
        self.note_write();
    }

    pub fn recover(&self, now: u64) {
        let dir = self.root.join("projects");
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().is_none_or(|ext| ext != "json") {
                    continue;
                }
                let Some(mut record) = read_record(&path) else {
                    continue;
                };
                if record.state == BuildState::Building {
                    record.state = BuildState::Failed;
                    record.finished_at = now;
                    record.error = Some("build interrupted by daemon restart".to_string());
                    if write_record(&path, &record).is_ok() {
                        self.note_write();
                    }
                }
            }
        }
        if let Ok(entries) = std::fs::read_dir(self.gcroots_dir()) {
            for entry in entries.flatten() {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }

    pub fn fingerprint(&self, key: &BuildKey) -> Fingerprint {
        fingerprint(&self.json_path(key))
    }

    pub fn keys_for(&self, project_names: &[Name]) -> Vec<(Name, Fingerprint)> {
        project_names
            .iter()
            .map(|name| {
                (
                    name.clone(),
                    self.fingerprint(&BuildKey::Project(name.clone())),
                )
            })
            .collect()
    }

    fn json_path(&self, key: &BuildKey) -> PathBuf {
        self.root.join(format!("{}.json", key.file_stem()))
    }

    fn log_path(&self, key: &BuildKey) -> PathBuf {
        self.root.join(format!("{}.log", key.file_stem()))
    }

    fn lock_streams(&self) -> MutexGuard<'_, BTreeMap<BuildKey, Stream>> {
        self.streams.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub(super) fn normalize_log_line(raw: &str) -> String {
    let trimmed = raw.trim_end_matches(['\r', '\n']);
    if trimmed.len() <= MAX_LOG_LINE_BYTES {
        return trimmed.to_string();
    }
    let mut end = MAX_LOG_LINE_BYTES;
    while !trimmed.is_char_boundary(end) {
        end -= 1;
    }
    trimmed[..end].to_string()
}

pub(super) fn short_commit(commit: Option<&str>) -> &str {
    commit.map_or("none", |sha| sha.get(..7).unwrap_or(sha))
}

fn read_record(path: &Path) -> Option<BuildRecord> {
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

fn write_record(path: &Path, record: &BuildRecord) -> Result<(), String> {
    let raw = serde_json::to_vec_pretty(record)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    crate::runtime::atomic::write_atomic(path, &raw)
        .map_err(|error| format!("{}: {error}", path.display()))
}

fn remove_if_exists(path: &Path) {
    let _ = std::fs::remove_file(path);
}
