//! Route descriptors with the access policy as data, and one dispatcher that
//! applies it. Handlers receive [`Ctx`], whose session was validated by the
//! dispatcher; they never call a guard themselves.
//!
//! This is the decorator seam: a route's `Access` is the decorator, composed by
//! the dispatcher once. Feature modules contribute routes through
//! `pub(crate) fn routes()`, so adding an endpoint does not edit a central
//! match. The legacy dispatcher still serves routes not yet moved here; as each
//! feature migrates, its old arms are deleted.

use crate::auth::Role;
use crate::context::{Api, Session};
use crate::handler::auth::{require_page, require_page_csrf};
use crate::handler::{settle, Guarded};
use crate::transport::{Request, Response};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Method {
    Get,
    Post,
}

impl Method {
    fn matches(self, method: &str) -> bool {
        matches!(
            (self, method),
            (Method::Get, "GET") | (Method::Post, "POST")
        )
    }
}

/// The path shape: an exact path, or one segment between a prefix and suffix
/// (`/admin/users/:name/delete`).
#[derive(Debug, Clone, Copy)]
pub(crate) enum Pattern {
    Exact(&'static str),
    One {
        prefix: &'static str,
        suffix: &'static str,
    },
}

impl Pattern {
    pub(crate) const fn exact(path: &'static str) -> Self {
        Pattern::Exact(path)
    }

    pub(crate) const fn one(prefix: &'static str, suffix: &'static str) -> Self {
        Pattern::One { prefix, suffix }
    }

    fn matches<'a>(&self, path: &'a str) -> Hit<'a> {
        let path = normalize(path);
        match self {
            Pattern::Exact(want) => {
                if path == *want {
                    Hit::Exact
                } else {
                    Hit::No
                }
            }
            Pattern::One { prefix, suffix } => {
                let Some(rest) = path.strip_prefix(prefix) else {
                    return Hit::No;
                };
                let Some(name) = rest.strip_suffix(suffix) else {
                    return Hit::No;
                };
                if name.is_empty() || name.contains('/') {
                    Hit::No
                } else {
                    Hit::Capture(name)
                }
            }
        }
    }
}

/// One trailing slash is ignored, so `/admin/users/` and `/admin/users` are the
/// same route instead of two aliases.
enum Hit<'a> {
    No,
    Exact,
    Capture(&'a str),
}

fn normalize(path: &str) -> &str {
    if path.len() > 1 {
        path.strip_suffix('/').unwrap_or(path)
    } else {
        path
    }
}

/// A guarded handler. The dispatcher has already validated the session; a
/// handler that needs the actor asks for it with `?` and answers 500 if the
/// route were ever misdeclared (it cannot be, by construction).
pub(crate) type Handler = fn(&Ctx<'_>) -> Guarded;

/// What a handler sees: the request, the validated session (if guarded), the
/// captured path segment.
pub(crate) struct Ctx<'a> {
    pub api: &'a Api,
    pub request: &'a Request,
    capture: Option<&'a str>,
    session: Option<Session>,
}

impl<'a> Ctx<'a> {
    /// The actor this route was guarded for. `Err` is an internal invariant
    /// violation, never an authorization decision.
    pub(crate) fn session(&self) -> Result<&Session, Response> {
        self.session
            .as_ref()
            .ok_or_else(|| Response::error(500, "route is not guarded"))
    }

    /// The `:name` segment of a `Pattern::One` route.
    pub(crate) fn param(&self) -> Result<&'a str, Response> {
        self.capture
            .ok_or_else(|| Response::error(500, "route capture missing"))
    }
}

pub(crate) struct Route {
    method: Method,
    pattern: Pattern,
    role: Role,
    handler: Handler,
}

impl Route {
    pub(crate) fn page(method: Method, pattern: Pattern, role: Role, handler: Handler) -> Self {
        Route {
            method,
            pattern,
            role,
            handler,
        }
    }

    fn run(&self, api: &Api, request: &Request, capture: Option<&str>) -> Response {
        let checked = if request.method == "GET" {
            require_page(api, request, self.role)
        } else {
            require_page_csrf(api, request, self.role)
        };
        let session = match checked {
            Ok(session) => session,
            Err(denial) => return denial,
        };
        let ctx = Ctx {
            api,
            request,
            capture,
            session: Some(session),
        };
        settle((self.handler)(&ctx))
    }
}

pub(crate) struct Router {
    routes: Vec<Route>,
}

impl Router {
    pub(crate) fn new() -> Self {
        Router { routes: Vec::new() }
    }

    pub(crate) fn extend(&mut self, routes: Vec<Route>) {
        self.routes.extend(routes);
    }

    fn dispatch(&self, api: &Api, request: &Request) -> Option<Response> {
        let mut path_known = false;
        for route in &self.routes {
            let capture = match route.pattern.matches(&request.path) {
                Hit::No => continue,
                Hit::Exact => None,
                Hit::Capture(name) => Some(name),
            };
            path_known = true;
            if !route.method.matches(&request.method) {
                continue;
            }
            return Some(route.run(api, request, capture));
        }
        if path_known {
            Some(Response::error(405, "method not allowed"))
        } else {
            None
        }
    }
}

static ROUTES: std::sync::LazyLock<Router> = std::sync::LazyLock::new(|| {
    let mut router = Router::new();
    router.extend(crate::handler::users::routes());
    router.extend(crate::handler::registries::routes());
    router.extend(crate::handler::audit::routes());
    router
});

/// Dispatch a request to a migrated route. `None` means no route in this table
/// knows the path; the legacy dispatcher continues.
pub(crate) fn dispatch(api: &Api, request: &Request) -> Option<Response> {
    ROUTES.dispatch(api, request)
}
