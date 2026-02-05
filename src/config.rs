pub const COIN: &str = "BTC";
pub const INITIAL_BALANCE: f64 = 10000.0;
pub const LEVERAGE: f64 = 3.0;

// Fees (Tier 0)
// Taker Fee: 0.045%
// Maker Rebate: 0.015% (We treat this as negative fee)
pub const TAKER_FEE_RATE: f64 = 0.00045;
pub const MAKER_FEE_RATE: f64 = -0.00015;

pub const WS_URL: &str = "wss://api.hyperliquid.xyz/ws";
