use super::catalog;
use super::client::ProviderClient;
use super::config::ProviderConfig;
use super::error::ProviderError;
use crate::server::ChatRequest;
use axum::{Router, http::header::CONTENT_TYPE, routing::post};
use reqwest::StatusCode;
use serde_json::{Value, json};
use tokio::net::TcpListener;

fn sample_body() -> Value {
    json!({
        "model": "DeepSeek-V3",
        "messages": [
            {"role": "system", "content": "Be brief."},
            {"role": "user", "content": "Explain black holes"}
        ],
        "max_tokens": 128
    })
}

fn sample_request() -> ChatRequest {
    serde_json::from_value(sample_body()).unwrap()
}

#[test]
fn builds_authenticated_json_post_with_one_slash() {
    for base in [
        "https://provider.example/v1",
        "https://provider.example/v1/",
    ] {
        let client = ProviderClient::new("fake-key".into(), base.into());
        let request = client.build_chat_request(&sample_request()).unwrap();

        assert_eq!(request.method(), reqwest::Method::POST);
        assert_eq!(
            request.url().as_str(),
            "https://provider.example/v1/chat/completions"
        );
        assert_eq!(request.headers()["authorization"], "Bearer fake-key");
        assert_eq!(request.headers()["content-type"], "application/json");
        let bytes = request.body().unwrap().as_bytes().unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(bytes).unwrap(),
            sample_body()
        );
    }
}

// Port 0 lets the OS pick a free port for each test.
async fn mock_provider(
    status: StatusCode,
    body: String,
) -> (ProviderClient, tokio::task::JoinHandle<()>) {
    let app = Router::new().route(
        "/v1/chat/completions",
        post(move || async move { (status, [(CONTENT_TYPE, "application/json")], body) }),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let client = ProviderClient::new("fake-key".into(), format!("http://{address}/v1"));
    (client, server)
}

async fn send_to_mock(status: StatusCode) -> Result<reqwest::Response, ProviderError> {
    let (client, server) = mock_provider(status, json!({"id": "mock-reply"}).to_string()).await;
    let result = client.send_chat_request(&sample_request()).await;
    server.abort();
    result
}

#[tokio::test]
async fn success_preserves_status_and_body() {
    for status in [StatusCode::OK, StatusCode::CREATED] {
        let response = send_to_mock(status).await.unwrap();
        assert_eq!(response.status(), status);
        assert_eq!(
            response.json::<Value>().await.unwrap(),
            json!({"id": "mock-reply"})
        );
    }
}

#[tokio::test]
async fn unauthorized_is_authentication_failed() {
    let result = send_to_mock(StatusCode::UNAUTHORIZED).await;
    assert!(matches!(result, Err(ProviderError::AuthenticationFailed)));
}

#[tokio::test]
async fn too_many_requests_is_rate_limited() {
    let result = send_to_mock(StatusCode::TOO_MANY_REQUESTS).await;
    assert!(matches!(result, Err(ProviderError::RateLimited)));
}

#[tokio::test]
async fn server_failures_are_classified_as_server_errors() {
    for status in [
        StatusCode::INTERNAL_SERVER_ERROR,
        StatusCode::SERVICE_UNAVAILABLE,
    ] {
        let result = send_to_mock(status).await;
        assert!(matches!(result, Err(ProviderError::ServerError)));
    }
}

#[tokio::test]
async fn unexpected_status_preserves_the_code() {
    let result = send_to_mock(StatusCode::BAD_REQUEST).await;
    assert!(matches!(result, Err(ProviderError::UnexpectedStatus(400))));
}

#[tokio::test]
async fn invalid_url_preserves_the_builder_error() {
    let client = ProviderClient::new("fake-key".into(), "invalid URL".into());
    let result = client.send_chat_request(&sample_request()).await;
    assert!(matches!(result, Err(ProviderError::RequestFailed(err)) if err.is_builder()));
}

#[tokio::test]
async fn dropped_connection_is_a_request_failure() {
    // Accept the connection, then close it without returning an HTTP response.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        drop(stream);
    });
    let client = ProviderClient::new("fake-key".into(), format!("http://{address}/v1"));
    let result = client.send_chat_request(&sample_request()).await;
    server.await.unwrap();
    assert!(matches!(result, Err(ProviderError::RequestFailed(_))));
}

#[tokio::test]
#[ignore = "Requires a live Groq API key"]
async fn live_groq_inference() {
    let endpoint = catalog::groq_gpt_oss_20b();
    let config = ProviderConfig::new(
        String::from("Groq"),
        String::from("https://api.groq.com/openai/v1"),
        String::from("GROQ_API_KEY"),
    );

    let client = config.build_client().unwrap();

    let request: ChatRequest = serde_json::from_value(json!({
        "model": "openai/gpt-oss-20b",
        "messages": [
            {
                "role": "user",
                "content": "Explain inference routing in two sentences."
            }
        ],
        "max_tokens": 500
    }))
    .unwrap();

    let start = std::time::Instant::now();
    let body = client
        .complete_chat(&request)
        .await
        .expect("Groq inference failed");

    let elapsed = start.elapsed();
    println!("End-to-end latency: {:.2?}", elapsed);

    match body.content() {
        Some(text) => println!("Response: {}", text),
        None => println!("No content returned"),
    }

    match body.usage.as_ref() {
        Some(usage) => {
            println!("Input tokens: {}", usage.prompt_tokens);
            println!("Output tokens: {}", usage.completion_tokens);
            println!("Total tokens: {}", usage.total_tokens);
            println!("Reasoning tokens: {:?}", usage.reasoning_tokens());
            println!("Non-reasoning tokens: {:?}", usage.non_reasoning_tokens());

            let cost_pico =
                endpoint.estimated_cost_pico(usage.prompt_tokens, usage.completion_tokens);
            let cost_usd = cost_pico as f64 / 1_000_000_000_000.0;
            println!("Inference cost: ${:.8}", cost_usd);
        }
        None => {
            println!("Token usage unavailable");
        }
    }

    assert_eq!(body.model, "openai/gpt-oss-20b");
    assert!(!body.choices.is_empty());
}

mod registry;
mod response;
