use salvo::prelude::*;
use salvo::http::StatusCode;

use sha2::Digest;

use crate::auth::{decode_token, Claims};
use crate::AppState;

fn hash_token(token: &str) -> String {
    let mut hasher = sha2::Sha256::new();
    hasher.update(token.as_bytes());
    format!("{:x}", hasher.finalize())
}

pub fn auth_middleware() -> impl Handler {
    #[handler]
    async fn check_auth(req: &mut Request, depot: &mut Depot, res: &mut Response, ctrl: &mut FlowCtrl) {
        let state = depot.obtain::<AppState>().cloned().unwrap();

        let token_opt: Option<String> = req
            .headers()
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .map(|s| s.to_string())
            .or_else(|| req.query::<String>("token"));

        let token = match token_opt {
            Some(t) => t,
            None => {
                res.status_code(StatusCode::UNAUTHORIZED);
                res.render("Missing authorization header");
                ctrl.skip_rest();
                return;
            }
        };

        let token_hash = hash_token(&token);
        if state.token_blacklist.contains_key(&token) {
            let exp = state.token_blacklist.get(&token).map(|v| *v).unwrap_or(0);
            let now = chrono::Utc::now().timestamp();
            if exp > now {
                res.status_code(StatusCode::UNAUTHORIZED);
                res.render("Token revoked");
                ctrl.skip_rest();
                return;
            }
        }
        match state.db.is_blacklisted(&token_hash).await {
            Ok(true) => {
                res.status_code(StatusCode::UNAUTHORIZED);
                res.render("Token revoked");
                ctrl.skip_rest();
                return;
            }
            Ok(false) => {}
            Err(_) => {}
        }

        match decode_token(&token, &state.config.jwt.secret) {
            Ok(data) => {
                if data.claims.token_type != crate::auth::jwt::TokenType::Access {
                    res.status_code(StatusCode::UNAUTHORIZED);
                    res.render("Invalid token type");
                    ctrl.skip_rest();
                    return;
                }
                depot.insert("claims", data.claims);
            }
            Err(_) => {
                res.status_code(StatusCode::UNAUTHORIZED);
                res.render("Invalid token");
                ctrl.skip_rest();
                return;
            }
        }
    }
    check_auth
}

struct RbacChecker {
    resource: &'static str,
    action: &'static str,
}

#[salvo::async_trait]
impl salvo::Handler for RbacChecker {
    async fn handle(&self, _req: &mut Request, depot: &mut Depot, res: &mut Response, ctrl: &mut FlowCtrl) {
        let claims = depot.obtain::<Claims>().cloned().unwrap();
        let state = depot.obtain::<AppState>().cloned().unwrap();

        let role = crate::models::user::Role::from_str(&claims.role).unwrap_or(crate::models::user::Role::Viewer);
        if !state.rbac.can_access(role.as_str(), self.resource, self.action) {
            res.status_code(StatusCode::FORBIDDEN);
            res.render("Permission denied");
            ctrl.skip_rest();
        }
    }
}

pub fn rbac_middleware(resource: &'static str, action: &'static str) -> impl Handler {
    RbacChecker { resource, action }
}

#[handler]
pub async fn logout(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let state = depot.obtain::<AppState>().cloned().unwrap();
    let token = req
        .headers()
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));

    if let Some(token) = token {
        let expires_at = chrono::Utc::now().timestamp() + state.config.jwt.access_expires;
        state.token_blacklist.insert(token.to_string(), expires_at);
        let token_hash = hash_token(token);
        let expires_str = chrono::Utc::now()
            .checked_add_signed(chrono::TimeDelta::seconds(state.config.jwt.access_expires))
            .map(|dt| dt.to_rfc3339())
            .unwrap_or_else(|| chrono::Utc::now().to_rfc3339());
        if let Err(e) = state.db.add_to_blacklist(&token_hash, &expires_str).await {
            tracing::error!("Failed to persist token blacklist: {}", e);
        }
    }

    res.render("Logged out");
}
