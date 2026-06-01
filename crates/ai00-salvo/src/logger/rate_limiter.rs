use std::io::{self, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tracing_appender::rolling::{RollingFileAppender, RollingWriter};
use tracing_subscriber::fmt::MakeWriter;

const DEFAULT_MAX_LINE_SIZE: u64 = 8192;
const DEFAULT_REFILL_RATE: u64 = 5 * 1024 * 1024;
const DEFAULT_MAX_FILE_SIZE: u64 = 512 * 1024 * 1024;

pub struct SharedRateLimiter {
    state: Mutex<RateLimiterState>,
    pub dropped: AtomicU64,
    pub total_written: AtomicU64,
}

struct RateLimiterState {
    tokens: u64,
    last_refill: Instant,
    max_tokens: u64,
    refill_rate: u64,
    max_file_size: u64,
    max_line_size: u64,
}

impl SharedRateLimiter {
    pub fn new(
        max_mb_per_sec: Option<u64>,
        max_file_mb: Option<u64>,
        max_line_bytes: Option<u64>,
    ) -> Self {
        let refill_rate = max_mb_per_sec
            .unwrap_or(DEFAULT_REFILL_RATE / (1024 * 1024))
            .max(1)
            .min(50)
            * 1024
            * 1024;
        let max_tokens = refill_rate * 2;

        let max_file_size = max_file_mb
            .unwrap_or(DEFAULT_MAX_FILE_SIZE / (1024 * 1024))
            .max(1)
            .min(1024)
            * 1024
            * 1024;

        let max_line_size = max_line_bytes
            .unwrap_or(DEFAULT_MAX_LINE_SIZE)
            .max(256)
            .min(65536);

        Self {
            state: Mutex::new(RateLimiterState {
                tokens: max_tokens,
                last_refill: Instant::now(),
                max_tokens,
                refill_rate,
                max_file_size,
                max_line_size,
            }),
            dropped: AtomicU64::new(0),
            total_written: AtomicU64::new(0),
        }
    }
}

pub struct RateLimitedWriter<'a> {
    inner: RollingWriter<'a>,
    limiter: &'a SharedRateLimiter,
}

impl Write for RateLimitedWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let buf_original_len = buf.len() as u64;

        let mut state = self.limiter.state.lock().unwrap();

        let now = Instant::now();
        let elapsed = now.duration_since(state.last_refill).as_secs_f64();
        if elapsed > 0.0 && state.refill_rate > 0 {
            let new_tokens = (elapsed * state.refill_rate as f64) as u64;
            state.tokens = (state.tokens + new_tokens).min(state.max_tokens);
            state.last_refill = now;
        }

        let max_line = state.max_line_size as usize;
        let truncated = if buf.len() > max_line {
            &buf[..max_line]
        } else {
            buf
        };
        let n = truncated.len() as u64;

        if state.refill_rate > 0 && n > state.tokens {
            state.tokens = 0;
            self.limiter.dropped.fetch_add(n, Ordering::Relaxed);
            return Ok(buf_original_len as usize);
        }

        let current_size = self.limiter.total_written.load(Ordering::Relaxed);
        if state.max_file_size > 0 && current_size + n > state.max_file_size {
            self.limiter.dropped.fetch_add(n, Ordering::Relaxed);
            return Ok(buf_original_len as usize);
        }

        if state.refill_rate > 0 {
            state.tokens -= n;
        }

        let written = self.inner.write(truncated)?;
        self.limiter
            .total_written
            .fetch_add(written as u64, Ordering::Relaxed);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

pub struct RateLimitedMakeWriter {
    inner: RollingFileAppender,
    limiter: Arc<SharedRateLimiter>,
}

impl RateLimitedMakeWriter {
    pub fn new(inner: RollingFileAppender, limiter: Arc<SharedRateLimiter>) -> Self {
        Self { inner, limiter }
    }
}

impl<'a> MakeWriter<'a> for RateLimitedMakeWriter {
    type Writer = RateLimitedWriter<'a>;

    fn make_writer(&'a self) -> Self::Writer {
        RateLimitedWriter {
            inner: self.inner.make_writer(),
            limiter: &self.limiter,
        }
    }

    fn make_writer_for(&'a self, _meta: &tracing::Metadata<'_>) -> Self::Writer {
        RateLimitedWriter {
            inner: self.inner.make_writer(),
            limiter: &self.limiter,
        }
    }
}