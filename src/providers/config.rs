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
}
