use crate::router::proxy::{ProxyRequest, ProxyResponse};

pub mod headers;
pub mod logging;

/// The context that flows through the middleware pipeline
pub struct RequestContext {
    pub client_ip: String,
    pub start_time: std::time::Instant,
    pub _origin: Option<String>, // from req.headers().get("Origin") in main.rs
}

/// The middleware trait - implement this to create new middleware
pub trait Middleware: Send + Sync {
    /// Called before the request is forwarded to the backend
    /// Return the (possibly modified) request, or return a response
    /// to short-circuit the pipeline and skip the backend entirely
    #[allow(
        clippy::result_large_err,
        reason = "Err = a short-circuit Response, rare; boxing it would allocate for nothing"
    )]
    fn on_request(
        &self,
        req: ProxyRequest,
        ctx: &RequestContext,
    ) -> Result<ProxyRequest, ProxyResponse>;

    /// Called after the response comes back from the backend.
    /// Return the (possibly modified) response.
    fn on_response(&self, resp: ProxyResponse, _ctx: &RequestContext) -> ProxyResponse {
        // Default: pass through unchanged
        resp
    }

    /// A human-readable name for this middleware (used in logging)
    fn name(&self) -> &str;
}

/// a pipeline of middleware that process requests in order
pub struct MiddlewarePipeline {
    middlewares: Vec<Box<dyn Middleware>>,
}

impl MiddlewarePipeline {
    pub fn new() -> Self {
        MiddlewarePipeline {
            middlewares: Vec::new(),
        }
    }

    pub fn add(&mut self, middleware: Box<dyn Middleware>) {
        println!("  Middleware added: {}", middleware.name());
        self.middlewares.push(middleware);
    }

    /// Process a request through all middleware before forwarding
    #[allow(
        clippy::result_large_err,
        reason = "Err = a short-circuit Response, rare; boxing it would allocate for nothing"
    )]
    pub fn process_request(
        &self,
        mut req: ProxyRequest,
        ctx: &RequestContext,
    ) -> Result<ProxyRequest, ProxyResponse> {
        for mw in &self.middlewares {
            match mw.on_request(req, ctx) {
                Ok(modified_req) => req = modified_req,
                Err(response) => return Err(response),
            }
        }
        Ok(req)
    }

    /// Process a response through all middleware in reverse order
    pub fn process_response(&self, mut resp: ProxyResponse, ctx: &RequestContext) -> ProxyResponse {
        for mw in self.middlewares.iter().rev() {
            resp = mw.on_response(resp, ctx);
        }
        resp
    }
}
