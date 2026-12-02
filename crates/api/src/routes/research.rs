//! Kho điểm đến + agent Tra cứu (quyết định 01/12).
//!
//! Lên kèo một điểm đến chưa có dữ liệu → `ensure` mở một lượt tra ở nền (mỗi điểm đến một lượt), trả ngay cho người
//! dùng "đang tra"; giao diện hỏi `GET /destinations/research` tới khi xong rồi gửi lại form lên kèo.
//!
//! Kiểm tra trước khi lưu (giá AI tra chỉ vào dự toán khi qua được, BL quyết định 01/12):
//! - mỗi giá > 0 phải xuất hiện trên chính trang `source_url` (code tự tải trang, đọc số tiền bằng `domain::guard`);
//! - giá nằm trong khoảng hợp lý; sai một điều thì bỏ dòng đó.
//!
//! Quy đổi do code: vé xe một chiều × 2 = khứ hồi; giá phòng ÷ số người một phòng = giá mỗi người mỗi đêm.
//! Dữ liệu người nhập (`origin_kind = 'seed'`) không bao giờ bị ghi đè. Tra lại sau 30 ngày.

use std::{collections::HashMap, sync::Arc, time::Instant};

use ai::research::{fetch_page_text, DestinationFacts, Researcher};
use axum::{
    extract::{Query, State},
    Json,
};
use domain::guard;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{error::ApiResult, state::AppState};

/// Tra lại dữ liệu agent sau 30 ngày (quyết định 01/12).
pub const STALE_DAYS: i64 = 30;
/// Lượt "running" quá lâu (API khởi động lại giữa chừng) thì cho mở lượt mới.
const STUCK_MINUTES: i64 = 6;
/// Lượt thất bại: chờ 10 phút mới cho tra lại, tránh tốn tiền khi web lỗi liên tục.
const RETRY_FAILED_MINUTES: i64 = 10;

/// Khoảng giá hợp lý (đồng), ngoài khoảng thì bỏ (quyết định 01/12).
const TICKET: (i64, i64) = (0, 2_000_000);
const ROOM_PER_NIGHT: (i64, i64) = (300_000, 15_000_000);
const FOOD_PER_DAY: (i64, i64) = (100_000, 1_000_000);
const BUS_ONE_WAY: (i64, i64) = (50_000, 2_000_000);

pub fn key(destination: &str) -> String {
    destination.trim().to_lowercase()
}

/// Mở lượt tra ở nền nếu chưa có lượt nào đang chạy (hoặc lượt cũ kẹt / thất bại đủ lâu / dữ liệu quá 30 ngày).
/// Trả trạng thái hiện tại: "running" | "done" | "failed".
pub async fn ensure(
    state: &AppState,
    researcher: &Arc<Researcher>,
    destination: &str,
    origin: &str,
) -> ApiResult<String> {
    let row: Option<(String,)> = store::sqlx::query_as(
        "INSERT INTO destination_research (destination_key, destination, origin, status)
         VALUES ($1, $2, $3, 'running')
         ON CONFLICT (destination_key) DO UPDATE
            SET status = 'running', started_at = now(), finished_at = NULL, error = NULL,
                origin = EXCLUDED.origin, destination = EXCLUDED.destination
          WHERE (destination_research.status = 'running' AND destination_research.started_at < now() - make_interval(mins => $4))
             OR (destination_research.status = 'failed' AND destination_research.finished_at < now() - make_interval(mins => $5))
             OR (destination_research.status = 'done' AND destination_research.finished_at < now() - make_interval(days => $6))
         RETURNING status",
    )
    .bind(key(destination))
    .bind(destination.trim())
    .bind(origin)
    .bind(STUCK_MINUTES as i32)
    .bind(RETRY_FAILED_MINUTES as i32)
    .bind(STALE_DAYS as i32)
    .fetch_optional(&state.pool)
    .await?;
    if row.is_some() {
        let (state, researcher) = (state.clone(), researcher.clone());
        let (destination, origin) = (destination.trim().to_string(), origin.to_string());
        tokio::spawn(async move { run(state, researcher, destination, origin).await });
        return Ok("running".into());
    }
    let (status,): (String,) =
        store::sqlx::query_as("SELECT status FROM destination_research WHERE destination_key = $1")
            .bind(key(destination))
            .fetch_one(&state.pool)
            .await?;
    Ok(status)
}

async fn run(state: AppState, researcher: Arc<Researcher>, destination: String, origin: String) {
    let started = Instant::now();
    let out = researcher.research(&destination, &origin).await;
    let (usage, err) = match &out {
        Ok((_, u)) => (*u, None),
        Err(e) => (ai::Usage::default(), Some(e.to_string())),
    };
    let call = store::LlmCall {
        session_id: None,
        route: ai::research::ROUTE,
        model: ai::research::MODEL,
        latency_ms: started.elapsed().as_millis(),
        fallback_used: out.is_err(),
        error: err.as_deref(),
        input_tokens: usage.input_tokens,
        output_tokens: usage.output_tokens,
    };
    store::log_llm_call(&state.pool, call).await;

    let result = match out {
        Ok((facts, _)) => {
            let checked = verify(facts).await;
            store_facts(&state, &destination, &origin, &checked).await.map(|_| checked.summary)
        }
        Err(e) => Err(crate::error::ApiError::Unprocessable(e.to_string())),
    };
    let (status, error, summary) = match result {
        Ok(s) if s["sights"].as_i64().unwrap_or(0) > 0 => ("done", None, s),
        Ok(s) => ("failed", Some("không tìm được điểm tham quan có giá kiểm chứng được".to_string()), s),
        Err(e) => ("failed", Some(format!("{e:?}").chars().take(300).collect()), json!({})),
    };
    if let Err(e) = store::sqlx::query(
        "UPDATE destination_research SET status = $2, finished_at = now(), error = $3, summary = $4
          WHERE destination_key = $1",
    )
    .bind(key(&destination))
    .bind(status)
    .bind(error)
    .bind(summary)
    .execute(&state.pool)
    .await
    {
        tracing::error!(error = %e, "không ghi được trạng thái tra cứu");
    }
}

struct CheckedSight {
    name: String,
    price: i64,
    duration_min: i32,
    area: String,
    url: String,
}

struct Checked {
    sights: Vec<CheckedSight>,
    /// Giá mỗi người mỗi đêm, nguồn.
    stay: Option<(i64, String)>,
    food: Option<(i64, String)>,
    /// Vé xe khứ hồi mỗi người, nguồn.
    bus: Option<(i64, String)>,
    summary: Value,
}

type PageCache = HashMap<String, Result<Vec<i64>, String>>;

/// Giá hợp lệ khi nằm trong khoảng và có trên trang nguồn (giá 0 = miễn phí, không cần đối chiếu). Tải mỗi trang
/// một lần. Lỗi trả lý do để ghi vào `summary.rejected`.
async fn check(cache: &mut PageCache, url: &str, value: i64, (lo, hi): (i64, i64)) -> Result<(), String> {
    if !(lo..=hi).contains(&value) {
        return Err(format!("{value} ngoài khoảng {lo}–{hi}"));
    }
    if value == 0 {
        return Ok(());
    }
    if !cache.contains_key(url) {
        let amounts = fetch_page_text(url).await.map(|t| guard::amounts_in(&t));
        cache.insert(url.to_string(), amounts);
    }
    match &cache[url] {
        Err(e) => Err(format!("không tải được trang: {e}")),
        Ok(a) if a.contains(&value) => Ok(()),
        Ok(_) => Err(format!("không thấy {value} trên trang")),
    }
}

async fn verify(facts: DestinationFacts) -> Checked {
    let mut cache = PageCache::new();
    let mut rejected: Vec<Value> = vec![];
    let mut reject = |what: &str, url: &str, why: String| {
        rejected.push(json!({ "item": what, "url": url, "reason": why }));
    };
    let mut sights = vec![];
    for s in facts.sights.into_iter().take(10) {
        match check(&mut cache, &s.source_url, s.price_vnd, TICKET).await {
            Ok(()) if !s.name.trim().is_empty() => sights.push(CheckedSight {
                name: s.name.trim().chars().take(120).collect(),
                price: s.price_vnd,
                duration_min: s.duration_min.clamp(15, 480) as i32,
                area: s.area.trim().chars().take(60).collect(),
                url: s.source_url,
            }),
            Ok(()) => reject("điểm không tên", &s.source_url, "thiếu tên".into()),
            Err(why) => reject(&s.name, &s.source_url, why),
        }
    }
    // Mỗi mục giá: nguồn đầu tiên đối chiếu được thì dùng; không nguồn nào qua thì ghi lý do từng nguồn.
    let mut stay = None;
    for st in facts.stay.into_iter().take(3) {
        if !(1..=6).contains(&st.guests_per_room) {
            reject("chỗ ở", &st.source_url, format!("{} người/phòng", st.guests_per_room));
            continue;
        }
        match check(&mut cache, &st.source_url, st.room_price_per_night_vnd, ROOM_PER_NIGHT).await {
            // Mỗi người mỗi đêm, làm tròn lên 1.000đ.
            Ok(()) => {
                stay = Some(((st.room_price_per_night_vnd / st.guests_per_room + 999) / 1000 * 1000, st.source_url));
                break;
            }
            Err(why) => reject("chỗ ở", &st.source_url, why),
        }
    }
    let mut food = None;
    for f in facts.food_per_person_per_day.into_iter().take(3) {
        match check(&mut cache, &f.source_url, f.value_vnd, FOOD_PER_DAY).await {
            Ok(()) => {
                food = Some((f.value_vnd, f.source_url));
                break;
            }
            Err(why) => reject("ăn uống", &f.source_url, why),
        }
    }
    let mut bus = None;
    for b in facts.bus_one_way.into_iter().take(3) {
        match check(&mut cache, &b.source_url, b.value_vnd, BUS_ONE_WAY).await {
            Ok(()) => {
                bus = Some((b.value_vnd * 2, b.source_url));
                break;
            }
            Err(why) => reject("xe khách", &b.source_url, why),
        }
    }
    let summary = json!({
        "sights": sights.len(), "stay": stay.is_some(), "food": food.is_some(), "bus": bus.is_some(),
        "rejected": rejected,
    });
    Checked { sights, stay, food, bus, summary }
}

async fn store_facts(state: &AppState, destination: &str, origin: &str, c: &Checked) -> ApiResult<()> {
    if c.sights.is_empty() {
        return Ok(());
    }
    let mut tx = state.pool.begin().await?;
    // Dữ liệu agent cũ của điểm đến này: ngừng dùng (giữ vì kế hoạch cũ còn tham chiếu).
    store::sqlx::query(
        "UPDATE service_catalog SET retired = true
          WHERE lower(destination) = $1 AND origin_kind = 'research' AND NOT retired
            AND (kind <> 'bus' OR lower(coalesce(from_place, '')) = lower($2))",
    )
    .bind(key(destination))
    .bind(origin)
    .execute(&mut *tx)
    .await?;
    for s in &c.sights {
        store::sqlx::query(
            "INSERT INTO service_catalog (id, kind, destination, name, price, duration_min, area, source, source_url,
                                          origin_kind, researched_at)
             VALUES ($1, 'ticket', $2, $3, $4, $5, $6, 'agent tra cứu, đã đối chiếu trang nguồn', $7, 'research', now())",
        )
        .bind(Uuid::new_v4())
        .bind(destination)
        .bind(&s.name)
        .bind(s.price)
        .bind(s.duration_min)
        .bind(&s.area)
        .bind(&s.url)
        .execute(&mut *tx)
        .await?;
    }
    if let Some((price, url)) = &c.bus {
        store::sqlx::query(
            "INSERT INTO service_catalog (id, kind, destination, name, price, source, source_url, origin_kind,
                                          researched_at, from_place)
             VALUES ($1, 'bus', $2, $3, $4, 'agent tra cứu: vé một chiều × 2', $5, 'research', now(), $6)",
        )
        .bind(Uuid::new_v4())
        .bind(destination)
        .bind(format!("Xe khách giường nằm {origin} – {destination} (khứ hồi)"))
        .bind(price)
        .bind(url)
        .bind(origin)
        .execute(&mut *tx)
        .await?;
    }
    for (category, v) in [("stay", &c.stay), ("food", &c.food)] {
        if let Some((per, url)) = v {
            // Không ghi đè giá người nhập (origin_kind = 'seed').
            store::sqlx::query(
                "INSERT INTO price_estimates (destination, category, per_person_per_day, origin_kind, source_url,
                                              researched_at)
                 VALUES ($1, $2, $3, 'research', $4, now())
                 ON CONFLICT (destination, category) DO UPDATE
                    SET per_person_per_day = EXCLUDED.per_person_per_day, source_url = EXCLUDED.source_url,
                        researched_at = now()
                  WHERE price_estimates.origin_kind = 'research'",
            )
            .bind(destination)
            .bind(category)
            .bind(per)
            .bind(url)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

#[derive(Deserialize)]
pub struct StatusQuery {
    destination: String,
}

/// `GET /destinations/research?destination=…`: trạng thái tra cứu để giao diện biết khi nào gửi lại form.
pub async fn status(State(state): State<AppState>, Query(q): Query<StatusQuery>) -> ApiResult<Json<Value>> {
    let row: Option<(String, Option<String>, Option<Value>)> =
        store::sqlx::query_as("SELECT status, error, summary FROM destination_research WHERE destination_key = $1")
            .bind(key(&q.destination))
            .fetch_optional(&state.pool)
            .await?;
    Ok(Json(match row {
        Some((status, error, summary)) => json!({ "status": status, "error": error, "summary": summary }),
        None => json!({ "status": "none" }),
    }))
}
