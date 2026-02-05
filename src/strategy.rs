use crate::models::{BookLevel, Side};
use crate::simulator::Simulator;

pub struct Strategy {
    pub bid_spread: f64,
    pub ask_spread: f64,
    pub order_size: f64,
    pub skew_factor: f64, // Alpha parameter
}

impl Strategy {
    pub fn new() -> Self {
        Self {
            bid_spread: 0.0001, // 1 bps
            ask_spread: 0.0001,
            order_size: 0.1,   // 0.01 BTC
            skew_factor: 0.5,
        }
    }

    pub fn run(&self, sim: &mut Simulator, bids: &[BookLevel], asks: &[BookLevel]) {
        if bids.is_empty() || asks.is_empty() {
            return;
        }

        let best_bid = bids[0].px;
        let best_ask = asks[0].px;
        let mid_price = (best_bid + best_ask) / 2.0;

        // Alpha: Order Book Imbalance
        // Calculate imbalance from top 5 levels
        let depth = 5.min(bids.len()).min(asks.len());
        let mut bid_vol = 0.0;
        let mut ask_vol = 0.0;

        for i in 0..depth {
            bid_vol += bids[i].sz;
            ask_vol += asks[i].sz;
        }

        let imbalance = if bid_vol + ask_vol > 0.0 {
            (bid_vol - ask_vol) / (bid_vol + ask_vol)
        } else {
            0.0
        };

        // Adjust spreads based on imbalance (Alpha)
        // If imbalance > 0 (Buy pressure), we want to buy more aggressively (lower bid spread) and sell less aggressively (higher ask spread)?
        // Wait, if high buy pressure, price likely goes UP.
        // So we should Move our Buy Price UP (Closer to mid) to catch the move? Or buy cheaper?
        // Standard inventory skew: If we have too much inventory, we skew to sell.
        // Standard alpha skew: If price is predicted to go UP, we want to be Long.
        // So we should Buy more easily (higher bid price) and Sell harder (higher sell price).
        // Yes: Shift BOTH quotes UP.
        
        let shift = imbalance * self.skew_factor * self.bid_spread; // Simple shift logic

        let bid_price = mid_price * (1.0 - self.bid_spread + shift);
        let sell_price = mid_price * (1.0 + self.ask_spread + shift);

        // Simple Refresh Logic: Cancel all and replace
        // In real HFT, we modify orders to save rate limits. Here we simulate "Cancel All + Place".
        sim.cancel_all();

        // Place orders
        sim.place_order(Side::Buy, bid_price, self.order_size);
        sim.place_order(Side::Sell, sell_price, self.order_size);
    }
}
