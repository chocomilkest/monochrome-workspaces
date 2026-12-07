use cosmic::cosmic_config::{self, cosmic_config_derive::CosmicConfigEntry, CosmicConfigEntry};

#[derive(Debug, Clone, CosmicConfigEntry, Eq, PartialEq)]
#[version = 1]
pub struct Config {
    pub scroll_delay_ms: u32
}

impl Default for Config {
    fn default() -> Self {
        Self {
            scroll_delay_ms: 150
        }
    }
}
