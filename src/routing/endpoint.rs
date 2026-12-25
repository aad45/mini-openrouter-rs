// Endpoint struct

pub struct Endpoint {
    provider: String,
    context_length: u32, // u is unsigned integer, i is signed ineger, f is float
    available: bool,
    cost_per_million_tok_input: u64, // measuring in microdollars
    cost_per_million_tok_output: u64,
}

impl Endpoint {
    // means implementation of endpoint

    pub fn new(
        provider: String,
        context_length: u32,
        cost_per_million_tok_input: u64,
        cost_per_million_tok_output: u64,
    ) -> Self {
        Self {
            provider,
            context_length,
            available: true,
            cost_per_million_tok_input,
            cost_per_million_tok_output,
        }
    }
}
