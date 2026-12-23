// SPDX-License-Identifier: AGPL-3.0-or-later
//! Fixed-window counters in Redis for login and MFA attempts.

use redis::aio::ConnectionManager;

#[derive(Clone)]
pub struct RateLimiter {
    redis: ConnectionManager,
    prefix: String,
}

impl RateLimiter {
    pub fn new(redis: ConnectionManager, prefix: String) -> Self {
        Self { redis, prefix }
    }

    /// Counts one attempt for `key`. Returns false when `limit` is exceeded
    /// within `window_secs`.
    pub async fn hit(&self, key: &str, limit: u64, window_secs: i64) -> redis::RedisResult<bool> {
        let full = format!("{}rl:{key}", self.prefix);
        let mut conn = self.redis.clone();
        let (count,): (u64,) = redis::pipe()
            .atomic()
            .incr(&full, 1u64)
            .expire(&full, window_secs)
            .arg("NX")
            .ignore()
            .query_async(&mut conn)
            .await?;
        Ok(count <= limit)
    }

    pub async fn reset(&self, key: &str) -> redis::RedisResult<()> {
        let full = format!("{}rl:{key}", self.prefix);
        let mut conn = self.redis.clone();
        redis::cmd("DEL")
            .arg(full)
            .query_async::<()>(&mut conn)
            .await
    }
}
