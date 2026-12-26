use crate::auth::{password, AuthPolicy, ProofUnavailable};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, OnceLock};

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
}

struct SharedQueue {
    state: Mutex<QueueState>,
    available: Condvar,
    cap: usize,
}

struct ProofPool {
    queue: Arc<SharedQueue>,
}

static PROOF_POOL: OnceLock<Option<ProofPool>> = OnceLock::new();

pub fn init_proof_pool(policy: AuthPolicy) {
    PROOF_POOL.get_or_init(|| ProofPool::new(policy));
}

impl ProofPool {
    fn new(policy: AuthPolicy) -> Option<Self> {
        let cap = policy
            .proof_queue
            .get()
            .saturating_mul(policy.workers())
            .max(8);
        let queue = Arc::new(SharedQueue {
            state: Mutex::new(QueueState {
                jobs: VecDeque::with_capacity(cap),
                closed: false,
            }),
            available: Condvar::new(),
            cap,
        });
        for index in 0..policy.workers() {
            let shared = Arc::clone(&queue);
            let spawned = std::thread::Builder::new()
                .name(format!("proof-{index}"))
                .spawn(move || worker_loop(&shared));
            if spawned.is_err() {
                if let Ok(mut guard) = queue.state.lock() {
                    guard.closed = true;
                }
                queue.available.notify_all();
                return None;
            }
        }
        Some(ProofPool { queue })
    }
}

fn worker_loop(shared: &Arc<SharedQueue>) {
    loop {
        let job = {
            let Ok(mut guard) = shared.state.lock() else {
                return;
            };
            while guard.jobs.is_empty() && !guard.closed {
                guard = match shared.available.wait(guard) {
                    Ok(g) => g,
                    Err(_) => return,
                };
            }
            match guard.jobs.pop_front() {
                Some(job) => job,
                None => return,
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
    let Some(Some(pool)) = PROOF_POOL.get() else {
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
    }
    pool.queue.available.notify_one();
    reply_rx.recv().map_err(|_| ProofUnavailable)
}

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
