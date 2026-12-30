use platform_domain::Name;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ContractError {
    #[error("contract version {got}, want 1")]
    BadVersion { got: u32 },
    #[error("contract declares {got} components, want 1-24")]
    ComponentCount { got: usize },
    #[error("invalid component name {component:?}")]
    BadComponent { component: String },
    #[error("app name {component} is invalid: {source}")]
    BadName {
        component: String,
        source: platform_domain::NameError,
    },
    #[error("{component}: {message}")]
    BadImage { component: String, message: String },
    #[error("{component}: declare either image or build")]
    MissingSource { component: String },
    #[error("{component}: declare image or build, not both")]
    TwoSources { component: String },
    #[error("{component}: invalid build output {output:?}")]
    BadBuildOutput { component: String, output: String },
    #[error("{component}: build image has not been resolved")]
    MissingImage { component: String },
    #[error("{component}: links to unknown component {link:?}")]
    BadLink { component: String, link: String },
    #[error("{component}: service and job components must declare port")]
    MissingPort { component: String },
    #[error("web port {port} outside 8100-8199")]
    OutsidePool { port: u16 },
    #[error("port for life: {name} was assigned {recorded}, spec says {requested}")]
    PortChanged {
        name: Name,
        recorded: u16,
        requested: u16,
    },
    #[error("port {port} is already allocated")]
    PortTaken { port: u16 },
    #[error("no free web port in 8100-8199")]
    PoolExhausted,
    #[error("{component}: {name} is not a valid env var name")]
    BadEnvName { component: String, name: String },
    #[error("{component}: {name} is reserved")]
    ReservedEnvName { component: String, name: String },
}
