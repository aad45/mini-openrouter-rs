use crate::server::ChatRequest;
use reqwest::Client;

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
}
