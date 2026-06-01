use salvo::prelude::*;
use salvo::http::StatusCode;
use std::collections::HashMap;

use crate::models::{
    ApiResponse, SendCodeRequest, VerifyCodeRequest, VerifyCodeResponse,
};
use crate::AppState;

#[handler]
pub async fn send_verify_code(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let body: SendCodeRequest = match req.parse_json().await {
        Ok(b) => b,
        Err(e) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render(Json(ApiResponse::<()>::err(400, format!("Invalid request: {}", e))));
            return;
        }
    };

    let state = depot.obtain::<AppState>().unwrap().clone();

    if !state.verify_code_service.can_resend(
        &body.email,
        &body.purpose,
        state.config.auth.resend_cooldown,
    ) {
        res.status_code(StatusCode::TOO_MANY_REQUESTS);
        res.render(Json(ApiResponse::<()>::err(
            429,
            "Please wait before requesting another code",
        )));
        return;
    }

    let code = state.verify_code_service.generate(
        &body.email,
        &body.purpose,
        state.config.auth.verify_code_ttl,
    );

    let purpose_str = match body.purpose {
        crate::models::CodePurpose::Register => "register",
        crate::models::CodePurpose::ResetPassword => "reset_password",
        crate::models::CodePurpose::BindEmail => "bind_email",
    };

    let mut variables = HashMap::new();
    variables.insert("code".to_string(), code.clone());
    variables.insert("email".to_string(), body.email.clone());
    variables.insert("purpose".to_string(), purpose_str.to_string());

    let result = if let Some(ref subject) = body.subject {
        let body_template = body.body.as_deref().unwrap_or("Your code is: {{code}}");
        state.email_service.send_templated(
            &body.email,
            subject,
            body_template,
            &variables,
        ).await
    } else {
        let template_name = format!("verify_{}", purpose_str);
        let template = state.config.get_template(&template_name)
            .or_else(|| state.config.get_template("verify_default"));

        if let Some(template) = template {
            state.email_service.send_templated(
                &body.email,
                &template.subject,
                &template.body,
                &variables,
            ).await
        } else {
            state.email_service.send_verification_code(&body.email, &code, &body.purpose).await
        }
    };

    match result {
        Ok(_) => {
            res.render(Json(ApiResponse::<()>::ok_empty()));
        }
        Err(e) => {
            tracing::error!("Failed to send email: {}", e);
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(ApiResponse::<()>::err(500, "Failed to send verification email")));
        }
    }
}

#[handler]
pub async fn check_verify_code(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let body: VerifyCodeRequest = match req.parse_json().await {
        Ok(b) => b,
        Err(e) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render(Json(ApiResponse::<()>::err(400, format!("Invalid request: {}", e))));
            return;
        }
    };

    let state = depot.obtain::<AppState>().unwrap().clone();

    let valid = state.verify_code_service.verify(
        &body.email,
        &body.code,
        &body.purpose,
        state.config.auth.code_max_attempts,
    );

    res.render(Json(ApiResponse::ok(VerifyCodeResponse { valid })));
}
