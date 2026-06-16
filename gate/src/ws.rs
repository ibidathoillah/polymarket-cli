use crate::types::{PriceTick, GateError, PriceStream, OrderbookSnapshot, OrderbookLevel, OrderbookStream};
use futures_util::{StreamExt, SinkExt};
use tokio_tungstenite::{connect_async, tungstenite::protocol::Message};
use serde_json::Value;
use polymarket_client_sdk_v2::gamma::{
    Client as GammaClient,
    types::request::{MarketByIdRequest, MarketBySlugRequest},
};
use std::collections::HashMap;

const POLYMARKET_WS_URL: &str = "wss://ws-subscriptions-clob.polymarket.com/ws/market";

async fn resolve_yes_token(gamma: &GammaClient, pair: &str) -> Option<String> {
    let is_numeric = pair.chars().all(|c| c.is_ascii_digit());
    let market_res = if is_numeric {
        let req = MarketByIdRequest::builder().id(pair.to_string()).build();
        gamma.market_by_id(&req).await
    } else {
        let req = MarketBySlugRequest::builder().slug(pair.to_string()).build();
        gamma.market_by_slug(&req).await
    };

    if let Ok(m) = market_res {
        if let Some(ids) = m.clob_token_ids {
            if let Some(yes_token) = ids.first() {
                return Some(yes_token.to_string());
            }
        }
    }
    None
}

pub async fn connect_price_stream(pairs: &[String]) -> Result<PriceStream, GateError> {
    if pairs.is_empty() {
        return Err(GateError::InvalidSymbol("No pairs specified".to_string()));
    }

    let gamma = GammaClient::default();
    let mut token_to_pair = HashMap::new();
    let mut asset_ids = Vec::new();

    for pair in pairs {
        if let Some(token) = resolve_yes_token(&gamma, pair).await {
            token_to_pair.insert(token.clone(), pair.clone());
            asset_ids.push(token);
        }
    }

    if asset_ids.is_empty() {
        return Err(GateError::InvalidSymbol("Could not resolve any YES tokens for specified pairs".to_string()));
    }

    let (ws_stream, _) = connect_async(POLYMARKET_WS_URL).await
        .map_err(|e| GateError::WebSocket(e.to_string()))?;

    let (mut tx, mut rx) = ws_stream.split();

    // Subscribe to CLOB market channel for asset IDs
    let sub_msg = serde_json::json!({
        "type": "market",
        "assets_ids": asset_ids,
        "custom_feature_enabled": true
    }).to_string();

    tx.send(Message::Text(sub_msg)).await
        .map_err(|e| GateError::WebSocket(e.to_string()))?;

    let (tx_chan, rx_chan) = tokio::sync::mpsc::unbounded_channel();

    tokio::spawn(async move {
        while let Some(msg_res) = rx.next().await {
            match msg_res {
                Ok(msg) => {
                    match msg {
                        Message::Text(text) => {
                            if let Ok(val) = serde_json::from_str::<Value>(&text) {
                                // Respond to ping if necessary (tungstenite handles ping frames, but CLOB might send text pings)
                                if val.get("type").and_then(|v| v.as_str()) == Some("ping") {
                                    let pong = serde_json::json!({ "type": "pong" }).to_string();
                                    let _ = tx.send(Message::Text(pong)).await;
                                    continue;
                                }

                                let event_type = val.get("event_type").and_then(|v| v.as_str()).unwrap_or_default();
                                
                                if event_type == "price_change" {
                                    if let Some(changes) = val.get("price_changes").and_then(|v| v.as_array()) {
                                        for change in changes {
                                            if let Some(asset_id) = change.get("asset_id").and_then(|v| v.as_str()) {
                                                if let Some(matched_pair) = token_to_pair.get(asset_id) {
                                                    if let Some(price_str) = change.get("price").and_then(|v| v.as_str()) {
                                                        if let Ok(price) = price_str.parse::<f64>() {
                                                            let _ = tx_chan.send(Ok(PriceTick {
                                                                symbol: matched_pair.clone(),
                                                                price,
                                                                timestamp: chrono::Utc::now().timestamp_millis() as u64,
                                                            }));
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                } else if event_type == "last_trade_price" {
                                    if let Some(asset_id) = val.get("asset_id").and_then(|v| v.as_str()) {
                                        if let Some(matched_pair) = token_to_pair.get(asset_id) {
                                            if let Some(price_str) = val.get("price").and_then(|v| v.as_str()) {
                                                if let Ok(price) = price_str.parse::<f64>() {
                                                    let _ = tx_chan.send(Ok(PriceTick {
                                                        symbol: matched_pair.clone(),
                                                        price,
                                                        timestamp: chrono::Utc::now().timestamp_millis() as u64,
                                                    }));
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        Message::Ping(payload) => {
                            let _ = tx.send(Message::Pong(payload)).await;
                        }
                        Message::Close(_) => {
                            break;
                        }
                        _ => {}
                    }
                }
                Err(e) => {
                    let _ = tx_chan.send(Err(GateError::WebSocket(e.to_string())));
                    break;
                }
            }
        }
    });

    let mapped = futures_util::stream::unfold(rx_chan, |mut rx| async move {
        rx.recv().await.map(|item| (item, rx))
    });

    Ok(Box::pin(mapped))
}

pub async fn connect_orderbook_stream(pair: &str, depth: usize) -> Result<OrderbookStream, GateError> {
    let gamma = GammaClient::default();
    let yes_token = resolve_yes_token(&gamma, pair).await
        .ok_or_else(|| GateError::InvalidSymbol(format!("Could not resolve YES token for pair: {}", pair)))?;

    let (ws_stream, _) = connect_async(POLYMARKET_WS_URL).await
        .map_err(|e| GateError::WebSocket(e.to_string()))?;

    let (mut tx, mut rx) = ws_stream.split();

    // Subscribe to CLOB market channel for asset ID
    let sub_msg = serde_json::json!({
        "type": "market",
        "assets_ids": [yes_token],
        "custom_feature_enabled": true
    }).to_string();

    tx.send(Message::Text(sub_msg)).await
        .map_err(|e| GateError::WebSocket(e.to_string()))?;

    let (tx_chan, rx_chan) = tokio::sync::mpsc::unbounded_channel();
    let symbol = pair.to_string();

    tokio::spawn(async move {
        while let Some(msg_res) = rx.next().await {
            match msg_res {
                Ok(msg) => {
                    match msg {
                        Message::Text(text) => {
                            if let Ok(val) = serde_json::from_str::<Value>(&text) {
                                if val.get("type").and_then(|v| v.as_str()) == Some("ping") {
                                    let pong = serde_json::json!({ "type": "pong" }).to_string();
                                    let _ = tx.send(Message::Text(pong)).await;
                                    continue;
                                }

                                let event_type = val.get("event_type").and_then(|v| v.as_str()).unwrap_or_default();
                                if event_type == "book" {
                                    let asset_id = val.get("asset_id").and_then(|v| v.as_str()).unwrap_or_default();
                                    if asset_id == yes_token {
                                        let bids_val = val.get("bids").and_then(|v| v.as_array());
                                        let asks_val = val.get("asks").and_then(|v| v.as_array());

                                        let parse_levels = |levels: &Vec<Value>| -> Vec<OrderbookLevel> {
                                            levels.iter().filter_map(|level| {
                                                let price: f64 = level.get("price").and_then(|v| v.as_str()).and_then(|s| s.parse().ok())?;
                                                let amount: f64 = level.get("size").and_then(|v| v.as_str()).and_then(|s| s.parse().ok())?;
                                                Some(OrderbookLevel { price, amount })
                                            }).collect()
                                        };

                                        let bids = bids_val.map(|b| parse_levels(b)).unwrap_or_default();
                                        let asks = asks_val.map(|a| parse_levels(a)).unwrap_or_default();

                                        let timestamp = val.get("timestamp").and_then(|v| v.as_u64())
                                            .unwrap_or_else(|| chrono::Utc::now().timestamp_millis() as u64);

                                        let _ = tx_chan.send(Ok(OrderbookSnapshot {
                                            symbol: symbol.clone(),
                                            bids: bids.into_iter().take(depth).collect(),
                                            asks: asks.into_iter().take(depth).collect(),
                                            timestamp,
                                        }));
                                    }
                                }
                            }
                        }
                        Message::Ping(payload) => {
                            let _ = tx.send(Message::Pong(payload)).await;
                        }
                        Message::Close(_) => {
                            break;
                        }
                        _ => {}
                    }
                }
                Err(e) => {
                    let _ = tx_chan.send(Err(GateError::WebSocket(e.to_string())));
                    break;
                }
            }
        }
    });

    let mapped = futures_util::stream::unfold(rx_chan, |mut rx| async move {
        rx.recv().await.map(|item| (item, rx))
    });

    Ok(Box::pin(mapped))
}
