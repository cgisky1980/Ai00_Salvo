use salvo::prelude::*;
use salvo::http::StatusCode;
use chrono::Utc;
use uuid::Uuid;
use validator::Validate;

use crate::models::{
    ApiKey, ApiResponse, RegisterRequest, User, UserListResponse, UserResponse, UserStatus,
};
use crate::utils::{hash_password, is_valid_password};
use crate::AppState;

#[handler]
pub async fn register(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let body: RegisterRequest = match req.parse_json().await {
        Ok(b) => b,
        Err(e) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render(Json(ApiResponse::<()>::err(400, format!("Invalid request: {}", e))));
            return;
        }
    };

    if let Err(e) = body.validate() {
        res.status_code(StatusCode::BAD_REQUEST);
        res.render(Json(ApiResponse::<()>::err(400, format!("Validation failed: {}", e))));
        return;
    }

    if !is_valid_password(&body.password) {
        res.status_code(StatusCode::BAD_REQUEST);
        res.render(Json(ApiResponse::<()>::err(
            400,
            "Password must be at least 8 characters and contain both letters and digits",
        )));
        return;
    }

    let state = depot.obtain::<AppState>().unwrap().clone();
    let apikey = depot.obtain::<ApiKey>().unwrap().clone();

    let mut users = state.users.write().await;

    if users.iter().any(|u| u.email == body.email && u.app_id == apikey.app_id) {
        res.status_code(StatusCode::CONFLICT);
        res.render(Json(ApiResponse::<()>::err(409, "Email already registered for this app")));
        return;
    }

    if state.config.auth.enable_email_verification {
        match body.verify_code {
            Some(code) => {
                if !state.verify_code_service.verify(
                    &body.email,
                    &code,
                    &crate::models::CodePurpose::Register,
                    state.config.auth.code_max_attempts,
                ) {
                    res.status_code(StatusCode::BAD_REQUEST);
                    res.render(Json(ApiResponse::<()>::err(400, "Invalid or expired verification code")));
                    return;
                }
            }
            None => {
                res.status_code(StatusCode::BAD_REQUEST);
                res.render(Json(ApiResponse::<()>::err(400, "Verification code is required")));
                return;
            }
        }
    }

    let password_hash = match hash_password(&body.password) {
        Ok(h) => h,
        Err(_) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(ApiResponse::<()>::err(500, "Failed to hash password")));
            return;
        }
    };

    let now = Utc::now();
    let user = User {
        id: Uuid::new_v4().to_string(),
        app_id: apikey.app_id.clone(),
        username: body.username,
        email: body.email,
        email_verified: state.config.auth.enable_email_verification,
        password_hash,
        status: UserStatus::Active,
        created_at: now,
        updated_at: now,
    };

    let response = UserResponse::from(&user);
    users.push(user);
    drop(users);

    res.status_code(StatusCode::CREATED);
    res.render(Json(ApiResponse::ok(response)));
}

#[handler]
pub async fn delete_user(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let user_id = req.param::<String>("id").unwrap_or_default();
    let state = depot.obtain::<AppState>().unwrap().clone();

    let mut users = state.users.write().await;
    let pos = users.iter().position(|u| u.id == user_id);

    match pos {
        Some(idx) => {
            users.remove(idx);
            drop(users);
            res.render(Json(ApiResponse::<()>::ok_empty()));
        }
        None => {
            drop(users);
            res.status_code(StatusCode::NOT_FOUND);
            res.render(Json(ApiResponse::<()>::err(404, "User not found")));
        }
    }
}

#[handler]
pub async fn list_users(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let state = depot.obtain::<AppState>().unwrap().clone();
    let apikey = depot.obtain::<ApiKey>().unwrap().clone();

    let app_id_filter = req.query::<String>("app_id");

    let users = state.users.read().await;
    let items: Vec<UserResponse> = users
        .iter()
        .filter(|u| {
            if let Some(ref filter) = app_id_filter {
                u.app_id == *filter
            } else {
                u.app_id == apikey.app_id || apikey.permissions.contains(&"*".to_string())
            }
        })
        .map(|u| {
            let mut resp = UserResponse::from(u);
            resp.app_user_id = None;
            resp
        })
        .collect();

    let total = items.len();
    drop(users);

    res.render(Json(ApiResponse::ok(UserListResponse { total, items })));
}

#[handler]
pub async fn get_user(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let user_id = req.param::<String>("id").unwrap_or_default();
    let state = depot.obtain::<AppState>().unwrap().clone();

    let users = state.users.read().await;
    match users.iter().find(|u| u.id == user_id) {
        Some(u) => {
            let resp = UserResponse::from(u);
            drop(users);
            res.render(Json(ApiResponse::ok(resp)));
        }
        None => {
            drop(users);
            res.status_code(StatusCode::NOT_FOUND);
            res.render(Json(ApiResponse::<()>::err(404, "User not found")));
        }
    }
}
