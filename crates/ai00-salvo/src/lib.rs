pub mod api;
pub mod auth;
pub mod config;
pub mod db;
pub mod logger;
pub mod manager;
pub mod models;
pub mod vhost;
pub mod ws;

use std::sync::Arc;
use tokio::sync::RwLock;
use dashmap::DashMap;

use crate::db::Database;
use crate::models::user::User;
use crate::models::vhost::VHostConfig;
use crate::auth::rbac::RbacEngine;
use crate::manager::process_manager::ProcessManager;
use crate::manager::system_monitor::SystemMonitor;
use crate::vhost::acme::AcmeManager;
use ai00_script::actor::ActorScheduler;

pub type VHosts = Arc<RwLock<Vec<VHostConfig>>>;
pub type Users = Arc<RwLock<Vec<User>>>;
pub type TokenBlacklist = Arc<DashMap<String, i64>>;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<config::ServerConfig>,
    pub db: Arc<Database>,
    pub users: Users,
    pub vhosts: VHosts,
    pub rbac: Arc<RbacEngine>,
    pub token_blacklist: TokenBlacklist,
    pub process_manager: Arc<ProcessManager>,
    pub system_monitor: Arc<SystemMonitor>,
    pub acme_manager: Arc<AcmeManager>,
    pub tls_reload_notify: Arc<tokio::sync::Notify>,
    pub script_engine: Arc<ai00_script::ScriptEngine>,
    pub script_scheduler: Arc<ActorScheduler>,
}

impl AppState {
    pub async fn new(mut config: config::ServerConfig) -> anyhow::Result<Self> {
        let acme_dir = std::path::Path::new(&config.vhost.ssl_dir).join("acme");
        let acme_manager = Arc::new(AcmeManager::new(false, &acme_dir).await?);

        let admin_password = std::env::var("ADMIN_INITIAL_PASSWORD")
            .ok()
            .or_else(|| config.manager.initial_admin_password.clone())
            .unwrap_or_else(|| {
                let random_pw = uuid::Uuid::new_v4().to_string();
                tracing::warn!(
                    "No admin password configured. Generated random password: {}",
                    random_pw
                );
                random_pw
            });

        let jwt_secret = std::env::var("JWT_SECRET").unwrap_or_else(|_| {
            if config.jwt.secret.is_empty() || config.jwt.secret == "change-me-in-production" {
                let new_secret = uuid::Uuid::new_v4().to_string();
                tracing::warn!("JWT secret was default or empty. Generated new random secret.");
                config.jwt.secret = new_secret.clone();
                if let Err(e) = config.save("config/server.toml") {
                    tracing::error!("Failed to persist generated JWT secret: {}", e);
                }
                new_secret
            } else {
                config.jwt.secret.clone()
            }
        });
        config.jwt.secret = jwt_secret;

        let default_user = User {
            id: "admin".to_string(),
            username: "admin".to_string(),
            password_hash: bcrypt::hash(&admin_password, bcrypt::DEFAULT_COST)?,
            role: crate::models::user::Role::Admin,
            created_at: chrono::Utc::now(),
        };

        let script_config = ai00_script::ScriptConfig {
            scripts_dir: config.script.scripts_dir.clone(),
            modules_dir: config.script.modules_dir.clone(),
            timeout_secs: config.script.timeout_secs,
            js_memory_limit_mb: config.script.js_memory_limit_mb,
            enable_shell: config.script.enable_shell,
            rate_limit: config.script.rate_limit.clone(),
            metrics: config.script.metrics.clone(),
            databases: config.script.databases.clone(),
        };
        let script_scheduler = Arc::new(ActorScheduler::new(script_config.clone(), 128));
        let script_engine = Arc::new(ai00_script::ScriptEngine::new(script_config).await?);

        std::fs::create_dir_all("data").ok();
        let db = Arc::new(Database::new("data/ai00.db")?);
        if db.find_user_by_username("admin").await?.is_none() {
            db.create_user(&default_user).await?;
            tracing::info!("Created default admin user in database");
        }

        let token_blacklist: Arc<DashMap<String, i64>> = Arc::new(DashMap::new());
        let blacklist_clone = token_blacklist.clone();
        let db_clone = db.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
                let now = chrono::Utc::now().timestamp();
                blacklist_clone.retain(|_key: &String, exp: &mut i64| *exp > now);
                if let Err(e) = db_clone.cleanup_blacklist().await {
                    tracing::error!("Failed to cleanup token blacklist: {}", e);
                }
            }
        });

        Ok(Self {
            db,
            users: Arc::new(RwLock::new(vec![])),
            vhosts: Arc::new(RwLock::new(vec![])),
            rbac: Arc::new(RbacEngine::from_config(crate::auth::rbac::RbacConfig {
                roles: vec![
                    crate::auth::rbac::RoleDef {
                        name: "admin".to_string(),
                        permissions: vec!["*".to_string()],
                    },
                    crate::auth::rbac::RoleDef {
                        name: "operator".to_string(),
                        permissions: vec![
                            "vhosts:read".to_string(),
                            "vhosts:write".to_string(),
                            "processes:read".to_string(),
                            "processes:write".to_string(),
                            "plugins:read".to_string(),
                            "plugins:run".to_string(),
                            "system:read".to_string(),
                            "config:read".to_string(),
                            "config:write".to_string(),
                            "files:read".to_string(),
                            "files:write".to_string(),
                            "scripts:read".to_string(),
                            "scripts:write".to_string(),
                            "users:read".to_string(),
                        ],
                    },
                    crate::auth::rbac::RoleDef {
                        name: "viewer".to_string(),
                        permissions: vec![
                            "vhosts:read".to_string(),
                            "processes:read".to_string(),
                            "system:read".to_string(),
                            "config:read".to_string(),
                            "plugins:read".to_string(),
                            "files:read".to_string(),
                            "scripts:read".to_string(),
                            "users:read".to_string(),
                        ],
                    },
                ],
            })),
            token_blacklist: Arc::new(DashMap::new()),
            process_manager: Arc::new(ProcessManager::new(config.manager.process_log_retention)),
            system_monitor: Arc::new(SystemMonitor::new(100)),
            acme_manager,
            tls_reload_notify: Arc::new(tokio::sync::Notify::new()),
            config: Arc::new(config),
            script_engine,
            script_scheduler,
        })
    }
}