use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WsMessage {
    pub channel: String,
    pub data: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct L2BookMsg {
    pub coin: String,
    pub time: u64,
    pub levels: Vec<Vec<BookLevel>>, // [bids, asks]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookLevel {
    #[serde(deserialize_with = "deserialize_f64_from_string")]
    pub px: f64,
    #[serde(deserialize_with = "deserialize_f64_from_string")]
    pub sz: f64,
    pub n: u64,
}

fn deserialize_f64_from_string<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let s: String = Deserialize::deserialize(deserializer)?;
    s.parse().map_err(serde::de::Error::custom)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Buy,
    Sell,
}

#[derive(Debug, Clone)]
pub struct Order {
    pub id: u64,
    pub side: Side,
    pub price: f64,
    pub size: f64,
    pub timestamp: u64,
}

#[derive(Debug, Clone)]
pub struct Trade {
    pub side: Side,
    pub price: f64,
    pub size: f64,
    pub fee: f64,
    pub timestamp: u64,
}

#[derive(Debug, Clone)]
pub struct Portfolio {
    pub cash: f64,
    pub positions: HashMap<String, f64>, // coin -> size (positive for long, negative for short)
    pub locked_cash: f64,
}

impl Portfolio {
    pub fn new(start_cash: f64) -> Self {
        Self {
            cash: start_cash,
            positions: HashMap::new(),
            locked_cash: 0.0,
        }
    }
}
