use std::path::Path;

use dashmap::DashMap;
use instant_acme::{
    Account, AuthorizationStatus, ChallengeType, Identifier,
    LetsEncrypt, NewAccount, NewOrder, OrderStatus, RetryPolicy,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CertMeta {
    pub issuer: String,
    pub domains: Vec<String>,
    pub not_before: String,
    pub not_after: String,
}

#[derive(Debug, Clone)]
pub struct CertificateInfo {
    pub issuer: String,
    pub domains: Vec<String>,
    pub not_before: String,
    pub not_after: String,
}

pub struct AcmeManager {
    account: Account,
    challenges: DashMap<String, String>,
    staging: bool,
}

impl std::fmt::Debug for AcmeManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AcmeManager")
            .field("staging", &self.staging)
            .finish_non_exhaustive()
    }
}

impl AcmeManager {
    pub async fn new(staging: bool, account_key_dir: &Path) -> anyhow::Result<Self> {
        let credentials_path = account_key_dir.join("acme-credentials.json");
        tokio::fs::create_dir_all(account_key_dir).await?;

        let account = if credentials_path.exists() {
            let creds_json = tokio::fs::read_to_string(&credentials_path).await?;
            let credentials: instant_acme::AccountCredentials = serde_json::from_str(&creds_json)?;
            Account::builder()?
                .from_credentials(credentials)
                .await?
        } else {
            let new_account = NewAccount {
                contact: &[],
                terms_of_service_agreed: true,
                only_return_existing: false,
            };
            let (account, credentials) = Account::builder()?
                .create(
                    &new_account,
                    if staging {
                        LetsEncrypt::Staging.url().to_owned()
                    } else {
                        LetsEncrypt::Production.url().to_owned()
                    },
                    None,
                )
                .await?;
            tokio::fs::write(
                &credentials_path,
                serde_json::to_string_pretty(&credentials)?,
            )
            .await?;
            account
        };

        Ok(Self {
            account,
            challenges: DashMap::new(),
            staging,
        })
    }

    pub async fn request_certificate(
        &self,
        domains: &[String],
        _email: &str,
        cert_dir: &Path,
    ) -> anyhow::Result<CertificateInfo> {
        tracing::info!("ACME: requesting certificate for domains: {:?}", domains);
        let identifiers: Vec<_> = domains
            .iter()
            .map(|d| Identifier::Dns(d.clone()))
            .collect();

        let mut order = self
            .account
            .new_order(&NewOrder::new(&identifiers))
            .await?;
        tracing::info!("ACME: new order created");

        let mut authorizations = order.authorizations();
        while let Some(result) = authorizations.next().await {
            let mut authz = result?;
            tracing::info!("ACME: authz status={:?}", authz.status);
            match authz.status {
                AuthorizationStatus::Pending => {}
                AuthorizationStatus::Valid => continue,
                _ => continue,
            }

            let mut challenge = authz
                .challenge(ChallengeType::Http01)
                .ok_or_else(|| anyhow::anyhow!("no http01 challenge found"))?;

            let token = challenge.token.to_string();
            let key_auth = challenge.key_authorization().as_str().to_string();
            tracing::info!("ACME: challenge token={}, key_auth={}", token, key_auth);
            self.challenges.insert(token.clone(), key_auth.clone());

            challenge.set_ready().await?;
            tracing::info!("ACME: challenge set_ready() succeeded for token={}", token);
        }

        tracing::info!("ACME: polling order readiness...");
        let status = order.poll_ready(&RetryPolicy::default()).await?;
        tracing::info!("ACME: order status={:?}", status);
        if status != OrderStatus::Ready {
            tracing::error!("ACME: order not ready: {:?}", status);
            return Err(anyhow::anyhow!("order not ready: {:?}", status));
        }

        let private_key_pem = order.finalize().await?;
        let cert_chain_pem = order.poll_certificate(&RetryPolicy::default()).await?;
        tracing::info!("ACME: certificate obtained successfully");

        tokio::fs::create_dir_all(cert_dir).await?;
        tokio::fs::write(cert_dir.join("key.pem"), private_key_pem).await?;
        tokio::fs::write(cert_dir.join("cert.pem"), &cert_chain_pem).await?;

        let cert_info = Self::parse_cert_info(&cert_chain_pem, domains)?;

        let meta = CertMeta {
            issuer: "Let's Encrypt".to_string(),
            domains: domains.to_vec(),
            not_before: cert_info.not_before.clone(),
            not_after: cert_info.not_after.clone(),
        };
        tokio::fs::write(
            cert_dir.join("meta.json"),
            serde_json::to_string_pretty(&meta)?,
        )
        .await?;

        Ok(cert_info)
    }

    pub fn get_challenge_response(&self, token: &str) -> Option<String> {
        self.challenges.get(token).map(|v| v.clone())
    }

    pub fn needs_renewal(cert_dir: &Path, days_before: i64) -> bool {
        let meta_path = cert_dir.join("meta.json");
        if !meta_path.exists() {
            return true;
        }
        let meta: CertMeta = match std::fs::read_to_string(&meta_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
        {
            Some(m) => m,
            None => return true,
        };
        let not_after = match chrono::DateTime::parse_from_rfc3339(&meta.not_after) {
            Ok(dt) => dt,
            Err(_) => return true,
        };
        let now = chrono::Utc::now();
        let days_remaining = (not_after.timestamp() - now.timestamp()) / 86400;
        days_remaining < days_before
    }

    fn parse_cert_info(cert_pem: &str, domains: &[String]) -> anyhow::Result<CertificateInfo> {
    let pem = x509_parser::pem::Pem::iter_from_buffer(cert_pem.as_bytes())
        .next()
        .ok_or_else(|| anyhow::anyhow!("no PEM data found in certificate"))??;

    let (_, x509) = x509_parser::parse_x509_certificate(&pem.contents)?;

    let issuer = x509.issuer().to_string();
    let not_before = chrono::DateTime::from_timestamp(x509.validity().not_before.timestamp(), 0)
        .map(|dt| dt.to_rfc3339())
        .unwrap_or_else(|| "unknown".to_string());
    let not_after = chrono::DateTime::from_timestamp(x509.validity().not_after.timestamp(), 0)
        .map(|dt| dt.to_rfc3339())
        .unwrap_or_else(|| "unknown".to_string());

    Ok(CertificateInfo {
        issuer,
        domains: domains.to_vec(),
        not_before,
        not_after,
    })
}
}
