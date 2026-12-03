use platform_domain::{DecodeError, EncodeError, Request, Response, Route};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct HelperClient {
    socket: PathBuf,
}

impl HelperClient {
    pub fn at(socket: impl Into<PathBuf>) -> Self {
        HelperClient {
            socket: socket.into(),
        }
    }

    pub fn path(&self) -> &Path {
        &self.socket
    }

    pub fn ping(&self) -> Result<Response, HelperError> {
        self.call(&Request::Ping)
    }

    pub fn send(
        &self,
        routes: &crate::runtime::routes::RouteTable,
        generation: u64,
    ) -> ApplyOutcome {
        match self.apply(generation, routes.as_slice()) {
            Ok(Response::Applied) => ApplyOutcome::Applied,
            Ok(Response::Error { message }) => ApplyOutcome::HelperRejected(message),
            Ok(other) => ApplyOutcome::HelperRejected(format!("{other:?}")),
            Err(HelperError::Connect { source, .. }) => {
                ApplyOutcome::HelperUnavailable(format!("{source}; routes pending"))
            }
            Err(e) => ApplyOutcome::HelperRejected(e.to_string()),
        }
    }

    pub fn apply(&self, generation: u64, routes: &[Route]) -> Result<Response, HelperError> {
        self.call(&Request::Apply {
            generation,
            routes: routes.to_vec(),
        })
    }

    fn call(&self, request: &Request) -> Result<Response, HelperError> {
        let wire = request.encode()?;
        let mut stream =
            UnixStream::connect(&self.socket).map_err(|source| HelperError::Connect {
                path: self.socket.clone(),
                source,
            })?;
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(10)))
            .map_err(HelperError::Io)?;
        stream.write_all(wire.as_bytes()).map_err(HelperError::Io)?;
        stream.flush().map_err(HelperError::Io)?;

        let mut response = String::new();
        BufReader::new(&stream)
            .read_line(&mut response)
            .map_err(HelperError::Io)?;
        let mut tail = String::new();
        BufReader::new(&stream)
            .read_line(&mut tail)
            .map_err(HelperError::Io)?;
        response.push_str(&tail);
        Ok(Response::decode(&response)?)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum HelperError {
    #[error("cannot connect to helper socket {}: {source}", path.display())]
    Connect {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("helper io: {0}")]
    Io(#[source] std::io::Error),
    #[error(transparent)]
    Encode(#[from] EncodeError),
    #[error(transparent)]
    Decode(#[from] DecodeError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyOutcome {
    Applied,
    HelperUnavailable(String),
    HelperRejected(String),
}

impl HelperClient {
    pub fn apply_or_report(&self, generation: u64, routes: &[Route]) -> (ApplyOutcome, Vec<Route>) {
        match self.apply(generation, routes) {
            Ok(Response::Applied) => (ApplyOutcome::Applied, Vec::new()),
            Ok(Response::Error { message }) => (ApplyOutcome::HelperRejected(message), Vec::new()),
            Ok(other) => (
                ApplyOutcome::HelperRejected(format!("{other:?}")),
                Vec::new(),
            ),
            Err(HelperError::Connect { source, .. }) => (
                ApplyOutcome::HelperUnavailable(format!("{source}; routes pending")),
                routes.to_vec(),
            ),
            Err(e) => (ApplyOutcome::HelperRejected(e.to_string()), Vec::new()),
        }
    }
}
