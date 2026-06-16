use polymarket_gate::{PolymarketGate, ExchangeGate};

#[tokio::test]
async fn test_polymarket_gate_rest() {
    let gate = PolymarketGate::new();
    
    // Test list_pairs
    let pairs = gate.list_pairs().await.expect("failed to list pairs");
    assert!(!pairs.is_empty(), "symbols list should not be empty");
    
    // Use the first active pair dynamically to avoid hardcoding a slug that might resolve/close
    let active_pair = pairs.iter().find(|p| p.active)
        .or_else(|| pairs.first())
        .expect("should have at least one pair");
        
    println!("Testing with active pair: {}", active_pair.symbol);
    assert_eq!(active_pair.base, "YES");
    assert_eq!(active_pair.quote, "USDC");

    // Test last_price
    let tick = gate.last_price(&active_pair.symbol).await.expect("failed to get last price");
    assert_eq!(tick.symbol, active_pair.symbol);
    assert!(tick.price >= 0.0 && tick.price <= 1.0, "Polymarket price should be between 0.0 and 1.0 (got {})", tick.price);
}
