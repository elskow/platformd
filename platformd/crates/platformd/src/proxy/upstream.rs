use hyper::body::Incoming;
use hyper::http::uri::Authority;
use hyper_util::client::legacy::{connect::HttpConnector, Client};
use hyper_util::rt::{TokioExecutor, TokioTimer};
use std::sync::{PoisonError, RwLock};
use std::time::Duration;

const CONNECT_TIMEOUT: Duration = Duration::from_millis(500);
const POOL_IDLE_TIMEOUT: Duration = Duration::from_secs(60);
const POOL_MAX_IDLE_PER_HOST: usize = 16;

pub(super) type UpstreamClient = Client<HttpConnector, Incoming>;

pub(super) struct UpstreamPool {
    authority: Authority,
    client: RwLock<Option<UpstreamClient>>,
}

impl std::fmt::Debug for UpstreamPool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpstreamPool")
            .field("authority", &self.authority)
            .finish_non_exhaustive()
    }
}

impl UpstreamPool {
    pub(super) fn new(target_port: u16) -> Self {
        let authority = format!("127.0.0.1:{target_port}")
            .parse()
            .expect("loopback target authority");
        UpstreamPool {
            authority,
            client: RwLock::new(None),
        }
    }

    pub(super) fn authority(&self) -> &Authority {
        &self.authority
    }

    pub(super) fn client(&self) -> UpstreamClient {
        {
            let guard = self.client.read().unwrap_or_else(PoisonError::into_inner);
            if let Some(client) = guard.as_ref() {
                return client.clone();
            }
        }
        let mut guard = self.client.write().unwrap_or_else(PoisonError::into_inner);
        if let Some(client) = guard.as_ref() {
            return client.clone();
        }
        let client = build_client();
        *guard = Some(client.clone());
        client
    }

    pub(super) fn invalidate(&self) {
        let mut guard = self.client.write().unwrap_or_else(PoisonError::into_inner);
        *guard = None;
    }
}

fn build_client() -> UpstreamClient {
    let mut connector = HttpConnector::new();
    connector.set_nodelay(true);
    connector.enforce_http(true);
    connector.set_connect_timeout(Some(CONNECT_TIMEOUT));
    let mut builder = Client::builder(TokioExecutor::new());
    builder.pool_timer(TokioTimer::new());
    builder.pool_idle_timeout(POOL_IDLE_TIMEOUT);
    builder.pool_max_idle_per_host(POOL_MAX_IDLE_PER_HOST);
    builder.build(connector)
}
