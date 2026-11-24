use iaml_core::{EdgeParser, Lane, LaneSpan};
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Handler invoked when an incoming Burst Frame matches a registered `:Ia.auto.` key
pub trait AutoHandler: Send + Sync + 'static {
    fn handle<'a>(&'a self, spans: &'a [LaneSpan<'a>]) -> BoxFuture<'a, Result<Vec<u8>, String>>;
}

/// Zero-body-parse dispatch table keyed by `:Ia.auto.` target prefix
#[derive(Default)]
pub struct AutoRouter {
    routes: HashMap<Vec<u8>, Arc<dyn AutoHandler>>,
}

impl AutoRouter {
    pub fn new() -> Self {
        Self {
            routes: HashMap::new(),
        }
    }

    pub fn register<H: AutoHandler>(&mut self, auto_key: &[u8], handler: H) {
        self.routes.insert(auto_key.to_vec(), Arc::new(handler));
    }

    /// Scans incoming payload in a single O(n) pass via `iaml-core` and dispatches
    pub async fn dispatch(&self, frame_payload: &[u8]) -> Result<Vec<u8>, String> {
        let parser = EdgeParser::new(true);
        let mut spans = Vec::new();
        let mut target_key: Option<&[u8]> = None;

        for item in parser.scan(frame_payload) {
            let span = item.map_err(|e| format!("IaML parse error: {:?}", e))?;
            if span.lane == Lane::Auto && target_key.is_none() {
                target_key = Some(span.tag_key);
            }
            spans.push(span);
        }

        let key = target_key.ok_or_else(|| "Missing :Ia.auto. routing span".to_string())?;
        let handler = self
            .routes
            .get(key)
            .ok_or_else(|| format!("No handler registered for :Ia.auto.{}", String::from_utf8_lossy(key)))?;

        handler.handle(&spans).await
    }
}