use crate::types::{MarketPair, PriceTick, GateError};
use polymarket_client_sdk_v2::gamma::{
    Client as GammaClient,
    types::request::{MarketsRequest, MarketByIdRequest, MarketBySlugRequest},
};

pub struct RestClient {
    client: GammaClient,
}

impl RestClient {
    pub fn new() -> Self {
        Self {
            client: GammaClient::default(),
        }
    }

    pub async fn list_pairs(&self) -> Result<Vec<MarketPair>, GateError> {
        let req = MarketsRequest::builder()
            .limit(50)
            .maybe_closed(Some(false))
            .build();
            
        let markets = self.client.markets(&req).await
            .map_err(|e| GateError::Api(e.to_string()))?;
            
        let mut pairs = Vec::new();
        for m in markets {
            let slug = m.slug.unwrap_or_else(|| m.id.clone());
            let active = m.active.unwrap_or(true) && !m.closed.unwrap_or(false);
            
            pairs.push(MarketPair {
                symbol: slug,
                base: "YES".to_string(),
                quote: "USDC".to_string(),
                active,
            });
        }
        Ok(pairs)
    }

    pub async fn last_price(&self, pair: &str) -> Result<PriceTick, GateError> {
        let is_numeric = pair.chars().all(|c| c.is_ascii_digit());
        let market = if is_numeric {
            let req = MarketByIdRequest::builder().id(pair.to_string()).build();
            self.client.market_by_id(&req).await
        } else {
            let req = MarketBySlugRequest::builder().slug(pair.to_string()).build();
            self.client.market_by_slug(&req).await
        }.map_err(|e| GateError::Api(e.to_string()))?;
        
        let price_decimal = market.outcome_prices.as_ref()
            .and_then(|p| p.first())
            .ok_or_else(|| GateError::Api("No outcome prices found for market".to_string()))?;
            
        let price: f64 = price_decimal.to_string().parse()
            .map_err(|e| GateError::Api(format!("Invalid decimal price ({}): {}", price_decimal, e)))?;
            
        Ok(PriceTick {
            symbol: pair.to_string(),
            price,
            timestamp: chrono::Utc::now().timestamp_millis() as u64,
        })
    }
}
