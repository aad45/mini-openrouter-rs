// Endpoint struct
#[derive(Clone)]
pub struct Endpoint {
    provider: String,
    model: String,
    context_length: u32, // u is unsigned integer, i is signed ineger, f is float
    available: bool,
    cost_per_million_tok_input: u64, // measuring in microdollars
    cost_per_million_tok_output: u64,
}

impl Endpoint {
    // means implementation of endpoint

    pub fn new(
        provider: String,
        model: String,
        context_length: u32,
        cost_per_million_tok_input: u64,
        cost_per_million_tok_output: u64,
    ) -> Self {
        Self {
            provider,
            model,
            context_length,
            available: true,
            cost_per_million_tok_input,
            cost_per_million_tok_output,
        }
    }

    pub fn supports_context(&self, required_context: u64) -> bool {
        u64::from(self.context_length) >= required_context
    }

    pub fn is_available(&self) -> bool {
        self.available
    }

    pub fn set_available(&mut self, available: bool) -> () {
        self.available = available
    }

    pub fn provider(&self) -> &str {
        &self.provider
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    pub fn is_eligible(&self, required_context: u64) -> bool {
        // self.supports_context(required_context) && self.is_available()
        if self.supports_context(required_context) && self.is_available() {
            return true;
        } else {
            return false;
        }
    }

    pub fn estimated_cost_pico(&self, input_tokens: u32, output_tokens: u32) -> u128 {
        /*
        let cost: u64;
        // cant set twice

        cost = ((u64::from(input_tokens) * self.cost_per_million_tok_input) + (u64::from(output_tokens) * self.cost_per_million_tok_output)) / 1_000_000;
        return cost;
        */

        let input_cost = u128::from(input_tokens) * u128::from(self.cost_per_million_tok_input);

        let output_cost = u128::from(output_tokens) * u128::from(self.cost_per_million_tok_output);

        return input_cost + output_cost;
    }
}
