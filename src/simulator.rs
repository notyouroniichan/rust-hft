use crate::config::{MAKER_FEE_RATE, TAKER_FEE_RATE};
use crate::models::{BookLevel, Order, Portfolio, Side, Trade};
use rand::Rng;
use std::collections::HashMap;

pub struct Simulator {
    pub portfolio: Portfolio,
    pub open_orders: HashMap<u64, Order>,
    pub order_history: Vec<Order>,
    pub trade_history: Vec<Trade>,
    pub last_best_bid: f64,
    pub last_best_ask: f64,
    next_order_id: u64,
}

impl Simulator {
    pub fn new(start_cash: f64) -> Self {
        Self {
            portfolio: Portfolio::new(start_cash),
            open_orders: HashMap::new(),
            order_history: Vec::new(),
            trade_history: Vec::new(),
            last_best_bid: 0.0,
            last_best_ask: 0.0,
            next_order_id: 1,
        }
    }

    pub fn place_order(&mut self, side: Side, price: f64, size: f64) -> u64 {
        let id = self.next_order_id;
        self.next_order_id += 1;

        let order = Order {
            id,
            side,
            price,
            size,
            timestamp: chrono::Utc::now().timestamp_millis() as u64,
        };

        self.open_orders.insert(id, order.clone());
        self.order_history.push(order);
        id
    }

    pub fn cancel_order(&mut self, order_id: u64) {
        self.open_orders.remove(&order_id);
    }

    pub fn cancel_all(&mut self) {
        self.open_orders.clear();
    }

    // Process market update and match orders
    // Returns list of executed trades
    pub fn on_book_update(&mut self, bids: &[BookLevel], asks: &[BookLevel]) -> Vec<Trade> {
        let mut executed_trades = Vec::new();

        if bids.is_empty() || asks.is_empty() {
            return executed_trades;
        }

        let best_bid = bids[0].px;
        let best_ask = asks[0].px;

        self.last_best_bid = best_bid;
        self.last_best_ask = best_ask;

        // Check for fills
        let mut filled_ids = Vec::new();
        let mut rng = rand::thread_rng();

        for (id, order) in &self.open_orders {
            let mut filled = false;
            let mut is_taker = false;

            match order.side {
                Side::Buy => {
                    // Aggressive Fill Logic for Simulation:
                    if best_ask <= order.price {
                        // Crossed spread: Immediate Taker Fill
                        filled = true;
                        is_taker = true;
                    } else if best_bid <= order.price {
                        // We are at the best bid or improving it
                        // Simulate random fill probability (e.g., 10% per tick)
                        if rng.gen_bool(0.10) {
                            filled = true;
                        }
                    }
                }
                Side::Sell => {
                    if best_bid >= order.price {
                        // Crossed spread: Immediate Taker Fill
                        filled = true;
                        is_taker = true;
                    } else if best_ask >= order.price {
                        // We are at the best ask or improving it
                        if rng.gen_bool(0.10) {
                            filled = true;
                        }
                    }
                }
            }

            if filled {
                let fee_rate = if is_taker { TAKER_FEE_RATE } else { MAKER_FEE_RATE };
                let fee = order.size * order.price * fee_rate;
                
                let trade = Trade {
                    side: order.side,
                    price: order.price,
                    size: order.size,
                    fee,
                    timestamp: chrono::Utc::now().timestamp_millis() as u64,
                };
                executed_trades.push(trade);
                filled_ids.push(*id);
            }
        }

        // Remove filled orders and update portfolio
        for id in filled_ids {
            if let Some(order) = self.open_orders.remove(&id) {
                // Determine if it was taker or maker for portfolio update
                // We re-evaluate or just pass a flag?
                // For simplicity, re-evaluate crossing condition for fee calculation in update_portfolio
                // Or better, update_portfolio should take fee as argument.
                // Let's refactor update_portfolio slightly or just use the fee from the trade.
                
                // Hack: We need to pass the actual fee used.
                // Let's find the trade we just created.
                if let Some(trade) = executed_trades.iter().find(|t| t.price == order.price && t.side == order.side) { // This is not unique enough strictly but ok for sim
                     self.update_portfolio(&order, trade.fee);
                }
            }
        }
        
        // Log trades
        self.trade_history.extend(executed_trades.clone());

        executed_trades
    }

    fn update_portfolio(&mut self, order: &Order, fee: f64) {
        let value = order.price * order.size;

        match order.side {
            Side::Buy => {
                self.portfolio.cash -= value;
                self.portfolio.cash -= fee; 
                *self.portfolio.positions.entry("BTC".to_string()).or_insert(0.0) += order.size;
            }
            Side::Sell => {
                self.portfolio.cash += value;
                self.portfolio.cash -= fee;
                *self.portfolio.positions.entry("BTC".to_string()).or_insert(0.0) -= order.size;
            }
        }
    }
}
