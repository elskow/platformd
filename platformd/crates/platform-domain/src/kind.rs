use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Web,
    Service,
    Job,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Web => "web",
            Kind::Service => "service",
            Kind::Job => "job",
        }
    }

    pub fn socket_activated(self) -> bool {
        matches!(self, Kind::Web)
    }

    pub fn serves_traffic(self) -> bool {
        matches!(self, Kind::Web)
    }

    pub fn overhead_mib(self) -> u32 {
        match self {
            Kind::Web => 16,
            Kind::Service => 8,
            Kind::Job => 4,
        }
    }

    pub fn accepts_health(self, health: Health) -> bool {
        matches!(
            (self, health),
            (Kind::Web, Health::Http)
                | (Kind::Service, Health::Tcp | Health::None)
                | (Kind::Job, Health::None)
        )
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
pub enum Health {
    #[default]
    Http,
    Tcp,
    None,
}

impl Health {
    pub fn label(&self) -> &'static str {
        match self {
            Health::Http => "http",
            Health::Tcp => "tcp",
            Health::None => "none",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_web_workload_sleeps_services_do_not() {
        assert!(Kind::Web.socket_activated());
        assert!(!Kind::Service.socket_activated());
        assert!(!Kind::Job.socket_activated());
    }

    #[test]
    fn only_web_gets_a_public_route() {
        assert!(Kind::Web.serves_traffic());
        assert!(!Kind::Service.serves_traffic());
        assert!(!Kind::Job.serves_traffic());
    }

    #[test]
    fn a_web_workload_pays_for_its_bridge() {
        assert!(Kind::Web.overhead_mib() > Kind::Service.overhead_mib());
    }

    #[test]
    fn overhead_is_the_measured_bridge_plus_conmon_cost() {
        assert_eq!(Kind::Web.overhead_mib(), 16);
        assert_eq!(Kind::Service.overhead_mib(), 8);
    }
}
