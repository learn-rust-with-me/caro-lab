//! Optional cloud coach: untrusted response text and environment-only credentials.
use crate::engine::{Board, N};
use reqwest::{
    header::{HeaderValue, AUTHORIZATION},
    StatusCode,
};
use serde_json::{json, Value};
use std::time::Duration;

const ENDPOINT: &str = "https://api.openai.com/v1/chat/completions";
const DEFAULT_MODEL: &str = "gpt-4.1-mini";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const TOTAL_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_KEY_BYTES: usize = 4096;
const MAX_MODEL_BYTES: usize = 256;
const MAX_RESPONSE_BYTES: usize = 64 * 1024;
const MAX_ADVICE_BYTES: usize = 12 * 1024;

#[derive(Debug, PartialEq, Eq)]
enum CoachError {
    MissingKey,
    InvalidKey,
    InvalidModel,
    InvalidBoard,
    Client,
    Network,
    Http(u16),
    ResponseTooLarge,
    InvalidResponse,
}

impl CoachError {
    // Never propagate a reqwest/serde error, a remote error body or a secret.
    fn message(&self) -> String {
        match self {
            Self::MissingKey => {
                "Chưa cấu hình OPENAI_API_KEY. Bạn vẫn có thể dùng gợi ý offline.".into()
            }
            Self::InvalidKey => "OPENAI_API_KEY không hợp lệ.".into(),
            Self::InvalidModel => "OPENAI_MODEL không hợp lệ.".into(),
            Self::InvalidBoard => "Dữ liệu bàn cờ không hợp lệ.".into(),
            Self::Client | Self::Network => {
                "Không kết nối được API. Hãy dùng gợi ý offline.".into()
            }
            Self::Http(status) => format!("API trả về HTTP {status}"),
            Self::ResponseTooLarge => "Phản hồi API vượt giới hạn kích thước.".into(),
            Self::InvalidResponse => "Không đọc được phản hồi hợp lệ.".into(),
        }
    }
}

fn authorization(key: &str) -> Result<HeaderValue, CoachError> {
    if key.is_empty() {
        return Err(CoachError::MissingKey);
    }
    if key.len() > MAX_KEY_BYTES || !key.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(CoachError::InvalidKey);
    }
    let mut value =
        HeaderValue::from_str(&format!("Bearer {key}")).map_err(|_| CoachError::InvalidKey)?;
    value.set_sensitive(true);
    Ok(value)
}

fn validate_model(model: &str) -> Result<(), CoachError> {
    if model.is_empty()
        || model.len() > MAX_MODEL_BYTES
        || !model
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':'))
    {
        return Err(CoachError::InvalidModel);
    }
    Ok(())
}

fn request_body(
    model: &str,
    board: &Board,
    side: u8,
    rule: &'static str,
    no_center: bool,
) -> Result<Value, CoachError> {
    validate_model(model)?;
    if !matches!(side, 1 | 2) || board.iter().any(|&cell| cell > 2) {
        return Err(CoachError::InvalidBoard);
    }
    let grid = board
        .chunks(N)
        .map(|row| {
            row.iter()
                .map(|v| match v {
                    1 => 'X',
                    2 => 'O',
                    _ => '.',
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n");
    Ok(json!({
        "model": model,
        "max_completion_tokens": 800,
        "messages": [
            {
                "role": "system",
                "content": "Bạn là huấn luyện viên Gomoku 15x15. X và O là hai bên. Phân tích bằng tiếng Việt, ngắn gọn. Cột A-O, hàng 1-15. Áp dụng luật được cung cấp trong dữ liệu. Không khẳng định chắc chắn khi chưa kiểm chứng."
            },
            {
                "role": "user",
                "content": format!(
                    "Luật: {rule}; cấm trung tâm lượt đầu: {no_center}; lượt: {}\n{grid}",
                    crate::mark(side)
                )
            }
        ]
    }))
}

fn check_status(status: StatusCode) -> Result<(), CoachError> {
    if status.is_success() {
        Ok(())
    } else {
        Err(CoachError::Http(status.as_u16()))
    }
}

fn check_length(length: Option<u64>) -> Result<(), CoachError> {
    if length.is_some_and(|n| n > MAX_RESPONSE_BYTES as u64) {
        Err(CoachError::ResponseTooLarge)
    } else {
        Ok(())
    }
}

fn append_bounded(buffer: &mut Vec<u8>, chunk: &[u8]) -> Result<(), CoachError> {
    if chunk.len() > MAX_RESPONSE_BYTES.saturating_sub(buffer.len()) {
        return Err(CoachError::ResponseTooLarge);
    }
    buffer.extend_from_slice(chunk);
    Ok(())
}

fn parse_advice(body: &[u8]) -> Result<String, CoachError> {
    check_length(Some(body.len() as u64))?;
    let value: Value = serde_json::from_slice(body).map_err(|_| CoachError::InvalidResponse)?;
    let content = value["choices"][0]["message"]["content"]
        .as_str()
        .ok_or(CoachError::InvalidResponse)?;
    if content.len() > MAX_ADVICE_BYTES {
        return Err(CoachError::ResponseTooLarge);
    }
    if content.trim().is_empty()
        || content
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
    {
        return Err(CoachError::InvalidResponse);
    }
    // Only plain advice is returned to Iced text; no tools or commands execute.
    Ok(content.to_owned())
}

async fn read_advice(mut response: reqwest::Response) -> Result<String, CoachError> {
    // Do not consume remote error bodies, including redirect responses.
    check_status(response.status())?;
    check_length(response.content_length())?;
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| CoachError::Network)? {
        append_bounded(&mut body, &chunk)?;
    }
    parse_advice(&body)
}

async fn request_coach(
    b: Board,
    s: u8,
    r: &'static str,
    nc: bool,
) -> Result<String, CoachError> {
    let key = match std::env::var("OPENAI_API_KEY") {
        Ok(key) => key,
        Err(std::env::VarError::NotPresent) => return Err(CoachError::MissingKey),
        Err(_) => return Err(CoachError::InvalidKey),
    };
    let auth = authorization(&key)?;
    drop(key);
    let model = match std::env::var("OPENAI_MODEL") {
        Ok(model) => model,
        Err(std::env::VarError::NotPresent) => DEFAULT_MODEL.into(),
        Err(_) => return Err(CoachError::InvalidModel),
    };
    let payload = request_body(&model, &b, s, r, nc)?;
    // Retain normal certificate verification and configured proxy behavior.
    // Never follow redirects or change the fixed endpoint.
    let client = reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(TOTAL_TIMEOUT)
        .build()
        .map_err(|_| CoachError::Client)?;
    let response = client
        .post(ENDPOINT)
        .header(AUTHORIZATION, auth)
        .json(&payload)
        .send()
        .await
        .map_err(|_| CoachError::Network)?;
    read_advice(response).await
}

pub(super) async fn coach(b: Board, s: u8, r: &'static str, nc: bool) -> String {
    match request_coach(b, s, r, nc).await {
        Ok(advice) => advice,
        Err(error) => error.message(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn advice_json(content: &str) -> Vec<u8> {
        serde_json::to_vec(&json!({
            "choices": [{"message": {"content": content}}]
        }))
        .unwrap()
    }

    #[test]
    fn credential_validation_and_sensitive_header() {
        assert!(authorization("sample-credential").unwrap().is_sensitive());
        assert!(matches!(authorization(""), Err(CoachError::MissingKey)));
        for invalid in ["a b", "a\r\nb", "a\t", "é", "\0"] {
            assert!(matches!(
                authorization(invalid),
                Err(CoachError::InvalidKey)
            ));
        }
        assert!(authorization(&"a".repeat(MAX_KEY_BYTES)).is_ok());
        assert!(matches!(
            authorization(&"a".repeat(MAX_KEY_BYTES + 1)),
            Err(CoachError::InvalidKey)
        ));
    }

    #[test]
    fn model_validation_accepts_normal_and_fine_tuned_ids() {
        for model in [DEFAULT_MODEL, "ft:gpt-4.1-mini:org::example", "model_1"] {
            assert!(validate_model(model).is_ok());
        }
        for invalid in ["", "a b", "https://host", "a\n", "é"] {
            assert_eq!(validate_model(invalid), Err(CoachError::InvalidModel));
        }
        assert!(validate_model(&"m".repeat(MAX_MODEL_BYTES)).is_ok());
        assert_eq!(
            validate_model(&"m".repeat(MAX_MODEL_BYTES + 1)),
            Err(CoachError::InvalidModel)
        );
    }

    #[test]
    fn payload_is_only_model_instructions_and_current_board() {
        let mut b = [0; N * N];
        b[0] = 1;
        b[N * N - 1] = 2;
        let v = request_body(DEFAULT_MODEL, &b, 1, "Free", false).unwrap();
        let fields = v.as_object().unwrap();
        assert_eq!(fields.len(), 3);
        assert_eq!(v["model"], DEFAULT_MODEL);
        assert_eq!(v["max_completion_tokens"], 800);
        let messages = v["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0]["role"], "system");
        assert_eq!(messages[1]["role"], "user");
        let content = messages[1]["content"].as_str().unwrap();
        let rows: Vec<_> = content.lines().skip(1).collect();
        assert_eq!(rows.len(), N);
        assert!(rows.iter().all(|row| row.len() == N));
        assert!(rows[0].starts_with('X'));
        assert!(rows[N - 1].ends_with('O'));
    }

    #[test]
    fn invalid_board_and_side_are_rejected() {
        let mut b = [0; N * N];
        assert_eq!(
            request_body(DEFAULT_MODEL, &b, 0, "Free", false),
            Err(CoachError::InvalidBoard)
        );
        b[0] = 3;
        assert_eq!(
            request_body(DEFAULT_MODEL, &b, 1, "Free", false),
            Err(CoachError::InvalidBoard)
        );
    }

    #[test]
    fn declared_length_is_checked_and_unknown_length_is_allowed() {
        assert!(check_length(None).is_ok());
        assert!(check_length(Some(MAX_RESPONSE_BYTES as u64)).is_ok());
        assert_eq!(
            check_length(Some(MAX_RESPONSE_BYTES as u64 + 1)),
            Err(CoachError::ResponseTooLarge)
        );
        assert_eq!(
            check_length(Some(u64::MAX)),
            Err(CoachError::ResponseTooLarge)
        );
    }

    #[test]
    fn cumulative_chunks_stop_before_exceeding_limit() {
        let mut body = Vec::new();
        append_bounded(&mut body, &vec![b'a'; MAX_RESPONSE_BYTES - 1]).unwrap();
        append_bounded(&mut body, b"b").unwrap();
        assert_eq!(body.len(), MAX_RESPONSE_BYTES);
        assert_eq!(
            append_bounded(&mut body, b"c"),
            Err(CoachError::ResponseTooLarge)
        );
        assert_eq!(body.len(), MAX_RESPONSE_BYTES);
        assert_eq!(body.last(), Some(&b'b'));
    }

    #[test]
    fn single_oversized_chunk_does_not_mutate_buffer() {
        let mut body = Vec::new();
        assert_eq!(
            append_bounded(&mut body, &vec![0; MAX_RESPONSE_BYTES + 1]),
            Err(CoachError::ResponseTooLarge)
        );
        assert!(body.is_empty());
    }

    #[test]
    fn valid_unicode_advice_is_preserved_with_newline_and_tab() {
        let content = "Chặn nước H8.\n\tXem đường chéo.";
        assert_eq!(parse_advice(&advice_json(content)).unwrap(), content);
        let exact = "a".repeat(MAX_ADVICE_BYTES);
        assert_eq!(parse_advice(&advice_json(&exact)).unwrap(), exact);
    }

    #[test]
    fn rejects_invalid_json_shape_blank_and_control_characters() {
        for body in [
            b"not json".as_slice(),
            b"{}".as_slice(),
            b"{\"choices\":[]}".as_slice(),
            b"{\"choices\":[{\"message\":{\"content\":42}}]}".as_slice(),
        ] {
            assert_eq!(parse_advice(body), Err(CoachError::InvalidResponse));
        }
        for content in ["", " \n\t", "bad\0text", "bad\x1btext", "bad\rtext"] {
            assert_eq!(
                parse_advice(&advice_json(content)),
                Err(CoachError::InvalidResponse)
            );
        }
    }

    #[test]
    fn oversized_advice_and_body_are_rejected() {
        assert_eq!(
            parse_advice(&advice_json(&"é".repeat(MAX_ADVICE_BYTES / 2 + 1))),
            Err(CoachError::ResponseTooLarge)
        );
        assert_eq!(
            parse_advice(&vec![b' '; MAX_RESPONSE_BYTES + 1]),
            Err(CoachError::ResponseTooLarge)
        );
    }

    #[test]
    fn http_errors_only_report_numeric_status() {
        assert!(check_status(StatusCode::OK).is_ok());
        for code in [302, 401, 429, 500] {
            let error = check_status(StatusCode::from_u16(code).unwrap()).unwrap_err();
            assert_eq!(error, CoachError::Http(code));
            assert_eq!(error.message(), format!("API trả về HTTP {code}"));
        }
        assert_eq!(
            CoachError::Network.message(),
            CoachError::Client.message()
        );
        assert_eq!(
            CoachError::InvalidKey.message(),
            "OPENAI_API_KEY không hợp lệ."
        );
    }
}
