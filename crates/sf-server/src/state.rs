use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use sf_store::Store;
use tokio::sync::RwLock;

use crate::config::Config;
use crate::poll::PollCache;

pub struct AppState {
    pub store: Store,
    pub config: Config,
    pub http: ureq::Agent,
    pub world_id: i64,
    pub poll_cache: PollCache,
    upstream_cache: RwLock<HashMap<String, (Instant, String)>>,
}

impl AppState {
    #[allow(deprecated)]
    pub async fn new(
        config: Config,
    ) -> Result<Arc<Self>, Box<dyn std::error::Error + Send + Sync>> {
        let store = Store::connect(&config.database).await?;
        let world_id = store
            .ensure_world(&config.world_ident, &config.world_name)
            .await?;
        let _ = rustls::crypto::ring::default_provider().install_default();
        let http: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(30)))
            .build()
            .into();
        Ok(Arc::new(Self {
            store,
            config,
            http,
            world_id,
            poll_cache: PollCache::new(),
            upstream_cache: RwLock::new(HashMap::new()),
        }))
    }

    pub async fn fetch_cached(
        &self,
        url: &str,
        ttl: Duration,
    ) -> Result<String, String> {
        if let Some((at, text)) =
            self.upstream_cache.read().await.get(url).cloned()
            && at.elapsed() < ttl
        {
            return Ok(text);
        }
        let agent = self.http.clone();
        let url_owned = url.to_string();
        let text =
            tokio::task::spawn_blocking(move || -> Result<String, String> {
                let mut response = agent
                    .get(&url_owned)
                    .call()
                    .map_err(|error| error.to_string())?;
                response
                    .body_mut()
                    .read_to_string()
                    .map_err(|error| error.to_string())
            })
            .await
            .map_err(|error| error.to_string())??;
        self.upstream_cache
            .write()
            .await
            .insert(url.to_string(), (Instant::now(), text.clone()));
        Ok(text)
    }
}
