use salvo::prelude::*;
use salvo::websocket::WebSocketUpgrade;
use tokio::time::{interval, Duration};

use crate::AppState;

#[handler]
pub async fn ws_handler(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let state = depot.obtain::<AppState>().cloned().unwrap();

    let ws = WebSocketUpgrade::new();
    let _ = ws.upgrade(req, res, move |mut ws| async move {
        let mut ticker = interval(Duration::from_secs(5));
        loop {
            ticker.tick().await;
            if let Some(metric) = state.system_monitor.get_latest_metric().await {
                let msg = salvo::websocket::Message::text(
                    serde_json::to_string(&metric).unwrap_or_default(),
                );
                if ws.send(msg).await.is_err() {
                    break;
                }
            }
        }
    })
    .await;
}
