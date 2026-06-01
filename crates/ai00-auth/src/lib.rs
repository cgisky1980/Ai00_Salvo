pub mod config;
pub mod handlers;
pub mod middleware;
pub mod models;
pub mod services;
pub mod utils;

use salvo::prelude::*;
use salvo::cors::Cors;
use salvo::logging::Logger;
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::config::AuthConfig;
use crate::middleware::apikey_middleware;
use crate::models::{ApiKey, ApiKeyPermission, ApiKeyStatus, User};
use crate::services::{ApiKeyService, EmailService, VerifyCodeService};
use crate::utils::hash_password;
use chrono::Utc;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AuthConfig>,
    pub users: Arc<RwLock<Vec<User>>>,
    pub email_service: Arc<EmailService>,
    pub verify_code_service: Arc<VerifyCodeService>,
    pub apikey_service: Arc<ApiKeyService>,
}

impl AppState {
    pub async fn new(config: AuthConfig) -> anyhow::Result<Self> {
        let email_service = Arc::new(EmailService::new(&config.smtp)?);
        let verify_code_service = Arc::new(VerifyCodeService::new());
        let apikey_service = Arc::new(ApiKeyService::new());

        if let Some(ref admin_key) = config.initial_admin_key {
            let id = format!("ak_admin_{}", cuid2::create_id());
            let key_hash = hash_password(admin_key)?;
            let admin_apikey = ApiKey {
                id: id.clone(),
                name: "built-in-admin".to_string(),
                key_hash: key_hash.clone(),
                app_id: "system".to_string(),
                permissions: vec!["*".to_string()],
                status: ApiKeyStatus::Active,
                created_at: Utc::now(),
                last_used_at: None,
            };
            apikey_service.insert_raw(id.clone(), key_hash, admin_apikey);
            tracing::info!("Built-in admin API Key initialized: id={}", id);
        }

        Ok(Self {
            config: Arc::new(config),
            users: Arc::new(RwLock::new(Vec::new())),
            email_service,
            verify_code_service,
            apikey_service,
        })
    }
}

pub fn build_auth_router(state: AppState) -> Router {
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

    Router::new()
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
        )
}
