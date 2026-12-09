//! Fixed, non-streaming JSON HTTP adapters. No arbitrary endpoint or tool name.
use super::{AiProvider, Error, Kind, ProviderFuture, RawResponse, Request, Usage};
use reqwest::{Client, RequestBuilder};
use serde_json::{json, Value};
use std::time::Duration;

const MAX_RESPONSE: usize = 1_048_576;
const MCP_VERSION: &str = "2026-07-28";
const MCP_TOOL: &str = "seaf_propose";

pub struct HttpProvider {
    kind: Kind,
    model: String,
    port: u16,
    credential: Option<String>,
    client: Client,
}

impl HttpProvider {
    /// Cloud credentials come only from the named environment variable.
    /// Local endpoints are restricted to 127.0.0.1; no proxies or redirects.
    pub fn from_env(kind: Kind, model: &str, port: u16, timeout: Duration) -> Result<Self, Error> {
        if kind == Kind::Mock
            || port == 0
            || timeout.is_zero()
            || timeout > Duration::from_secs(600)
            || model.is_empty()
            || model.len() > 128
            || !model.bytes().all(|b| {
                b.is_ascii_alphanumeric()
                    || b"-_.:".contains(&b)
                    || (kind != Kind::Gemini && b == b'/')
            })
            || (kind == Kind::Gemini
                && !model
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)))
        {
            return Err(Error::InvalidConfig);
        }
        let env_key = match kind {
            Kind::OpenAi => Some("OPENAI_API_KEY"),
            Kind::Claude => Some("ANTHROPIC_API_KEY"),
            Kind::Gemini => Some("GEMINI_API_KEY"),
            _ => None,
        };
        let credential = if let Some(key) = env_key {
            let value = std::env::var(key).map_err(|_| Error::MissingCredential)?;
            if value.trim().is_empty()
                || value.len() > 4096
                || !value.bytes().all(|b| (33..=126).contains(&b))
            {
                return Err(Error::MissingCredential);
            }
            Some(value)
        } else {
            None
        };
        let client = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .timeout(timeout)
            .build()
            .map_err(|_| Error::InvalidConfig)?;
        Ok(Self {
            kind,
            model: model.into(),
            port,
            credential,
            client,
        })
    }

    fn endpoint(&self) -> String {
        match self.kind {
            Kind::OpenAi => "https://api.openai.com/v1/chat/completions".into(),
            Kind::Claude => "https://api.anthropic.com/v1/messages".into(),
            Kind::Gemini => format!(
                "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
                self.model
            ),
            Kind::Ollama => format!("http://127.0.0.1:{}/api/chat", self.port),
            Kind::LlamaCpp => format!("http://127.0.0.1:{}/v1/chat/completions", self.port),
            Kind::Mcp => format!("http://127.0.0.1:{}/mcp", self.port),
            Kind::Mock => unreachable!("mock is not HTTP"),
        }
    }

    fn request(&self, r: &Request) -> Result<RequestBuilder, Error> {
        let mut builder = self
            .client
            .post(self.endpoint())
            .json(&body(self.kind, &self.model, r));
        if let Some(key) = self.credential.as_ref() {
            let mut header = reqwest::header::HeaderValue::from_str(key)
                .map_err(|_| Error::MissingCredential)?;
            header.set_sensitive(true);
            builder = match self.kind {
                Kind::OpenAi => {
                    let mut bearer =
                        reqwest::header::HeaderValue::from_str(&format!("Bearer {key}"))
                            .map_err(|_| Error::MissingCredential)?;
                    bearer.set_sensitive(true);
                    builder.header(reqwest::header::AUTHORIZATION, bearer)
                }
                Kind::Claude => builder
                    .header("x-api-key", header)
                    .header("anthropic-version", "2023-06-01"),
                Kind::Gemini => builder.header("x-goog-api-key", header),
                _ => return Err(Error::InvalidConfig),
            };
        }
        if self.kind == Kind::Mcp {
            builder = builder
                .header("accept", "application/json, text/event-stream")
                .header("mcp-protocol-version", MCP_VERSION)
                .header("mcp-method", "tools/call")
                .header("mcp-name", MCP_TOOL);
        }
        Ok(builder)
    }

    async fn send(&self, r: &Request) -> Result<RawResponse, Error> {
        r.validate()?;
        if self.kind.external() && !r.allow_external {
            return Err(Error::ExternalDenied);
        }
        let mut response = self
            .request(r)?
            .send()
            .await
            .map_err(|_| Error::Transport)?;
        if !response.status().is_success() {
            return Err(Error::Http(response.status().as_u16()));
        }
        if response
            .content_length()
            .is_some_and(|n| n > MAX_RESPONSE as u64)
        {
            return Err(Error::ResponseTooLarge);
        }
        if self.kind == Kind::Mcp {
            let content_type = response
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            if content_type.split(';').next().map(str::trim) != Some("application/json") {
                return Err(Error::Protocol);
            }
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| Error::Transport)? {
            if chunk.len() > MAX_RESPONSE - bytes.len() {
                return Err(Error::ResponseTooLarge);
            }
            bytes.extend_from_slice(&chunk);
        }
        let value: Value = serde_json::from_slice(&bytes).map_err(|_| Error::Protocol)?;
        parse(self.kind, &value)
    }
}
impl AiProvider for HttpProvider {
    fn kind(&self) -> Kind {
        self.kind
    }
    fn complete<'a>(&'a self, r: &'a Request) -> ProviderFuture<'a> {
        Box::pin(async move { self.send(r).await })
    }
}

fn body(kind: Kind, model: &str, r: &Request) -> Value {
    let prompt = r.prompt();
    let system = r.system();
    let messages = json!([{"role":"system","content":system},{"role":"user","content":prompt}]);
    match kind {
        Kind::OpenAi => json!({
            "model": model, "messages": messages, "stream": false, "n": 1,
            "max_completion_tokens": r.max_output_tokens, "response_format": {"type":"json_object"},
            "store": false
        }),
        Kind::LlamaCpp => json!({
            "model": model, "messages": messages, "stream": false, "n": 1,
            "max_tokens": r.max_output_tokens, "response_format": {"type":"json_object"}
        }),
        Kind::Ollama => json!({
            "model": model, "messages": messages, "stream": false, "format": "json",
            "keep_alive": 0, "options": {"num_predict":r.max_output_tokens, "num_ctx":r.input_token_allowance + r.max_output_tokens}
        }),
        Kind::Claude => json!({
            "model": model, "system": system, "messages":[{"role":"user","content":prompt}],
            "max_tokens":r.max_output_tokens, "stream":false
        }),
        Kind::Gemini => json!({
            "systemInstruction":{"parts":[{"text":system}]},
            "contents":[{"role":"user","parts":[{"text":prompt}]}],
            "generationConfig":{"candidateCount":1,"maxOutputTokens":r.max_output_tokens,"responseMimeType":"application/json"}
        }),
        Kind::Mcp => json!({
            "jsonrpc":"2.0","id":1,"method":"tools/call",
            "params":{"name":MCP_TOOL,"arguments":{
                "model":model,"system":system,"prompt":prompt,
                "input_token_allowance":r.input_token_allowance,"max_output_tokens":r.max_output_tokens
            },"_meta":{
                "io.modelcontextprotocol/protocolVersion":MCP_VERSION,
                "io.modelcontextprotocol/clientInfo":{"name":"seaf","version":"0.5.0"},
                "io.modelcontextprotocol/clientCapabilities":{}
            }}
        }),
        Kind::Mock => unreachable!("mock has no wire request"),
    }
}

fn count(v: &Value, key: &str) -> Result<u64, Error> {
    v[key].as_u64().ok_or(Error::MissingUsage)
}
fn optional_count(v: &Value, key: &str) -> Result<u64, Error> {
    if v.get(key).is_some() {
        count(v, key)
    } else {
        Ok(0)
    }
}
fn text(v: &Value) -> Result<String, Error> {
    v.as_str()
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .ok_or(Error::IncompleteOutput)
}
fn one(v: &Value) -> Result<&Value, Error> {
    let a = v.as_array().ok_or(Error::Protocol)?;
    if a.len() != 1 {
        return Err(Error::Protocol);
    }
    Ok(&a[0])
}
fn no_tools(v: &Value) -> bool {
    v.is_null() || v.as_array().is_some_and(Vec::is_empty)
}
fn parse(kind: Kind, v: &Value) -> Result<RawResponse, Error> {
    let (output, usage) = match kind {
        Kind::OpenAi | Kind::LlamaCpp => {
            let choice = one(&v["choices"])?;
            let message = &choice["message"];
            if choice["finish_reason"] != "stop"
                || !message["refusal"].is_null()
                || !no_tools(&message["tool_calls"])
                || !message["function_call"].is_null()
            {
                return Err(Error::IncompleteOutput);
            }
            (
                text(&message["content"])?,
                Usage {
                    input: count(&v["usage"], "prompt_tokens")?,
                    output: count(&v["usage"], "completion_tokens")?,
                },
            )
        }
        Kind::Ollama => {
            if v["done"] != true
                || v["done_reason"] != "stop"
                || !no_tools(&v["message"]["tool_calls"])
            {
                return Err(Error::IncompleteOutput);
            }
            (
                text(&v["message"]["content"])?,
                Usage {
                    input: count(v, "prompt_eval_count")?,
                    output: count(v, "eval_count")?,
                },
            )
        }
        Kind::Claude => {
            if v["stop_reason"] != "end_turn" {
                return Err(Error::IncompleteOutput);
            }
            let mut output = String::new();
            for item in v["content"].as_array().ok_or(Error::Protocol)? {
                match item["type"].as_str() {
                    Some("text") => output.push_str(&text(&item["text"])?),
                    Some("thinking" | "redacted_thinking") => {}
                    _ => return Err(Error::Protocol),
                }
            }
            let u = &v["usage"];
            let input = count(u, "input_tokens")?
                .checked_add(optional_count(u, "cache_creation_input_tokens")?)
                .ok_or(Error::MissingUsage)?
                .checked_add(optional_count(u, "cache_read_input_tokens")?)
                .ok_or(Error::MissingUsage)?;
            (
                output,
                Usage {
                    input,
                    output: count(u, "output_tokens")?,
                },
            )
        }
        Kind::Gemini => {
            let candidate = one(&v["candidates"])?;
            if candidate["finishReason"] != "STOP" {
                return Err(Error::IncompleteOutput);
            }
            let mut output = String::new();
            for part in candidate["content"]["parts"]
                .as_array()
                .ok_or(Error::Protocol)?
            {
                if !part["functionCall"].is_null()
                    || !part["executableCode"].is_null()
                    || !part["functionResponse"].is_null()
                {
                    return Err(Error::Protocol);
                }
                if part["thought"] == true {
                    continue;
                }
                output.push_str(&text(&part["text"])?);
            }
            let u = &v["usageMetadata"];
            let input = count(u, "promptTokenCount")?;
            let output_count = count(u, "totalTokenCount")?
                .checked_sub(input)
                .ok_or(Error::MissingUsage)?;
            let minimum = count(u, "candidatesTokenCount")?
                .checked_add(optional_count(u, "thoughtsTokenCount")?)
                .ok_or(Error::MissingUsage)?;
            if output_count < minimum {
                return Err(Error::MissingUsage);
            }
            (
                output,
                Usage {
                    input,
                    output: output_count,
                },
            )
        }
        Kind::Mcp => {
            if v["jsonrpc"] != "2.0"
                || v["id"] != 1
                || !v["error"].is_null()
                || (!v["result"]["isError"].is_null() && v["result"]["isError"] != false)
                || !v["result"]["inputRequests"].is_null()
                || !v["inputRequests"].is_null()
            {
                return Err(Error::Protocol);
            }
            // Custom trusted seaf_propose gateway contract, not arbitrary tool execution.
            let s = &v["result"]["structuredContent"];
            if !s["proposal"].is_object() {
                return Err(Error::Protocol);
            }
            (
                s["proposal"].to_string(),
                Usage {
                    input: count(&s["usage"], "input_tokens")?,
                    output: count(&s["usage"], "output_tokens")?,
                },
            )
        }
        Kind::Mock => return Err(Error::Protocol),
    };
    if output.trim().is_empty() {
        return Err(Error::IncompleteOutput);
    }
    Ok(RawResponse {
        text: output,
        usage,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> Request {
        Request {
            task: crate::Task::Plan,
            context: "fixture".into(),
            allow_external: false,
            input_token_allowance: 2048,
            max_output_tokens: 512,
        }
    }

    #[test]
    fn request_limits_match_each_protocol_and_mcp_tool_is_fixed() {
        let r = request();
        assert_eq!(body(Kind::OpenAi, "m", &r)["max_completion_tokens"], 512);
        assert_eq!(body(Kind::LlamaCpp, "m", &r)["max_tokens"], 512);
        assert_eq!(body(Kind::Ollama, "m", &r)["options"]["num_predict"], 512);
        assert_eq!(body(Kind::Claude, "m", &r)["max_tokens"], 512);
        assert_eq!(
            body(Kind::Gemini, "m", &r)["generationConfig"]["maxOutputTokens"],
            512
        );
        let mcp = body(Kind::Mcp, "m", &r);
        assert_eq!(mcp["method"], "tools/call");
        assert_eq!(mcp["params"]["name"], MCP_TOOL);
        assert_eq!(
            mcp["params"]["_meta"]["io.modelcontextprotocol/protocolVersion"],
            MCP_VERSION
        );
    }

    #[test]
    fn response_usage_fixtures_for_every_wire_adapter() {
        let openai = json!({"choices":[{"finish_reason":"stop","message":{"content":"{}"}}],
            "usage":{"prompt_tokens":10,"completion_tokens":3}});
        for kind in [Kind::OpenAi, Kind::LlamaCpp] {
            assert_eq!(
                parse(kind, &openai).unwrap().usage,
                Usage {
                    input: 10,
                    output: 3
                }
            );
        }
        let ollama = json!({"done":true,"done_reason":"stop","message":{"content":"{}"},
            "prompt_eval_count":10,"eval_count":3});
        assert_eq!(
            parse(Kind::Ollama, &ollama).unwrap().usage,
            Usage {
                input: 10,
                output: 3
            }
        );
        let claude = json!({"stop_reason":"end_turn","content":[{"type":"text","text":"{}"}],
            "usage":{"input_tokens":10,"output_tokens":3,"cache_creation_input_tokens":4,"cache_read_input_tokens":5}});
        assert_eq!(
            parse(Kind::Claude, &claude).unwrap().usage,
            Usage {
                input: 19,
                output: 3
            }
        );
        let gemini = json!({"candidates":[{"finishReason":"STOP","content":{"parts":[{"text":"{}"}]}}],
            "usageMetadata":{"promptTokenCount":10,"candidatesTokenCount":3,"thoughtsTokenCount":4,"totalTokenCount":17}});
        assert_eq!(
            parse(Kind::Gemini, &gemini).unwrap().usage,
            Usage {
                input: 10,
                output: 7
            }
        );
        let mcp = json!({"jsonrpc":"2.0","id":1,"result":{"structuredContent":{"proposal":{},
            "usage":{"input_tokens":10,"output_tokens":3}}}});
        assert_eq!(
            parse(Kind::Mcp, &mcp).unwrap().usage,
            Usage {
                input: 10,
                output: 3
            }
        );
    }

    #[test]
    fn rejects_partial_usage_tool_calls_and_rpc_errors() {
        let mut v = json!({"choices":[{"finish_reason":"length","message":{"content":"{}"}}],
            "usage":{"prompt_tokens":10,"completion_tokens":3}});
        assert_eq!(parse(Kind::OpenAi, &v).err(), Some(Error::IncompleteOutput));
        v["choices"][0]["finish_reason"] = json!("stop");
        v["usage"] = Value::Null;
        assert_eq!(parse(Kind::OpenAi, &v).err(), Some(Error::MissingUsage));
        v["choices"][0]["message"]["tool_calls"] = json!([{}]);
        assert_eq!(parse(Kind::OpenAi, &v).err(), Some(Error::IncompleteOutput));
        assert!(parse(Kind::Mcp, &json!({"jsonrpc":"2.0","id":2,"result":{}})).is_err());
        assert!(parse(
            Kind::Mcp,
            &json!({"jsonrpc":"2.0","id":1,"error":{"code":-32603}})
        )
        .is_err());
    }

    #[test]
    fn local_http_roundtrip_and_redirect_refusal() {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        for redirect in [false, true] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let server = std::thread::spawn(move || {
                let (mut socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut bytes = Vec::new();
                let mut buf = [0; 1024];
                // Drain the entire HTTP request before replying.
                loop {
                    let n = socket.read(&mut buf).unwrap();
                    assert!(n > 0);
                    bytes.extend_from_slice(&buf[..n]);
                    if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&bytes[..end]).to_lowercase();
                        let length = headers
                            .lines()
                            .find_map(|line| line.strip_prefix("content-length:"))
                            .unwrap()
                            .trim()
                            .parse::<usize>()
                            .unwrap();
                        if bytes.len() >= end + 4 + length {
                            break;
                        }
                    }
                    assert!(bytes.len() < 65_536);
                }
                assert!(String::from_utf8_lossy(&bytes).starts_with("POST /api/chat "));
                if redirect {
                    socket.write_all(b"HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
                } else {
                    let body = json!({"done":true,"done_reason":"stop","message":{"content":"{}"},
                        "prompt_eval_count":10,"eval_count":3})
                    .to_string();
                    write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).unwrap();
                }
            });
            let provider =
                HttpProvider::from_env(Kind::Ollama, "fixture", port, Duration::from_secs(5))
                    .unwrap();
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            let result = runtime.block_on(provider.complete(&request()));
            server.join().unwrap();
            if redirect {
                assert_eq!(result.err(), Some(Error::Http(302)));
            } else {
                assert_eq!(
                    result.unwrap().usage,
                    Usage {
                        input: 10,
                        output: 3
                    }
                );
            }
        }
    }
}
