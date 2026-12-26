use super::endpoint::Endpoint;
use super::request::Request;

pub struct Router {
    endpoints: Vec<Endpoint>,
}

impl Router {
    // router

    pub fn new() -> Self {
        Self {
            endpoints: Vec::new(),
        }
    }

    pub fn add_endpoint(&mut self, endpoint: Endpoint) -> () {
        self.endpoints.push(endpoint)
    }

    pub fn endpoint_count(&self) -> usize {
        self.endpoints.len()
    }

    pub fn route(&self, request: &Request) -> Option<&Endpoint> {
        for endpoint in &self.endpoints {
            if endpoint.model() == request.model()
                && endpoint.is_eligible(request.required_context())
            {
                return Some(endpoint);
            }
        }

        return None;
    }
}
