use salvo::prelude::*;

use crate::AppState;

#[handler]
pub async fn system_info(depot: &mut Depot, res: &mut Response) {
    let state = depot.obtain::<AppState>().cloned().unwrap();
    let info = state.system_monitor.get_info().await;
    res.render(Json(info));
}

#[handler]
pub async fn system_metrics(depot: &mut Depot, res: &mut Response) {
    let state = depot.obtain::<AppState>().cloned().unwrap();
    let metrics = state.system_monitor.get_metrics().await;
    res.render(Json(metrics));
}
