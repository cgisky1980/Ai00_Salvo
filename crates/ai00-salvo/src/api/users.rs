use salvo::prelude::*;
use salvo::http::StatusCode;

use crate::AppState;
use crate::auth::{verify_password, hash_password};
use crate::models::ChangePasswordRequest;

#[handler]
pub async fn list_users(depot: &mut Depot, res: &mut Response) {
    let state = depot.obtain::<AppState>().cloned().unwrap();
    let users = match state.db.list_users().await {
        Ok(u) => u,
        Err(_) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render("Database error");
            return;
        }
    };
    let user_list: Vec<_> = users
        .iter()
        .map(|u| serde_json::json!({
            "id": u.id,
            "username": u.username,
            "role": u.role.as_str(),
            "created_at": u.created_at,
        }))
        .collect();
    res.render(Json(user_list));
}

#[handler]
pub async fn change_password(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let body: ChangePasswordRequest = match req.parse_json().await {
        Ok(b) => b,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render("Invalid request body");
            return;
        }
    };

    let claims = match depot.get::<crate::auth::Claims>("claims") {
        Ok(c) => c.clone(),
        Err(_) => {
            res.status_code(StatusCode::UNAUTHORIZED);
            res.render("Unauthorized");
            return;
        }
    };

    let state = depot.obtain::<AppState>().cloned().unwrap();

    let user = match state.db.find_user_by_username(&claims.username).await {
        Ok(Some(u)) => u,
        Ok(None) => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render("User not found");
            return;
        }
        Err(_) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render("Database error");
            return;
        }
    };

    if !verify_password(&body.old_password, &user.password_hash) {
        res.status_code(StatusCode::FORBIDDEN);
        res.render("Old password incorrect");
        return;
    }

    match hash_password(&body.new_password) {
        Ok(new_hash) => {
            if state.db.update_password(&claims.username, &new_hash).await.is_err() {
                res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
                res.render("Failed to update password");
                return;
            }
            res.render("Password changed successfully");
        }
        Err(_) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render("Failed to hash password");
        }
    }
}
