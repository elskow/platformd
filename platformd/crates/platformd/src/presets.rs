use crate::appform::{AppForm, VolumeForm};
use platform_domain::{Health, Kind, Profile};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preset {
    pub id: &'static str,
    pub label: &'static str,
    pub suffix: &'static str,
    pub kind: Kind,
    pub health: Health,
    pub profile: Profile,
    pub port: u16,
    pub mem: &'static str,
    pub cpu: &'static str,
    pub idle_timeout: &'static str,
    pub cold_start_budget: &'static str,
    pub health_path: &'static str,
    pub volume: Option<(&'static str, &'static str)>,
    pub image_hint: &'static str,
    pub env_template: &'static str,
}

pub const POSTGRES: Preset = Preset {
    id: "postgres",
    label: "PostgreSQL",
    suffix: "db",
    kind: Kind::Service,
    health: Health::Tcp,
    profile: Profile::Generic,
    port: 5432,
    mem: "256MiB",
    cpu: "0.25",
    idle_timeout: "10m",
    cold_start_budget: "15s",
    health_path: "/healthz",
    volume: Some(("pgdata", "/var/lib/postgresql/data")),
    image_hint: "docker.io/library/postgres:16@sha256:…",
    env_template: "POSTGRES_PASSWORD=\nPOSTGRES_DB=app\n",
};

pub const REDIS: Preset = Preset {
    id: "redis",
    label: "Redis",
    suffix: "cache",
    kind: Kind::Service,
    health: Health::Tcp,
    profile: Profile::Generic,
    port: 6379,
    mem: "128MiB",
    cpu: "0.25",
    idle_timeout: "10m",
    cold_start_budget: "15s",
    health_path: "/healthz",
    volume: Some(("redisdata", "/data")),
    image_hint: "docker.io/library/redis:7@sha256:…",
    env_template: "",
};

pub const NATS: Preset = Preset {
    id: "nats",
    label: "NATS",
    suffix: "mq",
    kind: Kind::Service,
    health: Health::Tcp,
    profile: Profile::Generic,
    port: 4222,
    mem: "128MiB",
    cpu: "0.25",
    idle_timeout: "10m",
    cold_start_budget: "15s",
    health_path: "/healthz",
    volume: None,
    image_hint: "docker.io/library/nats:2@sha256:…",
    env_template: "",
};

pub const MYSQL: Preset = Preset {
    id: "mysql",
    label: "MySQL",
    suffix: "mysql",
    kind: Kind::Service,
    health: Health::Tcp,
    profile: Profile::Generic,
    port: 3306,
    mem: "256MiB",
    cpu: "0.25",
    idle_timeout: "10m",
    cold_start_budget: "15s",
    health_path: "/healthz",
    volume: Some(("mysqldata", "/var/lib/mysql")),
    image_hint: "docker.io/library/mysql:8@sha256:…",
    env_template: "MYSQL_ROOT_PASSWORD=\nMYSQL_DATABASE=app\n",
};

pub const MONGO: Preset = Preset {
    id: "mongo",
    label: "MongoDB",
    suffix: "mongo",
    kind: Kind::Service,
    health: Health::Tcp,
    profile: Profile::Generic,
    port: 27017,
    mem: "256MiB",
    cpu: "0.25",
    idle_timeout: "10m",
    cold_start_budget: "15s",
    health_path: "/healthz",
    volume: Some(("mongodata", "/data/db")),
    image_hint: "docker.io/library/mongo:7@sha256:…",
    env_template: "MONGO_INITDB_ROOT_USERNAME=admin\nMONGO_INITDB_ROOT_PASSWORD=\n",
};

pub const RABBITMQ: Preset = Preset {
    id: "rabbitmq",
    label: "RabbitMQ",
    suffix: "amqp",
    kind: Kind::Service,
    health: Health::Tcp,
    profile: Profile::Generic,
    port: 5672,
    mem: "256MiB",
    cpu: "0.25",
    idle_timeout: "10m",
    cold_start_budget: "15s",
    health_path: "/healthz",
    volume: Some(("rabbitdata", "/var/lib/rabbitmq")),
    image_hint: "docker.io/library/rabbitmq:3@sha256:…",
    env_template: "RABBITMQ_DEFAULT_PASS=\n",
};

pub const PRESETS: &[Preset] = &[POSTGRES, MYSQL, MONGO, REDIS, NATS, RABBITMQ];

pub fn find(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|preset| preset.id == id)
}

pub fn to_form(preset: &Preset, name: String) -> AppForm {
    AppForm {
        name,
        kind: preset.kind.label().to_string(),
        health: preset.health.label().to_string(),
        links: String::new(),
        deployment: String::new(),
        profile: preset.profile.label().to_string(),
        image: String::new(),
        port: preset.port.to_string(),
        mem: preset.mem.to_string(),
        cpu: preset.cpu.to_string(),
        idle_timeout: preset.idle_timeout.to_string(),
        cold_start_budget: preset.cold_start_budget.to_string(),
        health_path: preset.health_path.to_string(),
        env_file: false,
        volumes: preset
            .volume
            .iter()
            .map(|(name, path)| VolumeForm {
                name: name.to_string(),
                path: path.to_string(),
            })
            .collect(),
        backup_hour: String::new(),
        backup_keep: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_decodes_and_passes_validation() {
        for preset in PRESETS {
            let mut form = to_form(preset, format!("shop-{}", preset.suffix));
            assert!(form.image.is_empty(), "presets never default an image");
            form.image = format!(
                "example.com/shop/{}:1@sha256:727b8f089e1dcc9219d625dde601d3a07fee939c27e1e94e69d982048766b8b5",
                preset.id
            );
            let app = form.to_app().expect("preset decodes");
            assert!(app.port.fits(app.kind), "{} port fits its kind", preset.id);
            platform_domain::check_app(&app).expect("preset passes check_app");
        }
    }

    #[test]
    fn presets_stay_in_picker_order() {
        let ids = PRESETS.iter().map(|preset| preset.id).collect::<Vec<_>>();
        assert_eq!(
            ids,
            ["postgres", "mysql", "mongo", "redis", "nats", "rabbitmq"]
        );
    }
}
