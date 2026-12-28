#[derive(Debug)]
pub enum ProviderError {
    AuthenticationFailed,
    RateLimited,
    ServerError,
    UnexpectedStatus(u16), // allows enum variants to cntain data
    RequestFailed(reqwest::Error),
}

#[derive(Debug)]
pub enum ConfigError {
    MissingApiKey,
    EmptyApiKey,
    InvalidUnicode,
}
