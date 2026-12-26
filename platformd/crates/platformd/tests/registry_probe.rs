use platformd::handler::registries::probe;
use platformd::registry::{FetchRequest, FetchResponse};
use std::cell::RefCell;

#[test]
fn probe_exchanges_bearer_token_for_docker_hub() {
    let seen = RefCell::new(Vec::new());
    let fetch = |request: FetchRequest| -> Result<FetchResponse, String> {
        seen.borrow_mut().push(request.clone());
        if request.url.starts_with("https://auth.docker.io/token") {
            assert!(request
                .headers
                .iter()
                .any(|(k, v)| k == "Authorization" && v == "Basic dXNlcjpwYXQ="));
            return Ok(FetchResponse {
                status: 200,
                headers: Vec::new(),
                body: r#"{"token":"hub-tok"}"#.to_string(),
            });
        }
        if request
            .headers
            .iter()
            .any(|(k, v)| k == "Authorization" && v == "Bearer hub-tok")
        {
            return Ok(FetchResponse {
                status: 200,
                headers: Vec::new(),
                body: "{}".to_string(),
            });
        }
        Ok(FetchResponse {
            status: 401,
            headers: vec![(
                "WWW-Authenticate".to_string(),
                "Bearer realm=\"https://auth.docker.io/token\",service=\"registry.docker.io\""
                    .to_string(),
            )],
            body: String::new(),
        })
    };
    probe("docker.io", "dXNlcjpwYXQ=", &fetch).expect("docker.io bearer probe");
    assert_eq!(seen.borrow().len(), 3);
    assert_eq!(seen.borrow()[0].url, "https://registry-1.docker.io/v2/");
    assert_eq!(
        seen.borrow()[1].url,
        "https://auth.docker.io/token?service=registry.docker.io"
    );
}

#[test]
fn probe_rejects_bad_credentials_at_bearer_token_endpoint() {
    let fetch = |request: FetchRequest| -> Result<FetchResponse, String> {
        if request.url.starts_with("https://auth.docker.io/token") {
            return Ok(FetchResponse {
                status: 401,
                headers: Vec::new(),
                body: String::new(),
            });
        }
        Ok(FetchResponse {
            status: 401,
            headers: vec![(
                "WWW-Authenticate".to_string(),
                "Bearer realm=\"https://auth.docker.io/token\",service=\"registry.docker.io\""
                    .to_string(),
            )],
            body: String::new(),
        })
    };
    let error = probe("docker.io", "bad", &fetch).expect_err("rejected");
    assert!(error.contains("rejected"), "{error}");
}

#[test]
fn probe_rejects_insecure_bearer_realm() {
    let fetch = |_: FetchRequest| -> Result<FetchResponse, String> {
        Ok(FetchResponse {
            status: 401,
            headers: vec![(
                "WWW-Authenticate".to_string(),
                "Bearer realm=\"http://auth.example/token\",service=\"x\"".to_string(),
            )],
            body: String::new(),
        })
    };
    let error = probe("example.com", "dXNlcjpwYXNz", &fetch).expect_err("http realm");
    assert!(error.contains("insecure"), "{error}");
}
