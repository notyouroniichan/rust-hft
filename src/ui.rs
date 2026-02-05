use crate::models::{BookLevel, Order, Trade};
use crate::simulator::Simulator;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::{Backend, CrosstermBackend},
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style, Stylize},
    text::{Span, Line},
    symbols,
    widgets::{Axis, Block, Borders, Chart, Dataset, GraphType, List, ListItem, Paragraph, Row, Table},
    Frame, Terminal,
};
use std::io;
use std::time::{Duration, Instant};
use crate::config::INITIAL_BALANCE;

pub struct App {
    pub simulator: Simulator,
    pub bids: Vec<BookLevel>,
    pub asks: Vec<BookLevel>,
    pub pnl_history: Vec<(f64, f64)>, // (time, pnl)
}

pub fn setup_terminal() -> io::Result<Terminal<CrosstermBackend<std::io::Stdout>>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    Terminal::new(backend)
}

pub fn restore_terminal(mut terminal: Terminal<CrosstermBackend<std::io::Stdout>>) -> io::Result<()> {
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;
    Ok(())
}

pub fn draw_ui(f: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(30), Constraint::Percentage(40), Constraint::Percentage(30)].as_ref())
        .split(f.size());

    // 1. Top Section: Portfolio Stats & PnL Graph
    let top_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(30), Constraint::Percentage(70)].as_ref())
        .split(chunks[0]);

    // Portfolio Stats
    let cash = app.simulator.portfolio.cash;
    let pos = *app.simulator.portfolio.positions.get("BTC").unwrap_or(&0.0);
    // Approximate Equity (using mid price if available, else last)
    let mid_price = if !app.bids.is_empty() && !app.asks.is_empty() {
        (app.bids[0].px + app.asks[0].px) / 2.0
    } else {
        0.0
    };
    let equity = cash + pos * mid_price;
    let pnl = equity - INITIAL_BALANCE;

    let pnl_color = if pnl >= 0.0 { Color::Green } else { Color::Red };

    let portfolio_text = vec![
        Line::from(vec![Span::raw(format!("Cash:      ${:.2}", cash))]),
        Line::from(vec![Span::raw(format!("Position:  {:.4} BTC", pos))]),
        Line::from(vec![Span::raw(format!("Equity:    ${:.2}", equity))]),
        Line::from(vec![Span::raw(format!("Mid Price: {:.2}", mid_price))]),
        Line::from(vec![Span::raw("Running PnL: "), Span::styled(format!("${:.2}", pnl), Style::default().fg(pnl_color))]),
    ];
    let portfolio = Paragraph::new(portfolio_text)
        .block(Block::default().title("Portfolio").borders(Borders::ALL));
    f.render_widget(portfolio, top_chunks[0]);

    // PnL Graph
    let datasets = vec![
        Dataset::default()
            .name("PnL")
            .marker(symbols::Marker::Braille)
            .style(Style::default().fg(Color::Cyan))
            .graph_type(GraphType::Line)
            .data(&app.pnl_history),
    ];
    
    // Calculate Chart Bounds
    let min_pnl = app.pnl_history.iter().map(|(_, v)| *v).fold(f64::INFINITY, |a, b| a.min(b)).min(0.0);
    let max_pnl = app.pnl_history.iter().map(|(_, v)| *v).fold(f64::NEG_INFINITY, |a, b| a.max(b)).max(10.0); // At least show some range
    let min_time = app.pnl_history.first().map(|(t, _)| *t).unwrap_or(0.0);
    let max_time = app.pnl_history.last().map(|(t, _)| *t).unwrap_or(100.0);

    let chart = Chart::new(datasets)
        .block(Block::default().title("PnL History").borders(Borders::ALL))
        .x_axis(Axis::default()
            .title("Time")
            .style(Style::default().fg(Color::Gray))
            .bounds([min_time, max_time])
            .labels(vec![
                Span::styled(format!("{:.0}", min_time), Style::default().bold()),
                Span::styled(format!("{:.0}", max_time), Style::default().bold()),
            ]))
        .y_axis(Axis::default()
            .title("PnL ($)")
            .style(Style::default().fg(Color::Gray))
            .bounds([min_pnl, max_pnl])
            .labels(vec![
                Span::styled(format!("{:.1}", min_pnl), Style::default().bold()),
                Span::styled(format!("{:.1}", (min_pnl + max_pnl) / 2.0), Style::default().bold()),
                Span::styled(format!("{:.1}", max_pnl), Style::default().bold()),
            ]));
    f.render_widget(chart, top_chunks[1]);

    // 2. Order Book & Orders
    // We'll split the middle chunk into Book (Left) and Open Orders (Right)
    let mid_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)].as_ref())
        .split(chunks[1]);

    // Order Book List
    // Show top 10 asks (red) and top 10 bids (green)
    let mut book_items = Vec::new();
    for ask in app.asks.iter().take(10).rev() {
        book_items.push(ListItem::new(format!("{:.2}  |  {:.4}", ask.px, ask.sz)).style(Style::default().fg(Color::Red)));
    }
    book_items.push(ListItem::new("---------------------"));
    for bid in app.bids.iter().take(10) {
        book_items.push(ListItem::new(format!("{:.2}  |  {:.4}", bid.px, bid.sz)).style(Style::default().fg(Color::Green)));
    }
    let book_list = List::new(book_items).block(Block::default().title("Order Book (Top 10)").borders(Borders::ALL));
    f.render_widget(book_list, mid_chunks[0]);

    // Open Orders
    let mut order_items = Vec::new();
    for order in app.simulator.open_orders.values() {
        let color = match order.side {
            crate::models::Side::Buy => Color::Green,
            crate::models::Side::Sell => Color::Red,
        };
        order_items.push(ListItem::new(format!(
            "ID: {} | {:?} | {:.2} | {:.4}",
            order.id, order.side, order.price, order.size
        )).style(Style::default().fg(color)));
    }
    let orders_list = List::new(order_items).block(Block::default().title("Active Orders").borders(Borders::ALL));
    f.render_widget(orders_list, mid_chunks[1]);

    // 3. Trade History
    let mut trade_items = Vec::new();
    for trade in app.simulator.trade_history.iter().rev().take(10) {
        let color = match trade.side {
            crate::models::Side::Buy => Color::Green,
            crate::models::Side::Sell => Color::Red,
        };
        trade_items.push(ListItem::new(format!(
            "{:?} {:.4} @ {:.2} (Fee: {:.4})",
            trade.side, trade.size, trade.price, trade.fee
        )).style(Style::default().fg(color)));
    }
    let history_list = List::new(trade_items).block(Block::default().title("Recent Trades").borders(Borders::ALL));
    f.render_widget(history_list, chunks[2]);
}
