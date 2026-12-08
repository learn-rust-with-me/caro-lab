//! Cloud coach: API credentials are environment-only, never persisted.
use crate::engine::{Board, N};
pub(super) async fn coach(b: Board, s: u8, r: &'static str, nc: bool) -> String {
    let key = match std::env::var("OPENAI_API_KEY") {
        Ok(k) if !k.is_empty() => k,
        _ => return "Chưa cấu hình OPENAI_API_KEY. Bạn vẫn có thể dùng gợi ý offline.".into(),
    };
    let model = std::env::var("OPENAI_MODEL").unwrap_or_else(|_| "gpt-4.1-mini".into());
    let grid = b
        .chunks(N)
        .map(|r| {
            r.iter()
                .map(|v| match v {
                    1 => 'X',
                    2 => 'O',
                    _ => '.',
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n");
    let client = reqwest::Client::new();
    let res=client.post("https://api.openai.com/v1/chat/completions").bearer_auth(key).timeout(std::time::Duration::from_secs(30)).json(&serde_json::json!({"model":model,"max_completion_tokens":800,"messages":[{"role":"system","content":"Bạn là huấn luyện viên Gomoku 15x15. X và O là hai bên. Phân tích bằng tiếng Việt, ngắn gọn. Cột A-O, hàng 1-15. Áp dụng luật được cung cấp trong dữ liệu. Không khẳng định chắc chắn khi chưa kiểm chứng."},{"role":"user","content":format!("Luật: {r}; cấm trung tâm lượt đầu: {nc}; lượt: {}\n{grid}",crate::mark(s))}]})).send().await;
    match res {
        Ok(r) if r.status().is_success() => match r.json::<serde_json::Value>().await {
            Ok(v) => v["choices"][0]["message"]["content"]
                .as_str()
                .unwrap_or("Không có phản hồi.")
                .into(),
            Err(_) => "Không đọc được phản hồi.".into(),
        },
        Ok(r) => format!("API trả về HTTP {}", r.status()),
        Err(_) => "Không kết nối được API. Hãy dùng gợi ý offline.".into(),
    }
}
