//! Host-owned provider configuration shared by SEAF example CLIs.
use seaf_ai_provider::{Budget, HttpProvider, Kind, Price, Route, Router, Task};
use seaf_coding_agent::Options;
use std::time::Duration;

fn env_num(name: &str) -> Result<u64, Box<dyn std::error::Error>> {
    Ok(std::env::var(name)?.parse()?)
}
pub(super) fn configure(
    calls: u64,
) -> Result<(Router, Budget, Options), Box<dyn std::error::Error>> {
    let kind = match std::env::var("SEAF_AGENT_PROVIDER")?.as_str() {
        "ollama" => Kind::Ollama,
        "llama-cpp" => Kind::LlamaCpp,
        "openai" => Kind::OpenAi,
        "claude" => Kind::Claude,
        "gemini" => Kind::Gemini,
        "mcp" => Kind::Mcp,
        _ => return Err("explicit supported provider required".into()),
    };
    let external = std::env::var("SEAF_ALLOW_EXTERNAL").as_deref() == Ok("1");
    if kind.external() && !external {
        return Err("external transmission requires consent".into());
    }
    let model = std::env::var("SEAF_AGENT_MODEL")?;
    let port = match std::env::var("SEAF_AGENT_PORT") {
        Ok(s) => s.parse()?,
        Err(std::env::VarError::NotPresent) => match kind {
            Kind::Ollama => 11434,
            Kind::LlamaCpp => 8080,
            Kind::Mcp => 8765,
            _ => 443,
        },
        Err(e) => return Err(e.into()),
    };
    let price = if kind.external() {
        Price {
            input_per_million: env_num("SEAF_INPUT_PRICE_MICROUSD_PER_MTOK")?,
            output_per_million: env_num("SEAF_OUTPUT_PRICE_MICROUSD_PER_MTOK")?,
        }
    } else {
        Price::default()
    };
    let mut options = Options {
        allow_external: external,
        ..Options::default()
    };
    if std::env::var_os("SEAF_AGENT_INPUT_ALLOWANCE").is_some() {
        options.input_token_allowance = env_num("SEAF_AGENT_INPUT_ALLOWANCE")?;
    }
    if std::env::var_os("SEAF_AGENT_MAX_OUTPUT").is_some() {
        options.max_output_tokens = env_num("SEAF_AGENT_MAX_OUTPUT")?;
    }
    let mut routes = Vec::new();
    for task in Task::SPEC {
        routes.push(Route {
            task,
            price,
            provider: Box::new(HttpProvider::from_env(
                kind,
                &model,
                port,
                Duration::from_secs(120),
            )?),
        });
    }
    Ok((
        Router::new(routes)?,
        Budget::new(
            calls,
            env_num("SEAF_AGENT_TOKEN_BUDGET")?,
            if kind.external() {
                env_num("SEAF_BUDGET_MICROUSD")?
            } else {
                0
            },
        ),
        options,
    ))
}

/// Used by the durable Evolution and live acceptance commands, not the
/// older proposal-only examples. Explicit directory required, never auto-init.
#[allow(dead_code)]
pub(super) fn reserve(
    budget: Budget,
    head: &str,
    phase: &str,
) -> Result<seaf_coding_agent::budget_ledger::Reservation, Box<dyn std::error::Error>> {
    let root = std::env::var_os("SEAF_BUDGET_LEDGER")
        .ok_or("SEAF_BUDGET_LEDGER must name an existing operator-created ledger")?;
    Ok(
        seaf_coding_agent::budget_ledger::Ledger::open(std::path::Path::new(&root))?
            .reserve(&format!("{phase}:{head}"), budget)?,
    )
}
