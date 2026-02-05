use crate::config::{COIN, WS_URL};
use crate::models::{L2BookMsg, WsMessage};
use anyhow::Result;
use futures_util::{SinkExt, StreamExt};
use log::{error, info};
use serde_json::json;
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::protocol::Message};
use url::Url;

pub async fn start_market_feed(tx: mpsc::Sender<L2BookMsg>) -> Result<()> {
    let url = Url::parse(WS_URL)?;
    info!("Connecting to {}", url);

    let (ws_stream, _) = connect_async(url).await?;
    info!("Connected to Hyperliquid WS");

    let (mut write, mut read) = ws_stream.split();

    // Subscribe
    let sub_msg = json!({
        "method": "subscribe",
        "subscription": {
            "type": "l2Book",
            "coin": COIN
        }
    });

    write.send(Message::Text(sub_msg.to_string())).await?;
    info!("Subscribed to {} l2Book", COIN);

    while let Some(msg) = read.next().await {
        match msg {
            Ok(Message::Text(text)) => {
                // Parse generic wrapper first
                if let Ok(ws_msg) = serde_json::from_str::<WsMessage>(&text) {
                    if ws_msg.channel == "l2Book" {
                        if let Ok(book_msg) = serde_json::from_value::<L2BookMsg>(ws_msg.data) {
                            if tx.send(book_msg).await.is_err() {
                                error!("Receiver dropped");
                                break;
                            }
                        } else {
                            // error!("Failed to parse l2Book data: {}", text);
                        }
                    }
                } else {
                    // It might be a subscription response or heartbeat, ignore for now
                }
            }
            Ok(Message::Ping(_)) => {
                // Tungstenite handles pong automatically usually, but good to know
            }
            Err(e) => {
                error!("WS Error: {}", e);
                break;
            }
            _ => {}
        }
    }

    Ok(())
}
