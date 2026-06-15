use polymarket_client_sdk_v2::gamma::types::response::{
    SportsMarketTypesResponse, SportsMetadata, Team,
};
use tabled::settings::Style;
use tabled::{Table, Tabled};

use super::{DASH, OutputFormat, print_json, truncate};

#[derive(Tabled)]
struct SportRow {
    #[tabled(rename = "Sport")]
    sport: String,
    #[tabled(rename = "Resolution")]
    resolution: String,
    #[tabled(rename = "Series")]
    series: String,
    #[tabled(rename = "Tags")]
    tags: String,
}

fn sport_to_row(s: &SportsMetadata) -> SportRow {
    SportRow {
        sport: s.sport.clone(),
        resolution: truncate(&s.resolution, 40),
        series: s.series.clone(),
        tags: s.tags.join(", "),
    }
}

pub fn print_sports(sports: &[SportsMetadata], output: &OutputFormat) -> anyhow::Result<()> {
    match output {
        OutputFormat::Table => {
            if sports.is_empty() {
                println!("No sports found.");
                return Ok(());
            }
            let rows: Vec<SportRow> = sports.iter().map(sport_to_row).collect();
            let table = Table::new(rows).with(Style::rounded()).to_string();
            println!("{table}");
        }
        OutputFormat::Json => print_json(sports)?,
    }
    Ok(())
}

pub fn print_sport_types(
    types: &SportsMarketTypesResponse,
    output: &OutputFormat,
) -> anyhow::Result<()> {
    match output {
        OutputFormat::Table => {
            if types.market_types.is_empty() {
                println!("No market types found.");
                return Ok(());
            }
            let rows: Vec<[String; 1]> = types.market_types.iter().map(|t| [t.clone()]).collect();
            let table = Table::from_iter(rows).with(Style::rounded()).to_string();
            println!("{table}");
        }
        OutputFormat::Json => print_json(types)?,
    }
    Ok(())
}

#[derive(Tabled)]
struct TeamRow {
    #[tabled(rename = "ID")]
    id: String,
    #[tabled(rename = "Name")]
    name: String,
    #[tabled(rename = "League")]
    league: String,
    #[tabled(rename = "Record")]
    record: String,
    #[tabled(rename = "Abbreviation")]
    abbreviation: String,
}

fn team_to_row(t: &Team) -> TeamRow {
    TeamRow {
        id: t.id.to_string(),
        name: t.name.as_deref().unwrap_or(DASH).into(),
        league: t.league.as_deref().unwrap_or(DASH).into(),
        record: t.record.as_deref().unwrap_or(DASH).into(),
        abbreviation: t.abbreviation.as_deref().unwrap_or(DASH).into(),
    }
}

pub fn print_teams(teams: &[Team], output: &OutputFormat) -> anyhow::Result<()> {
    match output {
        OutputFormat::Table => {
            if teams.is_empty() {
                println!("No teams found.");
                return Ok(());
            }
            let rows: Vec<TeamRow> = teams.iter().map(team_to_row).collect();
            let table = Table::new(rows).with(Style::rounded()).to_string();
            println!("{table}");
        }
        OutputFormat::Json => print_json(teams)?,
    }
    Ok(())
}

// --- Games display ---

use crate::gateway::{SportsEvent, SportsEventsResponse};

const DASH_H: &str = "—";

#[derive(Tabled)]
struct SportsGameRow {
    #[tabled(rename = "ID")]
    id: String,
    #[tabled(rename = "Home")]
    home: String,
    #[tabled(rename = "Away")]
    away: String,
    #[tabled(rename = "Start")]
    start: String,
    #[tabled(rename = "Status")]
    status: String,
    #[tabled(rename = "Markets")]
    markets: String,
    #[tabled(rename = "League")]
    league: String,
}

fn extract_home_away(e: &SportsEvent) -> (String, String) {
    let (mut home, mut away) = (DASH_H.to_string(), DASH_H.to_string());
    if let Some(ref participants) = e.participants {
        if participants.len() > 1 {
            if let Some(ref team) = participants[0].team {
                home = team.name.clone();
            }
            if let Some(ref team) = participants[1].team {
                away = team.name.clone();
            }
        } else if let Some(ref team) = participants.first().and_then(|p| p.team.as_ref()) {
            home = team.name.clone();
        }
    }
    (home, away)
}

fn format_status(e: &SportsEvent) -> String {
    match e.period.as_deref() {
        Some("NS") => "Scheduled",
        Some("1H") => "Live (1H)",
        Some("2H") => "Live (2H)",
        Some("HT") => "Halftime",
        Some("ET") => "Extra Time",
        Some("FT") | Some("FT_PENS") | Some("FT_AET") => "Finished",
        Some("INT") => "Interrupted",
        Some("PST") => "Postponed",
        Some("CAN") => "Canceled",
        Some(other) => other,
        None => DASH_H,
    }
    .into()
}

fn format_start(e: &SportsEvent) -> String {
    e.start_time
        .as_deref()
        .or(e.start_date.as_deref())
        .map(|s| {
            if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(s) {
                dt.format("%Y-%m-%d %H:%M UTC").to_string()
            } else {
                truncate(s, 16)
            }
        })
        .unwrap_or_else(|| DASH_H.into())
}

fn extract_league(e: &SportsEvent) -> String {
    e.primary_tag
        .as_ref()
        .and_then(|t| t.label.as_deref())
        .unwrap_or_else(|| {
            e.series_slug
                .as_deref()
                .unwrap_or(DASH_H)
        })
        .into()
}

fn game_to_row(e: &SportsEvent) -> SportsGameRow {
    let (home, away) = extract_home_away(e);
    SportsGameRow {
        id: e.id.clone(),
        home: truncate(&home, 20),
        away: truncate(&away, 20),
        start: format_start(e),
        status: format_status(e),
        markets: e.markets.len().to_string(),
        league: extract_league(e),
    }
}

fn format_percent(s: &str) -> String {
    if let Ok(v) = s.parse::<f64>() {
        format!("{:.1}%", v * 100.0)
    } else {
        s.to_string()
    }
}

#[derive(Tabled)]
struct MarketRow {
    #[tabled(rename = "Type")]
    mtype: String,
    #[tabled(rename = "Question")]
    question: String,
    #[tabled(rename = "Yes")]
    yes_price: String,
    #[tabled(rename = "No")]
    no_price: String,
}

fn build_market_rows(e: &SportsEvent) -> Vec<MarketRow> {
    e.markets
        .iter()
        .map(|m| {
            let q = m
                .title_short
                .as_deref()
                .or(m.title.as_deref())
                .or(m.question.as_deref())
                .unwrap_or(DASH_H);
            let mtype = m
                .sports_market_type
                .as_deref()
                .or(m.market_type.as_deref())
                .unwrap_or(DASH_H);
            let (yes_px, no_px) = if let Some(ref sides) = m.market_sides {
                let mut yes = DASH_H.to_string();
                let mut no = DASH_H.to_string();
                for side in sides {
                    let desc = side.description.as_deref().unwrap_or("");
                    let price_str = side.price.as_deref().unwrap_or("");
                    let formatted = format_percent(price_str);
                    match desc.to_lowercase().as_str() {
                        "yes" => yes = formatted,
                        "no" => no = formatted,
                        _ => {
                            if side.team_id.is_some() {
                                yes = formatted;
                            }
                        }
                    }
                }
                (yes, no)
            } else if let Some(ref prices_str) = m.outcome_prices {
                let prices: Vec<&str> = prices_str
                    .trim_start_matches('[')
                    .trim_end_matches(']')
                    .split(',')
                    .map(|s| s.trim().trim_matches('"'))
                    .collect();
                if prices.len() >= 2 {
                    (format_percent(prices[0]), format_percent(prices[1]))
                } else {
                    (DASH_H.into(), DASH_H.into())
                }
            } else {
                (DASH_H.into(), DASH_H.into())
            };
            MarketRow {
                mtype: mtype.into(),
                question: truncate(q, 40),
                yes_price: yes_px,
                no_price: no_px,
            }
        })
        .collect()
}

pub fn print_sports_games(
    resp: &SportsEventsResponse,
    with_markets: bool,
    output: &OutputFormat,
) -> anyhow::Result<()> {
    match output {
        OutputFormat::Table => {
            if resp.events.is_empty() {
                println!("No games found.");
                return Ok(());
            }

            let sport_name = &resp.sport.name;
            println!(
                "{} — {} games",
                sport_name,
                resp.events.len()
            );
            println!();

            let rows: Vec<SportsGameRow> = resp.events.iter().map(game_to_row).collect();
            let table = Table::new(rows).with(Style::rounded()).to_string();
            println!("{table}");

            if with_markets {
                for e in &resp.events {
                    let (home, away) = extract_home_away(e);
                    println!();
                    println!("  Markets: {home} vs {away} ({})", format_status(e));
                    let mrows = build_market_rows(e);
                    if mrows.is_empty() {
                        println!("    No markets.");
                    } else {
                        let mtable = Table::new(mrows).with(Style::rounded()).to_string();
                        for line in mtable.lines() {
                            println!("  {line}");
                        }
                    }
                }
            }
        }
        OutputFormat::Json => print_json(resp)?,
    }
    Ok(())
}
