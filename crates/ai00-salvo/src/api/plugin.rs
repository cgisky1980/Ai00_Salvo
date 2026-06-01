use salvo::prelude::*;
use salvo::http::StatusCode;
use serde::Deserialize;

use crate::AppState;

#[derive(Debug, Deserialize)]
struct RunPluginRequest {
    name: String,
    args: Option<serde_json::Value>,
}

#[handler]
pub async fn list_plugins(depot: &mut Depot, res: &mut Response) {
    let state = depot.obtain::<AppState>().cloned().unwrap();
    let plugins = state.script_engine.list_scripts().await;
    res.render(Json(plugins));
}

#[handler]
pub async fn run_plugin(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let body: RunPluginRequest = match req.parse_json().await {
        Ok(b) => b,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render("Invalid request body");
            return;
        }
    };

    let args = body.args.unwrap_or(serde_json::Value::Null);
    let state = depot.obtain::<AppState>().cloned().unwrap();
    match state.script_engine.run_script(&body.name, args, None).await {
        Ok(result) => res.render(Json(result)),
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(format!("Failed to run plugin: {}", e));
        }
    }
}
