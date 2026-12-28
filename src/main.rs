use mini_openrouter_rs::providers::config::ProviderConfig;
use mini_openrouter_rs::providers::error::ConfigError;
use mini_openrouter_rs::providers::registry::ProviderRegistry;
use mini_openrouter_rs::{routing, server};
use routing::endpoint::Endpoint;
use routing::request::Request;
use routing::router::Router;
use routing::strategy::Strategy;

//Rust requires a synchronous program entry point. However, we want to execute asynchronous functions inside main().
//Tokio handles that conversion for us.

#[tokio::main]
async fn main() -> std::io::Result<()> {
    // could also write as let endp1: Endpoint = Endpoint::new()

    //let api_key = std::env::var("TEST_API_KEY");

    //match api_key {
    //Ok(_) => println!("api key found"),
    //Err(_) => println!("api key missing"),
    //}
    /*
    let mut providers: HashMap<String, u32> = HashMap::new();
    providers.insert(String::from("DeepInfra"), 250);
    providers.insert(String::from("Fireworks"), 120);
    providers.insert(String::from("Together"), 180);

    let latency = providers.get("Fireworks");
    match latency {
        Some(value) => {
            println!("Latency: {} ms", value);
        }
        None => {
            println!("Provider not found");
        }
    }

    */

    let endp1 = Endpoint::new(
        String::from("DeepInfra"),
        String::from("DeepSeek-V3"),
        32_000,
        80_000,
        280_000,
    );

    let mut endp2 = Endpoint::new(
        String::from("Together"),
        String::from("DeepSeek-V3"),
        64_000,
        100_000,
        300_000,
    );
    endp2.set_available(false);

    let endp3 = Endpoint::new(
        String::from("Groq"),
        String::from("openai/gpt-oss-20b"),
        131_072,
        170_000,
        360_000,
    );

    let endp4 = Endpoint::new(
        String::from("Fireworks"),
        String::from("DeepSeek-V3"),
        128_000,
        120_000,
        400_000,
    );

    let mut router = Router::new();
    let mut providers = ProviderRegistry::new();

    let config = ProviderConfig::new(
        String::from("Groq"),
        String::from("https://api.groq.com/openai/v1"),
        String::from("GROQ_API_KEY"),
    );

    match providers.register(&config) {
        Ok(()) => {
            println!("Registered {}", config.name());
        }
        Err(ConfigError::MissingApiKey) => {
            println!("Missing API key, running in routing-only mode");
        }
        Err(error) => {
            return Err(std::io::Error::other(format!("{error:?}")));
            //ain() returns std::io::Result<()> while register() returns Result<(), ConfigError>.
            //converting the configuration error into a compatible error type
        }
    }

    router.add_endpoint(endp1);
    router.add_endpoint(endp2);
    router.add_endpoint(endp3);
    router.add_endpoint(endp4);

    // find a deepseel model
    let request = Request::new(String::from("openai/gpt-oss-20b"), 100, 500);

    // match is like a c++ switch statemtn that can extract values
    match router.route(&request, &Strategy::Cheapest) {
        Ok(endpoint) => {
            println!("Selected provider {}", endpoint.provider());
        }
        Err(error) => {
            eprintln!("Routing failed: {error:?}");
        }
    }

    server::run(router, providers).await
}
