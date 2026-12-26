pub struct Request {
    model: String,
    input_tokens: u32,
    max_output_tokens: u32,
}

impl Request {
    // new req

    pub fn new(model: String, input_tokens: u32, max_output_tokens: u32) -> Self {
        Self {
            model,
            input_tokens,
            max_output_tokens,
        }
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    pub fn required_context(&self) -> u64 {
        u64::from(self.input_tokens) + u64::from(self.max_output_tokens)
    }

    pub fn input_tokens(&self) -> u32 {
        self.input_tokens
    }

    pub fn max_output_tokens(&self) -> u32 {
        self.max_output_tokens
    }
}
