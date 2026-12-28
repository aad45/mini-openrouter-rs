use crate::providers::client::ProviderClient;
use crate::providers::error::ConfigError;
use std::env;

pub struct ProviderConfig {
    name: String,
    base_url: String,
    api_key_env: String,
}

impl ProviderConfig {
    pub fn new(name: String, base_url: String, api_key_env: String) -> Self {
        Self {
            name,
            base_url,
            api_key_env,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn load_api_key(&self) -> Result<String, ConfigError> {
        let api_key = env::var(&self.api_key_env);

        match api_key {
            Ok(key) => {
                if key.trim().is_empty() {
                    return Err(ConfigError::EmptyApiKey);
                }

                return Ok(key);
            }
            Err(env::VarError::NotPresent) => {
                return Err(ConfigError::MissingApiKey);
            }
            Err(env::VarError::NotUnicode(_)) => {
                return Err(ConfigError::InvalidUnicode);
            }
        }
    }

    pub fn build_client(&self) -> Result<ProviderClient, ConfigError> {
        let api_key = self.load_api_key()?;
        return Ok(ProviderClient::new(api_key, self.base_url.clone()));
    }
}
