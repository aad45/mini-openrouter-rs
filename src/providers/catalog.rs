use crate::routing::endpoint::Endpoint;

pub fn groq_gpt_oss_20b() -> Endpoint {
    Endpoint::new(
        String::from("Groq"),
        String::from("openai/gpt-oss-20b"),
        131_072,
        170_000,
        360_000,
    )
}
