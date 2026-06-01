use chrono::{DateTime, Duration, Utc};
use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub fn generate_self_signed_cert(domain: &str, out_dir: &str) -> anyhow::Result<()> {
    fs::create_dir_all(out_dir)?;

    let mut params = CertificateParams::new(vec![domain.to_string()])?;
    params.distinguished_name = DistinguishedName::new();
    params
        .distinguished_name
        .push(DnType::CommonName, domain.to_string());

    let key_pair = KeyPair::generate()?;
    let cert = params.self_signed(&key_pair)?;

    let cert_pem = cert.pem();
    let key_pem = key_pair.serialize_pem();

    fs::write(format!("{}/cert.pem", out_dir), cert_pem)?;
    fs::write(format!("{}/key.pem", out_dir), key_pem)?;

    let meta = CertMeta {
        domain: domain.to_string(),
        domains: vec![],
        issuer: "Self-Signed (Ai00_Salvo)".to_string(),
        not_before: Utc::now().to_rfc3339(),
        not_after: (Utc::now() + Duration::days(365)).to_rfc3339(),
    };
    fs::write(format!("{}/meta.json", out_dir), serde_json::to_string_pretty(&meta)?)?;

    Ok(())
}

pub fn read_cert_info(cert_dir: &str) -> Option<CertInfo> {
    let meta: CertMeta = serde_json::from_str(&fs::read_to_string(format!("{}/meta.json", cert_dir)).ok()?).ok()?;
    let expires = DateTime::parse_from_rfc3339(&meta.not_after).ok()?;
    let now = Utc::now();
    let days_remaining = (expires.timestamp() - now.timestamp()) / 86400;

    let domains = if !meta.domains.is_empty() {
        meta.domains.clone()
    } else if !meta.domain.is_empty() {
        vec![meta.domain.clone()]
    } else {
        vec![]
    };

    Some(CertInfo {
        issuer: meta.issuer,
        domains,
        not_before: Some(meta.not_before.clone()),
        not_after: Some(meta.not_after.clone()),
        days_remaining: Some(days_remaining),
    })
}

pub fn cert_exists(cert_dir: &str) -> bool {
    Path::new(&format!("{}/cert.pem", cert_dir)).exists()
        && Path::new(&format!("{}/key.pem", cert_dir)).exists()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CertMeta {
    #[serde(default)]
    domain: String,
    #[serde(default)]
    domains: Vec<String>,
    issuer: String,
    #[serde(default, alias = "generated_at")]
    not_before: String,
    #[serde(default, alias = "expires_at")]
    not_after: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CertInfo {
    pub issuer: String,
    pub domains: Vec<String>,
    pub not_before: Option<String>,
    pub not_after: Option<String>,
    pub days_remaining: Option<i64>,
}
