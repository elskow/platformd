use platform_domain::deployment::groups;
use platform_domain::App;

fn app(name: &str, deployment: Option<&str>) -> App {
    let yaml = format!(
        "name: {name}\nprofile: generic\nimage: r/a@sha256:{}\nport: {}\nhealth: tcp\n{}",
        "a".repeat(64),
        if name.len().is_multiple_of(2) {
            9001
        } else {
            9002
        },
        deployment.map_or_default(|group| format!(
            "deployment: {group}
"
        ))
    );
    let mut app: App = serde_yaml::from_str(&yaml).expect("app");
    if deployment.is_some() {
        app.kind = platform_domain::Kind::Service;
    }
    app
}

#[test]
fn workloads_sharing_a_deployment_are_grouped() {
    let apps = vec![
        app("shop-db", Some("shop")),
        app("shop-cache", Some("shop")),
        app("lonely-app", None),
    ];
    let grouped = groups(&apps);
    assert_eq!(
        grouped.len(),
        1,
        "an ungrouped workload forms no deployment"
    );
    assert_eq!(grouped["shop"].len(), 2);
}
