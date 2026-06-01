use salvo::prelude::*;
use salvo::http::StatusCode;

use crate::models::ApiResponse;
use crate::AppState;

pub struct ApiKeyMiddleware {
    required_permission: &'static str,
}

impl ApiKeyMiddleware {
    pub fn new(required_permission: &'static str) -> Self {
        Self { required_permission }
    }
}

#[async_trait]
impl Handler for ApiKeyMiddleware {
    async fn handle(
        &self,
        req: &mut Request,
        depot: &mut Depot,
        res: &mut Response,
        ctrl: &mut FlowCtrl,
    ) {
        let state = match depot.obtain::<AppState>() {
            Ok(s) => s.clone(),
            Err(_) => {
                res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
                res.render(Json(ApiResponse::<()>::err(500, "Internal server error")));
                ctrl.skip_rest();
                return;
            }
        };

        let plain_key = req
            .header::<String>("X-API-Key")
            .or_else(|| req.query::<String>("api_key"));

        let plain_key = match plain_key {
            Some(k) => k,
            None => {
                res.status_code(StatusCode::UNAUTHORIZED);
                res.render(Json(ApiResponse::<()>::err(401, "Missing X-API-Key header")));
                ctrl.skip_rest();
                return;
            }
        };

        let apikey = match state.apikey_service.verify(&plain_key) {
            Some(k) => k,
            None => {
                res.status_code(StatusCode::UNAUTHORIZED);
                res.render(Json(ApiResponse::<()>::err(401, "Invalid or revoked API Key")));
                ctrl.skip_rest();
                return;
            }
        };

        if !state.apikey_service.has_permission(&apikey, self.required_permission) {
            res.status_code(StatusCode::FORBIDDEN);
            res.render(Json(ApiResponse::<()>::err(
                403,
                format!("Permission denied: {}", self.required_permission),
            )));
            ctrl.skip_rest();
            return;
        }

        state.apikey_service.touch(&apikey.id);
        depot.insert("apikey", apikey);
    }
}

pub fn apikey_middleware(required_permission: &'static str) -> ApiKeyMiddleware {
    ApiKeyMiddleware::new(required_permission)
}
