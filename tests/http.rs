// Exercise the real Axum router, including JSON extraction, state and HTTP responses.
// Run just this suite with `cargo test --test http`.
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header::CONTENT_TYPE};
use axum::response::Response;
use mini_openrouter_rs::providers::registry::ProviderRegistry;
use mini_openrouter_rs::routing::endpoint::Endpoint;
use mini_openrouter_rs::routing::router::Router as InferenceRouter;
use mini_openrouter_rs::server;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tokio::task::JoinSet;
use tower::ServiceExt;

const CHAT: &str = "/v1/chat/completions";
const MODEL: &str = "DeepSeek-V3";

fn endpoint(provider: &str, model: &str, context: u32, input: u64, output: u64) -> Endpoint {
    Endpoint::new(provider.into(), model.into(), context, input, output)
}

fn app_with(endpoints: Vec<Endpoint>) -> Router {
    let mut router = InferenceRouter::new();
    for endpoint in endpoints {
        router.add_endpoint(endpoint);
    }
    server::build_app(Arc::new(Mutex::new(router)), ProviderRegistry::new())
}

fn gateway() -> Router {
    let mut offline = endpoint("Together", MODEL, 64_000, 100_000, 300_000);
    offline.set_available(false);
    app_with(vec![
        endpoint("DeepInfra", MODEL, 32_000, 80_000, 280_000),
        offline,
        endpoint("Groq", "Qwen3", 128_000, 50_000, 200_000),
        endpoint("Fireworks", MODEL, 128_000, 120_000, 400_000),
    ])
}

fn get(path: &str) -> Request<Body> {
    Request::get(path).body(Body::empty()).unwrap()
}

// The current estimator counts "Explain black holes" as five input tokens.
fn chat(model: &str, max_tokens: u32) -> Request<Body> {
    let body = json!({
        "model": model,
        "messages": [{"role": "user", "content": "Explain black holes"}],
        "max_tokens": max_tokens
    });
    post_json(body.to_string())
}

fn post_json(body: String) -> Request<Body> {
    Request::post(CHAT)
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(body))
        .unwrap()
}

async fn send(app: &Router, request: Request<Body>) -> Response {
    app.clone().oneshot(request).await.unwrap()
}

async fn success(app: &Router, request: Request<Body>) -> Value {
    let response = send(app, request).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[CONTENT_TYPE], "application/json");
    let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn health_reports_registered_and_available_counts() {
    assert_eq!(
        success(&gateway(), get("/health")).await,
        json!({
            "status": "ok",
            "registered_endpoints": 4,
            "available_endpoints": 3,
            "registered_clients": 0
        })
    );
}

#[tokio::test]
async fn models_are_unique_in_registration_order_and_include_offline_models() {
    let mut offline = endpoint("C", "Offline-only", 100, 1, 1);
    offline.set_available(false);
    let app = app_with(vec![
        endpoint("A", "Zeta", 100, 1, 1),
        endpoint("B", "Alpha", 100, 1, 1),
        offline,
        endpoint("D", "Zeta", 100, 1, 1),
    ]);
    assert_eq!(
        success(&app, get("/v1/models")).await,
        json!({
            "object": "list",
            "data": [
                {"id": "Zeta", "object": "model"},
                {"id": "Alpha", "object": "model"},
                {"id": "Offline-only", "object": "model"}
            ]
        })
    );
}

#[tokio::test]
async fn empty_gateway_has_an_empty_catalog_and_cannot_route() {
    let app = app_with(vec![]);
    assert_eq!(
        success(&app, get("/v1/models")).await,
        json!({"object":"list","data":[]})
    );
    assert_eq!(
        send(&app, chat(MODEL, 1000)).await.status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
}

#[tokio::test]
async fn chat_returns_provider_token_counts_and_usd_estimate() {
    assert_eq!(
        success(&gateway(), chat(MODEL, 1000)).await,
        json!({
            "model": MODEL,
            "provider": "DeepInfra",
            "estimated_input_tokens": 5,
            "max_output_tokens": 1000,
            "estimated_cost_usd": 0.0002804
        })
    );
}

#[tokio::test]
async fn one_extra_token_changes_provider_and_skips_offline_endpoint() {
    let app = gateway();
    let exact = success(&app, chat(MODEL, 31_995)).await;
    let over = success(&app, chat(MODEL, 31_996)).await;
    assert_eq!(exact["provider"], "DeepInfra");
    assert_eq!(over["provider"], "Fireworks");
    assert_eq!(over["estimated_cost_usd"], 0.012799);
}

#[tokio::test]
async fn cheapest_compares_prices_before_rounding_to_microdollars() {
    // Five input tokens and one output token cost less than one microdollar either way.
    let app = app_with(vec![
        endpoint("First", MODEL, 100, 80_001, 280_000),
        endpoint("Cheaper", MODEL, 100, 80_000, 280_000),
    ]);
    let body = success(&app, chat(MODEL, 1)).await;
    assert_eq!(body["provider"], "Cheaper");
    assert_eq!(body["estimated_cost_usd"], 0.00000068);
}

#[tokio::test]
async fn estimator_counts_unicode_characters_and_rounds_each_message_up() {
    let request = post_json(
        json!({
            "model": MODEL,
            "messages": [
                {"role": "system", "content": "abc🦀"},
                {"role": "user", "content": "a"},
                {"role": "assistant", "content": "b"}
            ],
            "max_tokens": 10
        })
        .to_string(),
    );
    let body = success(&gateway(), request).await;
    assert_eq!(body["estimated_input_tokens"], 3);
    assert_eq!(body["max_output_tokens"], 10);
}

#[tokio::test]
async fn unknown_model_returns_404() {
    assert_eq!(
        send(&gateway(), chat("missing", 100)).await.status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn over_context_limit_returns_400_even_at_u32_max() {
    let app = gateway();
    for limit in [127_996, u32::MAX] {
        assert_eq!(
            send(&app, chat(MODEL, limit)).await.status(),
            StatusCode::BAD_REQUEST
        );
    }
}

#[tokio::test]
async fn no_available_provider_for_requested_model_returns_503() {
    let mut offline = endpoint("Offline", MODEL, 64_000, 100, 100);
    offline.set_available(false);
    let app = app_with(vec![offline, endpoint("Other", "Qwen3", 64_000, 100, 100)]);
    assert_eq!(
        send(&app, chat(MODEL, 100)).await.status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
}

#[tokio::test]
async fn malformed_json_returns_400() {
    let request = post_json("{".into());
    assert_eq!(
        send(&gateway(), request).await.status(),
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn invalid_chat_fields_return_422() {
    let app = gateway();
    for body in [
        json!({"model": MODEL, "messages": []}),
        json!({"model": MODEL, "messages": [{"role": "user"}], "max_tokens": 1}),
        json!({"model": MODEL, "messages": [], "max_tokens": -1}),
    ] {
        let response = send(&app, post_json(body.to_string())).await;
        assert_eq!(
            response.status(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{body}"
        );
    }
}

#[tokio::test]
async fn missing_json_content_type_returns_415() {
    let request = Request::post(CHAT).body(Body::from("{}")).unwrap();
    assert_eq!(
        send(&gateway(), request).await.status(),
        StatusCode::UNSUPPORTED_MEDIA_TYPE
    );
}

#[tokio::test]
async fn get_on_chat_returns_405() {
    assert_eq!(
        send(&gateway(), get(CHAT)).await.status(),
        StatusCode::METHOD_NOT_ALLOWED
    );
}

#[tokio::test]
async fn poisoned_router_returns_500_on_all_routes() {
    let shared = Arc::new(Mutex::new(InferenceRouter::new()));
    let copy = Arc::clone(&shared);
    let result = std::thread::spawn(move || {
        let _guard = copy.lock().unwrap();
        panic!("simulate a failure while the router is locked");
    })
    .join();
    assert!(result.is_err());
    assert!(shared.is_poisoned());
    let app = server::build_app(shared, ProviderRegistry::new());
    for request in [get("/health"), get("/v1/models"), chat(MODEL, 1000)] {
        assert_eq!(
            send(&app, request).await.status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_requests_share_state_without_mixing_responses() {
    let app = gateway();
    let mut jobs = JoinSet::new();
    for i in 0..60 {
        let app = app.clone();
        jobs.spawn(async move {
            match i % 5 {
                0 => assert_eq!(
                    success(&app, chat(MODEL, 1000)).await["provider"],
                    "DeepInfra"
                ),
                1 => assert_eq!(
                    success(&app, chat(MODEL, 32_000)).await["provider"],
                    "Fireworks"
                ),
                2 => assert_eq!(success(&app, chat("Qwen3", 200)).await["provider"], "Groq"),
                3 => assert_eq!(
                    send(&app, chat("missing", 10)).await.status(),
                    StatusCode::NOT_FOUND
                ),
                _ => assert_eq!(
                    success(&app, get("/health")).await["available_endpoints"],
                    3
                ),
            }
        });
    }
    while let Some(result) = jobs.join_next().await {
        result.unwrap();
    }
}
