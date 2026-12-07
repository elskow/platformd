use axum::{
    routing::{get, post},
    Json, Router,
};
use serde_json::{json, Value};
use tokio::net::TcpListener;

const SHA: &str = "01_234_56789abcdef01_234_56789abcdef01_234_567";

pub(crate) fn router() -> Router {
    Router::new()
        .route("/app", get(app))
        .route("/app/installations", get(installations))
        .route("/app/installations/{id}/access_tokens", post(token))
        .route("/installation/repositories", get(repositories))
        .route("/repos/{owner}/{repo}/branches", get(branches))
        .route("/repos/{owner}/{repo}/branches/{branch}", get(branch))
}

pub(crate) async fn serve(listener: TcpListener) {
    let _ = axum::serve(listener, router()).await;
}

async fn app() -> Json<Value> {
    Json(json!({ "id": 1_234_567, "slug": "platformd-dev" }))
}

async fn installations() -> Json<Value> {
    Json(json!([
        { "id": 424_242, "account": { "login": "acme" } },
        { "id": 515_151, "account": { "login": "acme-org" } }
    ]))
}

async fn token() -> Json<Value> {
    Json(json!({ "token": "ghs_dev_installation_token" }))
}

async fn repositories() -> Json<Value> {
    Json(json!({
        "total_count": 2,
        "repositories": [
            { "full_name": "acme/prospectus", "default_branch": "main" },
            { "full_name": "acme/atlas", "default_branch": "main" }
        ]
    }))
}

async fn branches() -> Json<Value> {
    Json(json!([{ "name": "main" }, { "name": "staging" }]))
}

async fn branch() -> Json<Value> {
    Json(json!({ "commit": { "sha": SHA } }))
}
