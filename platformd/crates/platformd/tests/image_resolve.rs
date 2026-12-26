use platformd::registry::resolve::{
    host_of, resolve_auth, resolve_with, FetchRequest, FetchResponse, ResolveError,
};

fn fetched<'a>(
    calls: &'a std::cell::RefCell<Vec<FetchRequest>>,
    status: u16,
    headers: Vec<(&'a str, &'a str)>,
    body: &'a str,
) -> impl Fn(FetchRequest) -> Result<FetchResponse, String> + 'a {
    move |request: FetchRequest| {
        calls.borrow_mut().push(request);
        Ok(FetchResponse {
            status,
            headers: headers
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            body: body.to_string(),
        })
    }
}

#[test]
fn pinned_input_passes_through_untouched() {
    let pinned = "redis:7@sha256:727b8f089e1dcc9219d625dde601d3a07fee939c27e1e94e69d982048766b8b5";
    assert_eq!(resolve_auth(pinned, None).unwrap(), pinned);
}

#[test]
fn direct_manifest_yields_a_pinned_ref() {
    let calls = std::cell::RefCell::new(Vec::new());
    let fetch = fetched(
        &calls,
        200,
        vec![("Docker-Content-Digest", "sha256:abc123")],
        "{}",
    );
    let pinned = resolve_with("redis:7", None, &fetch).unwrap();
    assert_eq!(pinned, "docker.io/library/redis:7@sha256:abc123");
    assert_eq!(calls.borrow().len(), 1);
    assert_eq!(
        calls.borrow()[0].url,
        "https://registry-1.docker.io/v2/library/redis/manifests/7"
    );
}

#[test]
fn bearer_challenge_fetches_a_token_and_retries() {
    let seen: std::cell::RefCell<Vec<String>> = std::cell::RefCell::new(Vec::new());
    let fetch = |request: FetchRequest| -> Result<FetchResponse, String> {
        seen.borrow_mut().push(request.url.clone());
        if request.url.contains("/token") {
            return Ok(FetchResponse {
                status: 200,
                headers: Vec::new(),
                body: r#"{"token":"tok"}"#.to_string(),
            });
        }
        if request.headers.iter().any(|(_, v)| v == "Bearer tok") {
            return Ok(FetchResponse {
                status: 200,
                headers: vec![(
                    "Docker-Content-Digest".to_string(),
                    "sha256:def456".to_string(),
                )],
                body: "{}".to_string(),
            });
        }
        Ok(FetchResponse {
            status: 401,
            headers: vec![(
                "WWW-Authenticate".to_string(),
                "Bearer realm=\"https://auth.docker.io/token\",service=\"registry\",scope=\"repository:library/redis:pull\"".to_string(),
            )],
            body: "{}".to_string(),
        })
    };
    let pinned = resolve_with("redis:7", None, &fetch).unwrap();
    assert_eq!(pinned, "docker.io/library/redis:7@sha256:def456");
    assert_eq!(seen.borrow().len(), 3);
}

#[test]
fn stored_credentials_ride_the_token_request() {
    let seen: std::cell::RefCell<Vec<FetchRequest>> = std::cell::RefCell::new(Vec::new());
    let fetch = |request: FetchRequest| -> Result<FetchResponse, String> {
        seen.borrow_mut().push(request.clone());
        if request.url.contains("/token") {
            return Ok(FetchResponse {
                status: 200,
                headers: Vec::new(),
                body: r#"{"token":"tok"}"#.to_string(),
            });
        }
        if request.headers.iter().any(|(_, v)| v == "Bearer tok") {
            return Ok(FetchResponse {
                status: 200,
                headers: vec![(
                    "Docker-Content-Digest".to_string(),
                    "sha256:def456".to_string(),
                )],
                body: "{}".to_string(),
            });
        }
        Ok(FetchResponse {
            status: 401,
            headers: vec![(
                "WWW-Authenticate".to_string(),
                "Bearer realm=\"https://auth.docker.io/token\",service=\"registry\",scope=\"repository:library/redis:pull\"".to_string(),
            )],
            body: "{}".to_string(),
        })
    };
    let pinned = resolve_with("redis:7", Some("dXNlcjpwYXNz"), &fetch).unwrap();
    assert_eq!(pinned, "docker.io/library/redis:7@sha256:def456");
    let token_call = seen
        .borrow()
        .iter()
        .find(|call| call.url.contains("/token"))
        .expect("token fetch")
        .clone();
    assert!(token_call
        .headers
        .iter()
        .any(|(name, value)| { name == "Authorization" && value == "Basic dXNlcjpwYXNz" }));
}

#[test]
fn host_of_maps_bare_refs_to_docker_io() {
    assert_eq!(host_of("redis:7"), Some("docker.io".to_string()));
    assert_eq!(host_of("ghcr.io/a/b:1"), Some("ghcr.io".to_string()));
    assert_eq!(host_of(":::nope"), None);
}

#[test]
fn unknown_tag_names_the_tag() {
    let calls = std::cell::RefCell::new(Vec::new());
    let fetch = fetched(
        &calls,
        404,
        Vec::new(),
        r#"{"errors":[{"code":"MANIFEST_UNKNOWN","message":"nope"}]}"#,
    );
    let error = resolve_with("redis:nope", None, &fetch).expect_err("unknown tag");
    assert_eq!(error.to_string(), "tag \"nope\" not found on docker.io");
}

#[test]
fn basic_challenge_means_login() {
    let calls = std::cell::RefCell::new(Vec::new());
    let fetch = fetched(
        &calls,
        401,
        vec![("WWW-Authenticate", "Basic realm=\"x\"")],
        "{}",
    );
    let error = resolve_with("quay.io/a/b:1", None, &fetch).expect_err("basic auth");
    assert!(matches!(error, ResolveError::NeedsLogin(_)));
}

#[test]
fn non_https_token_realm_is_rejected() {
    let seen: std::cell::RefCell<Vec<String>> = std::cell::RefCell::new(Vec::new());
    let fetch = |request: FetchRequest| -> Result<FetchResponse, String> {
        seen.borrow_mut().push(request.url);
        Ok(FetchResponse {
            status: 401,
            headers: vec![(
                "WWW-Authenticate".to_string(),
                "Bearer realm=\"http://evil/token\"".to_string(),
            )],
            body: "{}".to_string(),
        })
    };
    let error = resolve_with("redis:7", None, &fetch).expect_err("http realm");
    assert!(matches!(error, ResolveError::NeedsLogin(_)));
    assert_eq!(seen.borrow().len(), 1);
}

#[test]
fn resolved_refs_are_fully_qualified() {
    let calls = std::cell::RefCell::new(Vec::new());
    let fetch = fetched(
        &calls,
        200,
        vec![("Docker-Content-Digest", "sha256:abc123")],
        "{}",
    );
    let docker_hub = resolve_with("zimengxiong/excalidash-backend", None, &fetch).unwrap();
    assert_eq!(
        docker_hub,
        "docker.io/zimengxiong/excalidash-backend:latest@sha256:abc123"
    );
    let ghcr = resolve_with("ghcr.io/elskow/app:1", None, &fetch).unwrap();
    assert_eq!(ghcr, "ghcr.io/elskow/app:1@sha256:abc123");
}
