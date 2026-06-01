use salvo::prelude::*;
use salvo::http::StatusCode;

use crate::models::StartProcessRequest;
use crate::AppState;

#[handler]
pub async fn list_processes(depot: &mut Depot, res: &mut Response) {
    let state = depot.obtain::<AppState>().cloned().unwrap();
    let processes = state.process_manager.list_processes().await;
    res.render(Json(processes));
}

#[handler]
pub async fn start_process(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let body: StartProcessRequest = match req.parse_json().await {
        Ok(b) => b,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render("Invalid request body");
            return;
        }
    };

    let state = depot.obtain::<AppState>().cloned().unwrap();
    match state.process_manager.start_process(body).await {
        Ok(p) => res.render(Json(p)),
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(format!("Failed to start process: {}", e));
        }
    }
}

#[handler]
pub async fn stop_process(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let id = req.param::<String>("id").unwrap_or_default();
    let state = depot.obtain::<AppState>().cloned().unwrap();
    match state.process_manager.stop_process(&id).await {
        Ok(_) => res.render("Process stopped"),
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(format!("Failed to stop process: {}", e));
        }
    }
}

#[handler]
pub async fn delete_process(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let id = req.param::<String>("id").unwrap_or_default();
    let state = depot.obtain::<AppState>().cloned().unwrap();
    match state.process_manager.remove_process(&id).await {
        Ok(_) => res.render("Process deleted"),
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(format!("Failed to delete process: {}", e));
        }
    }
}

#[handler]
pub async fn process_logs(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let id = req.param::<String>("id").unwrap_or_default();
    let state = depot.obtain::<AppState>().cloned().unwrap();
    let logs = state.process_manager.get_logs(&id).await;
    res.render(Json(logs));
}
