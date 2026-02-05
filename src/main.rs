mod config;
mod market;
mod models;
mod simulator;
mod strategy;
mod ui;

use crate::config::INITIAL_BALANCE;
use crate::market::start_market_feed;
use crate::simulator::Simulator;
use crate::strategy::Strategy;
use crate::ui::{draw_ui, restore_terminal, setup_terminal, App};
use anyhow::Result;
use crossterm::event::{self, Event, KeyCode};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio::time::interval;

#[tokio::main]
async fn main() -> Result<()> {
    // Setup UI
    let mut terminal = setup_terminal()?;
    
    // Setup Communication
    let (tx, mut rx) = mpsc::channel(100);
    let (input_tx, mut input_rx) = mpsc::channel(10);

    // Start Market Data Feed
    tokio::spawn(async move {
        if let Err(e) = start_market_feed(tx).await {
            eprintln!("Market Feed Error: {}", e);
        }
    });

    // Start Input Handler
    tokio::spawn(async move {
        loop {
            if event::poll(Duration::from_millis(100)).unwrap_or(false) {
                if let Ok(evt) = event::read() {
                    if input_tx.send(evt).await.is_err() {
                        break;
                    }
                }
            }
        }
    });

    // Initialize Components
    let mut app = App {
        simulator: Simulator::new(INITIAL_BALANCE),
        bids: Vec::new(),
        asks: Vec::new(),
        pnl_history: Vec::new(),
    };
    let strategy = Strategy::new();

    let mut tick_rate = interval(Duration::from_millis(50)); // UI refresh rate
    let start_time = Instant::now();

    loop {
        // 1. Draw UI
        terminal.draw(|f| draw_ui(f, &app))?;

        // 2. Handle Inputs & Data
        tokio::select! {
            _ = tick_rate.tick() => {
                // Update PnL History periodically
                let cash = app.simulator.portfolio.cash;
                let pos = *app.simulator.portfolio.positions.get("BTC").unwrap_or(&0.0);
                
                // Only record if we have market data (valid price)
                if !app.bids.is_empty() && !app.asks.is_empty() {
                     let mid_price = (app.bids[0].px + app.asks[0].px) / 2.0;
                     let equity = cash + pos * mid_price;
                     let pnl = equity - INITIAL_BALANCE;
                     let time = start_time.elapsed().as_secs_f64();
                     
                     app.pnl_history.push((time, pnl));
                     // Keep last 60 seconds (approx 1200 points at 50ms)
                     if app.pnl_history.len() > 1200 {
                         app.pnl_history.remove(0);
                     }
                }
            }
            Some(msg) = rx.recv() => {
                // Market Data Update
                if msg.levels.len() >= 2 {
                    app.bids = msg.levels[0].clone();
                    app.asks = msg.levels[1].clone();

                    // Run Simulation Logic
                    app.simulator.on_book_update(&app.bids, &app.asks);

                    // Run Strategy
                    strategy.run(&mut app.simulator, &app.bids, &app.asks);
                }
            }
            Some(Event::Key(key)) = input_rx.recv() => {
                if let KeyCode::Char('q') = key.code {
                    break;
                }
            }
        }
    }

    // Cleanup
    restore_terminal(terminal)?;
    Ok(())
}
