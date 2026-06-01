use salvo::prelude::*;
use salvo::http::StatusCode;

use crate::AppState;

#[handler]
pub async fn get_config(depot: &mut Depot, res: &mut Response) {
    let state = depot.obtain::<AppState>().cloned().unwrap();
    res.render(Json(&state.config));
}

#[handler]
pub async fn update_config(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let body: serde_json::Value = match req.parse_json().await {
        Ok(b) => b,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render("Invalid request body");
            return;
        }
    };

    res.render(Json(body));
}
