use crate::providers::error::ProviderError;
use crate::providers::registry::ProviderRegistry;
use crate::routing::endpoint::Endpoint;
use crate::routing::error::RoutingError;
use crate::routing::request::Request;
use crate::routing::router::Router as InferenceRouter;
use crate::routing::strategy::Strategy;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router, extract::State, routing::get};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;

#[derive(Clone)]
struct AppState {
    router: Arc<Mutex<InferenceRouter>>,
    providers: Arc<ProviderRegistry>,
}

// async produces a future
// &str reference to string data
// 'static = referenced data is valid for the entire programs lifetime

// we're asking Rust to generate serialization functionality.
#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    registered_endpoints: usize,
    available_endpoints: usize,
    registered_clients: usize,
}

#[derive(Serialize)]
struct RoutingResponse {
    model: String,
    provider: String,
    estimated_input_tokens: u32,
    max_output_tokens: u32,
    estimated_cost_usd: f64, // double
}

#[derive(Deserialize, Serialize)]
struct ChatMessage {
    role: String,
    content: String,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct ChatRequest {
    // crate makes it accesble anywehre within this crate
    model: String,
    messages: Vec<ChatMessage>,
    max_tokens: u32,
}

impl ChatRequest {
    fn estimate_input_tokens(&self) -> u32 {
        let mut token_counter: usize = 0;

        for message in &self.messages {
            let characters = message.content.chars().count();
            let estimated = characters.div_ceil(4); // assuming for now each token is 4 chars, need to change mdoel dependant later

            token_counter += estimated;
        }

        return u32::try_from(token_counter).unwrap_or(u32::MAX); // return the maximum value if conversion fails
    }

    fn to_routing_request(&self) -> Request {
        let input_tokens = self.estimate_input_tokens();

        return Request::new(self.model.clone(), input_tokens, self.max_tokens);
    }
}

#[derive(Serialize)]
struct ModelInfo {
    id: String,
    object: &'static str,
}

#[derive(Serialize)]
struct ModelsResponse {
    object: &'static str,
    data: Vec<ModelInfo>,
}

async fn list_models(State(state): State<AppState>) -> Result<Json<ModelsResponse>, StatusCode> {
    let models = match state.router.lock() {
        Ok(guard) => guard.list_models(),
        Err(_) => return Err(StatusCode::INTERNAL_SERVER_ERROR),
    };
    let mut data: Vec<ModelInfo> = Vec::new();

    for model in models {
        let model_info = ModelInfo {
            id: model,
            object: "model",
        };
        data.push(model_info);
    }

    return Ok(Json(ModelsResponse {
        object: "list",
        data: data,
    }));
}

async fn health(State(state): State<AppState>) -> Result<Json<HealthResponse>, StatusCode> {
    let response = match state.router.lock() {
        Ok(guard) => HealthResponse {
            status: "ok",
            registered_endpoints: guard.endpoint_count(),
            available_endpoints: guard.available_endpoint_count(),
            registered_clients: state.providers.len(),
        },
        Err(_) => return Err(StatusCode::INTERNAL_SERVER_ERROR),
    };

    return Ok(Json(response));
}

fn select_endpoint(state: &AppState, request: &Request) -> Result<Endpoint, StatusCode> {
    let mut guard = match state.router.lock() {
        Ok(guard) => guard,
        Err(_) => return Err(StatusCode::INTERNAL_SERVER_ERROR),
    };

    match guard.route(request, &Strategy::Cheapest) {
        Ok(endpoint) => return Ok(endpoint.clone()),

        Err(RoutingError::ModelNotFound) => {
            return Err(StatusCode::NOT_FOUND);
        }
        Err(RoutingError::ContextLengthExceeded) => {
            return Err(StatusCode::BAD_REQUEST);
        }
        Err(RoutingError::NoEndpoints) => {
            return Err(StatusCode::SERVICE_UNAVAILABLE);
        }
        Err(RoutingError::NoAvailableProviders) => {
            return Err(StatusCode::SERVICE_UNAVAILABLE);
        }
    }
}

async fn chat_completion(
    State(state): State<AppState>,
    Json(request): Json<ChatRequest>,
) -> Result<Response, StatusCode> {
    let routing_request = request.to_routing_request();

    let endpoint = select_endpoint(&state, &routing_request)?;
    let client = state.providers.get(endpoint.provider()); // Option<&ProviderClient>

    if !state.providers.is_empty() && client.is_none() {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }

    if let Some(client) = client {
        let response = match client.complete_chat(&request).await {
            Ok(response) => response,

            Err(ProviderError::RateLimited) => {
                return Err(StatusCode::TOO_MANY_REQUESTS);
            }

            Err(_) => {
                return Err(StatusCode::BAD_GATEWAY);
            }
        };

        return Ok(Json(response).into_response());
    }

    let input_tokens = routing_request.input_tokens();
    let output_tokens = routing_request.max_output_tokens();

    let cost = endpoint.estimated_cost_pico(input_tokens, output_tokens);

    return Ok(Json(RoutingResponse {
        model: request.model,
        provider: String::from(endpoint.provider()),
        estimated_input_tokens: input_tokens,
        max_output_tokens: output_tokens,
        estimated_cost_usd: cost as f64 / 1_000_000_000_000.0,
    })
    .into_response());
}

// Build the same HTTP routes for the TCP server and in-process tests.
pub fn build_app(router: Arc<Mutex<InferenceRouter>>, providers: ProviderRegistry) -> Router {
    let state = AppState {
        router,
        providers: Arc::new(providers),
    };

    Router::new()
        .route("/health", get(health))
        .route("/v1/models", get(list_models))
        .route("/v1/chat/completions", post(chat_completion))
        .with_state(state)
}

// function has three responsibilities
// 1. Define which HTTP requests our server understands
// 2. Open a network port to receive connections
// 3. Start accepting and processing requests

pub async fn run(router: InferenceRouter, providers: ProviderRegistry) -> std::io::Result<()> {
    /*
    // Result<(), std::io::Error>

    let app = Router::new().route("/health", get(health)); // Creates an empty Axum HTTP router
    let listener = TcpListener::bind("127.0.0.1:8080").await?; // transmission control protocol

    // bind asks the operating system to associate a network socket with that IP address and port


    let future = TcpListener::bind("127.0.0.1:8080");

    let result = future.await;

    let listener = match result {
        Ok(listener) => listener,
        Err(error) => return Err(error),
    };


    axum::serve(listener, app).await*/

    let app = build_app(Arc::new(Mutex::new(router)), providers);
    let listener = TcpListener::bind("127.0.0.1:8080").await?;

    axum::serve(listener, app).await
}
