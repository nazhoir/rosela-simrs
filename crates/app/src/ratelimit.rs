// SPDX-License-Identifier: AGPL-3.0-or-later
//! Fixed-window counters in Redis for login and MFA attempts, and the
//! progressive lockout of an account after repeated failed sign-ins.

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

    /// Seconds an account stays locked, if it is locked now.
    pub async fn locked_for(&self, key: &str) -> redis::RedisResult<Option<i64>> {
        let mut conn = self.redis.clone();
        let ttl: i64 = redis::cmd("TTL")
            .arg(format!("{}lock:{key}", self.prefix))
            .query_async(&mut conn)
            .await?;
        Ok((ttl > 0).then_some(ttl))
    }

    /// Counts a failed sign-in. From the fifth failure within a day the
    /// account is locked: one minute, then twice as long after each further
    /// failure, up to an hour. Returns the lock that this failure started.
    pub async fn record_failure(&self, key: &str) -> redis::RedisResult<Option<Lock>> {
        let fail = format!("{}fail:{key}", self.prefix);
        let mut conn = self.redis.clone();
        let (count,): (u32,) = redis::pipe()
            .atomic()
            .incr(&fail, 1u32)
            .expire(&fail, 86_400)
            .arg("NX")
            .ignore()
            .query_async(&mut conn)
            .await?;
        let Some(secs) = lock_seconds(count) else {
            return Ok(None);
        };
        redis::cmd("SET")
            .arg(format!("{}lock:{key}", self.prefix))
            .arg(count)
            .arg("EX")
            .arg(secs)
            .query_async::<()>(&mut conn)
            .await?;
        Ok(Some(Lock {
            seconds: secs,
            first: count == LOCK_AFTER,
        }))
    }

    /// Forgets the failures of an account after a successful sign-in.
    pub async fn clear_failures(&self, key: &str) -> redis::RedisResult<()> {
        let mut conn = self.redis.clone();
        redis::cmd("DEL")
            .arg(format!("{}fail:{key}", self.prefix))
            .arg(format!("{}lock:{key}", self.prefix))
            .query_async::<()>(&mut conn)
            .await
    }

    /// Remembers `key` for `secs` seconds, such as a device that signed in
    /// to an account. Remembering it again starts the time anew.
    pub async fn remember(&self, key: &str, secs: u64) -> redis::RedisResult<()> {
        let mut conn = self.redis.clone();
        redis::cmd("SET")
            .arg(format!("{}known:{key}", self.prefix))
            .arg(1)
            .arg("EX")
            .arg(secs)
            .query_async::<()>(&mut conn)
            .await
    }

    /// Whether `key` is remembered now.
    pub async fn remembers(&self, key: &str) -> redis::RedisResult<bool> {
        let mut conn = self.redis.clone();
        redis::cmd("EXISTS")
            .arg(format!("{}known:{key}", self.prefix))
            .query_async(&mut conn)
            .await
    }
}

/// Failures before the first lock.
pub const LOCK_AFTER: u32 = 5;

/// A lock started by a failed sign-in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lock {
    pub seconds: i64,
    /// True for the first lock of the day, which is worth telling the user.
    pub first: bool,
}

/// 60 s at the fifth failure, doubling with each further one, capped at an hour.
pub fn lock_seconds(failures: u32) -> Option<i64> {
    let over = failures.checked_sub(LOCK_AFTER)?;
    Some((60i64 << over.min(6)).min(3_600))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_grows_and_is_capped() {
        assert_eq!(lock_seconds(4), None);
        assert_eq!(lock_seconds(5), Some(60));
        assert_eq!(lock_seconds(6), Some(120));
        assert_eq!(lock_seconds(10), Some(1_920));
        assert_eq!(lock_seconds(11), Some(3_600));
        assert_eq!(lock_seconds(500), Some(3_600));
    }
}
