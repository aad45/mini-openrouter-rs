#[derive(Debug, PartialEq, Eq)] // generate implementations of certain traits
pub enum RoutingError {
    NoEndpoints,
    ModelNotFound,
    NoAvailableProviders,
    ContextLengthExceeded,
}

// let error = RoutingError::ModelNotFound;
// println!("{:?}", error);
// ModelNotFound
