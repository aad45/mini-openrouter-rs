use crate::providers::client::ProviderClient;
use crate::providers::config::ProviderConfig;
use crate::providers::error::ConfigError;
use std::collections::HashMap;

pub struct ProviderRegistry {
    clients: HashMap<String, ProviderClient>,
}

impl ProviderRegistry {
    pub fn new() -> Self {
        Self {
            clients: HashMap::new(),
        }
    }

    pub fn register(&mut self, config: &ProviderConfig) -> Result<(), ConfigError> {
        let name = config.name().to_string();
        let client = config.build_client()?;

        self.clients.insert(name, client);

        return Ok(());
    }

    pub fn get(&self, name: &str) -> Option<&ProviderClient> {
        return self.clients.get(name);
    }

    pub fn len(&self) -> usize {
        return self.clients.len();
    }

    pub fn is_empty(&self) -> bool {
        return self.clients.is_empty();
    }

    pub fn contains(&self, name: &str) -> bool {
        return self.clients.contains_key(name);
    }
}
