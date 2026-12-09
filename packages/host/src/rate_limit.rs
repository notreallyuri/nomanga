use nomanga_core::extension::rate_limit::{RateLimit, SourceMethod};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// What a method gets when its source declares nothing for it. Most sources are
/// scrapes against a site that publishes no budget at all, and the polite
/// reading of "no budget stated" is one request a second -- not as many as the
/// network will carry. A source that can take more says so, which is what
/// `Source::rate_limits` is for.
const DEFAULT_REQUESTS: u32 = 1;
const DEFAULT_PER_MS: u64 = 1_000;

/// The slowest pace a declared budget can impose. The numbers come from the
/// extension and are slept off on a real thread, so an absurd window must not be
/// able to park a source -- or overflow the `Instant` it is added to.
const MAX_PER_TOKEN_MS: f64 = 300_000.0;

pub struct RateLimiter {
    limits: Vec<RateLimit>,
    buckets: HashMap<SourceMethod, TokenBucket>,
    /// Set when the source answered 429. Source-wide rather than per method: a
    /// site rate limiting us is not doing it one endpoint at a time, so the
    /// whole source waits.
    blocked_until: Option<Instant>,
}

impl RateLimiter {
    pub fn new(limits: &[RateLimit]) -> Self {
        let mut buckets: HashMap<_, _> = limits
            .iter()
            .filter(|l| l.requests > 0 && l.per_ms > 0)
            .map(|l| (l.method, TokenBucket::new(l.requests, l.per_ms)))
            .collect();

        // Every method gets a bucket, declared or not. Filling only the declared
        // ones meant a source that named one method left the other five running
        // flat out, and a source that named none ran flat out entirely.
        for method in SourceMethod::ALL {
            buckets
                .entry(method)
                .or_insert_with(|| TokenBucket::new(DEFAULT_REQUESTS, DEFAULT_PER_MS));
        }

        Self {
            limits: limits.to_vec(),
            buckets,
            blocked_until: None,
        }
    }

    /// The source asked us to slow down. Holds every method back until the
    /// window passes, so the rest of a sweep paces itself instead of spending
    /// the next forty requests earning the same answer.
    pub fn penalise(&mut self, wait: Duration) {
        let until = Instant::now() + wait;

        if self.blocked_until.is_none_or(|current| until > current) {
            self.blocked_until = Some(until);
            self.hold_buckets(until);
        }
    }

    // The penalty is written into the buckets rather than compared against at
    // reserve time, so calls that arrive during it queue up behind its end
    // instead of all waking at the same instant.
    fn hold_buckets(&mut self, until: Instant) {
        for bucket in self.buckets.values_mut() {
            bucket.hold_until(until);
        }
    }

    // Fresh buckets start full, so an unconditional swap would hand out a free
    // burst every time the budget is re-read. Re-reading usually confirms what
    // is already installed, and that case has to leave the spent tokens alone.
    pub fn replace(&mut self, limits: &[RateLimit]) -> bool {
        if self.limits == limits {
            return false;
        }

        let blocked_until = self.blocked_until;
        *self = Self::new(limits);
        self.blocked_until = blocked_until;
        if let Some(until) = blocked_until {
            self.hold_buckets(until);
        }
        true
    }

    /// Claims the next slot for `method` and returns how long to wait for it.
    pub fn reserve(&mut self, method: SourceMethod) -> Duration {
        self.reserve_at(method, Instant::now())
    }

    fn reserve_at(&mut self, method: SourceMethod, now: Instant) -> Duration {
        self.buckets
            .get_mut(&method)
            .map(|bucket| bucket.reserve(now))
            .unwrap_or(Duration::ZERO)
    }
}

struct TokenBucket {
    capacity: f64,
    tokens: f64,
    per_token_ms: f64,
    updated: Instant,
}

impl TokenBucket {
    fn new(requests: u32, per_ms: u64) -> Self {
        let capacity = f64::from(requests);
        Self {
            capacity,
            tokens: capacity,
            per_token_ms: (per_ms as f64 / capacity).min(MAX_PER_TOKEN_MS),
            updated: Instant::now(),
        }
    }

    // `updated` sits in the future while calls are queued: it is the last slot
    // handed out, and the next one is measured from there rather than from now.
    fn reserve(&mut self, now: Instant) -> Duration {
        let base = self.updated.max(now);
        let elapsed_ms = base.duration_since(self.updated).as_secs_f64() * 1000.0;
        self.tokens = (self.tokens + elapsed_ms / self.per_token_ms).min(self.capacity);
        self.updated = base;

        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
        } else {
            let missing_ms = (1.0 - self.tokens) * self.per_token_ms;
            self.tokens = 0.0;
            self.updated = base + Duration::from_secs_f64(missing_ms / 1000.0);
        }

        self.updated.saturating_duration_since(now)
    }

    // Leaves exactly one token at `until`: the first call goes out the moment
    // the hold ends and the rest follow at the steady rate, rather than a full
    // bucket greeting the site that just asked for less. A queue already
    // reaching past `until` satisfies the hold as it stands.
    fn hold_until(&mut self, until: Instant) {
        if self.updated < until {
            self.updated = until;
            self.tokens = 1.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_a_burst_then_throttles() {
        let mut bucket = TokenBucket::new(3, 1_000);
        let now = Instant::now();
        assert!(bucket.reserve(now).is_zero());
        assert!(bucket.reserve(now).is_zero());
        assert!(bucket.reserve(now).is_zero());

        let wait = bucket.reserve(now);
        assert!(wait >= Duration::from_millis(300) && wait <= Duration::from_millis(340));
    }

    fn assert_near(actual: Duration, expected: Duration) {
        assert!(
            actual.abs_diff(expected) < Duration::from_millis(1),
            "expected about {expected:?}, got {actual:?}"
        );
    }

    #[test]
    fn simultaneous_calls_are_spaced_out() {
        let mut limiter = RateLimiter::new(&[RateLimit::per_second(SourceMethod::Search, 1)]);
        let now = Instant::now();

        for i in 0..5 {
            let wait = limiter.reserve_at(SourceMethod::Search, now);
            assert_near(wait, Duration::from_secs(i));
        }

        // A later arrival joins the back of the queue, not the middle of it.
        let later = now + Duration::from_millis(2_500);
        let wait = limiter.reserve_at(SourceMethod::Search, later);
        assert_near(wait, Duration::from_millis(2_500));
    }

    #[test]
    fn concurrent_callers_are_spaced_out() {
        let limiter = std::sync::Mutex::new(RateLimiter::new(&[RateLimit::per_second(
            SourceMethod::Search,
            1,
        )]));

        let mut waits: Vec<Duration> = std::thread::scope(|s| {
            let callers: Vec<_> = (0..5)
                .map(|_| s.spawn(|| limiter.lock().unwrap().reserve(SourceMethod::Search)))
                .collect();
            callers.into_iter().map(|c| c.join().unwrap()).collect()
        });
        waits.sort();

        for (wait, expected) in waits.into_iter().zip(0..) {
            let expected = Duration::from_secs(expected);
            assert!(
                wait.abs_diff(expected) < Duration::from_millis(500),
                "expected about {expected:?}, got {wait:?}"
            );
        }
    }

    #[test]
    fn calls_made_during_a_penalty_wake_spaced_out() {
        // A budget with burst to spare, which is what would otherwise all land
        // on the site the instant the penalty ends.
        let mut limiter = RateLimiter::new(&[RateLimit::per_second(SourceMethod::Search, 4)]);
        limiter.penalise(Duration::from_secs(30));
        let until = limiter.blocked_until.unwrap();
        let now = until - Duration::from_secs(20);

        for i in 0..5 {
            let wait = limiter.reserve_at(SourceMethod::Search, now);
            assert_near(
                wait,
                Duration::from_secs(20) + Duration::from_millis(250) * i,
            );
        }
    }

    #[test]
    fn a_penalty_shorter_than_the_queue_does_not_reorder_it() {
        let mut limiter = RateLimiter::new(&[]);
        let now = Instant::now();
        for _ in 0..5 {
            limiter.reserve_at(SourceMethod::Search, now);
        }

        limiter.penalise(Duration::from_secs(1));

        let wait = limiter.reserve_at(SourceMethod::Search, now);
        assert_near(wait, Duration::from_secs(5));
    }

    #[test]
    fn a_new_budget_still_spaces_calls_after_a_penalty() {
        let mut limiter = RateLimiter::new(&[]);
        limiter.penalise(Duration::from_secs(30));
        let until = limiter.blocked_until.unwrap();

        assert!(limiter.replace(&[RateLimit::per_second(SourceMethod::Search, 2)]));
        assert_eq!(limiter.blocked_until, Some(until));

        let now = until - Duration::from_secs(10);
        let first = limiter.reserve_at(SourceMethod::Search, now);
        let second = limiter.reserve_at(SourceMethod::Search, now);
        assert_near(first, Duration::from_secs(10));
        assert_near(second, Duration::from_millis(10_500));
    }

    #[test]
    fn an_undeclared_method_falls_back_to_the_floor() {
        let mut limiter = RateLimiter::new(&[]);

        // The first call is free -- a fresh bucket is full -- and the second
        // pays, which is what "one a second" means.
        assert!(limiter.reserve(SourceMethod::Search).is_zero());
        assert!(!limiter.reserve(SourceMethod::Search).is_zero());
    }

    #[test]
    fn declaring_one_method_does_not_unthrottle_the_rest() {
        let mut limiter = RateLimiter::new(&[RateLimit::per_second(SourceMethod::Search, 50)]);

        for _ in 0..10 {
            assert!(
                limiter.reserve(SourceMethod::Search).is_zero(),
                "the declared budget should be honoured"
            );
        }

        assert!(limiter.reserve(SourceMethod::Chapters).is_zero());
        assert!(
            !limiter.reserve(SourceMethod::Chapters).is_zero(),
            "an undeclared method ran flat out alongside a declared one"
        );
    }

    #[test]
    fn a_penalty_holds_every_method_back() {
        let mut limiter = RateLimiter::new(&[RateLimit::per_second(SourceMethod::Search, 100)]);
        limiter.penalise(Duration::from_secs(30));

        let wait = limiter.reserve(SourceMethod::Search);
        assert!(
            wait > Duration::from_secs(29),
            "a 429 on one method left the others going"
        );
    }

    #[test]
    fn a_penalty_survives_a_budget_re_read() {
        let mut limiter = RateLimiter::new(&[]);
        limiter.penalise(Duration::from_secs(30));

        limiter.replace(&[RateLimit::per_second(SourceMethod::Search, 5)]);

        assert!(
            limiter.reserve(SourceMethod::Search) > Duration::from_secs(29),
            "re-reading the budget cleared a backoff the source had asked for"
        );
    }

    #[test]
    fn re_reading_the_same_budget_does_not_refill() {
        let limits = vec![RateLimit::new(SourceMethod::Search, 2, 1_000)];
        let mut limiter = RateLimiter::new(&limits);

        assert!(limiter.reserve(SourceMethod::Search).is_zero());
        assert!(limiter.reserve(SourceMethod::Search).is_zero());

        assert!(
            !limiter.replace(&limits),
            "an unchanged budget should not be reinstalled"
        );
        assert!(
            !limiter.reserve(SourceMethod::Search).is_zero(),
            "re-reading the same budget handed out a free burst"
        );
    }

    #[test]
    fn an_absurd_window_is_capped() {
        let mut limiter = RateLimiter::new(&[RateLimit::new(SourceMethod::Search, 1, u64::MAX)]);
        let now = Instant::now();

        assert!(limiter.reserve_at(SourceMethod::Search, now).is_zero());
        assert_near(
            limiter.reserve_at(SourceMethod::Search, now),
            Duration::from_secs(300),
        );
    }

    #[test]
    fn a_raised_budget_takes_effect() {
        let mut limiter = RateLimiter::new(&[RateLimit::new(SourceMethod::Search, 1, 60_000)]);

        assert!(limiter.reserve(SourceMethod::Search).is_zero());
        assert!(!limiter.reserve(SourceMethod::Search).is_zero());

        // What an API key that lifts the ceiling looks like once the configured
        // instance reports its real budget.
        assert!(limiter.replace(&[RateLimit::new(SourceMethod::Search, 4, 60_000)]));
        assert!(limiter.reserve(SourceMethod::Search).is_zero());
    }
}
