//! Cloudflare Turnstile cho hai trang không đăng nhập `/pay`, `/shop` (TS §13).
//!
//! Chỉ bật khi có `TURNSTILE_SECRET` (chưa đặt thì bỏ qua, như trước). Bật rồi thì yêu cầu ghi tiền phải kèm
//! `turnstile_token`; kiểm qua siteverify trước khi ghi. Cloudflare lỗi hoặc quá 5 giây → từ chối (đóng an toàn).

use std::time::Duration;

use serde::Deserialize;

use crate::error::{ApiError, ApiResult};

const VERIFY_URL: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";

pub struct Turnstile {
    secret: Option<String>,
    http: reqwest::Client,
}

#[derive(Deserialize)]
struct Verdict {
    success: bool,
}

impl Turnstile {
    pub fn from_env() -> Self {
        let secret = std::env::var("TURNSTILE_SECRET").ok().filter(|s| !s.is_empty());
        let http = reqwest::Client::builder().timeout(Duration::from_secs(5)).build().expect("http client");
        Turnstile { secret, http }
    }

    pub async fn check(&self, token: Option<&str>) -> ApiResult<()> {
        let Some(secret) = &self.secret else { return Ok(()) };
        let token = token
            .filter(|t| !t.is_empty() && t.len() <= 2048)
            .ok_or(ApiError::BadRequest("thiếu xác minh chống robot, tải lại trang rồi thử lại".into()))?;
        let res = self.http.post(VERIFY_URL).form(&[("secret", secret.as_str()), ("response", token)]).send().await;
        let ok = match res {
            Ok(r) => r.json::<Verdict>().await.map(|v| v.success).unwrap_or(false),
            Err(e) => {
                tracing::warn!(error = %e, "turnstile siteverify failed");
                false
            }
        };
        if ok {
            Ok(())
        } else {
            Err(ApiError::BadRequest("xác minh chống robot không đạt, tải lại trang rồi thử lại".into()))
        }
    }
}
