use super::{mock_provider, sample_request};
use crate::providers::catalog;
use crate::providers::error::ProviderError;
use crate::providers::response::{ChatResponse, Usage};
use reqwest::StatusCode;
use serde_json::{Value, json};

fn reply() -> Value {
    json!({
        "id": "chatcmpl-test",
        "model": "DeepSeek-V3",
        "choices": [{
            "index": 0,
            "message": {"role": "assistant", "content": "Hello"},
            "finish_reason": "stop"
        }]
    })
}

async fn complete_with(status: StatusCode, body: String) -> Result<ChatResponse, ProviderError> {
    let (client, server) = mock_provider(status, body).await;
    let result = client.complete_chat(&sample_request()).await;
    server.abort();
    result
}

#[tokio::test]
async fn reads_first_choice_without_usage_or_finish_reason() {
    let mut body = reply();
    body["choices"][0]
        .as_object_mut()
        .unwrap()
        .remove("finish_reason");
    body["choices"].as_array_mut().unwrap().push(json!({
        "index": 1,
        "message": {"role": "assistant", "content": "Another answer"}
    }));
    body["provider_metadata"] = json!({"extra": true});

    let response = complete_with(StatusCode::OK, body.to_string())
        .await
        .unwrap();
    assert_eq!(response.content(), Some("Hello"));
    assert!(response.choices[0].finish_reason.is_none());
    assert!(response.usage.is_none());
}

#[test]
fn distinguishes_absent_content_from_empty_text() {
    let mut body = reply();
    for (message, expected) in [
        (json!({"role": "assistant"}), None),
        (json!({"role": "assistant", "content": null}), None),
        (json!({"role": "assistant", "content": ""}), Some("")),
    ] {
        body["choices"][0]["message"] = message;
        let response: ChatResponse = serde_json::from_value(body.clone()).unwrap();
        assert_eq!(response.content(), expected);
    }
}

#[tokio::test]
async fn rejects_malformed_json() {
    let result = complete_with(StatusCode::OK, r#"{"choices":["#.into()).await;
    assert!(matches!(result, Err(ProviderError::InvalidResponse(err)) if err.is_decode()));
}

#[tokio::test]
async fn rejects_missing_required_fields() {
    let mut body = reply();
    body.as_object_mut().unwrap().remove("choices");
    let result = complete_with(StatusCode::OK, body.to_string()).await;
    assert!(matches!(result, Err(ProviderError::InvalidResponse(err)) if err.is_decode()));
}

#[tokio::test]
async fn rejects_incorrect_nested_field_types() {
    let mut body = reply();
    body["choices"][0]["message"]["content"] = json!(42);
    let result = complete_with(StatusCode::OK, body.to_string()).await;
    assert!(matches!(result, Err(ProviderError::InvalidResponse(err)) if err.is_decode()));
}

#[tokio::test]
async fn empty_choices_parse_but_are_not_a_completion() {
    let mut body = reply();
    body["choices"] = json!([]);
    let parsed: ChatResponse = serde_json::from_value(body.clone()).unwrap();
    assert_eq!(parsed.content(), None);

    let result = complete_with(StatusCode::OK, body.to_string()).await;
    assert!(matches!(result, Err(ProviderError::EmptyChoices)));
}

#[tokio::test]
async fn http_error_takes_precedence_over_invalid_json() {
    let result = complete_with(StatusCode::TOO_MANY_REQUESTS, "slow down".into()).await;
    assert!(matches!(result, Err(ProviderError::RateLimited)));
}

#[test]
fn groq_cost_uses_all_completion_tokens_once() {
    let endpoint = catalog::groq_gpt_oss_20b();
    let mut body = reply();
    body["model"] = json!(endpoint.model());
    body["usage"] = json!({
        "prompt_tokens": 78,
        "completion_tokens": 99,
        "total_tokens": 177,
        "completion_tokens_details": {"reasoning_tokens": 30}
    });

    let response: ChatResponse = serde_json::from_value(body).unwrap();
    let usage = response.usage.unwrap();
    assert_eq!(usage.reasoning_tokens(), Some(30));
    assert_eq!(usage.non_reasoning_tokens(), Some(69));
    assert_eq!(usage.total_tokens, 177);
    let cost = endpoint.estimated_cost_pico(usage.prompt_tokens, usage.completion_tokens);
    assert_eq!(cost, 48_900_000);
}

fn usage_with_details(details: Value) -> Usage {
    serde_json::from_value(json!({
        "prompt_tokens": 3,
        "completion_tokens": 10,
        "total_tokens": 13,
        "completion_tokens_details": details
    }))
    .unwrap()
}

#[test]
fn missing_reasoning_counts_are_distinct_from_zero() {
    for details in [Value::Null, json!({}), json!({"reasoning_tokens": null})] {
        let usage = usage_with_details(details);
        assert_eq!(usage.reasoning_tokens(), None);
        assert_eq!(usage.non_reasoning_tokens(), None);
    }
    let usage = usage_with_details(json!({"reasoning_tokens": 0}));
    assert_eq!(usage.reasoning_tokens(), Some(0));
    assert_eq!(usage.non_reasoning_tokens(), Some(10));
}

#[test]
fn reasoning_counts_cannot_underflow() {
    let all = usage_with_details(json!({"reasoning_tokens": 10}));
    assert_eq!(all.non_reasoning_tokens(), Some(0));
    let invalid = usage_with_details(json!({"reasoning_tokens": 11}));
    assert_eq!(invalid.non_reasoning_tokens(), None);
}
