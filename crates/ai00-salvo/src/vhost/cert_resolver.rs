use std::path::Path;
use std::sync::Arc;

use dashmap::DashMap;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::server::{ClientHello, ResolvesServerCert};
use rustls::sign::CertifiedKey;

use crate::models::VHostConfig;

#[derive(Debug)]
pub struct VHostCertResolver {
    certs: DashMap<String, Arc<CertifiedKey>>,
}

impl VHostCertResolver {
    pub fn new() -> Self {
        Self {
            certs: DashMap::new(),
        }
    }

    pub fn load_from_vhosts(&self, vhosts: &[VHostConfig], ssl_dir: &str) {
        for vhost in vhosts {
            if !vhost.ssl_enabled {
                continue;
            }
            let _ = self.load_vhost(vhost, ssl_dir);
        }
    }

    pub fn reload_vhost(&self, vhost: &VHostConfig, ssl_dir: &str) -> anyhow::Result<()> {
        if !vhost.ssl_enabled {
            for domain in &vhost.server_name {
                self.certs.remove(domain);
            }
            return Ok(());
        }
        self.load_vhost(vhost, ssl_dir)?;
        Ok(())
    }

    fn load_vhost(&self, vhost: &VHostConfig, ssl_dir: &str) -> anyhow::Result<()> {
        let cert_dir = Path::new(ssl_dir).join(&vhost.name);
        let cert_path = cert_dir.join("cert.pem");
        let key_path = cert_dir.join("key.pem");

        tracing::info!("CertResolver: load_vhost name={}, cert_dir={:?}, cert_exists={}, key_exists={}", vhost.name, cert_dir, cert_path.exists(), key_path.exists());

        if !cert_path.exists() || !key_path.exists() {
            return Err(anyhow::anyhow!("cert or key not found for {}", vhost.name));
        }

        let cert_chain: Vec<CertificateDer<'static>> =
            CertificateDer::pem_file_iter(&cert_path)
                .map_err(|e| anyhow::anyhow!("read cert: {}", e))?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| anyhow::anyhow!("parse cert: {}", e))?;

        let key = PrivateKeyDer::from_pem_file(&key_path)
            .map_err(|e| anyhow::anyhow!("read key: {}", e))?;

        let signing_key = rustls::crypto::ring::sign::any_supported_type(&key)
            .map_err(|e| anyhow::anyhow!("signing key: {}", e))?;

        let certified_key = Arc::new(CertifiedKey::new(cert_chain, signing_key));

        for domain in &vhost.server_name {
            tracing::info!("CertResolver: inserting cert for domain={}", domain);
            self.certs.insert(domain.clone(), certified_key.clone());
        }

        Ok(())
    }
}

impl ResolvesServerCert for VHostCertResolver {
    fn resolve(&self, client_hello: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        let name = client_hello.server_name()?;
        let name_str = format!("{}", name);
        tracing::info!("CertResolver: resolve SNI raw={:?} str={}", name, name_str);
        let result = self.certs.get(&name_str).map(|v| v.clone());
        tracing::info!("CertResolver: resolve result for {}: found={}", name_str, result.is_some());
        result
    }
}
