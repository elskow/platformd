use crate::auth::{password, AuthPolicy, ProofUnavailable};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

const IDLE_TIMEOUT: Duration = Duration::from_secs(5);

enum ProofTask {
    Verify {
        hash: Option<String>,
        provided: String,
    },
    Hash {
        password: String,
    },
}

enum ProofReply {
    Verified(bool),
    Hashed(Option<String>),
}

struct ProofJob {
    task: ProofTask,
    reply: std::sync::mpsc::SyncSender<ProofReply>,
}

struct QueueState {
    jobs: VecDeque<ProofJob>,
    closed: bool,
    idle: usize,
    workers: usize,
    max_workers: usize,
}

struct SharedQueue {
    state: Mutex<QueueState>,
    available: Condvar,
    cap: usize,
}

struct ProofPool {
    queue: Arc<SharedQueue>,
}

static PROOF_POOL: OnceLock<ProofPool> = OnceLock::new();

pub fn init_proof_pool(policy: AuthPolicy) {
    PROOF_POOL.get_or_init(|| ProofPool::new(policy));
}

impl ProofPool {
    fn new(policy: AuthPolicy) -> Self {
        configure_allocator();
        let max_workers = policy.workers();
        let cap = policy
            .proof_queue
            .get()
            .saturating_mul(max_workers)
            .max(8);
        let queue = Arc::new(SharedQueue {
            state: Mutex::new(QueueState {
                jobs: VecDeque::with_capacity(cap),
                closed: false,
                idle: 0,
                workers: 0,
                max_workers,
            }),
            available: Condvar::new(),
            cap,
        });
        ProofPool { queue }
    }
}

fn worker_loop(shared: &Arc<SharedQueue>) {
    loop {
        let job = {
            let Ok(mut guard) = shared.state.lock() else {
                return;
            };
            loop {
                if let Some(job) = guard.jobs.pop_front() {
                    break job;
                }
                if guard.closed {
                    return;
                }
                guard.idle += 1;
                let waited = match shared.available.wait_timeout(guard, IDLE_TIMEOUT) {
                    Ok((restored, waited)) => {
                        guard = restored;
                        waited
                    }
                    Err(poisoned) => {
                        let (mut restored, _) = poisoned.into_inner();
                        restored.idle = restored.idle.saturating_sub(1);
                        return;
                    }
                };
                guard.idle = guard.idle.saturating_sub(1);
                if waited.timed_out() && guard.jobs.is_empty() {
                    guard.workers = guard.workers.saturating_sub(1);
                    drop(guard);
                    trim_heap();
                    return;
                }
            }
        };
        let reply = match job.task {
            ProofTask::Verify { hash, provided } => {
                let ok = if let Some(hash) = hash {
                    password::verify(&provided, &hash)
                } else {
                    password::dummy_verify(&provided);
                    false
                };
                ProofReply::Verified(ok)
            }
            ProofTask::Hash { password } => ProofReply::Hashed(password::hash(&password).ok()),
        };
        let _ = job.reply.send(reply);
    }
}

fn dispatch(task: ProofTask) -> Result<ProofReply, ProofUnavailable> {
    let Some(pool) = PROOF_POOL.get() else {
        return Err(ProofUnavailable);
    };
    let (reply_tx, reply_rx) = std::sync::mpsc::sync_channel(0);
    {
        let mut guard = pool.queue.state.lock().map_err(|_| ProofUnavailable)?;
        if guard.closed || guard.jobs.len() >= pool.queue.cap {
            return Err(ProofUnavailable);
        }
        guard.jobs.push_back(ProofJob {
            task,
            reply: reply_tx,
        });
        if guard.idle == 0 && guard.workers < guard.max_workers {
            let shared = Arc::clone(&pool.queue);
            let index = guard.workers;
            let spawned = std::thread::Builder::new()
                .name(format!("proof-{index}"))
                .spawn(move || worker_loop(&shared));
            if spawned.is_ok() {
                guard.workers += 1;
            } else if guard.workers == 0 {
                guard.jobs.pop_back();
                guard.closed = true;
                return Err(ProofUnavailable);
            }
        }
    }
    pool.queue.available.notify_one();
    reply_rx.recv().map_err(|_| ProofUnavailable)
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn configure_allocator() {
    extern "C" {
        fn mallopt(param: i32, value: i32) -> i32;
    }
    const M_MMAP_THRESHOLD: i32 = -3;
    // SAFETY: `mallopt` only adjusts glibc's large-allocation threshold so
    // freed Argon2 workspaces are returned instead of cached in thread arenas.
    unsafe {
        mallopt(M_MMAP_THRESHOLD, 128 * 1024);
    }
}

#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
fn configure_allocator() {}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn trim_heap() {
    extern "C" {
        fn malloc_trim(pad: usize) -> i32;
    }
    // SAFETY: `malloc_trim` only asks glibc to return free pages to the OS;
    // it takes an integer padding value and touches no caller memory.
    unsafe {
        malloc_trim(0);
    }
}

#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
fn trim_heap() {}

pub(super) fn prove(hash: Option<&str>, provided: &str) -> Result<bool, ProofUnavailable> {
    match dispatch(ProofTask::Verify {
        hash: hash.map(str::to_owned),
        provided: provided.to_owned(),
    })? {
        ProofReply::Verified(ok) => Ok(ok),
        ProofReply::Hashed(_) => Err(ProofUnavailable),
    }
}

pub fn hash_password(provided: &str) -> Result<String, ProofUnavailable> {
    match dispatch(ProofTask::Hash {
        password: provided.to_owned(),
    })? {
        ProofReply::Hashed(Some(hash)) => Ok(hash),
        ProofReply::Hashed(None) | ProofReply::Verified(_) => Err(ProofUnavailable),
    }
}
