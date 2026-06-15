use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

const GATEWAY_BASE: &str = "https://gateway.polymarket.us/v2";

#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
}

impl Default for Client {
    fn default() -> Self {
        Self {
            http: reqwest::Client::new(),
        }
    }
}

#[allow(dead_code)]
impl Client {
    fn url(&self, path: &str) -> String {
        format!("{GATEWAY_BASE}{path}")
    }

    async fn get<T: serde::de::DeserializeOwned>(&self, path: &str) -> Result<T> {
        let resp = self
            .http
            .get(self.url(path))
            .send()
            .await
            .context("Gateway request failed")?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            anyhow::bail!("Gateway API error (HTTP {status}): {body}");
        }

        resp.json::<T>()
            .await
            .context("Failed to parse Gateway response")
    }

    pub async fn events(
        &self,
        sport: &str,
        series_slug: Option<&str>,
        limit: Option<usize>,
        offset: Option<usize>,
    ) -> Result<SportsEventsResponse> {
        let mut req = self.http.get(self.url(&format!("/sports/{sport}/events")));

        let mut query = Vec::new();
        if let Some(slug) = series_slug {
            query.push(("seriesSlug", slug.to_string()));
        }
        if let Some(l) = limit {
            query.push(("limit", l.to_string()));
        }
        if let Some(o) = offset {
            query.push(("offset", o.to_string()));
        }

        if !query.is_empty() {
            req = req.query(&query);
        }

        let resp = req
            .send()
            .await
            .context("Gateway request failed")?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            anyhow::bail!("Gateway API error (HTTP {status}): {body}");
        }

        resp.json::<SportsEventsResponse>()
            .await
            .context("Failed to parse Gateway response")
    }

    pub async fn sports(&self) -> Result<SportsResponse> {
        self.get("/sports").await
    }
}

#[allow(dead_code)]
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SportsResponse {
    pub sports: Vec<SportInfo>,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SportInfo {
    pub name: String,
    pub slug: String,
    pub id: i32,
    pub leagues: Vec<LeagueInfo>,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeagueInfo {
    pub name: String,
    pub slug: String,
    #[serde(default)]
    pub abbreviation: Option<String>,
    #[serde(default)]
    pub image: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SportsEventsResponse {
    #[serde(rename = "type")]
    pub response_type: Option<String>,
    pub sport: GatewaySport,
    pub events: Vec<SportsEvent>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GatewaySport {
    pub name: String,
    pub slug: String,
    pub id: i32,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SportsEvent {
    pub id: String,
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub start_date: Option<String>,
    #[serde(default)]
    pub start_time: Option<String>,
    #[serde(default)]
    pub series_slug: Option<String>,
    #[serde(default)]
    pub period: Option<String>,
    #[serde(default)]
    pub participants: Option<Vec<Participant>>,
    #[serde(default)]
    pub markets: Vec<Market>,
    #[serde(default)]
    pub primary_tag: Option<Tag>,
    #[serde(default)]
    pub active: Option<bool>,
    #[serde(default)]
    pub closed: Option<bool>,
    #[serde(default)]
    pub event_state: Option<EventStateValue>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EventStateValue {
    #[serde(default)]
    pub main_spread_line: Option<f64>,
    #[serde(default)]
    pub main_total_line: Option<f64>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Participant {
    #[serde(default)]
    pub team: Option<TeamInfo>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamInfo {
    pub id: i32,
    pub name: String,
    #[serde(default)]
    pub abbreviation: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tag {
    pub id: String,
    pub label: Option<String>,
    pub slug: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Market {
    pub id: String,
    #[serde(default)]
    pub question: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub title_short: Option<String>,
    #[serde(default)]
    pub sports_market_type: Option<String>,
    #[serde(default)]
    pub market_type: Option<String>,
    #[serde(default)]
    pub outcomes: Option<String>,
    #[serde(default)]
    pub outcome_prices: Option<String>,
    #[serde(default)]
    pub market_sides: Option<Vec<MarketSide>>,
    #[serde(default)]
    pub best_bid_quote: Option<Quote>,
    #[serde(default)]
    pub best_ask_quote: Option<Quote>,
    #[serde(default)]
    pub active: Option<bool>,
    #[serde(default)]
    pub closed: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketSide {
    pub id: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub price: Option<String>,
    #[serde(default)]
    pub team_id: Option<i32>,
    #[serde(default)]
    pub team: Option<TeamInfo>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    pub value: Option<String>,
    pub currency: Option<String>,
}
