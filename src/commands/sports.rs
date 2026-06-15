use anyhow::Result;
use clap::{Args, Subcommand};
use polymarket_client_sdk_v2::gamma::{self, types::request::TeamsRequest};

use crate::gateway;
use crate::output::OutputFormat;
use crate::output::sports::{print_sport_types, print_sports, print_sports_games, print_teams};

#[derive(Args)]
pub struct SportsArgs {
    #[command(subcommand)]
    pub command: SportsCommand,
}

#[derive(Subcommand)]
pub enum SportsCommand {
    /// List supported sports
    List,

    /// List valid sports market types
    MarketTypes,

    /// List sports teams
    Teams {
        /// Max results
        #[arg(long, default_value = "25")]
        limit: i32,

        /// Pagination offset
        #[arg(long)]
        offset: Option<i32>,

        /// Sort field
        #[arg(long)]
        order: Option<String>,

        /// Sort ascending instead of descending
        #[arg(long)]
        ascending: bool,

        /// Filter by league
        #[arg(long)]
        league: Option<String>,
    },

    /// Browse sport events/games from the Gateway API
    Games {
        /// Sport slug (default: "soccer")
        #[arg(long, default_value = "soccer")]
        sport: String,

        /// Filter by series/league slug, e.g. "fwc" for World Cup
        #[arg(long)]
        series_slug: Option<String>,

        /// Show markets for each game
        #[arg(long)]
        with_markets: bool,

        /// Max results
        #[arg(long, default_value_t = 25)]
        limit: usize,

        /// Pagination offset
        #[arg(long, default_value_t = 0)]
        offset: usize,
    },
}

pub async fn execute(
    gamma: &gamma::Client,
    gateway: &gateway::Client,
    args: SportsArgs,
    output: OutputFormat,
) -> Result<()> {
    match args.command {
        SportsCommand::List => {
            let sports = gamma.sports().await?;
            print_sports(&sports, &output)?;
        }

        SportsCommand::MarketTypes => {
            let types = gamma.sports_market_types().await?;
            print_sport_types(&types, &output)?;
        }

        SportsCommand::Teams {
            limit,
            offset,
            order,
            ascending,
            league,
        } => {
            let request = TeamsRequest::builder()
                .limit(limit)
                .maybe_offset(offset)
                .maybe_order(order)
                .ascending(ascending)
                .league(league.into_iter().collect())
                .build();

            let teams = gamma.teams(&request).await?;
            print_teams(&teams, &output)?;
        }

        SportsCommand::Games {
            sport,
            series_slug,
            with_markets,
            limit,
            offset,
        } => {
            let mut resp = gateway
                .events(&sport, series_slug.as_deref(), Some(limit), Some(offset))
                .await?;

            // Local filtering as a fallback/refinement
            if let Some(slug) = &series_slug {
                resp.events.retain(|e| {
                    e.series_slug
                        .as_deref()
                        .is_some_and(|s| s == slug)
                });
            }

            // Ensure the result set respects the requested limit locally as well
            if resp.events.len() > limit {
                resp.events.truncate(limit);
            }

            print_sports_games(&resp, with_markets, &output)?;
        }
    }

    Ok(())
}
