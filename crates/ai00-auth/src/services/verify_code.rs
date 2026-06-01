use std::sync::Arc;

use chrono::{Duration, Utc};
use dashmap::DashMap;

use crate::models::{CodePurpose, VerificationCode};

#[derive(Clone)]
pub struct VerifyCodeService {
    codes: Arc<DashMap<String, VerificationCode>>,
}

impl VerifyCodeService {
    pub fn new() -> Self {
        Self {
            codes: Arc::new(DashMap::new()),
        }
    }

    pub fn generate(&self, email: &str, purpose: &CodePurpose, ttl_secs: u64) -> String {
        let code = format!("{:06}", rand::random::<u32>() % 1_000_000);
        let key = format!("{}:{:?}", email, purpose);
        let now = Utc::now();
        let vc = VerificationCode {
            email: email.to_string(),
            code: code.clone(),
            purpose: purpose.clone(),
            attempts: 0,
            created_at: now,
            expires_at: now + Duration::seconds(ttl_secs as i64),
        };
        self.codes.insert(key, vc);
        code
    }

    pub fn verify(&self, email: &str, code: &str, purpose: &CodePurpose, max_attempts: u32) -> bool {
        let key = format!("{}:{:?}", email, purpose);
        let mut entry = match self.codes.get_mut(&key) {
            Some(e) => e,
            None => return false,
        };

        if Utc::now() > entry.expires_at {
            return false;
        }

        if entry.attempts >= max_attempts {
            return false;
        }

        entry.attempts += 1;

        if entry.code == code {
            self.codes.remove(&key);
            true
        } else {
            false
        }
    }

    pub fn can_resend(&self, email: &str, purpose: &CodePurpose, cooldown_secs: u64) -> bool {
        let key = format!("{}:{:?}", email, purpose);
        match self.codes.get(&key) {
            Some(entry) => {
                let elapsed = (Utc::now() - entry.created_at).num_seconds() as u64;
                elapsed >= cooldown_secs
            }
            None => true,
        }
    }

    pub async fn start_cleanup_task(&self, interval_secs: u64) {
        let codes = self.codes.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(interval_secs));
            loop {
                interval.tick().await;
                let now = Utc::now();
                codes.retain(|_, v| now <= v.expires_at);
            }
        });
    }
}
