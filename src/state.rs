use sqlx::PgPool;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::config::Config;
use crate::shared::storage::Storage;

#[derive(Default)]
pub struct RateLimiter {
    hits: HashMap<String, VecDeque<Instant>>,
}

impl RateLimiter {
    pub fn hit(&mut self, key: &str, max: usize, window: Duration) -> bool {
        let now = Instant::now();
        let q = self.hits.entry(key.to_string()).or_default();
        while let Some(t) = q.front() {
            if now.duration_since(*t) > window {
                q.pop_front();
            } else {
                break;
            }
        }
        if q.len() >= max {
            false
        } else {
            q.push_back(now);
            true
        }
    }
}

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub cfg: Arc<Config>,
    pub rate: Arc<Mutex<RateLimiter>>,
    pub storage: Arc<Storage>,
}

impl AppState {
    pub fn new(pool: PgPool, cfg: Config, storage: Arc<Storage>) -> Self {
        Self {
            pool,
            cfg: Arc::new(cfg),
            rate: Arc::new(Mutex::new(RateLimiter::default())),
            storage,
        }
    }
}
