use salvo::prelude::*;
use salvo::http::StatusCode;

use crate::models::{
    ApiKeyResponse, ApiResponse, CreateApiKeyRequest, CreateApiKeyResponse,
};
use crate::AppState;

#[handler]
pub async fn create_apikey(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let body: CreateApiKeyRequest = match req.parse_json().await {
        Ok(b) => b,
        Err(e) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render(Json(ApiResponse::<()>::err(400, format!("Invalid request: {}", e))));
            return;
        }
    };

    let state = depot.obtain::<AppState>().unwrap().clone();

    match state
        .apikey_service
        .create(&body.name, &body.app_id, body.permissions)
    {
        Ok((apikey, plain_key)) => {
            res.status_code(StatusCode::CREATED);
            res.render(Json(ApiResponse::ok(CreateApiKeyResponse {
                id: apikey.id,
                name: apikey.name,
                app_id: apikey.app_id,
                permissions: apikey.permissions,
                plain_key,
                created_at: apikey.created_at,
            })));
        }
        Err(_) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(ApiResponse::<()>::err(500, "Failed to create API Key")));
        }
    }
}

#[handler]
pub async fn list_apikeys(depot: &mut Depot, res: &mut Response) {
    let state = depot.obtain::<AppState>().unwrap().clone();
    let apikeys = state.apikey_service.list_all();
    let items: Vec<ApiKeyResponse> = apikeys.iter().map(|k| ApiKeyResponse::from(k)).collect();
    res.render(Json(ApiResponse::ok(items)));
}

#[handler]
pub async fn revoke_apikey(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let apikey_id = req.param::<String>("id").unwrap_or_default();
    let state = depot.obtain::<AppState>().unwrap().clone();

    match state.apikey_service.revoke(&apikey_id) {
        Ok(_) => {
            res.render(Json(ApiResponse::<()>::ok_empty()));
        }
        Err(_) => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render(Json(ApiResponse::<()>::err(404, "API Key not found")));
        }
    }
}
