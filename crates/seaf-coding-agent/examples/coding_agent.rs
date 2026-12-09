//! Default is a deterministic offline demonstration. Real proposals require
//! explicit files, objective, provider, model and a token budget.
use seaf_ai_provider::{Budget, HttpProvider, Kind, Price, Route, Router, Task};
use seaf_coding_agent::{fixture, propose, Options, Snapshot, Status};
use std::{path::Path, time::Duration};

fn env_num(name: &str) -> Result<u64, Box<dyn std::error::Error>> {
    Ok(std::env::var(name)?.parse()?)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let report = if args.is_empty() || args == ["demo"] {
        runtime.block_on(propose(
            &fixture::router(),
            &mut Budget::new(6, 120_000, 0),
            &fixture::snapshot(),
            fixture::OBJECTIVE,
            Options::default(),
        ))?
    } else if args.first().is_some_and(|s| s == "propose") && (5..=8).contains(&args.len()) {
        let kind = match std::env::var("SEAF_AGENT_PROVIDER")?.as_str() {
            "ollama" => Kind::Ollama,
            "llama-cpp" => Kind::LlamaCpp,
            "openai" => Kind::OpenAi,
            "claude" => Kind::Claude,
            "gemini" => Kind::Gemini,
            "mcp" => Kind::Mcp,
            _ => return Err("unsupported explicit provider".into()),
        };
        let external = std::env::var("SEAF_ALLOW_EXTERNAL").as_deref() == Ok("1");
        if kind.external() && !external {
            return Err("external source transmission requires SEAF_ALLOW_EXTERNAL=1".into());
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
        let token_budget = env_num("SEAF_AGENT_TOKEN_BUDGET")?;
        let money = if kind.external() {
            env_num("SEAF_BUDGET_MICROUSD")?
        } else {
            0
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
        let snapshot = Snapshot::capture(Path::new(&args[1]), &args[2], &args[4..])?;
        let mut routes = Vec::new();
        for task in Task::ALL {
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
        let router = Router::new(routes)?;
        runtime.block_on(propose(
            &router,
            &mut Budget::new(6, token_budget, money),
            &snapshot,
            &args[3],
            options,
        ))?
    } else {
        return Err(
            "usage: coding_agent demo | propose ROOT SOURCE_SHA OBJECTIVE PATH [PATH ...]".into(),
        );
    };
    println!("{}", serde_json::to_string_pretty(&report)?);
    if report.status == Status::Blocked {
        std::process::exit(1);
    }
    if report.status == Status::NeedsRevision {
        std::process::exit(2);
    }
    Ok(())
}
