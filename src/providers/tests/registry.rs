use super::sample_request;
use crate::providers::config::ProviderConfig;
use crate::providers::error::ConfigError;
use crate::providers::registry::ProviderRegistry;
use std::{env, process::Command};

const FIRST_KEY: &str = "MINI_ROUTER_TEST_FIRST";
const SECOND_KEY: &str = "MINI_ROUTER_TEST_SECOND";
const MISSING: &str = "MINI_ROUTER_TEST_MISSING";
const EMPTY: &str = "MINI_ROUTER_TEST_EMPTY";
const BLANK: &str = "MINI_ROUTER_TEST_BLANK";

// Rerun just this test with synthetic environment variables. Changing the
// parent process environment would race with other tests running in parallel.
fn with_test_keys(check: impl FnOnce()) {
    const CHILD: &str = "MINI_ROUTER_TEST_CHILD";
    let thread = std::thread::current();
    let name = thread.name().expect("expected a named test thread");
    if env::var(CHILD).as_deref() == Ok(name) {
        check();
        println!("fixture checked: {name}");
        return;
    }

    let mut child = Command::new(env::current_exe().unwrap());
    child
        .args(["--exact", name, "--nocapture"])
        .env(CHILD, name)
        .env(FIRST_KEY, "fake-first")
        .env(SECOND_KEY, "fake-second")
        .env_remove(MISSING)
        .env(EMPTY, "")
        .env(BLANK, "  \t ");
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        child.env(
            "MINI_ROUTER_TEST_INVALID",
            std::ffi::OsStr::from_bytes(&[0xff]),
        );
    }

    let result = child.output().unwrap();
    let stdout = String::from_utf8_lossy(&result.stdout);
    assert!(
        result.status.success() && stdout.contains(&format!("fixture checked: {name}")),
        "{name} failed or was skipped:\n{stdout}\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn config(name: &str, key: &str) -> ProviderConfig {
    ProviderConfig::new(name.into(), "https://first.example/v1".into(), key.into())
}

fn assert_client(registry: &ProviderRegistry, name: &str, host: &str, auth: &str) {
    let client = registry.get(name).expect("provider should be registered");
    let request = client.build_chat_request(&sample_request()).unwrap();
    assert_eq!(request.url().host_str(), Some(host));
    assert_eq!(request.headers()["authorization"], auth);
}

#[test]
fn new_registry_has_no_clients() {
    let registry = ProviderRegistry::new();
    assert!(registry.is_empty());
    assert_eq!(registry.len(), 0);
    assert!(!registry.contains("Fireworks"));
    assert!(registry.get("Fireworks").is_none());
}

#[test]
fn config_reads_the_named_key_and_builds_a_client() {
    with_test_keys(|| {
        let provider = config("Fireworks", FIRST_KEY);
        assert_eq!(provider.name(), "Fireworks");
        assert_eq!(provider.load_api_key().unwrap(), "fake-first");
        let client = provider.build_client().unwrap();
        let request = client.build_chat_request(&sample_request()).unwrap();
        assert_eq!(
            request.url().as_str(),
            "https://first.example/v1/chat/completions"
        );
        assert_eq!(request.headers()["authorization"], "Bearer fake-first");
    });
}

#[test]
fn missing_key_prevents_registration() {
    with_test_keys(|| {
        let mut registry = ProviderRegistry::new();
        let result = registry.register(&config("Fireworks", MISSING));
        assert!(matches!(result, Err(ConfigError::MissingApiKey)));
        assert!(registry.is_empty());
    });
}

#[test]
fn empty_and_whitespace_keys_are_rejected() {
    with_test_keys(|| {
        for key in [EMPTY, BLANK] {
            assert!(matches!(
                config("Fireworks", key).build_client(),
                Err(ConfigError::EmptyApiKey)
            ));
        }
    });
}

#[cfg(unix)]
#[test]
fn non_unicode_key_is_rejected() {
    with_test_keys(|| {
        let provider = config("Fireworks", "MINI_ROUTER_TEST_INVALID");
        assert!(matches!(
            provider.load_api_key(),
            Err(ConfigError::InvalidUnicode)
        ));
    });
}

#[test]
fn lookup_keeps_provider_credentials_separate() {
    with_test_keys(|| {
        let mut registry = ProviderRegistry::new();
        registry.register(&config("Fireworks", FIRST_KEY)).unwrap();
        registry.register(&config("Groq", SECOND_KEY)).unwrap();
        assert!(!registry.is_empty());
        assert_eq!(registry.len(), 2);
        assert!(registry.contains("Groq"));
        assert_client(&registry, "Fireworks", "first.example", "Bearer fake-first");
        assert_client(&registry, "Groq", "first.example", "Bearer fake-second");
        assert!(registry.get("Together").is_none());
    });
}

#[test]
fn duplicate_name_replaces_the_client() {
    with_test_keys(|| {
        let mut registry = ProviderRegistry::new();
        registry.register(&config("Fireworks", FIRST_KEY)).unwrap();
        let replacement = ProviderConfig::new(
            "Fireworks".into(),
            "https://second.example/v1".into(),
            SECOND_KEY.into(),
        );
        registry.register(&replacement).unwrap();
        assert_eq!(registry.len(), 1);
        assert_client(
            &registry,
            "Fireworks",
            "second.example",
            "Bearer fake-second",
        );
    });
}

#[test]
fn failed_replacement_keeps_the_original_client() {
    with_test_keys(|| {
        let mut registry = ProviderRegistry::new();
        registry.register(&config("Fireworks", FIRST_KEY)).unwrap();
        let result = registry.register(&config("Fireworks", BLANK));
        assert!(matches!(result, Err(ConfigError::EmptyApiKey)));
        assert_eq!(registry.len(), 1);
        assert_client(&registry, "Fireworks", "first.example", "Bearer fake-first");
    });
}

#[test]
fn health_counts_clients_independently_of_endpoints() {
    use crate::routing::router::Router;
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode};
    use std::sync::{Arc, Mutex};
    use tower::ServiceExt;

    with_test_keys(|| {
        let mut registry = ProviderRegistry::new();
        registry.register(&config("Fireworks", FIRST_KEY)).unwrap();
        let app = crate::server::build_app(Arc::new(Mutex::new(Router::new())), registry);
        let request = Request::get("/health").body(Body::empty()).unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let response = app.oneshot(request).await.unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
            let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(body["registered_endpoints"], 0);
            assert_eq!(body["registered_clients"], 1);
        });
    });
}
