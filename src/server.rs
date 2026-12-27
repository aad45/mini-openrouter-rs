use crate::routing::router::Router as InferenceRouter;
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router, extract::State, routing::get};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;

// async produces a future
// &str reference to string data
// 'static = referenced data is valid for the entire programs lifetime

// we're asking Rust to generate serialization functionality.
#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    registered_endpoints: usize,
    available_endpoints: usize,
}

#[derive(Deserialize)]
struct ChatMessage {
    role: String,
    content: String,
}

#[derive(Deserialize)]
struct ChatRequest {
    model: String,
    messages: Vec<ChatMessage>,
    max_tokens: u32,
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

async fn list_models(
    State(router): State<Arc<Mutex<InferenceRouter>>>,
) -> Result<Json<ModelsResponse>, StatusCode> {
    let models = match router.lock() {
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

async fn health(
    State(router): State<Arc<Mutex<InferenceRouter>>>,
) -> Result<Json<HealthResponse>, StatusCode> {
    let response = match router.lock() {
        Ok(guard) => HealthResponse {
            status: "ok",
            registered_endpoints: guard.endpoint_count(),
            available_endpoints: guard.available_endpoint_count(),
        },
        Err(_) => return Err(StatusCode::INTERNAL_SERVER_ERROR),
    };

    return Ok(Json(response));
}

async fn chat_completion(Json(request): Json<ChatRequest>) -> &'static str {
    println!("Model: {}", request.model);
    println!("Max tokens: {}", request.max_tokens);

    for message in &request.messages {
        println!("{} {}", message.role, message.content);
    }

    return "Request received";
}

// function has three responsibilities
// 1. Define which HTTP requests our server understands
// 2. Open a network port to receive connections
// 3. Start accepting and processing requests

pub async fn run(router: InferenceRouter) -> std::io::Result<()> {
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

    let app = Router::new()
        .route("/health", get(health))
        .route("/v1/models", get(list_models))
        .route("/v1/chat/completions", post(chat_completion))
        .with_state(Arc::new(Mutex::new(router)));

    let listener = TcpListener::bind("127.0.0.1:8080").await?;

    axum::serve(listener, app).await
}
