use crate::providers::error::ProviderError;
use crate::providers::response::ChatResponse;
use crate::server::ChatRequest;
use reqwest::Client;
use reqwest::StatusCode;

pub struct ProviderClient {
    client: Client,
    api_key: String,
    base_url: String,
}

impl ProviderClient {
    pub fn new(api_key: String, base_url: String) -> Self {
        Self {
            client: Client::new(),
            api_key,
            base_url,
        }
    }

    //suppose base url is https://provider.example/v1
    // result bcomes https://provider.example/v1/chat/completions
    pub(crate) fn build_chat_request(
        &self,
        request: &ChatRequest,
    ) -> Result<reqwest::Request, reqwest::Error> {
        let url = format!("{}/chat/completions", self.base_url.trim_end_matches('/'));

        //Method	Purpose
        //.post(url)	Creates a POST request builder
        //.bearer_auth()	Adds the API authentication header
        //.json()	Converts our Rust struct into a JSON request body
        //.build()	Produces the finished HTTP request
        return self
            .client
            .post(url)
            .bearer_auth(&self.api_key)
            .json(request)
            .build();
    }

    pub(crate) async fn send_chat_request(
        &self,
        request: &ChatRequest,
    ) -> Result<reqwest::Response, ProviderError> {
        /*let http_request = self.build_chat_request(request)?; // to err or not to err
        return self.client.execute(http_request).await; // alr produces the error type
        //Successful response — 200	Ok(response)
        //Invalid API key — 401	Ok(response)
        //Rate limited — 429	Ok(response)
        //Provider internal error — 500	Ok(response)
        //Connection refused	Err(error)
        //DNS resolution failure	Err(error)*/

        let http_request = self
            .build_chat_request(request)
            .map_err(ProviderError::RequestFailed)?;
        let response = self
            .client
            .execute(http_request)
            .await
            .map_err(ProviderError::RequestFailed)?;

        return Self::handle_response(response);
    }

    pub(crate) fn handle_response(
        response: reqwest::Response,
    ) -> Result<reqwest::Response, ProviderError> {
        let status = response.status();

        if status.is_success() {
            return Ok(response);
        }

        if status.is_server_error() {
            return Err(ProviderError::ServerError);
        }

        if status == StatusCode::UNAUTHORIZED {
            return Err(ProviderError::AuthenticationFailed);
        }

        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(ProviderError::RateLimited);
        }

        return Err(ProviderError::UnexpectedStatus(status.as_u16()));
    }

    pub(crate) async fn complete_chat(
        &self,
        request: &ChatRequest,
    ) -> Result<ChatResponse, ProviderError> {
        let response = self.send_chat_request(request).await?;

        let body = response
            .json::<ChatResponse>()
            .await
            .map_err(ProviderError::InvalidResponse)?;

        if body.choices.is_empty() {
            return Err(ProviderError::EmptyChoices);
        }

        return Ok(body);
    }
}
