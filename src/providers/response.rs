use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
pub struct ChatResponse {
    pub id: String,
    pub model: String,
    pub choices: Vec<Choice>,
    pub usage: Option<Usage>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Choice {
    pub index: u32,
    pub message: ResponseMessage,
    pub finish_reason: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ResponseMessage {
    pub role: String,
    pub content: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Usage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
    pub completion_tokens_details: Option<CompletionTokenDetails>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct CompletionTokenDetails {
    pub reasoning_tokens: Option<u32>,
}

impl ChatResponse {
    pub fn content(&self) -> Option<&str> {
        let choice = self.choices.first()?; // also works w opotion
        return choice.message.content.as_deref();
        //converts Option<String> into Option<&str> when called on the field
        // zero copy accessor
    }
}

impl Usage {
    pub fn reasoning_tokens(&self) -> Option<u32> {
        let details = self.completion_tokens_details.as_ref()?;
        return details.reasoning_tokens;
    }

    pub fn non_reasoning_tokens(&self) -> Option<u32> {
        return self.completion_tokens.checked_sub(self.reasoning_tokens()?);
    }
}
