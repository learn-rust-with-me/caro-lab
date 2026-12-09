//! Explicit opt-in smoke demo. Only synthetic context is sent; never reads project files.
use seaf_ai_provider::{
    AiProvider, Budget, HttpProvider, Kind, MockProvider, Price, Request, Route, Router, Task,
};
use std::time::Duration;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let kind = match args.first().map(String::as_str).unwrap_or("mock") {
        "mock" => Kind::Mock,
        "ollama" => Kind::Ollama,
        "llama-cpp" => Kind::LlamaCpp,
        "openai" => Kind::OpenAi,
        "claude" => Kind::Claude,
        "gemini" => Kind::Gemini,
        "mcp" => Kind::Mcp,
        _ => return Err("unknown provider".into()),
    };
    let external = std::env::var("SEAF_ALLOW_EXTERNAL").as_deref() == Ok("1");
    if kind.external() && !external {
        return Err("external provider requires explicit SEAF_ALLOW_EXTERNAL=1".into());
    }
    let price = if kind.external() {
        Price {
            input_per_million: std::env::var("SEAF_INPUT_PRICE_MICROUSD_PER_MTOK")?.parse()?,
            output_per_million: std::env::var("SEAF_OUTPUT_PRICE_MICROUSD_PER_MTOK")?.parse()?,
        }
    } else {
        Price::default()
    };
    let mut budget = Budget::new(
        1,
        8192,
        if kind.external() {
            std::env::var("SEAF_BUDGET_MICROUSD")?.parse()?
        } else {
            0
        },
    );
    let provider: Box<dyn AiProvider> = if kind == Kind::Mock {
        Box::new(MockProvider)
    } else {
        let model = args.get(1).ok_or("explicit model required")?;
        let port = if let Some(s) = args.get(2) {
            s.parse()?
        } else {
            match kind {
                Kind::Ollama => 11434,
                Kind::LlamaCpp => 8080,
                Kind::Mcp => 8765,
                _ => 443,
            }
        };
        Box::new(HttpProvider::from_env(
            kind,
            model,
            port,
            Duration::from_secs(120),
        )?)
    };
    let router = Router::new(vec![Route {
        task: Task::Analyze,
        provider,
        price,
    }])?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let result = runtime.block_on(router.suggest(&Request {
        task: Task::Analyze, context: "Synthetic case: a benchmark has repeated openings and lacks an independent holdout.".into(),
        allow_external: external, input_token_allowance: 4096, max_output_tokens: 2048,
    }, &mut budget))?;
    println!("{}", serde_json::to_string_pretty(&result.proposal)?);
    println!(
        "provider={:?}, usage={:?}, estimated_micro_usd={}",
        result.provider, result.usage, result.estimated_micro_usd
    );
    println!("Review-only. No code executed or changed.");
    Ok(())
}
