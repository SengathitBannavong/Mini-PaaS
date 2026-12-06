use crate::router::middleware::Middleware;
use crate::router::middleware::RequestContext;
use crate::router::proxy::{ProxyRequest, ProxyResponse};

pub struct LoggingMiddleware;

impl Middleware for LoggingMiddleware {
    fn on_request(
        &self,
        req: ProxyRequest,
        ctx: &RequestContext,
    ) -> Result<ProxyRequest, ProxyResponse> {
        println!(
            "[{}] --> {} {} (from {})",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
            req.method(),
            req.uri().path(),
            ctx.client_ip
        );
        Ok(req)
    }

    fn on_response(&self, resp: ProxyResponse, ctx: &RequestContext) -> ProxyResponse {
        let elapsed = ctx.start_time.elapsed();
        println!(
            "[{}] <-- {} ({:.2}ms)",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
            resp.status(),
            elapsed.as_secs_f64() * 1000.0,
        );
        resp
    }

    fn name(&self) -> &str {
        "logging"
    }
}
