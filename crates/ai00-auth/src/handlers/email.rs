use salvo::prelude::*;
use salvo::http::StatusCode;

use crate::models::{ApiResponse, SendEmailRequest, SendEmailResponse};
use crate::AppState;

#[handler]
pub async fn send_email(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let body: SendEmailRequest = match req.parse_json().await {
        Ok(b) => b,
        Err(e) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render(Json(ApiResponse::<()>::err(400, format!("Invalid request: {}", e))));
            return;
        }
    };

    let state = depot.obtain::<AppState>().unwrap().clone();

    let mut variables = body.variables;
    variables.insert("email".to_string(), body.email.clone());

    match state
        .email_service
        .send_templated(&body.email, &body.subject, &body.body, &variables)
        .await
    {
        Ok(_) => {
            res.render(Json(ApiResponse::ok(SendEmailResponse { sent: true })));
        }
        Err(e) => {
            tracing::error!("Failed to send email: {}", e);
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(ApiResponse::<()>::err(500, "Failed to send email")));
        }
    }
}
