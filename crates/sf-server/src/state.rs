use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use reqwest::Client;
use sf_store::Store;
use tokio::sync::RwLock;

use crate::config::Config;
use crate::poll::PollCache;

pub struct AppState {
    pub store: Store,
    pub config: Config,
    pub http: Client,
    pub world_id: i64,
    pub poll_cache: PollCache,
    upstream_cache: RwLock<HashMap<String, (Instant, String)>>,
}

impl AppState {
    pub async fn new(
        config: Config,
    ) -> Result<Arc<Self>, Box<dyn std::error::Error + Send + Sync>> {
        let store = Store::connect(&config.database).await?;
        let world_id = store
            .ensure_world(&config.world_ident, &config.world_name)
            .await?;
        let http = Client::builder().user_agent("sf-server/0.1").build()?;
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
    ) -> Result<String, reqwest::Error> {
        if let Some((at, text)) =
            self.upstream_cache.read().await.get(url).cloned()
            && at.elapsed() < ttl
        {
            return Ok(text);
        }
        let resp = self.http.get(url).send().await?.error_for_status()?;
        let text = resp.text().await?;
        self.upstream_cache
            .write()
            .await
            .insert(url.to_string(), (Instant::now(), text.clone()));
        Ok(text)
    }
}
