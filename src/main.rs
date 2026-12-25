mod routing;
use routing::endpoint::Endpoint;

fn main() {
    // could also write as let endp1: Endpoint = Endpoint::new()
    let endp1 = Endpoint::new(String::from("DeepInfra"), 128_000, 80_000, 280_000);
    println!("rust steps");
}
