use rand::seq::IndexedRandom;

use super::endpoint::Endpoint;
use super::error::RoutingError;
use super::request::Request;
use super::strategy::Strategy;

pub struct Router {
    endpoints: Vec<Endpoint>,
    next_index: usize, // where to begin next search needed for round robin
}

impl Router {
    // router

    pub fn new() -> Self {
        Self {
            endpoints: Vec::new(),
            next_index: 0,
        }
    }

    pub fn add_endpoint(&mut self, endpoint: Endpoint) -> () {
        self.endpoints.push(endpoint)
    }

    pub fn endpoint_count(&self) -> usize {
        self.endpoints.len()
    }

    pub fn route_first_eligible(&self, request: &Request) -> Option<&Endpoint> {
        for endpoint in &self.endpoints {
            if endpoint.model() == request.model()
                && endpoint.is_eligible(request.required_context())
            {
                return Some(endpoint);
            }
        }

        return None;
    }

    pub fn route_cheapest(&self, request: &Request) -> Option<&Endpoint> {
        let mut cheapest_endpoint: Option<&Endpoint> = None;
        let mut lowest_cost: u128 = u128::MAX;

        for endpoint in &self.endpoints {
            if endpoint.model() == request.model()
                && endpoint.is_eligible(request.required_context())
            {
                let cost = endpoint
                    .estimated_cost_pico(request.input_tokens(), request.max_output_tokens());

                if cheapest_endpoint.is_none() || cost < lowest_cost {
                    lowest_cost = cost;
                    cheapest_endpoint = Some(endpoint);
                }
            }
        }

        return cheapest_endpoint;
    }

    pub fn route_round_robin(&mut self, request: &Request) -> Option<&Endpoint> {
        if self.endpoints.is_empty() {
            return None;
        }

        for i in 0..self.endpoints.len() {
            let index = (self.next_index + i) % self.endpoints.len();
            let endpoint = &self.endpoints[index];

            if endpoint.model() == request.model()
                && endpoint.is_eligible(request.required_context())
            {
                self.next_index = (index + 1) % self.endpoints.len();
                return Some(endpoint);
            }
        }

        return None;
    }

    pub fn route_random(&self, request: &Request) -> Option<&Endpoint> {
        let mut eligible: Vec<&Endpoint> = Vec::new(); // empty vector

        for endpoint in &self.endpoints {
            if endpoint.model() == request.model()
                && endpoint.is_eligible(request.required_context())
            {
                eligible.push(endpoint);
            }
        }

        let mut rng = rand::rng(); // rng = random num generator
        let selected = eligible.choose(&mut rng); // choose is equal probability, .choose() needs permission to modify the generator's state

        //eligible             Vec<&Endpoint>
        //selected             Option<&&Endpoint>
        //selected.copied()    Option<&Endpoint>
        return selected.copied();
    }

    pub fn route(
        &mut self,
        request: &Request,
        strategy: &Strategy,
    ) -> Result<&Endpoint, RoutingError> {
        self.validate_request(request)?; // ? means if an error occurs, immediately return that error from the current function. otherwise continue executing.

        let selected = match strategy {
            Strategy::FirstEligible => self.route_first_eligible(request),
            Strategy::Cheapest => self.route_cheapest(request),
            Strategy::RoundRobin => self.route_round_robin(request),
            Strategy::Random => self.route_random(request),
        };

        selected.ok_or(RoutingError::NoAvailableProviders) // converts an option into a result
    }

    fn validate_request(&self, request: &Request) -> Result<(), RoutingError> {
        // no pub means priv

        if self.endpoints.is_empty() {
            return Err(RoutingError::NoEndpoints);
        }

        let mut model_found = false;
        let mut provider_available = false;

        for endpoint in &self.endpoints {
            if endpoint.model() != request.model() {
                continue;
            }

            model_found = true;

            if endpoint.is_available() == false {
                continue;
            }

            provider_available = true;

            if endpoint.supports_context(request.required_context()) {
                return Ok(());
            }
        }

        if !model_found {
            return Err(RoutingError::ModelNotFound);
        }

        if !provider_available {
            return Err(RoutingError::NoAvailableProviders);
        }

        return Err(RoutingError::ContextLengthExceeded);
    }

    pub fn available_endpoint_count(&self) -> usize {
        self.endpoints
            .iter()
            .filter(|endpoint| endpoint.is_available())
            .count() // New syntax — Iterators and closures
    }

    pub fn list_models(&self) -> Vec<String> {
        let mut model_list: Vec<String> = Vec::new();

        for endpoint in &self.endpoints {
            let model = String::from(endpoint.model());
            if model_list.contains(&model) == false {
                model_list.push(model);
            }
        }

        return model_list;
    }
}

//

// gap for tests

//tests
#[cfg(test)] // compile this module only in test mode
mod tests {
    // module named tests
    use super::*; // import everything accesible
    // #[test] // mark a function as a test
    // #[...] is a n attribute in rust

    // into = String::from
    // expect
    // assert something is true or false

    //For cases where you expect no result, use:
    //assert!(router.route_first_eligible(&request).is_none());

    #[test]
    fn picks_first_eligible_provider() {
        let mut router = Router::new();

        router.add_endpoint(Endpoint::new(
            "First".into(),
            "DeepSeek-V3".into(),
            64_000,
            120_000,
            400_000,
        ));

        router.add_endpoint(Endpoint::new(
            "Cheaper".into(),
            "DeepSeek-V3".into(),
            64_000,
            80_000,
            280_000,
        ));

        let request = Request::new("DeepSeek-V3".into(), 40_000, 10_000);

        let selected = router
            .route_first_eligible(&request)
            .expect("expected an eligible endpoint");

        assert_eq!(selected.provider(), "First");
    }

    fn test_endpoint(provider: &str, model: &str, context_length: u32) -> Endpoint {
        Endpoint::new(
            provider.into(),
            model.into(),
            context_length,
            80_000,
            280_000,
        )
    }

    #[test]
    fn empty_router_returns_none() {
        let router = Router::new();
        let request = Request::new("DeepSeek-V3".into(), 40_000, 10_000);

        assert!(router.route_first_eligible(&request).is_none());
    }

    #[test]
    fn skips_unavailable_endpoint() {
        let mut router = Router::new();
        let mut first = test_endpoint("First", "DeepSeek-V3", 64_000);
        first.set_available(false);
        router.add_endpoint(first);
        router.add_endpoint(test_endpoint("Second", "DeepSeek-V3", 64_000));
        let request = Request::new("DeepSeek-V3".into(), 40_000, 10_000);

        let selected = router
            .route_first_eligible(&request)
            .expect("expected an available endpoint");
        assert_eq!(selected.provider(), "Second");
    }

    #[test]
    fn skips_insufficient_context() {
        let mut router = Router::new();
        router.add_endpoint(test_endpoint("First", "DeepSeek-V3", 49_999));
        router.add_endpoint(test_endpoint("Second", "DeepSeek-V3", 64_000));
        let request = Request::new("DeepSeek-V3".into(), 40_000, 10_000);

        let selected = router
            .route_first_eligible(&request)
            .expect("expected room for input and output");
        assert_eq!(selected.provider(), "Second");
    }

    #[test]
    fn skips_wrong_model() {
        let mut router = Router::new();
        router.add_endpoint(test_endpoint("First", "DeepSeek-R1", 64_000));
        router.add_endpoint(test_endpoint("Second", "DeepSeek-V3", 64_000));
        let request = Request::new("DeepSeek-V3".into(), 40_000, 10_000);

        let selected = router
            .route_first_eligible(&request)
            .expect("expected a matching model");
        assert_eq!(selected.provider(), "Second");
    }

    #[test]
    fn accepts_exact_context_limit() {
        let mut router = Router::new();
        router.add_endpoint(test_endpoint("First", "DeepSeek-V3", 128_000));
        let request = Request::new("DeepSeek-V3".into(), 120_000, 8_000);

        let selected = router
            .route_first_eligible(&request)
            .expect("expected an exact fit");
        assert_eq!(selected.provider(), "First");
    }

    #[test]
    fn all_unavailable_returns_none() {
        let mut router = Router::new();
        let mut first = test_endpoint("First", "DeepSeek-V3", 64_000);
        let mut second = test_endpoint("Second", "DeepSeek-V3", 64_000);
        first.set_available(false);
        second.set_available(false);
        router.add_endpoint(first);
        router.add_endpoint(second);
        let request = Request::new("DeepSeek-V3".into(), 40_000, 10_000);

        assert!(router.route_first_eligible(&request).is_none());
    }

    #[test]
    fn endpoint_count_increases() {
        let mut router = Router::new();
        assert_eq!(router.endpoint_count(), 0);

        router.add_endpoint(test_endpoint("First", "DeepSeek-V3", 64_000));
        assert_eq!(router.endpoint_count(), 1);

        router.add_endpoint(test_endpoint("Second", "DeepSeek-V3", 64_000));
        assert_eq!(router.endpoint_count(), 2);
    }

    fn priced_endpoint(provider: &str, input_price: u64, output_price: u64) -> Endpoint {
        Endpoint::new(
            provider.into(),
            "DeepSeek-V3".into(),
            64_000,
            input_price,
            output_price,
        )
    }

    #[test]
    fn cheapest_picks_lowest_cost_across_all_endpoints() {
        let mut router = Router::new();
        router.add_endpoint(priced_endpoint("First", 120_000, 400_000));
        router.add_endpoint(priced_endpoint("Cheapest", 80_000, 280_000));
        router.add_endpoint(priced_endpoint("Last", 100_000, 300_000));
        let request = Request::new("DeepSeek-V3".into(), 40_000, 10_000);

        let selected = router
            .route_cheapest(&request)
            .expect("expected a provider");
        assert_eq!(selected.provider(), "Cheapest");
    }

    #[test]
    fn cheapest_skips_unavailable_endpoint() {
        let mut router = Router::new();
        let mut offline = priced_endpoint("Offline", 80_000, 280_000);
        offline.set_available(false);
        router.add_endpoint(offline);
        router.add_endpoint(priced_endpoint("Online", 120_000, 400_000));
        let request = Request::new("DeepSeek-V3".into(), 40_000, 10_000);

        let selected = router
            .route_cheapest(&request)
            .expect("expected an available endpoint");
        assert_eq!(selected.provider(), "Online");
    }

    #[test]
    fn cheapest_skips_wrong_model() {
        let mut router = Router::new();
        router.add_endpoint(test_endpoint("Wrong model", "DeepSeek-R1", 64_000));
        router.add_endpoint(priced_endpoint("Matching model", 120_000, 400_000));
        let request = Request::new("DeepSeek-V3".into(), 40_000, 10_000);

        let selected = router
            .route_cheapest(&request)
            .expect("expected a matching model");
        assert_eq!(selected.provider(), "Matching model");
    }

    #[test]
    fn cheapest_skips_insufficient_context() {
        let mut router = Router::new();
        router.add_endpoint(test_endpoint("Too small", "DeepSeek-V3", 49_999));
        router.add_endpoint(priced_endpoint("Large enough", 120_000, 400_000));
        let request = Request::new("DeepSeek-V3".into(), 40_000, 10_000);

        let selected = router
            .route_cheapest(&request)
            .expect("expected room for input and output");
        assert_eq!(selected.provider(), "Large enough");
    }

    #[test]
    fn cheapest_keeps_first_endpoint_on_equal_total_cost() {
        let mut router = Router::new();
        // Both estimates are 7,200 microdollars for this request.
        router.add_endpoint(priced_endpoint("First", 100_000, 320_000));
        router.add_endpoint(priced_endpoint("Second", 80_000, 400_000));
        let request = Request::new("DeepSeek-V3".into(), 40_000, 10_000);

        let selected = router
            .route_cheapest(&request)
            .expect("expected a provider");
        assert_eq!(selected.provider(), "First");
    }

    #[test]
    fn cheapest_returns_none_when_no_endpoint_qualifies() {
        let mut router = Router::new();
        router.add_endpoint(test_endpoint("Wrong model", "DeepSeek-R1", 64_000));
        router.add_endpoint(test_endpoint("Too small", "DeepSeek-V3", 49_999));
        let request = Request::new("DeepSeek-V3".into(), 40_000, 10_000);

        assert!(router.route_cheapest(&request).is_none());
    }

    #[test]
    fn cheapest_depends_on_input_and_output_token_counts() {
        let mut router = Router::new();
        router.add_endpoint(priced_endpoint("Cheap input", 80_000, 400_000));
        router.add_endpoint(priced_endpoint("Cheap output", 120_000, 280_000));
        let input_heavy = Request::new("DeepSeek-V3".into(), 40_000, 10_000);
        let output_heavy = Request::new("DeepSeek-V3".into(), 10_000, 40_000);

        let selected = router
            .route_cheapest(&input_heavy)
            .expect("expected a provider");
        assert_eq!(selected.provider(), "Cheap input");

        let selected = router
            .route_cheapest(&output_heavy)
            .expect("expected a provider");
        assert_eq!(selected.provider(), "Cheap output");
    }

    fn rotation_router(providers: &[&str]) -> Router {
        let mut router = Router::new();
        for provider in providers {
            router.add_endpoint(test_endpoint(provider, "DeepSeek-V3", 64_000));
        }
        router
    }

    fn check_rotation(router: &mut Router, expected: &[&str]) {
        let request = Request::new("DeepSeek-V3".into(), 40_000, 10_000);
        for provider in expected {
            let selected = router
                .route_round_robin(&request)
                .expect("expected a provider");
            assert_eq!(selected.provider(), *provider);
        }
    }

    #[test]
    fn round_robin_rotates_two_providers() {
        let mut router = rotation_router(&["A", "B"]);
        check_rotation(&mut router, &["A", "B", "A", "B"]);
    }

    #[test]
    fn round_robin_wraps_after_last_endpoint() {
        let mut router = rotation_router(&["A", "B", "C"]);
        check_rotation(&mut router, &["A", "B", "C", "A"]);
    }

    #[test]
    fn round_robin_skips_unavailable_endpoint() {
        let mut router = rotation_router(&["A"]);
        let mut offline = test_endpoint("Offline", "DeepSeek-V3", 64_000);
        offline.set_available(false);
        router.add_endpoint(offline);
        router.add_endpoint(test_endpoint("B", "DeepSeek-V3", 64_000));
        check_rotation(&mut router, &["A", "B", "A"]);
    }

    #[test]
    fn round_robin_skips_wrong_model() {
        let mut router = rotation_router(&["A", "B"]);
        router.add_endpoint(test_endpoint("Other", "DeepSeek-R1", 64_000));
        check_rotation(&mut router, &["A", "B", "A"]);
    }

    #[test]
    fn round_robin_skips_insufficient_context() {
        let mut router = rotation_router(&[]);
        router.add_endpoint(test_endpoint("Small", "DeepSeek-V3", 49_999));
        router.add_endpoint(test_endpoint("Exact", "DeepSeek-V3", 50_000));
        check_rotation(&mut router, &["Exact", "Exact"]);
    }

    #[test]
    fn round_robin_reuses_single_provider() {
        let mut router = rotation_router(&["A"]);
        check_rotation(&mut router, &["A", "A", "A"]);
    }

    #[test]
    fn round_robin_empty_router_returns_none() {
        let mut router = Router::new();
        let request = Request::new("DeepSeek-V3".into(), 40_000, 10_000);
        assert!(router.route_round_robin(&request).is_none());
    }

    #[test]
    fn round_robin_no_eligible_provider_returns_none() {
        let mut router = rotation_router(&["A", "B"]);
        let request = Request::new("DeepSeek-V3".into(), 64_000, 1);
        assert!(router.route_round_robin(&request).is_none());
    }

    #[test]
    fn round_robin_failed_request_preserves_position() {
        let mut router = rotation_router(&["A", "B", "C"]);
        check_rotation(&mut router, &["A"]);
        let missing = Request::new("Missing".into(), 1, 1);
        assert!(router.route_round_robin(&missing).is_none());
        check_rotation(&mut router, &["B"]);
    }

    fn check_random_choices(router: &Router, allowed: &[&str]) {
        let request = Request::new("DeepSeek-V3".into(), 40_000, 10_000);
        // Any eligible provider can repeat, so check membership rather than frequency.
        for _ in 0..64 {
            let selected = router.route_random(&request).expect("expected a provider");
            assert!(
                allowed.contains(&selected.provider()),
                "unexpected provider: {}",
                selected.provider()
            );
        }
    }

    #[test]
    fn random_selects_an_eligible_provider() {
        let mut router = Router::new();
        router.add_endpoint(test_endpoint("First", "DeepSeek-V3", 50_000));
        router.add_endpoint(test_endpoint("Second", "DeepSeek-V3", 64_000));
        check_random_choices(&router, &["First", "Second"]);
    }

    #[test]
    fn random_skips_unavailable_endpoint() {
        let mut router = Router::new();
        let mut offline = test_endpoint("Offline", "DeepSeek-V3", 64_000);
        offline.set_available(false);
        router.add_endpoint(offline);
        router.add_endpoint(test_endpoint("Online", "DeepSeek-V3", 64_000));
        check_random_choices(&router, &["Online"]);
    }

    #[test]
    fn random_skips_wrong_model() {
        let mut router = Router::new();
        router.add_endpoint(test_endpoint("Wrong model", "DeepSeek-R1", 64_000));
        router.add_endpoint(test_endpoint("Matching model", "DeepSeek-V3", 64_000));
        check_random_choices(&router, &["Matching model"]);
    }

    #[test]
    fn random_skips_insufficient_context() {
        let mut router = Router::new();
        router.add_endpoint(test_endpoint("Too small", "DeepSeek-V3", 49_999));
        router.add_endpoint(test_endpoint("Exact fit", "DeepSeek-V3", 50_000));
        check_random_choices(&router, &["Exact fit"]);
    }

    #[test]
    fn random_empty_router_returns_none() {
        let router = Router::new();
        let request = Request::new("DeepSeek-V3".into(), 40_000, 10_000);
        assert!(router.route_random(&request).is_none());
    }

    #[test]
    fn random_selects_single_provider() {
        let mut router = Router::new();
        router.add_endpoint(test_endpoint("Only", "DeepSeek-V3", 64_000));
        check_random_choices(&router, &["Only"]);
    }

    #[test]
    fn random_no_eligible_provider_returns_none() {
        let mut router = Router::new();
        router.add_endpoint(test_endpoint("Wrong model", "DeepSeek-R1", 64_000));
        router.add_endpoint(test_endpoint("Too small", "DeepSeek-V3", 49_999));
        let request = Request::new("DeepSeek-V3".into(), 40_000, 10_000);
        assert!(router.route_random(&request).is_none());
    }

    fn dispatch_router() -> Router {
        let mut router = Router::new();
        router.add_endpoint(priced_endpoint("First", 120_000, 400_000));
        router.add_endpoint(priced_endpoint("Cheaper", 80_000, 280_000));
        router
    }

    fn dispatch(router: &mut Router, strategy: Strategy) -> &str {
        let request = Request::new("DeepSeek-V3".into(), 40_000, 10_000);
        router
            .route(&request, &strategy)
            .expect("expected a provider")
            .provider()
    }

    #[test]
    fn dispatch_first_eligible() {
        let mut router = dispatch_router();
        assert_eq!(dispatch(&mut router, Strategy::FirstEligible), "First");
        assert_eq!(dispatch(&mut router, Strategy::FirstEligible), "First");
    }

    #[test]
    fn dispatch_cheapest() {
        let mut router = dispatch_router();
        assert_eq!(dispatch(&mut router, Strategy::Cheapest), "Cheaper");
    }

    #[test]
    fn dispatch_round_robin() {
        let mut router = dispatch_router();
        assert_eq!(dispatch(&mut router, Strategy::RoundRobin), "First");
        assert_eq!(dispatch(&mut router, Strategy::RoundRobin), "Cheaper");
    }

    #[test]
    fn dispatch_random() {
        let mut router = dispatch_router();
        router.add_endpoint(test_endpoint("Wrong model", "DeepSeek-R1", 64_000));
        for _ in 0..32 {
            let provider = dispatch(&mut router, Strategy::Random);
            assert!(matches!(provider, "First" | "Cheaper"));
        }
    }

    #[test]
    fn switching_strategies_preserves_round_robin_position() {
        let mut router = dispatch_router();
        assert_eq!(dispatch(&mut router, Strategy::RoundRobin), "First");
        assert_eq!(dispatch(&mut router, Strategy::Cheapest), "Cheaper");
        assert_eq!(dispatch(&mut router, Strategy::FirstEligible), "First");
        dispatch(&mut router, Strategy::Random);
        assert_eq!(dispatch(&mut router, Strategy::RoundRobin), "Cheaper");
    }

    fn check_routing_error(router: &mut Router, expected: RoutingError) {
        let request = Request::new("DeepSeek-V3".into(), 40_000, 10_000);
        for strategy in [
            Strategy::FirstEligible,
            Strategy::Cheapest,
            Strategy::RoundRobin,
            Strategy::Random,
        ] {
            let error = router
                .route(&request, &strategy)
                .err()
                .expect("expected a routing error");
            assert_eq!(error, expected);
        }
    }

    #[test]
    fn route_reports_empty_router() {
        check_routing_error(&mut Router::new(), RoutingError::NoEndpoints);
    }

    #[test]
    fn route_reports_missing_model() {
        let mut router = Router::new();
        router.add_endpoint(test_endpoint("Other", "Qwen3", 64_000));
        check_routing_error(&mut router, RoutingError::ModelNotFound);
    }

    #[test]
    fn route_reports_unavailable_matching_providers() {
        let mut router = Router::new();
        router.add_endpoint(test_endpoint("Other", "Qwen3", 64_000));
        let mut offline = test_endpoint("Offline", "DeepSeek-V3", 64_000);
        offline.set_available(false);
        router.add_endpoint(offline);
        check_routing_error(&mut router, RoutingError::NoAvailableProviders);
    }

    #[test]
    fn route_reports_insufficient_context_on_available_providers() {
        let mut router = Router::new();
        let mut offline = test_endpoint("Offline", "DeepSeek-V3", 64_000);
        offline.set_available(false);
        router.add_endpoint(offline);
        router.add_endpoint(test_endpoint("Too small", "DeepSeek-V3", 49_999));
        check_routing_error(&mut router, RoutingError::ContextLengthExceeded);
    }

    #[test]
    fn failed_validation_preserves_round_robin_position() {
        let mut router = dispatch_router();
        assert_eq!(dispatch(&mut router, Strategy::RoundRobin), "First");
        let missing = Request::new("Missing".into(), 1, 1);
        assert_eq!(
            router.route(&missing, &Strategy::RoundRobin).err(),
            Some(RoutingError::ModelNotFound)
        );
        assert_eq!(dispatch(&mut router, Strategy::RoundRobin), "Cheaper");
    }
}
