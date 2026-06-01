use salvo::prelude::*;
use salvo::http::StatusCode;
use uuid::Uuid;
use chrono::Utc;

use crate::auth::{create_token, decode_token, hash_password, verify_password, TokenType};
use crate::models::{ChangePasswordRequest, LoginRequest, LoginResponse, RefreshRequest, RefreshResponse, Role, User, UserInfo};
use crate::AppState;

#[handler]
pub async fn login(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let body: LoginRequest = match req.parse_json().await {
        Ok(b) => b,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render("Invalid request body");
            return;
        }
    };

    let state = depot.obtain::<AppState>().cloned().unwrap();

    let user = match state.db.find_user_by_username(&body.username).await {
        Ok(Some(u)) => u,
        Ok(None) => {
            res.status_code(StatusCode::UNAUTHORIZED);
            res.render("Invalid username or password");
            return;
        }
        Err(_) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render("Database error");
            return;
        }
    };

    if !verify_password(&body.password, &user.password_hash) {
        res.status_code(StatusCode::UNAUTHORIZED);
        res.render("Invalid username or password");
        return;
    }

    let access_token = match create_token(
        &user.id,
        &user.username,
        &user.role,
        &state.config.jwt.secret,
        state.config.jwt.access_expires,
        TokenType::Access,
    ) {
        Ok(t) => t,
        Err(_) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render("Failed to create token");
            return;
        }
    };

    let refresh_token = match create_token(
        &user.id,
        &user.username,
        &user.role,
        &state.config.jwt.secret,
        state.config.jwt.refresh_expires,
        TokenType::Refresh,
    ) {
        Ok(t) => t,
        Err(_) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render("Failed to create token");
            return;
        }
    };

    let response = LoginResponse {
        access_token,
        refresh_token,
        user: UserInfo {
            id: user.id,
            username: user.username,
            role: user.role,
        },
    };

    res.render(Json(response));
}

#[handler]
pub async fn refresh(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let body: RefreshRequest = match req.parse_json().await {
        Ok(b) => b,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render("Invalid request body");
            return;
        }
    };

    let state = depot.obtain::<AppState>().cloned().unwrap();

    let data = match decode_token(&body.refresh_token, &state.config.jwt.secret) {
        Ok(d) => d,
        Err(_) => {
            res.status_code(StatusCode::UNAUTHORIZED);
            res.render("Invalid refresh token");
            return;
        }
    };

    if data.claims.token_type != TokenType::Refresh {
        res.status_code(StatusCode::UNAUTHORIZED);
        res.render("Invalid token type");
        return;
    }

    let role = Role::from_str(&data.claims.role).unwrap_or(Role::Viewer);

    let access_token = match create_token(
        &data.claims.sub,
        &data.claims.username,
        &role,
        &state.config.jwt.secret,
        state.config.jwt.access_expires,
        TokenType::Access,
    ) {
        Ok(t) => t,
        Err(_) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render("Failed to create token");
            return;
        }
    };

    res.render(Json(RefreshResponse { access_token }));
}

#[handler]
pub async fn register(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let state = depot.obtain::<AppState>().cloned().unwrap();

    if !state.config.admin.allow_registration {
        res.status_code(StatusCode::FORBIDDEN);
        res.render("Registration is disabled");
        return;
    }

    let body: LoginRequest = match req.parse_json().await {
        Ok(b) => b,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render("Invalid request body");
            return;
        }
    };

    if let Ok(Some(_)) = state.db.find_user_by_username(&body.username).await {
        res.status_code(StatusCode::CONFLICT);
        res.render("Username already exists");
        return;
    }

    let password_hash = match hash_password(&body.password) {
        Ok(h) => h,
        Err(_) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render("Failed to hash password");
            return;
        }
    };
    let user = User {
        id: Uuid::new_v4().to_string(),
        username: body.username,
        password_hash,
        role: Role::Viewer,
        created_at: Utc::now(),
    };
    if let Err(_) = state.db.create_user(&user).await {
        res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
        res.render("Failed to create user");
        return;
    }

    let user_info = UserInfo {
        id: user.id,
        username: user.username,
        role: user.role,
    };
    res.render(Json(user_info));
}