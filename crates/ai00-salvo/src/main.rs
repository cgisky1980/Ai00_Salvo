use salvo::prelude::*;
use salvo::cors::Cors;
use salvo::logging::Logger;
use salvo::conn::rustls::ServerConfig;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use ai00_salvo::api;
use ai00_salvo::auth;
use ai00_salvo::logger;
use ai00_salvo::config::ServerConfig as AppServerConfig;
use ai00_salvo::vhost;
use ai00_salvo::AppState;

struct ConfigStream {
    rx: tokio::sync::watch::Receiver<ServerConfig>,
    changed: Option<Pin<Box<dyn futures_util::Future<Output = Result<(), tokio::sync::watch::error::RecvError>> + Send>>>,
}

impl futures_util::stream::Stream for ConfigStream {
    type Item = ServerConfig;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        if let Some(mut fut) = self.changed.take() {
            match fut.as_mut().poll(cx) {
                Poll::Ready(Ok(())) => {
                    let config = (*self.rx.borrow()).clone();
                    let mut rx = self.rx.clone();
                    self.changed = Some(Box::pin(async move { rx.changed().await }));
                    Poll::Ready(Some(config))
                }
                Poll::Ready(Err(_)) => Poll::Ready(None),
                Poll::Pending => {
                    self.changed = Some(fut);
                    Poll::Pending
                }
            }
        } else {
            let config = (*self.rx.borrow()).clone();
            let mut rx = self.rx.clone();
            self.changed = Some(Box::pin(async move { rx.changed().await }));
            Poll::Ready(Some(config))
        }
    }
}

impl salvo::conn::IntoConfigStream<ServerConfig> for ConfigStream {
    type Stream = Self;
    fn into_stream(self) -> Self::Stream {
        self
    }
}

fn build_tls_config(vhosts: &[ai00_salvo::models::VHostConfig], ssl_dir: &str) -> ServerConfig {
    let cert_resolver = Arc::new(vhost::cert_resolver::VHostCertResolver::new());
    cert_resolver.load_from_vhosts(vhosts, ssl_dir);
    ServerConfig::builder()
        .with_no_client_auth()
        .with_cert_resolver(cert_resolver)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = rustls::crypto::ring::default_provider().install_default();

    let config = AppServerConfig::load("config/server.toml")?;
    logger::init_logger(&config.log)?;

    let state = AppState::new(config.clone()).await?;

    let mut auth_config = ai00_auth::config::AuthConfig::load("config/auth.toml")?;
    if let Ok(admin_key) = std::env::var("AUTH_ADMIN_KEY") {
        auth_config.initial_admin_key = Some(admin_key);
    }
    if auth_config.initial_admin_key.is_none() {
        tracing::warn!("AUTH_ADMIN_KEY not set; admin API Key creation will be unavailable");
    }
    let auth_state = ai00_auth::AppState::new(auth_config).await?;
    auth_state.verify_code_service.start_cleanup_task(60).await;
    let vhosts = vhost::loader::VHostLoader::load_from_dir(&config.vhost.config_dir).await;
    *state.vhosts.write().await = vhosts;

    state.system_monitor.start(config.manager.system_metrics_interval).await;

    let cors = {
        let mut c = Cors::new()
            .allow_methods(vec![
                salvo::http::Method::GET,
                salvo::http::Method::POST,
                salvo::http::Method::PUT,
                salvo::http::Method::DELETE,
                salvo::http::Method::OPTIONS,
            ])
            .allow_headers("*");
        if config.admin.cors_origins.is_empty() {
            c = c.allow_origin("*");
        } else {
            for origin in &config.admin.cors_origins {
                c = c.allow_origin(origin);
            }
        }
        c.into_handler()
    };

    let make_api_router = {
        let state = state.clone();
        let auth_state = auth_state.clone();
        move || {
            Router::new()
                .hoop(affix_state::inject(state.clone()))
                .push(Router::with_path("api/health").get(health))
                .push(Router::with_path("api/auth/login").post(api::auth::login))
                .push(Router::with_path("api/auth/refresh").post(api::auth::refresh))
                .push(Router::with_path("api/auth/register").post(api::auth::register))
                .push(
                    Router::with_path("api/auth/logout")
                        .hoop(auth::auth_middleware())
                        .post(auth::middleware::logout),
                )
                .push(
                    Router::with_path("api/auth/password")
                        .hoop(auth::auth_middleware())
                        .put(api::users::change_password),
                )
                .push(
                    Router::with_path("api/v2/auth")
                        .push(ai00_auth::build_auth_router(auth_state.clone())),
                )
                .push(
                    Router::with_path("api")
                        .hoop(auth::auth_middleware())
                        .push(
                            Router::with_path("system/info")
                                .hoop(auth::rbac_middleware("system", "read"))
                                .get(api::system::system_info),
                        )
                        .push(
                            Router::with_path("system/metrics")
                                .hoop(auth::rbac_middleware("system", "read"))
                                .get(api::system::system_metrics),
                        )
                        .push(
                            Router::with_path("processes")
                                .hoop(auth::rbac_middleware("processes", "read"))
                                .get(api::process::list_processes)
                                .hoop(auth::rbac_middleware("processes", "write"))
                                .post(api::process::start_process),
                        )
                        .push(
                            Router::with_path("processes/{id}/stop")
                                .hoop(auth::rbac_middleware("processes", "write"))
                                .post(api::process::stop_process),
                        )
                        .push(
                            Router::with_path("processes/{id}")
                                .hoop(auth::rbac_middleware("processes", "write"))
                                .delete(api::process::delete_process),
                        )
                        .push(
                            Router::with_path("processes/{id}/logs")
                                .hoop(auth::rbac_middleware("processes", "read"))
                                .get(api::process::process_logs),
                        )
                        .push(
                            Router::with_path("vhosts")
                                .hoop(auth::rbac_middleware("vhosts", "read"))
                                .get(api::vhost::list_vhosts)
                                .hoop(auth::rbac_middleware("vhosts", "write"))
                                .post(api::vhost::create_vhost),
                        )
                        .push(
                            Router::with_path("vhosts/{id}")
                                .hoop(auth::rbac_middleware("vhosts", "read"))
                                .get(api::vhost::get_vhost)
                                .hoop(auth::rbac_middleware("vhosts", "write"))
                                .put(api::vhost::update_vhost)
                                .delete(api::vhost::delete_vhost),
                        )
                        .push(
                            Router::with_path("vhosts/{id}/ssl/status")
                                .hoop(auth::rbac_middleware("vhosts", "read"))
                                .get(api::vhost::ssl_status),
                        )
                        .push(
                            Router::with_path("vhosts/{id}/ssl/apply")
                                .hoop(auth::rbac_middleware("vhosts", "write"))
                                .post(api::vhost::apply_ssl),
                        )
                        .push(
                            Router::with_path("vhosts/{id}/logs")
                                .hoop(auth::rbac_middleware("vhosts", "read"))
                                .get(api::vhost::vhost_logs),
                        )
                        .push(
                            Router::with_path("config")
                                .hoop(auth::rbac_middleware("config", "read"))
                                .get(api::config::get_config)
                                .hoop(auth::rbac_middleware("config", "write"))
                                .put(api::config::update_config),
                        )
                        .push(
                            Router::with_path("users")
                                .hoop(auth::rbac_middleware("users", "read"))
                                .get(api::users::list_users),
                        )
                        .push(
                            Router::with_path("plugins")
                                .hoop(auth::rbac_middleware("plugins", "read"))
                                .get(api::plugin::list_plugins)
                                .hoop(auth::rbac_middleware("plugins", "run"))
                                .post(api::plugin::run_plugin),
                        )
                        .push(
                            Router::with_path("scripts/compile")
                                .hoop(auth::rbac_middleware("scripts", "write"))
                                .post(api::scripts::compile_script),
                        )
                        .push(
                            Router::with_path("scripts/compile-all")
                                .hoop(auth::rbac_middleware("scripts", "write"))
                                .post(api::scripts::compile_all),
                        )
                        .push(
                            Router::with_path("scripts/metrics")
                                .hoop(auth::rbac_middleware("scripts", "read"))
                                .get(api::scripts::get_metrics),
                        )
                        .push(
                            Router::with_path("files/list")
                                .hoop(auth::rbac_middleware("files", "read"))
                                .get(api::files::list_files),
                        )
                        .push(
                            Router::with_path("files/read")
                                .hoop(auth::rbac_middleware("files", "read"))
                                .get(api::files::read_file),
                        )
                        .push(
                            Router::with_path("files/write")
                                .hoop(auth::rbac_middleware("files", "write"))
                                .post(api::files::write_file),
                        )
                        .push(
                            Router::with_path("files/delete")
                                .hoop(auth::rbac_middleware("files", "write"))
                                .delete(api::files::delete_file),
                        )
                        .push(
                            Router::with_path("files/mkdir")
                                .hoop(auth::rbac_middleware("files", "write"))
                                .post(api::files::create_dir),
                        )
                        .push(
                            Router::with_path("files/rename")
                                .hoop(auth::rbac_middleware("files", "write"))
                                .post(api::files::rename_file),
                        )
                        .push(
                            Router::with_path("files/upload")
                                .hoop(auth::rbac_middleware("files", "write"))
                                .post(api::files::upload_file),
                        )
                        .push(
                            Router::with_path("files/test-script")
                                .hoop(auth::rbac_middleware("plugins", "run"))
                                .post(api::files::test_script),
                        )
                        .push(
                            Router::with_path("files/annotations")
                                .hoop(auth::rbac_middleware("files", "read"))
                                .get(api::files::get_annotations),
                        )
                        .push(
                            Router::with_path("files/annotations/parse")
                                .hoop(auth::rbac_middleware("files", "read"))
                                .post(api::files::parse_annotations),
                        )
                        .push(Router::with_path("ws").get(ai00_salvo::ws::ws_handler)),
                )
        }
    };

    let root = std::env::current_dir()?.join("web/dist");
    tracing::info!("Serving admin static files from: {:?}", root);

    let make_static_router = {
        let root = root.clone();
        move || {
            Router::new()
                .push(
                    Router::with_path("assets/{**}")
                        .get(salvo::serve_static::StaticDir::new(root.join("assets")))
                )
                .push(
                    Router::new()
                        .get(salvo::serve_static::StaticFile::new(root.join("index.html")))
                )
                .push(
                    Router::with_path("{**path}")
                        .get(salvo::serve_static::StaticFile::new(root.join("index.html")))
                )
        }
    };

    let admin_router = Router::new()
        .hoop(Logger::new())
        .hoop(cors)
        .push(make_api_router())
        .push(make_static_router());

    let sites_dir = config.vhost.sites_dir.clone();
    let ssl_dir = config.vhost.ssl_dir.clone();
    let logs_dir = config.vhost.logs_dir.clone();
    let vhosts_snapshot = state.vhosts.read().await.clone();

    let vhost_http_router = Router::new()
        .hoop(affix_state::inject(state.clone()))
        .hoop(Logger::new())
        .push(
            Router::with_path("/.well-known/acme-challenge/{token}")
                .goal(vhost::router::acme_challenge_handler),
        )
        .push(make_api_router())
        .push(vhost::router::build_vhost_router(&vhosts_snapshot, &sites_dir, &logs_dir))
        .push(make_static_router());

    let admin_addr = format!("{}:{}", config.admin.host, config.admin.port);
    let admin_acceptor = TcpListener::new(admin_addr.clone()).bind().await;
    tracing::info!("Admin dashboard starting on http://{}", admin_addr);
    let admin_server = tokio::spawn(async move {
        Server::new(admin_acceptor).serve(admin_router).await;
    });

    let http_addr = format!("{}:{}", config.server.host, config.server.port);
    let http_acceptor = TcpListener::new(http_addr.clone()).bind().await;
    tracing::info!("VHost HTTP starting on http://{}", http_addr);
    let http_server = tokio::spawn(async move {
        Server::new(http_acceptor).serve(vhost_http_router).await;
    });

    let initial_config = build_tls_config(&vhosts_snapshot, &ssl_dir);
    let (config_tx, config_rx) = tokio::sync::watch::channel(initial_config);

    let https_addr = format!("{}:{}", config.server.host, config.server.https_port);
    tracing::info!("HTTPS bind address: {}", https_addr);
    match std::net::TcpListener::bind(&https_addr) {
        Ok(l) => {
            tracing::info!("std bind test ok: {:?}", l.local_addr());
            drop(l);
        }
        Err(e) => {
            tracing::error!("std bind test failed: {}", e);
        }
    }
    let stream = ConfigStream {
        rx: config_rx,
        changed: None,
    };
    let https_acceptor = TcpListener::new(https_addr.clone())
        .rustls(stream)
        .bind().await;
    tracing::info!("VHost HTTPS starting on https://{} (SNI multi-domain, hot-reload)", https_addr);

    let vhost_https_router = Router::new()
        .hoop(affix_state::inject(state.clone()))
        .hoop(Logger::new())
        .push(
            Router::with_path("/.well-known/acme-challenge/{token}")
                .goal(vhost::router::acme_challenge_handler),
        )
        .push(make_api_router())
        .push(vhost::router::build_vhost_router(&vhosts_snapshot, &sites_dir, &logs_dir))
        .push(make_static_router());
    let https_server = tokio::spawn(async move {
        Server::new(https_acceptor).serve(vhost_https_router).await;
    });

    let state_clone = state.clone();
    let ssl_dir_clone = ssl_dir.clone();
    let config_tx2 = config_tx.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(86400));
        loop {
            interval.tick().await;
            let vhosts = state_clone.vhosts.read().await.clone();
            let mut updated = false;
            for v in &vhosts {
                if !v.acme {
                    continue;
                }
                let cert_dir = Path::new(&ssl_dir_clone).join(&v.name);
                if vhost::acme::AcmeManager::needs_renewal(&cert_dir, 30) {
                    tracing::info!("Renewing ACME cert for {}", v.name);
                    if let Some(email) = &v.acme_email {
                        match state_clone.acme_manager.request_certificate(&v.server_name, email, &cert_dir).await {
                            Ok(_) => {
                                tracing::info!("ACME cert renewed for {}", v.name);
                                updated = true;
                            }
                            Err(e) => {
                                tracing::warn!("ACME renewal failed for {}: {}", v.name, e);
                            }
                        }
                    }
                }
            }
            if updated {
                let new_config = build_tls_config(&vhosts, &ssl_dir_clone);
                let _ = config_tx2.send(new_config);
                tracing::info!("HTTPS config hot-reloaded after renewal");
            }
        }
    });

    let state_clone2 = state.clone();
    let ssl_dir_clone2 = ssl_dir.clone();
    let config_tx3 = config_tx.clone();
    tokio::spawn(async move {
        let mut last_count = state_clone2.vhosts.read().await.len();
        loop {
            tokio::time::sleep(Duration::from_secs(30)).await;
            let vhosts = state_clone2.vhosts.read().await.clone();
            let new_count = vhosts.len();
            if new_count != last_count {
                last_count = new_count;
                let new_config = build_tls_config(&vhosts, &ssl_dir_clone2);
                let _ = config_tx3.send(new_config.clone());
                tracing::info!("HTTPS config hot-reloaded after vhost change");
            }
        }
    });

    let state_clone3 = state.clone();
    let ssl_dir_clone3 = ssl_dir.clone();
    tokio::spawn(async move {
        loop {
            state_clone3.tls_reload_notify.notified().await;
            let vhosts = state_clone3.vhosts.read().await.clone();
            let new_config = build_tls_config(&vhosts, &ssl_dir_clone3);
            let _ = config_tx.send(new_config);
            tracing::info!("HTTPS config hot-reloaded after ACME success");
        }
    });

    let _ = tokio::join!(admin_server, http_server, https_server);

    Ok(())
}

#[handler]
async fn health(res: &mut Response) {
    res.render("OK");
}
