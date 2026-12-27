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
        String::from("Qwen3"),
        128_000,
        50_000,
        200_000,
    );

    let endp4 = Endpoint::new(
        String::from("Fireworks"),
        String::from("DeepSeek-V3"),
        128_000,
        120_000,
        400_000,
    );

    let mut router = Router::new();

    router.add_endpoint(endp1);
    router.add_endpoint(endp2);
    router.add_endpoint(endp3);
    router.add_endpoint(endp4);

    // find a deepseel model
    let request = Request::new(String::from("DeepSeek-V3"), 40_000, 10_000);

    // match is like a c++ switch statemtn that can extract values
    match router.route(&request, &Strategy::Cheapest) {
        Ok(endpoint) => {
            println!("Selected provider {}", endpoint.provider());
        }
        Err(error) => {
            eprintln!("Routing failed: {error:?}");
        }
    }

    server::run(router).await
}
