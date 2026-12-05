use serde::Deserialize;

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    Generic,
    Go,
    Rust,
    Bun,
    Node,
    Python,
    Elixir,
    Jvm,
}

impl Profile {
    pub const ALL: [Profile; 8] = [
        Profile::Generic,
        Profile::Go,
        Profile::Rust,
        Profile::Bun,
        Profile::Node,
        Profile::Python,
        Profile::Elixir,
        Profile::Jvm,
    ];

    pub fn mem_floor_mib(self) -> u32 {
        match self {
            Profile::Generic | Profile::Bun | Profile::Node | Profile::Python => 128,
            Profile::Go | Profile::Rust => 64,
            Profile::Elixir => 256,
            Profile::Jvm => 512,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Profile::Generic => "generic",
            Profile::Go => "go",
            Profile::Rust => "rust",
            Profile::Bun => "bun",
            Profile::Node => "node",
            Profile::Python => "python",
            Profile::Elixir => "elixir",
            Profile::Jvm => "jvm",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Profile::Generic => "Generic container",
            Profile::Go => "Go binary",
            Profile::Rust => "Rust binary",
            Profile::Bun => "Bun runtime",
            Profile::Node => "Node.js runtime",
            Profile::Python => "Python runtime",
            Profile::Elixir => "Elixir / BEAM",
            Profile::Jvm => "JVM / Java",
        }
    }
}
