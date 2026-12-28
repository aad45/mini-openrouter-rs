#[derive(Debug)]
pub enum ProviderError {
    AuthenticationFailed,
    RateLimited,
    ServerError,
    UnexpectedStatus(u16), // allows enum variants to cntain data
    RequestFailed(reqwest::Error),
}
