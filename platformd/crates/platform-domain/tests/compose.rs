use platform_domain::compose::import_compose;

#[test]
fn imports_multi_service_compose_with_ports_links_volumes_and_env() {
    let yaml = r#"
name: my-stack
services:
  db:
    image: postgres:16-alpine
    environment:
      POSTGRES_USER: app
      POSTGRES_PASSWORD: ${DB_PASS:-secret}
    volumes:
      - pgdata:/var/lib/postgresql/data
      - ./init.sql:/docker-entrypoint-initdb.d/init.sql
  redis:
    image: redis:7-alpine
    command: ["redis-server", "--appendonly", "yes"]
  api:
    image: ghcr.io/example/api:1
    ports:
      - "8080:3000"
    depends_on:
      - db
      - redis
    environment:
      - DATABASE_URL=postgres://app:secret@db:5432/app
      - REDIS_HOST=redis
    labels:
      - platformd.host=api.helmyl.com
    deploy:
      resources:
        limits:
          memory: 512M
          cpus: "0.5"
    healthcheck:
      test: ["CMD", "curl", "-f", "http://localhost:3000/api/health"]
"#;

    let result = import_compose(yaml, "shop", &[8100], &[], "helmyl.com", 10);
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    assert_eq!(result.deployment_suggestion.as_deref(), Some("my-stack"));
    assert_eq!(result.members.len(), 3);

    let db = result.members.iter().find(|m| m.name == "shop-db").unwrap();
    assert_eq!(db.kind, "service");
    assert_eq!(db.port, "5432");
    assert_eq!(db.mem, "256MiB");
    assert_eq!(db.volumes.len(), 1);
    assert_eq!(db.volumes[0].name, "shop-pgdata");
    assert!(db.env_text.contains("POSTGRES_PASSWORD=secret"));
    assert!(result
        .warnings
        .iter()
        .any(|w| w.message.contains("bind mount")));

    let redis = result
        .members
        .iter()
        .find(|m| m.name == "shop-redis")
        .unwrap();
    assert_eq!(redis.kind, "service");
    assert_eq!(redis.port, "6379");
    assert_eq!(redis.command, "redis-server --appendonly yes");

    let api = result
        .members
        .iter()
        .find(|m| m.name == "shop-api")
        .unwrap();
    assert_eq!(api.kind, "web");
    assert_eq!(api.port, "8101");
    assert_eq!(api.target_port, "3000");
    assert_eq!(api.links, "shop-db, shop-redis");
    assert_eq!(api.mem, "512MiB");
    assert_eq!(api.cpu, "0.5");
    assert_eq!(api.health_path, "/api/health");
    assert!(api.expose_route);
    assert_eq!(api.route_host, "api.helmyl.com");
    assert!(api
        .env_text
        .contains("DATABASE_URL=postgres://app:secret@shop-db:5432/app"));
    assert!(api.env_text.contains("REDIS_HOST=shop-redis"));
}

#[test]
fn reports_build_only_services_and_unsupported_keys() {
    let yaml = r#"
services:
  web:
    build: .
    ports:
      - "8102:80"
    privileged: true
    network_mode: host
"#;
    let result = import_compose(yaml, "demo", &[], &[], "helmyl.com", 10);
    assert_eq!(result.errors.len(), 1);
    assert!(result.errors[0].message.contains("build:"));
    assert!(result
        .warnings
        .iter()
        .any(|w| w.message.contains("privileged")));
    let web = &result.members[0];
    assert_eq!(web.port, "8102");
    assert_eq!(web.target_port, "80");
}

#[test]
fn supports_x_platformd_expose_false_and_warns_on_unresolved_env() {
    let yaml = r#"
services:
  internal-web:
    image: nginx:alpine
    ports:
      - "80"
    environment:
      API_KEY: ${MISSING_KEY}
    x-platformd:
      expose: false
"#;
    let result = import_compose(yaml, "app", &[], &[], "helmyl.com", 10);
    assert_eq!(result.errors, []);
    let web = &result.members[0];
    assert!(!web.expose_route);
    assert!(result
        .warnings
        .iter()
        .any(|w| w.message.contains("MISSING_KEY")));
}

#[test]
fn ignores_published_datastore_ports_and_allows_duplicate_service_ports() {
    let yaml = r#"
services:
  db:
    image: postgres:16-alpine
    ports:
      - "15432:5432"
  cache:
    image: redis:7-alpine
    ports:
      - "16379:6379"
  worker-a:
    image: ghcr.io/acme/worker:1
    expose:
      - "9090"
  worker-b:
    image: ghcr.io/acme/worker:1
    environment:
      PORT: "9090"
"#;
    let result = import_compose(yaml, "stack", &[], &[], "helmyl.com", 10);
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    let by_name = |name: &str| {
        result
            .members
            .iter()
            .find(|member| member.name == format!("stack-{name}"))
            .unwrap()
    };
    let db = by_name("db");
    assert_eq!(db.kind, "service");
    assert_eq!(db.port, "5432");
    assert_eq!(db.target_port, "");
    assert!(result
        .warnings
        .iter()
        .any(|notice| notice.message.contains("Ignored host port 15432")));
    assert_eq!(by_name("cache").kind, "service");
    assert_eq!(by_name("cache").port, "6379");
    assert_eq!(by_name("worker-a").port, "9090");
    assert_eq!(by_name("worker-b").port, "9090");
}

#[test]
fn enforces_max_members_cap() {
    let yaml = r"
services:
  a: { image: nginx:alpine }
  b: { image: nginx:alpine }
  c: { image: nginx:alpine }
";
    let result = import_compose(yaml, "app", &[], &[], "helmyl.com", 2);
    assert!(result
        .errors
        .iter()
        .any(|e| e.message.contains("batch limit")));
}

#[test]
fn infers_service_port_from_port_env_and_rewrites_bare_host_port() {
    let yaml = r#"
services:
  backend:
    image: zimengxiong/excalidash-backend:latest
    environment:
      PORT: "${BACKEND_PORT:-8000}"
  frontend:
    image: zimengxiong/excalidash-frontend:latest
    ports:
      - "8101:8080"
    depends_on:
      - backend
    environment:
      - BACKEND_URL=backend:8000
"#;
    let result = import_compose(yaml, "excalidash", &[], &[], "helmyl.com", 10);
    assert!(result.errors.is_empty(), "{:?}", result.errors);

    let backend = result
        .members
        .iter()
        .find(|m| m.name == "excalidash-backend")
        .unwrap();
    assert_eq!(backend.port, "8000");

    let frontend = result
        .members
        .iter()
        .find(|m| m.name == "excalidash-frontend")
        .unwrap();
    assert_eq!(frontend.env_text, "BACKEND_URL=excalidash-backend:8000");
}
