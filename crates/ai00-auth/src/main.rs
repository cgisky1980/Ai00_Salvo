use salvo::prelude::*;
use salvo::cors::Cors;
use salvo::logging::Logger;
use std::env;

use ai00_auth::config::AuthConfig;
use ai00_auth::handlers;
use ai00_auth::middleware::apikey_middleware;
use ai00_auth::models::ApiKeyPermission;
use ai00_auth::AppState;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let config_path = env::var("AUTH_CONFIG_PATH").unwrap_or_else(|_| "config/auth.toml".to_string());
    let mut config = AuthConfig::load(&config_path)?;

    if let Ok(admin_key) = env::var("AUTH_ADMIN_KEY") {
        config.initial_admin_key = Some(admin_key);
    }

    if config.initial_admin_key.is_none() {
        anyhow::bail!("Initial admin API Key must be provided via AUTH_ADMIN_KEY env or config/auth.toml");
    }

    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let state = AppState::new(config).await?;

    state.verify_code_service.start_cleanup_task(60).await;

    let cors = Cors::new()
        .allow_origin("*")
        .allow_methods(vec![
            salvo::http::Method::GET,
            salvo::http::Method::POST,
            salvo::http::Method::PUT,
            salvo::http::Method::DELETE,
            salvo::http::Method::OPTIONS,
        ])
        .allow_headers("*")
        .into_handler();

    let router = Router::new()
        .hoop(Logger::new())
        .hoop(cors)
        .hoop(affix_state::inject(state.clone()))
        .push(
            Router::with_path("users")
                .push(
                    Router::new()
                        .hoop(apikey_middleware(ApiKeyPermission::USERS_REGISTER))
                        .post(handlers::user::register),
                )
                .push(
                    Router::new()
                        .hoop(apikey_middleware(ApiKeyPermission::USERS_LIST))
                        .get(handlers::user::list_users),
                )
                .push(
                    Router::with_path("{id}")
                        .push(
                            Router::new()
                                .hoop(apikey_middleware(ApiKeyPermission::USERS_GET))
                                .get(handlers::user::get_user),
                        )
                        .push(
                            Router::new()
                                .hoop(apikey_middleware(ApiKeyPermission::USERS_DELETE))
                                .delete(handlers::user::delete_user),
                        ),
                ),
        )
        .push(
            Router::with_path("verify/send")
                .hoop(apikey_middleware(ApiKeyPermission::VERIFY_SEND))
                .post(handlers::verify::send_verify_code),
        )
        .push(
            Router::with_path("verify/check")
                .hoop(apikey_middleware(ApiKeyPermission::VERIFY_CHECK))
                .post(handlers::verify::check_verify_code),
        )
        .push(
            Router::with_path("email/send")
                .hoop(apikey_middleware(ApiKeyPermission::EMAIL_SEND))
                .post(handlers::email::send_email),
        )
        .push(
            Router::with_path("admin/apikeys")
                .push(
                    Router::new()
                        .hoop(apikey_middleware(ApiKeyPermission::ADMIN_APIKEY_CREATE))
                        .post(handlers::admin::create_apikey),
                )
                .push(
                    Router::new()
                        .hoop(apikey_middleware(ApiKeyPermission::ADMIN_APIKEY_LIST))
                        .get(handlers::admin::list_apikeys),
                ),
        )
        .push(
            Router::with_path("admin/apikeys/{id}")
                .hoop(apikey_middleware(ApiKeyPermission::ADMIN_APIKEY_REVOKE))
                .delete(handlers::admin::revoke_apikey),
        );

    let addr = format!("{}:{}", state.config.server.host, state.config.server.port);
    tracing::info!("Auth server starting on http://{}", addr);

    let acceptor = TcpListener::new(addr).bind().await;
    Server::new(acceptor).serve(router).await;

    Ok(())
}
