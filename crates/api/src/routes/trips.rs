//! Quỹ du lịch (BL §7): lên kèo → kế hoạch + dự toán → cả nhóm vote → chủ quỹ xác nhận lập quỹ → góp hằng tháng.
//!
//! Mọi con số do code tính từ seed (`migrations/0004_seed_dalat.sql`) và `domain::plan`. Planner chỉ chọn hạng mục.

use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::{DateTime, Duration, Months, Utc};
use domain::{plan, Amount};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use store::{fmt_vnd, sqlx::PgConnection, NewMessage};
use uuid::Uuid;

use crate::{
    ctx::{Ctx, Session},
    error::{ApiError, ApiResult},
    routes::{
        access::{insert_fund, NewFund},
        group,
        proposals::session_people,
        research,
    },
    state::AppState,
};

/// Mặc định BL ⚙: dự phòng 10% (§7.4), chốt tiền 14 ngày trước ngày đi (§7.1), vote 24h (§6.5).
pub(crate) const BUFFER_PCT: u32 = 10;
const LOCK_DAYS: i64 = 14;
pub(crate) const VOTE_HOURS: i64 = 24;
/// Trần mỗi quỹ (TS §12, mặc định 25 triệu): chỉ cảnh báo.
pub(crate) const FUND_CAP: i64 = 25_000_000;
/// Câu không nói nơi xuất phát thì tính xe từ TP.HCM, ghi rõ trên thẻ kế hoạch (quyết định 01/12).
pub(crate) const DEFAULT_ORIGIN: &str = "TP.HCM";

#[derive(Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct KickoffForm {
    pub destination: String,
    #[serde(default)]
    pub origin: Option<String>,
    pub days: u32,
    /// Budget mỗi người, hoặc `budget_total` cho cả nhóm (code chia theo số người đi). Đúng một trong hai.
    #[serde(default)]
    pub budget_per_person: Option<Amount>,
    #[serde(default)]
    pub budget_total: Option<Amount>,
    /// Đi sau mấy tháng (1..12); bỏ qua khi có `depart_in_days`.
    #[serde(default)]
    pub depart_in_months: u32,
    /// Đi gần (quyết định 03/12): sau mấy ngày (1..60), vd "cuối tuần này". Không kịp kỳ góp tháng nào thì góp 1 lần.
    #[serde(default)]
    pub depart_in_days: Option<u32>,
    #[serde(default)]
    pub split_mode: Option<String>,
    /// Người đi chuyến này; rỗng = cả nhóm. Người lên kèo luôn đi.
    #[serde(default)]
    pub member_ids: Vec<Uuid>,
    /// UC10: kế hoạch nháp (quỹ chưa lập) mà kế hoạch này thay thế. Kế hoạch mới vẫn thuộc chủ quỹ cũ.
    #[serde(default)]
    pub replaces_fund_id: Option<Uuid>,
    /// Đi xe (`bus`) hay bay (`flight`); `None` = agent gợi ý theo quãng đường (quyết định 02/12, `pick_transport`).
    #[serde(default)]
    pub transport: Option<String>,
    /// Đổi budget (quyết định 02/12): lập 3 gói Tiết kiệm / Cân bằng / Xịn cho nhóm bầu chọn, thay một kế hoạch.
    #[serde(default)]
    pub packages: bool,
    /// Thẻ đề xuất (quyết định 02/12): người lên kèo đã tick địa điểm, hạng chỗ ở, ăn uống → lập kế hoạch đúng như vậy.
    #[serde(default)]
    pub selection: Option<Selection>,
    /// "Chuyến sau đi đâu?": quỹ đã tất toán của cùng nhóm, chuyển phần tiền giữ lại sang quỹ mới.
    #[serde(default)]
    pub carry_from: Option<Uuid>,
}

/// Lựa chọn trên thẻ đề xuất. Hạng 1–3 theo `price_tiers`; 0 = giá ước tính chung của điểm đến (chưa có hạng).
#[derive(Deserialize, Serialize, Clone)]
pub struct Selection {
    pub sight_ids: Vec<Uuid>,
    pub stay_tier: u8,
    pub food_tier: u8,
    /// Chuyến đi (ngày đầu) và chuyến về (ngày cuối) đã chọn trong lịch chuyến; thiếu thì tính giá khứ hồi chung.
    #[serde(default)]
    pub out_trip_id: Option<Uuid>,
    #[serde(default)]
    pub back_trip_id: Option<Uuid>,
}

/// `POST /trips`: form lên kèo thủ công (cũng là đường dự phòng khi Router lỗi).
pub async fn create(State(state): State<AppState>, ctx: Ctx, Json(f): Json<KickoffForm>) -> ApiResult<Json<Value>> {
    // Chỉ chủ quỹ lên kế hoạch / thay kế hoạch (quyết định 02/12); thành viên gửi đề xuất qua agent.
    group::require_owner(&mut *state.pool.acquire().await?, &ctx).await?;
    Ok(Json(kickoff(&state, &ctx, f).await?))
}

/// Một dòng danh mục seed (`service_catalog`).
pub(crate) struct CatalogRow {
    pub(crate) id: Uuid,
    pub(crate) kind: String,
    pub(crate) name: String,
    pub(crate) price: i64,
    pub(crate) destination: String,
    /// Điểm tham quan (migration 0015): thời gian gợi ý, phút; `None` = dịch vụ (xe, chỗ ở).
    pub(crate) duration_min: Option<i32>,
    pub(crate) area: Option<String>,
    /// Xe, máy bay (migration 0018): thời gian đi một chiều, phút.
    pub(crate) travel_min: Option<i32>,
    /// Lịch chuyến (migration 0021): `out` / `back`; `None` = dòng khứ hồi chung hoặc không phải đi lại.
    pub(crate) direction: Option<String>,
    /// Giờ khởi hành, phút từ 0:00.
    pub(crate) depart_min: Option<i32>,
    /// Điểm tham quan (migration 0025): ảnh Wikimedia Commons (tác giả, giấy phép) và đoạn giới thiệu có nguồn.
    pub(crate) media: Option<Value>,
}

/// Đi xe tối đa bao lâu một chiều thì agent còn gợi ý xe (quyết định 02/12); xa hơn thì gợi ý máy bay.
const BUS_MAX_MIN: i32 = 600;

/// Chọn đúng một dòng đi lại: theo `wanted` nếu điểm đến có loại đó, không thì gợi ý: xe khi có xe đi ≤ 10 giờ
/// (hoặc xe chưa ghi thời gian), còn lại máy bay; không có máy bay thì xe. Không có xe lẫn máy bay → `None`.
fn pick_transport<'a>(p: &'a Pricing, wanted: Option<&str>) -> Option<&'a CatalogRow> {
    let first = |kind: &str| p.catalog.iter().find(|c| c.kind == kind && c.direction.is_none());
    if let Some(c) = wanted.and_then(first) {
        return Some(c);
    }
    match first("bus") {
        Some(b) if b.travel_min.is_none_or(|m| m <= BUS_MAX_MIN) => Some(b),
        bus => first("flight").or(bus),
    }
}

/// Giá seed của một điểm đến: danh mục đặt được và giá ước tính theo người theo ngày.
pub(crate) struct Pricing {
    destination: String,
    pub(crate) catalog: Vec<CatalogRow>,
    pub(crate) per_day: Vec<(String, i64)>,
    /// Có dòng agent tra quá 30 ngày: tra lại ở nền, lần này vẫn dùng dữ liệu cũ.
    stale: bool,
}

/// Một dòng dự toán.
#[derive(Clone)]
struct Line {
    category: String,
    name: String,
    catalog_id: Option<Uuid>,
    amount: i64,
}

/// Kho giá của điểm đến; `None` khi chưa có dữ liệu (agent Tra cứu sẽ tra). Xe chỉ lấy giá từ đúng nơi xuất phát
/// (hoặc dòng seed dùng chung).
pub(crate) async fn load_pricing(
    conn: &mut PgConnection,
    destination: &str,
    origin: &str,
) -> ApiResult<Option<Pricing>> {
    type Row = (
        Uuid,
        String,
        String,
        i64,
        String,
        Option<i32>,
        Option<String>,
        Option<i32>,
        Option<String>,
        Option<i32>,
        Option<Value>,
    );
    let rows: Vec<Row> = store::sqlx::query_as(
        "SELECT id, kind, name, price, destination, duration_min, area, travel_min, direction, depart_min, media
           FROM service_catalog
          WHERE lower(destination) = lower($1) AND NOT retired
            AND (kind NOT IN ('bus', 'flight', 'train') OR from_place IS NULL OR lower(from_place) = lower($2))
          ORDER BY name",
    )
    .bind(destination)
    .bind(origin)
    .fetch_all(&mut *conn)
    .await?;
    let (stale,): (bool,) = store::sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM service_catalog WHERE lower(destination) = lower($1) AND NOT retired
                          AND origin_kind = 'research' AND researched_at < now() - make_interval(days => $2))",
    )
    .bind(destination)
    .bind(research::STALE_DAYS as i32)
    .fetch_one(&mut *conn)
    .await?;
    let catalog: Vec<CatalogRow> = rows
        .into_iter()
        .map(|(id, kind, name, price, destination, duration_min, area, travel_min, direction, depart_min, media)| {
            CatalogRow {
                id,
                kind,
                name,
                price,
                destination,
                duration_min,
                area,
                travel_min,
                direction,
                depart_min,
                media,
            }
        })
        .collect();
    let per_day: Vec<(String, i64)> = store::sqlx::query_as(
        "SELECT category, per_person_per_day FROM price_estimates WHERE lower(destination) = lower($1) ORDER BY category",
    )
    .bind(destination)
    .fetch_all(&mut *conn)
    .await?;
    let Some(canonical) = catalog.first().map(|c| c.destination.clone()) else {
        return Ok(None);
    };
    Ok(Some(Pricing { destination: canonical, catalog, per_day, stale }))
}

pub(crate) fn category_of(kind: &str) -> &'static str {
    match kind {
        "stay" => "stay",
        "ticket" => "activity",
        _ => "transport",
    }
}

pub(crate) fn category_label(category: &str, days: u32) -> String {
    match category {
        "food" => format!("Ăn uống {days} ngày"),
        "transport" => "Đi lại".into(),
        "stay" => "Chỗ ở".into(),
        _ => "Vui chơi".into(),
    }
}

/// Dòng dự toán: dịch vụ (chỗ ở) Planner chọn (id lạ bị bỏ; không chọn được gì thì lấy mọi dịch vụ), đúng một
/// dòng đi lại do code chọn (`pick_transport`, không theo Planner), vé các điểm tham quan đã xếp vào lịch trình
/// (`sights`; giá 0 thì không có dòng), rồi giá ước tính theo ngày cho hạng mục danh mục chưa có.
fn price_lines(
    p: &Pricing,
    picked_ids: &[String],
    sights: &[Uuid],
    transport: Option<&str>,
    people: u32,
    days: u32,
) -> Vec<Line> {
    let services = || {
        p.catalog.iter().filter(|c| c.duration_min.is_none() && !matches!(c.kind.as_str(), "bus" | "flight" | "train"))
    };
    let mut picked: Vec<&CatalogRow> = services().filter(|c| picked_ids.contains(&c.id.to_string())).collect();
    if picked.is_empty() {
        picked = services().collect();
    }
    picked.extend(pick_transport(p, transport));
    picked.extend(sights.iter().filter_map(|id| p.catalog.iter().find(|c| c.id == *id)));
    let mut lines: Vec<Line> = picked
        .iter()
        .map(|c| Line {
            category: category_of(&c.kind).into(),
            name: c.name.clone(),
            catalog_id: Some(c.id),
            amount: plan::line_cost(&c.kind, c.price, people, days),
        })
        .filter(|l| l.amount > 0)
        .collect();
    for (category, per_day) in &p.per_day {
        if !lines.iter().any(|l| &l.category == category) {
            lines.push(Line {
                category: category.clone(),
                name: category_label(category, days),
                catalog_id: None,
                // Chỗ ở agent tra là giá mỗi người mỗi đêm: tính theo số đêm như `line_cost` (ngày − 1, ít nhất 1).
                amount: if category == "stay" {
                    plan::per_day_cost(*per_day, people, days.saturating_sub(1).max(1))
                } else {
                    plan::per_day_cost(*per_day, people, days)
                },
            });
        }
    }
    lines
}

/// Xếp lịch các điểm theo thứ tự cho sẵn bằng bộ xếp của Planner (không gọi LLM). Trả lịch trình và id đã xếp được.
fn schedule(
    p: &Pricing,
    order: &[&CatalogRow],
    days: u32,
    trips: Option<(&CatalogRow, &CatalogRow)>,
) -> (Vec<Value>, Vec<Uuid>) {
    let entries: Vec<ai::planner::CatalogEntry> = order
        .iter()
        .map(|c| ai::planner::CatalogEntry {
            id: c.id.to_string(),
            kind: c.kind.clone(),
            name: c.name.clone(),
            duration_min: c.duration_min.map(|d| d.max(0) as u32),
            area: c.area.clone(),
        })
        .collect();
    let Some((out, back)) = trips else {
        let sketch = ai::planner::fallback(&p.destination, days, &entries);
        return schedule_days(p, &sketch.days, None);
    };
    let w = TripWindow::new(out, back);
    let caps: Vec<u32> = (1..=days.max(1)).map(|d| w.capacity(d, days.max(1))).collect();
    let mut sketch = ai::planner::fallback_with(&p.destination, days, &entries, &caps);
    w.add_travel_rows(&mut sketch.days, out, back, &p.destination);
    schedule_days(p, &sketch.days, Some(w.first_start))
}

/// Dòng dự toán cho một lựa chọn: đi lại (`pick_transport`), chỗ ở và ăn uống theo hạng (hạng 0 hoặc thiếu hạng →
/// giá ước tính chung, rồi tới dòng chỗ ở trong danh mục), vé các điểm `ids`.
#[allow(clippy::too_many_arguments)]
fn lines_for(
    p: &Pricing,
    tiers: &[(String, i16, i64)],
    stay_tier: u8,
    food_tier: u8,
    transport: Option<&str>,
    trips: Option<(&CatalogRow, &CatalogRow)>,
    ids: &[Uuid],
    people: u32,
    days: u32,
) -> Vec<Line> {
    let tier = |cat: &str, t: u8| tiers.iter().find(|x| x.0 == cat && x.1 == i16::from(t)).map(|x| x.2);
    let estimate = |cat: &str| p.per_day.iter().find(|x| x.0 == cat).map(|x| x.1);
    let nights = days.saturating_sub(1).max(1);
    let label = |t: u8, i: usize| TIERS.get(usize::from(t).wrapping_sub(1)).map(|x| if i == 1 { x.1 } else { x.2 });
    let mut lines = transport_lines(p, transport, trips, people, days);
    match (tier("stay", stay_tier), estimate("stay"), p.catalog.iter().find(|c| c.kind == "stay")) {
        (Some(pp), ..) | (None, Some(pp), _) => lines.push(Line {
            category: "stay".into(),
            name: match label(stay_tier, 1) {
                Some(l) if tier("stay", stay_tier).is_some() => format!("Chỗ ở {nights} đêm: {l}"),
                _ => format!("Chỗ ở {nights} đêm"),
            },
            catalog_id: None,
            amount: plan::per_day_cost(pp, people, nights),
        }),
        (None, None, Some(c)) => lines.push(Line {
            category: "stay".into(),
            name: c.name.clone(),
            catalog_id: Some(c.id),
            amount: plan::line_cost(&c.kind, c.price, people, days),
        }),
        _ => {}
    }
    if let Some(pp) = tier("food", food_tier).or_else(|| estimate("food")) {
        lines.push(Line {
            category: "food".into(),
            name: match label(food_tier, 2) {
                Some(l) if tier("food", food_tier).is_some() => format!("Ăn uống {days} ngày: {l}"),
                _ => category_label("food", days),
            },
            catalog_id: None,
            amount: plan::per_day_cost(pp, people, days),
        });
    }
    lines.extend(ids.iter().filter_map(|id| p.catalog.iter().find(|c| c.id == *id)).filter_map(|c| {
        let amount = plan::line_cost(&c.kind, c.price, people, days);
        (amount > 0).then(|| Line { category: "activity".into(), name: c.name.clone(), catalog_id: Some(c.id), amount })
    }));
    lines
}

/// "Đi: Phương Trang · xe giường nằm 22:00 → 05:00 (+1 ngày)": giờ đến = giờ đi + thời gian đi.
fn trip_label(leg: &str, c: &CatalogRow) -> String {
    let dep = c.depart_min.unwrap_or(0);
    let arr = dep + c.travel_min.unwrap_or(0);
    let next = if arr >= 1440 { format!(" (+{} ngày)", arr / 1440) } else { String::new() };
    format!("{leg}: {} {} → {}{next}", c.name, plan::hhmm(dep as u32), plan::hhmm((arr % 1440) as u32))
}

/// Khung giờ tham quan theo vé đã chọn (quyết định 02/12): ngày đầu bắt đầu sau khi tới nơi 1 tiếng (sớm nhất 8:00),
/// ngày cuối dừng trước giờ về (xe 1 tiếng, máy bay 2 tiếng để ra bến / sân bay).
struct TripWindow {
    first_start: u32,
    last_end: u32,
}

/// Ra bến / sân bay trước giờ chạy bao lâu.
fn lead_min(kind: &str) -> u32 {
    if kind == "flight" {
        120
    } else {
        60
    }
}

/// (giờ đi, giờ đến) của chuyến, phút từ 0:00 ngày đi; giờ đến ≥ 1440 là hôm sau.
fn trip_times(c: &CatalogRow) -> (u32, u32) {
    let dep = c.depart_min.unwrap_or(0).max(0) as u32;
    (dep, dep + c.travel_min.unwrap_or(0).max(0) as u32)
}

impl TripWindow {
    fn new(out: &CatalogRow, back: &CatalogRow) -> Self {
        let arr = trip_times(out).1 % 1440;
        let first_start = (arr + 60).max(8 * 60).div_ceil(15) * 15;
        let last_end = trip_times(back).0.saturating_sub(lead_min(&back.kind));
        TripWindow { first_start, last_end }
    }

    /// Sức chứa tham quan của ngày `d` (phút), trừ nghỉ trưa 11:30–13:00 khi khung giờ trùm qua, tối đa 6 giờ.
    fn capacity(&self, d: u32, days: u32) -> u32 {
        let span = |a: u32, b: u32| {
            let lunch = if a < 690 && b > 780 { 90 } else { 0 };
            b.saturating_sub(a).saturating_sub(lunch).min(360)
        };
        match (d, days) {
            (_, 1) => span(self.first_start, self.last_end),
            (1, _) => span(self.first_start, 17 * 60 + 30),
            (d, n) if d == n => span(8 * 60, self.last_end),
            _ => 360,
        }
    }

    /// Ngày đầu và ngày cuối: thay hoạt động mẫu bằng giờ lên xe / máy bay theo vé, về chỗ ở, ra bến, ăn uống.
    fn add_travel_rows(
        &self,
        days: &mut [ai::planner::DayPlan],
        out: &CatalogRow,
        back: &CatalogRow,
        destination: &str,
    ) {
        use ai::planner::Activity;
        let a = |time: u32, end: Option<u32>, title: String| Activity {
            time: plan::hhmm(time % 1440),
            end: end.map(|e| plan::hhmm(e % 1440)).unwrap_or_default(),
            title,
        };
        let ride = |c: &CatalogRow| match c.kind.as_str() {
            "flight" => "máy bay",
            "train" => "tàu",
            _ => "xe",
        };
        let (od, oa) = trip_times(out);
        let mut first: Vec<Activity> = if oa >= 1440 {
            let t = format!("Tới {destination}: {} (lên {} lúc {} tối hôm trước)", out.name, ride(out), plan::hhmm(od));
            vec![a(oa, None, t)]
        } else {
            vec![a(od, Some(oa), format!("Lên {} đi {destination}: {}", ride(out), out.name))]
        };
        first.push(a(oa, Some(oa + 30), "Về chỗ ở, gửi đồ".into()));
        if self.first_start <= 11 * 60 + 30 {
            first.push(a(11 * 60 + 30, Some(12 * 60 + 30), "Ăn trưa".into()));
        }
        let (bd, ba) = trip_times(back);
        let mut last: Vec<Activity> = vec![a(7 * 60, Some(7 * 60 + 45), "Ăn sáng, trả phòng".into())];
        if self.last_end >= 13 * 60 {
            last.push(a(11 * 60 + 30, Some(12 * 60 + 30), "Ăn trưa".into()));
        }
        let place = match back.kind.as_str() {
            "flight" => "sân bay",
            "train" => "ga",
            _ => "bến xe",
        };
        last.push(a(bd.saturating_sub(lead_min(&back.kind)), Some(bd), format!("Ra {place}")));
        last.push(if ba >= 1440 {
            a(bd, None, format!("Lên {} về: {} (tới nơi {} hôm sau)", ride(back), back.name, plan::hhmm(ba % 1440)))
        } else {
            a(bd, Some(ba), format!("Lên {} về: {}", ride(back), back.name))
        });
        let n = days.len();
        if n == 1 {
            first.extend(last.into_iter().skip(1));
            days[0].activities = first;
        } else if n > 1 {
            first.push(a(18 * 60 + 30, Some(19 * 60 + 30), "Ăn tối".into()));
            days[0].activities = first;
            days[n - 1].activities = last;
        }
    }
}

/// Chuyến một chiều của điểm đến theo chiều và loại (xe / máy bay), rẻ trước rồi sớm trước.
/// Dòng đi lại: hai chuyến một chiều đã chọn (mỗi chuyến một dòng đặt được, giá một chiều × số người), hoặc dòng
/// khứ hồi chung của phương tiện. Tàu chỉ có lịch chuyến (0023): chưa chọn chuyến thì tính cặp chuyến rẻ nhất.
fn transport_lines(
    p: &Pricing,
    transport: Option<&str>,
    trips: Option<(&CatalogRow, &CatalogRow)>,
    people: u32,
    days: u32,
) -> Vec<Line> {
    match trips.or_else(|| cheapest_trips(p, transport.filter(|t| *t == "train")?)) {
        Some((out, back)) => [("Đi", out), ("Về", back)]
            .into_iter()
            .map(|(leg, c)| Line {
                category: "transport".into(),
                name: trip_label(leg, c),
                catalog_id: Some(c.id),
                amount: c.price * i64::from(people),
            })
            .collect(),
        None => pick_transport(p, transport)
            .map(|c| Line {
                category: category_of(&c.kind).into(),
                name: c.name.clone(),
                catalog_id: Some(c.id),
                amount: plan::line_cost(&c.kind, c.price, people, days),
            })
            .into_iter()
            .collect(),
    }
}

/// Cặp chuyến đi/về rẻ nhất của một loại phương tiện.
fn cheapest_trips<'a>(p: &'a Pricing, kind: &str) -> Option<(&'a CatalogRow, &'a CatalogRow)> {
    trips_of(p, "out", Some(kind)).first().copied().zip(trips_of(p, "back", Some(kind)).first().copied())
}

fn trips_of<'a>(p: &'a Pricing, direction: &str, kind: Option<&str>) -> Vec<&'a CatalogRow> {
    let mut v: Vec<&CatalogRow> = p
        .catalog
        .iter()
        .filter(|c| c.direction.as_deref() == Some(direction) && kind.is_none_or(|k| c.kind == k))
        .collect();
    v.sort_by_key(|c| (c.price, c.depart_min));
    v
}

/// Các điểm đã chọn, gom theo khu vực (cùng khu đi cùng ngày), điểm đắt trước.
fn by_area(mut v: Vec<&CatalogRow>) -> Vec<&CatalogRow> {
    v.sort_by(|a, b| a.area.cmp(&b.area).then(b.price.cmp(&a.price)));
    v
}

/// Lập kế hoạch đúng như thẻ đề xuất đã tick. Điểm không xếp vừa số ngày → báo bỏ bớt (không tự bỏ).
fn selection_plan(
    p: &Pricing,
    tiers: &[(String, i16, i64)],
    sel: &Selection,
    transport: Option<&str>,
    people: u32,
    days: u32,
) -> ApiResult<(Vec<Value>, Vec<Line>)> {
    if sel.stay_tier > 3 || sel.food_tier > 3 {
        return Err(ApiError::BadRequest("hạng chỗ ở / ăn uống từ 0 đến 3".into()));
    }
    let picked: Vec<&CatalogRow> = sel
        .sight_ids
        .iter()
        .filter_map(|id| p.catalog.iter().find(|c| c.id == *id && c.duration_min.is_some()))
        .collect();
    if picked.len() != sel.sight_ids.len() {
        return Err(ApiError::Unprocessable("có địa điểm không thuộc điểm đến này".into()));
    }
    let trip = |id: Option<Uuid>, dir: &str| -> ApiResult<Option<&CatalogRow>> {
        id.map(|id| {
            p.catalog
                .iter()
                .find(|c| c.id == id && c.direction.as_deref() == Some(dir))
                .ok_or(ApiError::Unprocessable("chuyến xe / bay không thuộc điểm đến này".into()))
        })
        .transpose()
    };
    let trips = match (trip(sel.out_trip_id, "out")?, trip(sel.back_trip_id, "back")?) {
        (Some(o), Some(b)) => Some((o, b)),
        (None, None) => None,
        _ => return Err(ApiError::BadRequest("chọn cả chuyến đi và chuyến về".into())),
    };
    let (shown, ids) = schedule(p, &by_area(picked.clone()), days, trips);
    if ids.len() < picked.len() {
        return Err(ApiError::Unprocessable(format!("Chọn nhiều điểm quá cho {days} ngày, bỏ bớt vài điểm nhé.")));
    }
    Ok((shown, lines_for(p, tiers, sel.stay_tier, sel.food_tier, transport, trips, &ids, people, days)))
}

/// Phần tick sẵn: đi lại như gợi ý; hạng chỗ ở/ăn uống cao nhất mà riêng phần ở, ăn, đi còn ≤ 80% budget (chừa tiền
/// vui chơi); rồi thêm điểm từ đắt tới rẻ khi tổng (gồm dự phòng 10%) còn vừa budget và lịch còn chỗ.
fn recommend(p: &Pricing, tiers: &[(String, i16, i64)], people: u32, days: u32, budget_all: i64) -> (u8, Vec<Uuid>) {
    let kind = pick_transport(p, None).map(|c| c.kind.as_str());
    let trips = trips_of(p, "out", kind).first().copied().zip(trips_of(p, "back", kind).first().copied());
    let cost = |t: u8, ids: &[Uuid]| {
        let amounts: Vec<i64> =
            lines_for(p, tiers, t, t, None, trips, ids, people, days).iter().map(|l| l.amount).collect();
        plan::estimate(&amounts, BUFFER_PCT)
    };
    let tier = if tiers.iter().any(|x| x.0 == "stay") {
        (1..=3u8).rev().find(|t| cost(*t, &[]) * 10 <= budget_all * 8).unwrap_or(1)
    } else {
        0
    };
    let mut sights: Vec<&CatalogRow> = p.catalog.iter().filter(|c| c.duration_min.is_some()).collect();
    sights.sort_by(|a, b| b.price.cmp(&a.price).then(a.name.cmp(&b.name)));
    let mut chosen: Vec<&CatalogRow> = vec![];
    for s in sights {
        let mut cand = chosen.clone();
        cand.push(s);
        let (_, ids) = schedule(p, &by_area(cand.clone()), days, trips);
        if ids.len() == cand.len() && cost(tier, &ids) <= budget_all {
            chosen = cand;
        }
    }
    (tier, chosen.iter().map(|c| c.id).collect())
}

#[derive(Deserialize)]
pub struct OptionsQuery {
    destination: String,
    #[serde(default)]
    origin: Option<String>,
    days: u32,
    people: u32,
    budget_total: i64,
}

/// `GET /trips/options` (thẻ đề xuất, quyết định 02/12): mọi lựa chọn của điểm đến kèm giá (đi lại khứ hồi mỗi người,
/// chỗ ở mỗi người mỗi đêm, ăn uống mỗi người mỗi ngày, vé mỗi người) và phần tick sẵn vừa budget. Chưa có dữ liệu
/// → `available: false` (giao diện gửi form lên kèo để agent Tra cứu đi tra).
pub async fn options(
    State(state): State<AppState>,
    _ctx: Ctx,
    Query(q): Query<OptionsQuery>,
) -> ApiResult<Json<Value>> {
    let destination = q.destination.trim();
    if destination.is_empty()
        || destination.chars().count() > 60
        || !(1..=14).contains(&q.days)
        || !(1..=20).contains(&q.people)
    {
        return Err(ApiError::BadRequest("điểm đến, số ngày (1–14) hoặc số người (1–20) không hợp lệ".into()));
    }
    let origin = q.origin.as_deref().map(str::trim).filter(|o| !o.is_empty()).unwrap_or(DEFAULT_ORIGIN).to_string();
    let mut conn = state.pool.acquire().await?;
    let Some(p) = load_pricing(&mut conn, destination, &origin).await? else {
        return Ok(Json(json!({ "available": false, "destination": destination })));
    };
    let tiers = load_tiers(&mut conn, destination).await?;
    let (tier, sight_ids) = recommend(&p, &tiers, q.people, q.days, q.budget_total.max(0));
    // Chỉ có tàu (vd Đà Nẵng → Nha Trang): gợi ý tàu.
    let suggested = pick_transport(&p, None)
        .map(|c| c.kind.clone())
        .or_else(|| trips_of(&p, "out", Some("train")).first().map(|_| "train".to_string()));
    let transport: Vec<Value> = p
        .catalog
        .iter()
        .filter(|c| (c.kind == "bus" || c.kind == "flight") && c.direction.is_none())
        .map(|c| json!({ "kind": c.kind, "name": c.name, "price": c.price, "travel_min": c.travel_min }))
        .collect();
    // Tàu (0023) chỉ có lịch chuyến, không có dòng khứ hồi chung: giá = chuyến rẻ nhất mỗi chiều, thời gian ngắn nhất.
    let mut transport = transport;
    let (tout, tback) = (trips_of(&p, "out", Some("train")), trips_of(&p, "back", Some("train")));
    if let (Some(o), Some(b)) = (tout.first(), tback.first()) {
        let fastest = tout.iter().filter_map(|c| c.travel_min).min();
        transport
            .push(json!({ "kind": "train", "name": "Tàu hỏa", "price": o.price + b.price, "travel_min": fastest }));
    }
    // Lịch chuyến như trang bán vé: chiều đi / về, giờ, nhà xe / hãng, giá một chiều (giả lập có căn cứ).
    let trips = json!({ "out": trips_of(&p, "out", None).into_iter().map(trip_json).collect::<Vec<_>>(),
                        "back": trips_of(&p, "back", None).into_iter().map(trip_json).collect::<Vec<_>>() });
    let out_trip = trips_of(&p, "out", suggested.as_deref()).first().map(|c| c.id);
    let back_trip = trips_of(&p, "back", suggested.as_deref()).first().map(|c| c.id);
    let levels = |cat: &str, i: usize| -> Vec<Value> {
        let mut v: Vec<Value> = (1..=3u8)
            .filter_map(|t| {
                let pp = tiers.iter().find(|x| x.0 == cat && x.1 == i16::from(t))?.2;
                let l = TIERS[usize::from(t) - 1];
                Some(json!({ "tier": t, "label": if i == 1 { l.1 } else { l.2 }, "price": pp }))
            })
            .collect();
        if v.is_empty() {
            if let Some(pp) = p.per_day.iter().find(|x| x.0 == cat).map(|x| x.1) {
                v.push(json!({ "tier": 0, "label": "giá ước tính", "price": pp }));
            }
        }
        v
    };
    let sights: Vec<Value> = p
        .catalog
        .iter()
        .filter(|c| c.duration_min.is_some())
        .map(|c| {
            json!({ "id": c.id, "name": c.name, "price": c.price, "duration_min": c.duration_min, "area": c.area,
                        "media": c.media })
        })
        .collect();
    let capacity: Vec<u32> = (1..=q.days).map(|d| ai::planner::day_capacity(d, q.days)).collect();
    Ok(Json(json!({
        "available": true, "destination": p.destination, "origin": origin, "days": q.days, "people": q.people,
        "budget_total": q.budget_total, "buffer_pct": BUFFER_PCT, "nights": q.days.saturating_sub(1).max(1),
        "transport": transport, "stay": levels("stay", 1), "food": levels("food", 2), "sights": sights,
        "capacity_min": capacity, "travel_between_min": 30,
        "trips": trips,
        "recommended": { "transport": suggested, "stay_tier": tier, "food_tier": tier, "sight_ids": sight_ids,
                         "out_trip_id": out_trip, "back_trip_id": back_trip },
    })))
}

/// Một chuyến một chiều cho thẻ chọn vé.
fn trip_json(c: &CatalogRow) -> Value {
    json!({ "id": c.id, "kind": c.kind, "name": c.name, "price": c.price, "depart_min": c.depart_min,
            "duration_min": c.travel_min })
}

/// Đổi vé bằng chat (quyết định 02/12): lịch chuyến theo từng loại phương tiện có ở điểm đến, trừ loại `except`.
pub(crate) fn trips_by_kind(p: &Pricing, except: Option<&str>) -> Vec<Value> {
    [("bus", "Xe khách"), ("train", "Tàu hỏa"), ("flight", "Máy bay")]
        .into_iter()
        .filter(|(k, _)| Some(*k) != except)
        .filter_map(|(kind, label)| {
            let (out, back) = (trips_of(p, "out", Some(kind)), trips_of(p, "back", Some(kind)));
            (!out.is_empty() && !back.is_empty()).then(|| {
                let mut out = out;
                let mut back = back;
                out.sort_by_key(|c| c.depart_min);
                back.sort_by_key(|c| c.depart_min);
                json!({ "kind": kind, "label": label,
                        "out": out.into_iter().map(trip_json).collect::<Vec<_>>(),
                        "back": back.into_iter().map(trip_json).collect::<Vec<_>>() })
            })
        })
        .collect()
}

/// Loại phương tiện của một dòng danh mục (để biết kế hoạch đang đi bằng gì).
pub(crate) fn catalog_kind(p: &Pricing, id: Uuid) -> Option<&str> {
    p.catalog.iter().find(|c| c.id == id).map(|c| c.kind.as_str())
}

/// Dòng đi lại và lịch trình khi đổi sang cặp chuyến `out_id` / `back_id`: xếp lại các điểm đang có trong lịch
/// trình (giữ thứ tự) theo giờ tới và giờ về mới. Trả (dòng mới, lịch trình mới, tên điểm không còn xếp vừa).
#[allow(clippy::type_complexity)]
pub(crate) fn retime(
    p: &Pricing,
    plan_days: &Value,
    days: u32,
    people: u32,
    out_id: Uuid,
    back_id: Uuid,
) -> ApiResult<(Vec<(String, String, Option<Uuid>, i64)>, Vec<Value>, Vec<String>)> {
    let find = |id: Uuid, dir: &str| p.catalog.iter().find(|c| c.id == id && c.direction.as_deref() == Some(dir));
    let (Some(out), Some(back)) = (find(out_id, "out"), find(back_id, "back")) else {
        return Err(ApiError::BadRequest("chuyến đi / về không có trong lịch chuyến của điểm đến".into()));
    };
    let order = plan_stops(p, plan_days);
    let (shown, used) = schedule(p, &order, days, Some((out, back)));
    let dropped = order.iter().filter(|c| !used.contains(&c.id)).map(|c| c.name.clone()).collect();
    let lines = transport_lines(p, None, Some((out, back)), people, days)
        .into_iter()
        .map(|l| (l.category, l.name, l.catalog_id, l.amount))
        .collect();
    Ok((lines, shown, dropped))
}

/// Các điểm đang có trong lịch trình, theo thứ tự ngày rồi giờ.
pub(crate) fn plan_stops<'a>(p: &'a Pricing, plan_days: &Value) -> Vec<&'a CatalogRow> {
    let mut order: Vec<&CatalogRow> = vec![];
    for day in plan_days.as_array().into_iter().flatten() {
        for stop in day["stops"].as_array().into_iter().flatten() {
            let id = stop["catalog_id"].as_str().and_then(|s| s.parse::<Uuid>().ok());
            if let Some(c) = id.and_then(|id| p.catalog.iter().find(|c| c.id == id && c.duration_min.is_some())) {
                if !order.iter().any(|o| o.id == c.id) {
                    order.push(c);
                }
            }
        }
    }
    order
}

/// Một điểm tham quan cho thẻ chọn: giá vé, thời gian, khu vực, ảnh.
pub(crate) fn sight_json(c: &CatalogRow) -> Value {
    json!({ "id": c.id, "name": c.name, "price": c.price, "duration_min": c.duration_min, "area": c.area,
            "media": c.media })
}

/// Đổi điểm `from` sang `to` (quyết định 03/12): điểm mới vào đúng chỗ điểm cũ trong thứ tự, xếp lại lịch theo vé đang
/// có (`trips` = chuyến đi, chuyến về). Trả (lịch trình mới, tên điểm không còn xếp vừa).
pub(crate) fn swap_sight(
    p: &Pricing,
    plan_days: &Value,
    days: u32,
    trips: Option<(Uuid, Uuid)>,
    from: Uuid,
    to: Uuid,
) -> ApiResult<(Vec<Value>, Vec<String>)> {
    let to = p
        .catalog
        .iter()
        .find(|c| c.id == to && c.duration_min.is_some())
        .ok_or(ApiError::BadRequest("điểm mới không có trong danh sách điểm tham quan".into()))?;
    let order: Vec<&CatalogRow> =
        plan_stops(p, plan_days).into_iter().map(|c| if c.id == from { to } else { c }).collect();
    let pair = trips.and_then(|(o, b)| {
        let find = |id: Uuid| p.catalog.iter().find(|c| c.id == id);
        find(o).zip(find(b))
    });
    let (shown, used) = schedule(p, &order, days, pair);
    let dropped = order.iter().filter(|c| !used.contains(&c.id)).map(|c| c.name.clone()).collect();
    Ok((shown, dropped))
}

/// Giá theo hạng của điểm đến (`price_tiers`): (category, tier, mỗi người mỗi ngày).
async fn load_tiers(conn: &mut PgConnection, destination: &str) -> ApiResult<Vec<(String, i16, i64)>> {
    Ok(store::sqlx::query_as(
        "SELECT category, tier, per_person_per_day FROM price_tiers WHERE lower(destination) = lower($1)",
    )
    .bind(destination)
    .fetch_all(&mut *conn)
    .await?)
}

/// Một gói khi đổi budget (quyết định 02/12).
struct Package {
    name: &'static str,
    lines: Vec<Line>,
    days: Vec<Value>,
}

/// Điểm có vé từ mức này trở lên tính là điểm "đinh" (đắt); dưới mức này là điểm rẻ hoặc miễn phí.
const CHEAP_SIGHT: i64 = 100_000;
/// Tên gói, chỗ ở, ăn uống theo hạng 1–3.
const TIERS: [(&str, &str, &str); 3] = [
    ("Tiết kiệm", "homestay, nhà nghỉ", "bình dân"),
    ("Cân bằng", "khách sạn 3 sao", "tầm trung"),
    ("Xịn", "khách sạn 4–5 sao, resort", "nhà hàng"),
];

/// 3 gói khác nhau ở chỗ ở, ăn uống (giá theo hạng) và điểm vui chơi: Tiết kiệm = điểm rẻ hoặc miễn phí; Cân bằng =
/// thêm 1 điểm đắt nhất; Xịn = ưu tiên điểm đắt. Xếp lịch bằng bộ xếp của Planner (không gọi LLM), đi lại như kế hoạch
/// thường. Thiếu giá theo hạng → `None` (lên kèo một kế hoạch như cũ).
fn build_packages(
    p: &Pricing,
    tiers: &[(String, i16, i64)],
    transport: Option<&str>,
    people: u32,
    days: u32,
) -> Option<Vec<Package>> {
    let tier = |cat: &str, t: i16| tiers.iter().find(|x| x.0 == cat && x.1 == t).map(|x| x.2);
    let mut sights: Vec<&CatalogRow> = p.catalog.iter().filter(|c| c.duration_min.is_some()).collect();
    sights.sort_by(|a, b| a.price.cmp(&b.price).then(a.name.cmp(&b.name)));
    let cheap: Vec<&CatalogRow> = sights.iter().copied().filter(|c| c.price < CHEAP_SIGHT).collect();
    let star = sights.iter().copied().rfind(|c| c.price >= CHEAP_SIGHT);
    let orders: [Vec<&CatalogRow>; 3] = [
        cheap.clone(),
        star.into_iter().chain(cheap.iter().copied()).collect(),
        sights.iter().rev().copied().collect(),
    ];
    let nights = days.saturating_sub(1).max(1);
    (0..3)
        .map(|i| {
            let (name, stay_label, food_label) = TIERS[i];
            let stay = tier("stay", i as i16 + 1)?;
            let food = tier("food", i as i16 + 1)?;
            let entries: Vec<ai::planner::CatalogEntry> = orders[i]
                .iter()
                .map(|c| ai::planner::CatalogEntry {
                    id: c.id.to_string(),
                    kind: c.kind.clone(),
                    name: c.name.clone(),
                    duration_min: c.duration_min.map(|d| d.max(0) as u32),
                    area: c.area.clone(),
                })
                .collect();
            let sketch = ai::planner::fallback(&p.destination, days, &entries);
            let (shown, ids) = schedule_days(p, &sketch.days, None);
            let mut lines = transport_lines(p, transport, None, people, days);
            lines.push(Line {
                category: "stay".into(),
                name: format!("Chỗ ở {nights} đêm: {stay_label}"),
                catalog_id: None,
                amount: plan::per_day_cost(stay, people, nights),
            });
            lines.push(Line {
                category: "food".into(),
                name: format!("Ăn uống {days} ngày: {food_label}"),
                catalog_id: None,
                amount: plan::per_day_cost(food, people, days),
            });
            lines.extend(ids.iter().filter_map(|id| p.catalog.iter().find(|c| c.id == *id)).filter_map(|c| {
                let amount = plan::line_cost(&c.kind, c.price, people, days);
                (amount > 0).then(|| Line {
                    category: "activity".into(),
                    name: c.name.clone(),
                    catalog_id: Some(c.id),
                    amount,
                })
            }));
            Some(Package { name, lines, days: shown })
        })
        .collect()
}

fn package_total(p: &Package) -> i64 {
    plan::estimate(&p.lines.iter().map(|l| l.amount).collect::<Vec<_>>(), BUFFER_PCT)
}

/// Gói đề xuất: đắt nhất mà tổng (gồm dự phòng tạm 10%) không vượt budget cả nhóm; không gói nào vừa thì gói rẻ nhất.
fn recommended(list: &[Package], budget_all: i64) -> usize {
    (0..list.len())
        .filter(|i| package_total(&list[*i]) <= budget_all)
        .max_by_key(|i| package_total(&list[*i]))
        .unwrap_or(0)
}

/// Phương án phiếu chọn gói: nhãn ghi dự toán, mỗi người, "vừa budget" / "vượt X/người"; kèm hạng mục và lịch trình
/// để áp khi gói thắng (`store::apply_package`).
fn package_options(list: &[Package], budget_all: i64, people: u32) -> Vec<Value> {
    const KEYS: [&str; 3] = ["a", "b", "c"];
    let rec = recommended(list, budget_all);
    let n = i64::from(people.max(1));
    list.iter()
        .enumerate()
        .map(|(i, pk)| {
            let total = package_total(pk);
            let per_person = (total + n - 1) / n;
            let fits = total <= budget_all;
            let note = if i == rec && fits {
                " · vừa budget".to_string()
            } else if !fits {
                format!(" · vượt {}/người", fmt_vnd((total - budget_all + n - 1) / n))
            } else {
                String::new()
            };
            json!({
                "key": KEYS[i], "tier": i + 1, "name": pk.name,
                "label": format!("{}: dự toán {}, khoảng {}/người{note}", pk.name, fmt_vnd(total), fmt_vnd(per_person)),
                "total": total, "per_person": per_person, "fits": fits, "recommended": i == rec && fits,
                "lines": pk.lines.iter().map(|l| json!({ "category": l.category, "name": l.name, "amount": l.amount,
                                                         "catalog_id": l.catalog_id })).collect::<Vec<_>>(),
                "plan_days": pk.days,
            })
        })
        .collect()
}

/// "7:5" / "07:05" → "07:05"; ngoài 00:00–23:59 hoặc sai dạng → `None`.
fn valid_hhmm(t: &str) -> Option<String> {
    let (h, m) = t.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then(|| format!("{h:02}:{m:02}"))
}

/// Lịch trình hiển thị: mỗi ngày gắn giờ, giá vé, thời gian cho các điểm Planner chọn (quyết định 01/12).
/// Bỏ id lạ, id không phải điểm tham quan và điểm đã dùng ở ngày trước. Ngày đầu bắt đầu 13:00 (đến nơi, nhận
/// phòng), các ngày khác 8:00. Trả lịch trình và id các điểm đã xếp.
fn schedule_days(p: &Pricing, plan_days: &[ai::planner::DayPlan], first_start: Option<u32>) -> (Vec<Value>, Vec<Uuid>) {
    let mut used: Vec<Uuid> = vec![];
    let n = plan_days.len();
    let shown = plan_days
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let mut sights: Vec<&CatalogRow> = vec![];
            for id in &d.stops {
                if let Some(c) = p.catalog.iter().find(|c| c.id.to_string() == *id && c.duration_min.is_some()) {
                    if !used.contains(&c.id) {
                        used.push(c.id);
                        sights.push(c);
                    }
                }
            }
            let start = match first_start {
                Some(s) if i == 0 => s,
                _ if i == 0 && n > 1 => 13 * 60,
                _ => 8 * 60,
            };
            let durations: Vec<u32> = sights.iter().map(|c| c.duration_min.unwrap_or(0).max(0) as u32).collect();
            let stops: Vec<Value> = sights
                .iter()
                .zip(plan::schedule_day(start, &durations))
                .map(|(c, (from, to))| {
                    json!({ "catalog_id": c.id, "name": c.name, "area": c.area, "price": c.price,
                            "duration_min": c.duration_min, "start": plan::hhmm(from), "end": plan::hhmm(to),
                            "media": c.media })
                })
                .collect();
            // Giờ hoạt động do Planner gợi ý: chỉ giữ dạng HH:MM hợp lệ, sai thì để trống (không đoán).
            let activities: Vec<Value> = d
                .activities
                .iter()
                .map(|a| {
                    let (from, to) = (valid_hhmm(&a.time), valid_hhmm(&a.end));
                    // Giờ kết thúc phải sau giờ bắt đầu, không thì bỏ (chỉ hiện giờ bắt đầu).
                    let to = to.filter(|t| from.as_ref().is_some_and(|f| t > f));
                    json!({ "time": from.unwrap_or_default(), "end": to.unwrap_or_default(), "title": a.title })
                })
                .collect();
            json!({ "title": d.title, "activities": activities, "stops": stops })
        })
        .collect();
    (shown, used)
}

/// Tên chuẩn trong danh mục seed của điểm người dùng gõ, so không dấu, không hoa, bỏ khoảng trắng
/// ("Da Lat", "dalat" → "Đà Lạt"). `None` khi chưa có giá cho điểm đó.
pub async fn find_destination(conn: &mut PgConnection, said: &str) -> ApiResult<Option<String>> {
    let names: Vec<(String,)> =
        store::sqlx::query_as("SELECT DISTINCT destination FROM service_catalog WHERE NOT retired")
            .fetch_all(&mut *conn)
            .await?;
    let key = fold(said);
    Ok(names.into_iter().map(|(n,)| n).find(|n| fold(n) == key))
}

/// Nơi xuất phát có lịch chuyến (quyết định 03/12): TP.HCM, Hà Nội, Đà Nẵng… theo dữ liệu.
pub(crate) async fn known_origins(conn: &mut PgConnection) -> ApiResult<Vec<String>> {
    let rows: Vec<(String,)> = store::sqlx::query_as(
        "SELECT from_place FROM service_catalog
          WHERE direction IS NOT NULL AND from_place IS NOT NULL AND NOT retired
          GROUP BY from_place ORDER BY COUNT(*) DESC",
    )
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}

/// Tên chuẩn của nơi xuất phát người dùng gõ ("HN", "Sài Gòn", "hcm", "da nang"); `None` khi chưa có chuyến từ đó.
pub(crate) fn match_origin(said: &str, known: &[String]) -> Option<String> {
    let key = fold(said);
    let alias = match key.as_str() {
        "hn" | "hanoi" | "thudo" => "hanoi",
        "hcm" | "tphcm" | "saigon" | "sg" | "hochiminh" | "tphochiminh" | "thanhphohochiminh" => "tphcm",
        "dn" | "danang" => "danang",
        other => other,
    };
    known.iter().find(|k| fold(k) == alias).cloned()
}

/// Bỏ dấu tiếng Việt, chữ thường, chỉ giữ chữ và số.
pub(crate) fn fold(s: &str) -> String {
    const FROM: &str = "àáảãạăằắẳẵặâầấẩẫậèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵđ";
    const TO: &str = "aaaaaaaaaaaaaaaaaeeeeeeeeeeeiiiiiooooooooooooooooouuuuuuuuuuuyyyyyd";
    s.to_lowercase()
        .chars()
        .map(|c| FROM.chars().position(|f| f == c).and_then(|i| TO.chars().nth(i)).unwrap_or(c))
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

#[cfg(test)]
mod fold_tests {
    #[test]
    fn fold_ignores_accents_case_and_spaces() {
        assert_eq!(super::fold("Đà Lạt"), "dalat");
        assert_eq!(super::fold("da lat"), "dalat");
        assert_eq!(super::fold("Vũng Tàu"), "vungtau");
        assert_eq!(super::fold("PHAN THIẾT"), "phanthiet");
        let known = vec!["TP.HCM".to_string(), "Hà Nội".to_string(), "Đà Nẵng".to_string()];
        assert_eq!(super::match_origin("Sài Gòn", &known).as_deref(), Some("TP.HCM"));
        assert_eq!(super::match_origin("HN", &known).as_deref(), Some("Hà Nội"));
        assert_eq!(super::match_origin("da nang", &known).as_deref(), Some("Đà Nẵng"));
        assert_eq!(super::match_origin("Cần Thơ", &known), None);
    }
}

/// Gợi ý điểm đến khi câu lên kèo chưa có (BL §7.4): mọi điểm có giá seed, kèm dự toán mỗi người (gồm dự phòng,
/// cả danh mục, không gọi Planner) cho từng số ngày. Lọc "vừa budget" ở thẻ xác nhận vì budget cho ai chọn ở đó.
pub async fn destination_estimates(conn: &mut PgConnection, people: u32, days: &[u32]) -> ApiResult<Vec<Value>> {
    let names: Vec<(String,)> = store::sqlx::query_as(
        "SELECT DISTINCT destination FROM service_catalog WHERE NOT retired ORDER BY destination",
    )
    .fetch_all(&mut *conn)
    .await?;
    let people = people.max(1);
    let mut out = vec![];
    for (name,) in names {
        // Gộp 02/12: giá theo nơi xuất phát mặc định; điểm chỉ còn dòng đã nghỉ thì bỏ.
        let Some(p) = load_pricing(conn, &name, DEFAULT_ORIGIN).await? else { continue };
        let estimates: Vec<Value> = days
            .iter()
            .map(|&d| {
                // Ước tính tiết kiệm: đi lại gợi ý, ở / ăn giá chung, các điểm rẻ trước xếp vừa số ngày.
                let mut cheap: Vec<&CatalogRow> = p.catalog.iter().filter(|c| c.duration_min.is_some()).collect();
                cheap.sort_by_key(|c| c.price);
                let (_, ids) = schedule(&p, &cheap, d, None);
                let items: Vec<i64> =
                    lines_for(&p, &[], 0, 0, None, None, &ids, people, d).iter().map(|l| l.amount).collect();
                let n = i64::from(people);
                let per_person = (plan::estimate(&items, BUFFER_PCT) + n - 1) / n;
                json!({ "days": d, "per_person": per_person })
            })
            .collect();
        out.push(json!({ "destination": p.destination, "estimates": estimates }));
    }
    Ok(out)
}

/// UC10 (đúng phạm vi sơ đồ use case): chỉ thay được kế hoạch còn nháp (đang biểu quyết, bị bác, hoặc chờ chủ quỹ
/// lập quỹ), người đề xuất là thành viên của nó. Trả ngữ cảnh của chủ quỹ cũ để kế hoạch mới vẫn thuộc chủ quỹ đó.
async fn replace_ctx(state: &AppState, ctx: &Ctx, old: Uuid) -> ApiResult<Ctx> {
    let row: Option<(Uuid, Uuid)> = store::sqlx::query_as(
        "SELECT f.owner_id, a.id FROM funds f JOIN trips t ON t.fund_id = f.id
           JOIN accounts a ON a.user_id = f.owner_id AND a.session_id = f.session_id AND a.type = 'wallet'
          WHERE f.id = $1 AND f.session_id = $2 AND f.kind = 'trip' AND f.status = 'draft' AND t.phase = 'planning'
            AND EXISTS (SELECT 1 FROM fund_members m WHERE m.fund_id = f.id AND m.user_id = $3 AND m.left_at IS NULL)",
    )
    .bind(old)
    .bind(ctx.session.id)
    .bind(ctx.user.0)
    .fetch_optional(&state.pool)
    .await?;
    let (owner, wallet) =
        row.ok_or(ApiError::Conflict("kế hoạch này không còn sửa được: quỹ đã lập hoặc bạn không thuộc chuyến đi"))?;
    Ok(Ctx {
        session: Session { id: ctx.session.id, clock_offset_s: ctx.session.clock_offset_s },
        user: domain::UserId(owner),
        account: domain::AccountId(wallet),
    })
}

/// Hủy kế hoạch nháp cũ khi có kế hoạch thay (UC10): quỹ nháp, biểu quyết đang mở, thẻ chờ chủ quỹ; báo nhóm.
async fn retire_plan(tx: &mut PgConnection, ctx: &Ctx, old: Uuid, destination: &str) -> ApiResult<()> {
    store::sqlx::query("UPDATE funds SET status = 'cancelled' WHERE id = $1 AND status = 'draft'")
        .bind(old)
        .execute(&mut *tx)
        .await?;
    store::sqlx::query("UPDATE votes SET status = 'cancelled' WHERE fund_id = $1 AND status = 'open'")
        .bind(old)
        .execute(&mut *tx)
        .await?;
    store::sqlx::query("UPDATE proposals SET status = 'cancelled' WHERE fund_id = $1 AND status = 'pending'")
        .bind(old)
        .execute(&mut *tx)
        .await?;
    let text =
        format!("Kế hoạch này đã được thay bằng kế hoạch mới đi {destination}. Cả nhóm biểu quyết lại ở kế hoạch mới.");
    let m = NewMessage {
        session_id: ctx.session.id,
        fund_id: old,
        to_user: None,
        text: &text,
        card: None,
        draft: false,
        at_sim: ctx.session.now(),
    };
    store::post_message(tx, m).await?;
    Ok(())
}

/// Lên kèo: dựng kế hoạch, dự toán, quỹ nháp và mở vote kế hoạch. Không đụng tới tiền.
pub async fn kickoff(state: &AppState, ctx: &Ctx, f: KickoffForm) -> ApiResult<Value> {
    let owner_ctx;
    let ctx = match f.replaces_fund_id {
        Some(old) => {
            owner_ctx = replace_ctx(state, ctx, old).await?;
            &owner_ctx
        }
        None => ctx,
    };
    if !(1..=14).contains(&f.days) {
        return Err(ApiError::BadRequest("số ngày phải trong khoảng 1..14".into()));
    }
    match f.depart_in_days {
        Some(d) if !(1..=60).contains(&d) => return Err(ApiError::BadRequest("đi sau 1..60 ngày".into())),
        None if !(1..=12).contains(&f.depart_in_months) => {
            return Err(ApiError::BadRequest("đi sau 1..12 tháng".into()))
        }
        _ => {}
    }
    let split_mode = match f.split_mode.as_deref() {
        None | Some("equal") => "equal",
        Some("items") => "items",
        Some(_) => return Err(ApiError::BadRequest("split_mode là equal hoặc items".into())),
    };
    let echo = f.clone();
    let origin: String = f.origin.unwrap_or_default().trim().chars().take(100).collect();
    let origin = if origin.is_empty() { DEFAULT_ORIGIN.to_string() } else { origin };
    if fold(&origin) == fold(f.destination.trim()) {
        return Err(ApiError::Unprocessable("điểm đến trùng nơi xuất phát, chọn điểm đến khác nhé".into()));
    }

    let mut conn = state.pool.acquire().await?;
    let group = session_people(&mut conn, ctx.session.id).await?;
    let members = if f.member_ids.is_empty() {
        group
    } else {
        let mut m = f.member_ids.clone();
        if !m.contains(&ctx.user.0) {
            m.push(ctx.user.0);
        }
        m.sort();
        m.dedup();
        if m.iter().any(|u| !group.contains(u)) {
            return Err(ApiError::BadRequest("có người đi không thuộc nhóm".into()));
        }
        m
    };
    let people = members.len() as u32;
    let budget_per_person = match (f.budget_per_person, f.budget_total) {
        (Some(b), None) => b,
        (None, Some(t)) => Amount::new(t.vnd() / i64::from(people.max(1)))?,
        _ => return Err(ApiError::BadRequest("cần đúng một trong budget_per_person hoặc budget_total".into())),
    };
    if f.transport.as_deref().is_some_and(|t| !matches!(t, "bus" | "flight" | "train")) {
        return Err(ApiError::BadRequest("transport phải là bus, flight hoặc train".into()));
    }
    let pricing = load_pricing(&mut conn, f.destination.trim(), &origin).await?;
    let tiers =
        if f.packages || f.selection.is_some() { load_tiers(&mut conn, f.destination.trim()).await? } else { vec![] };
    drop(conn);
    let destination_in = f.destination.trim();
    let pricing = match (pricing, &state.researcher) {
        (Some(p), r) => {
            if let (true, Some(r)) = (p.stale, r) {
                research::ensure(state, r, &p.destination, &origin).await?;
            }
            p
        }
        // Chưa có dữ liệu: agent Tra cứu tra ở nền; giao diện chờ rồi gửi lại đúng form này.
        (None, Some(r)) => {
            // Mỗi lần tra tốn ~0,3 USD: chặn tên quá dài và tính vào hạn mức LLM của sandbox (chống spam đốt tiền).
            if destination_in.chars().count() > 60 {
                return Err(ApiError::BadRequest("tên điểm đến tối đa 60 ký tự".into()));
            }
            if !state.llm_allowed(ctx.session.id).await {
                return Err(ApiError::Unprocessable("phiên demo đã hết lượt tra cứu điểm đến mới".into()));
            }
            return match research::ensure(state, r, destination_in, &origin).await?.as_str() {
                "failed" => Err(ApiError::Unprocessable(format!(
                    "chưa tra được dữ liệu giá cho {destination_in}, thử lại sau ít phút"
                ))),
                _ => Ok(json!({
                    "type": "researching", "destination": destination_in, "origin": origin, "form": echo,
                    "text": format!(
                        "Mình chưa có dữ liệu {destination_in}. Mình đang tra trên web giá vé tham quan, chỗ ở, ăn uống và xe từ {origin} (khoảng 1 phút). Xong mình hiện nút lên kế hoạch."
                    ),
                })),
            };
        }
        (None, None) => return Err(ApiError::Unprocessable(format!("chưa có dữ liệu giá cho {destination_in}"))),
    };

    let entries: Vec<ai::planner::CatalogEntry> = pricing
        .catalog
        .iter()
        .map(|c| ai::planner::CatalogEntry {
            id: c.id.to_string(),
            kind: c.kind.clone(),
            name: c.name.clone(),
            duration_min: c.duration_min.map(|d| d.max(0) as u32),
            area: c.area.clone(),
        })
        .collect();
    // Đổi budget: 3 gói, kế hoạch tạm là gói đề xuất (đắt nhất mà vừa budget); không gọi Planner.
    let budget_all = budget_per_person.vnd() * i64::from(people);
    let packs =
        if f.packages { build_packages(&pricing, &tiers, f.transport.as_deref(), people, f.days) } else { None };
    let (shown_days, mut lines, plan_fallback) = if let Some(sel) = &f.selection {
        let (shown, lines) = selection_plan(&pricing, &tiers, sel, f.transport.as_deref(), people, f.days)?;
        (shown, lines, false)
    } else {
        match &packs {
            Some(list) => {
                let rec = recommended(list, budget_all);
                (list[rec].days.clone(), list[rec].lines.clone(), false)
            }
            None => {
                let llm = state.llm_for(ctx.session.id).await;
                let out = ai::planner::plan(
                    llm.as_ref(),
                    &pricing.destination,
                    people,
                    f.days,
                    budget_per_person.vnd(),
                    &entries,
                )
                .await;
                state.log_llm(ctx.session.id, ai::planner::ROUTE, llm.as_ref(), &out).await;
                let (shown, sights) = schedule_days(&pricing, &out.value.days, None);
                let lines =
                    price_lines(&pricing, &out.value.catalog_ids, &sights, f.transport.as_deref(), people, f.days);
                (shown, lines, out.fallback_used)
            }
        }
    };
    let subtotal: Vec<i64> = lines.iter().map(|l| l.amount).collect();
    let total = plan::estimate(&subtotal, BUFFER_PCT);
    let buffer = total - subtotal.iter().sum::<i64>();
    if buffer > 0 {
        lines.push(Line {
            category: "buffer".into(),
            name: format!("Dự phòng {BUFFER_PCT}%"),
            catalog_id: None,
            amount: buffer,
        });
    }

    let now = ctx.session.now();
    let depart = match f.depart_in_days {
        Some(d) => now + Duration::days(i64::from(d)),
        None => now
            .checked_add_months(Months::new(f.depart_in_months))
            .ok_or(ApiError::BadRequest("ngày đi không hợp lệ".into()))?,
    };
    // Góp theo tháng tới hạn chốt (14 ngày trước ngày đi); đi gần, không kịp kỳ tháng nào thì góp 1 lần trong 3 ngày,
    // trễ nhất 1 ngày trước ngày đi, hạn chốt tiền là hạn góp đó (quyết định 03/12).
    let mut lock = depart - Duration::days(LOCK_DAYS);
    let mut dates = store::collect_dates(now, lock);
    if dates.is_empty() {
        lock = store::one_time_due(now, depart)
            .ok_or(ApiError::Unprocessable("ngày đi quá gấp, chưa kịp góp quỹ: chọn đi sau ít nhất 2 ngày".into()))?;
        dates = vec![lock];
    }
    let first_due = dates[0];
    let months = dates.len() as u32;
    let monthly =
        plan::monthly_amount(total, people, months).ok_or(ApiError::Unprocessable("nhóm không có ai".into()))?;
    let destination = pricing.destination;
    let plan_days = Value::Array(shown_days);

    let mut tx = state.pool.begin().await?;
    let title = format!("Đi {destination}");
    let fund_id = insert_fund(
        &mut tx,
        ctx,
        NewFund {
            kind: "trip",
            title: &title,
            occasion: "happy",
            split_mode,
            // Quỹ du lịch bật minh bạch sẵn (quyết định 30/11): mua vượt ngưỡng phải vote.
            transparent: true,
            status: "draft",
            deadline_sim: lock,
            honoree_id: None,
            members: &members,
        },
    )
    .await?;
    store::sqlx::query(
        "INSERT INTO trips (fund_id, phase, origin, destination, people, days, budget_per_person, depart_sim,
                            collect_day, monthly_amount, lock_days, buffer_pct, plan)
         VALUES ($1,'planning',$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)",
    )
    .bind(fund_id)
    .bind(&origin)
    .bind(&destination)
    .bind(people as i32)
    .bind(f.days as i32)
    .bind(budget_per_person.vnd())
    .bind(depart)
    .bind(store::COLLECT_DAY as i32)
    .bind(monthly)
    .bind(LOCK_DAYS as i32)
    .bind(BUFFER_PCT as i32)
    .bind(&plan_days)
    .execute(&mut *tx)
    .await?;
    for l in &lines {
        store::sqlx::query(
            "INSERT INTO plan_items (id, fund_id, category, name, est_amount, catalog_id) VALUES ($1,$2,$3,$4,$5,$6)",
        )
        .bind(Uuid::new_v4())
        .bind(fund_id)
        .bind(&l.category)
        .bind(&l.name)
        .bind(l.amount)
        .bind(l.catalog_id)
        .execute(&mut *tx)
        .await?;
    }
    let mut question = format!(
        "Kế hoạch {destination} {} ngày: dự toán {} (ước tính), mỗi người {}. Cả nhóm vote nhé!",
        f.days,
        fmt_vnd(total),
        store::pay_phrase(monthly, months)
    );
    // Vé đã chọn trong lịch chuyến: ghi ngày, giờ, nhà xe / hãng, giá ngay trong tin để cả nhóm theo dõi (02/12).
    for l in
        lines.iter().filter(|l| l.category == "transport" && (l.name.starts_with("Đi:") || l.name.starts_with("Về:")))
    {
        // Chuyến đi đêm (tới nơi hôm sau) thì lên xe tối hôm trước ngày đi.
        let day = match (l.name.starts_with("Đi:"), l.name.contains("(+1 ngày)")) {
            (true, true) => depart - Duration::days(1),
            (true, false) => depart,
            _ => depart + Duration::days(i64::from(f.days.max(1) - 1)),
        };
        question.push_str(&format!(
            "\n{} ngày {}: {}/người",
            l.name,
            store::vn_time(day).format("%d/%m/%Y"),
            fmt_vnd(l.amount / i64::from(people.max(1)))
        ));
    }
    let closes = now + Duration::hours(VOTE_HOURS);
    let vote_id = match &packs {
        // Một vòng bầu: gói thắng là kế hoạch (quyết định 02/12), không mở phiếu đồng ý / không.
        Some(list) => {
            let options = package_options(list, budget_all, people);
            let q = format!(
                "Budget mới {}/người: cả nhóm chọn gói cho chuyến {destination} {} ngày nhé!",
                fmt_vnd(budget_per_person.vnd()),
                f.days
            );
            let v = store::NewVote {
                session_id: ctx.session.id,
                fund_id,
                subject: "package",
                subject_id: Some(fund_id),
                proposer: ctx.user.0,
                question: &q,
                closes_at_sim: closes,
                options: Some(Value::Array(options)),
            };
            store::open_vote_with(&mut tx, v, now).await?
        }
        None => {
            store::open_vote(
                &mut tx,
                ctx.session.id,
                fund_id,
                "plan",
                Some(fund_id),
                ctx.user.0,
                &question,
                closes,
                now,
            )
            .await?
        }
    };
    // Mức dự phòng do nhóm chọn, cùng hạn với phiếu kế hoạch; kế hoạch tạm tính 10% (quyết định 02/12).
    let base: i64 = subtotal.iter().sum();
    store::open_buffer_vote(&mut tx, ctx.session.id, fund_id, ctx.user.0, base, people, months, closes, now).await?;
    if let Some(old) = f.replaces_fund_id {
        retire_plan(&mut tx, ctx, old, &destination).await?;
    }
    let carried = match f.carry_from {
        Some(old) => {
            // Quỹ cũ phải cùng sandbox; `carry_into` kiểm chủ quỹ, đã tất toán, chưa chuyển.
            let same: Option<(i32,)> = store::sqlx::query_as("SELECT 1 FROM funds WHERE id = $1 AND session_id = $2")
                .bind(old)
                .bind(ctx.session.id)
                .fetch_optional(&mut *tx)
                .await?;
            same.ok_or(ApiError::NotFound("không tìm thấy chuyến trước"))?;
            store::carry_into(&mut tx, old, fund_id, ctx.user.0, now).await?
        }
        None => 0,
    };
    tx.commit().await?;

    let items: Vec<Value> = lines
        .iter()
        .map(|l| json!({ "category": l.category, "name": l.name, "est_amount": l.amount, "bookable": l.catalog_id.is_some() }))
        .collect();
    Ok(json!({
        "fund_id": fund_id,
        "vote_id": vote_id,
        "carried": carried,
        "card": {
            "type": "trip_plan", "destination": destination, "origin": origin, "people": people, "days": f.days,
            "plan_days": plan_days, "items": items, "total": total, "monthly_amount": monthly, "months": months,
            "depart_sim": depart, "lock_sim": lock, "first_due_sim": first_due,
            "over_budget": total > budget_per_person.vnd() * i64::from(people), "over_cap": total > FUND_CAP,
            "estimated": true, "plan_fallback": plan_fallback,
        }
    }))
}

type TripRow = (String, String, Uuid, String, i32, DateTime<Utc>, DateTime<Utc>);

/// Xác nhận proposal `create_trip_fund`: quỹ nháp → đang góp, mở kỳ góp đầu, điền giao kèo từ thông tin quỹ.
pub async fn execute_create_trip_fund(conn: &mut PgConnection, ctx: &Ctx, payload: &Value) -> ApiResult<Uuid> {
    let fund_id: Uuid = payload
        .get("fund_id")
        .and_then(Value::as_str)
        .and_then(|s| s.parse().ok())
        .ok_or(ApiError::Unprocessable("payload proposal hỏng".into()))?;
    let row: Option<TripRow> = store::sqlx::query_as(
        "SELECT f.status, f.title, f.owner_id, t.destination, t.days, t.depart_sim, f.deadline_sim
           FROM funds f JOIN trips t ON t.fund_id = f.id
          WHERE f.id = $1 AND f.session_id = $2 AND f.kind = 'trip' FOR UPDATE OF f",
    )
    .bind(fund_id)
    .bind(ctx.session.id)
    .fetch_optional(&mut *conn)
    .await?;
    let (status, title, owner, destination, _days, depart, lock) =
        row.ok_or(ApiError::NotFound("không tìm thấy quỹ"))?;
    if owner != ctx.user.0 {
        return Err(ApiError::NotFound("không tìm thấy quỹ"));
    }
    if status != "draft" {
        return Err(ApiError::Conflict("quỹ đã được lập"));
    }
    let now = ctx.session.now();
    // Đi gần (không còn ngày góp tháng nào): góp 1 lần đúng hạn chốt (quyết định 03/12).
    let dates = store::pay_dates(now, lock);
    if dates.is_empty() {
        return Err(ApiError::Unprocessable("đã qua hạn chốt, không còn kỳ góp nào".into()));
    }
    let (total,): (i64,) = store::sqlx::query_as(
        "SELECT COALESCE(SUM(est_amount), 0)::BIGINT FROM plan_items WHERE fund_id = $1 AND status <> 'cancelled'",
    )
    .bind(fund_id)
    .fetch_one(&mut *conn)
    .await?;
    let (people,): (i64,) =
        store::sqlx::query_as("SELECT COUNT(*) FROM fund_members WHERE fund_id = $1 AND left_at IS NULL")
            .bind(fund_id)
            .fetch_one(&mut *conn)
            .await?;
    let months = dates.len() as u32;
    let monthly =
        plan::monthly_amount(total, people as u32, months).ok_or(ApiError::Unprocessable("quỹ không có ai".into()))?;

    // Giao kèo (BL §7.3): code điền từ thông tin quỹ, không do LLM viết.
    let pact = json!({
        "monthly_amount": monthly, "collect_day": store::COLLECT_DAY, "months": months,
        "one_time": store::collect_dates(now, lock).is_empty(),
        "lock_sim": lock, "depart_sim": depart,
        "leave": [
            "Rút trước khi quỹ mua dịch vụ nào: hoàn 100% số đã góp.",
            "Rút sau khi quỹ đã mua dịch vụ: hoàn số đã góp trừ phần của mình trong các khoản không hoàn lại được.",
            "Có người thay vào (nhóm đồng ý): hoàn 100%, người thay góp bù đúng phần đó.",
        ],
        "late": "Trễ 1 kỳ: nhắc riêng. Trễ 2 kỳ liên tiếp: hỏi riêng còn đi không, kèm lựa chọn chia đợt hoặc lùi hạn.",
        "amend": "Sửa giao kèo cần 2/3 thành viên đã vào kèo đồng ý; luật mới chỉ áp cho sự việc sau khi sửa.",
    });
    store::sqlx::query("UPDATE funds SET status = 'collecting' WHERE id = $1")
        .bind(fund_id)
        .execute(&mut *conn)
        .await?;
    store::sqlx::query("UPDATE trips SET phase = 'collecting', monthly_amount = $2, pact = $3 WHERE fund_id = $1")
        .bind(fund_id)
        .bind(monthly)
        .bind(&pact)
        .execute(&mut *conn)
        .await?;
    store::open_trip_period(conn, ctx.session.id, fund_id, 1, dates[0], monthly, now).await?;
    // Nhắc giờ đi theo vé đã chọn (quyết định 03/12): tối hôm trước và trước giờ có mặt.
    store::schedule_trip_reminders(conn, ctx.session.id, fund_id, now).await?;
    // Hạn chốt tiền: kiểm phần còn thiếu (BL §7.5).
    store::schedule_job(conn, ctx.session.id, Some(fund_id), "lock_check", lock, json!({ "fund_id": fund_id })).await?;
    if let Some(next) = dates.get(1) {
        let payload = json!({ "fund_id": fund_id, "no": 2, "due_at": next, "monthly": monthly });
        store::schedule_job(conn, ctx.session.id, Some(fund_id), "period_open", dates[0], payload).await?;
    }
    let when = if months <= 1 {
        format!("góp 1 lần {}, hạn {}", fmt_vnd(monthly), store::vn_time(dates[0]).format("%d/%m"))
    } else {
        format!("góp {}/tháng vào ngày {} trong {months} tháng", fmt_vnd(monthly), store::COLLECT_DAY)
    };
    let text =
        format!("Quỹ \u{201c}{title}\u{201d} đã lập: mỗi người {when}. Mọi người đọc giao kèo rồi bấm đồng ý nhé.");
    store::post_message(
        conn,
        NewMessage {
            session_id: ctx.session.id,
            fund_id,
            to_user: None,
            text: &text,
            card: Some(json!({ "type": "pact", "fund_id": fund_id, "destination": destination, "pact": pact })),
            draft: false,
            at_sim: now,
        },
    )
    .await?;
    Ok(fund_id)
}

type PlanRow = (
    String,
    String,
    String,
    i32,
    i32,
    i64,
    Option<DateTime<Utc>>,
    Option<i64>,
    Option<Value>,
    Option<Value>,
    String,
    DateTime<Utc>,
    Option<DateTime<Utc>>,
);

/// `GET /trips/:fund_id/plan`: kế hoạch, dự toán, trạng thái vote, giao kèo.
pub async fn get_plan(State(state): State<AppState>, ctx: Ctx, Path(fund_id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut conn = state.pool.acquire().await?;
    let row: Option<PlanRow> = store::sqlx::query_as(
        "SELECT t.phase, t.origin, COALESCE(t.destination, ''), t.people, t.days, t.budget_per_person, t.depart_sim,
                t.monthly_amount, t.plan, t.pact, f.status, f.created_at_sim, f.deadline_sim
           FROM trips t JOIN funds f ON f.id = t.fund_id
           JOIN fund_members m ON m.fund_id = f.id AND m.user_id = $3
          WHERE t.fund_id = $1 AND f.session_id = $2",
    )
    .bind(fund_id)
    .bind(ctx.session.id)
    .bind(ctx.user.0)
    .fetch_optional(&mut *conn)
    .await?;
    let (phase, origin, destination, people, days, budget, depart, monthly, plan_days, pact, status, created, lock) =
        row.ok_or(ApiError::NotFound("không tìm thấy chuyến đi"))?;
    let items: Vec<(String, String, i64, Option<Uuid>, String, Uuid)> = store::sqlx::query_as(
        "SELECT category, name, est_amount, catalog_id, status, id FROM plan_items WHERE fund_id = $1
          ORDER BY category = 'buffer', est_amount DESC",
    )
    .bind(fund_id)
    .fetch_all(&mut *conn)
    .await?;
    let total: i64 = items.iter().filter(|i| i.4 != "cancelled").map(|i| i.2).sum();
    // Vé đi lại đã chọn trong lịch chuyến (quyết định 02/12): cả nhóm xem ngày, giờ, nhà xe / hãng, giá.
    // Chiều đi vào ngày đi; chiều về vào ngày cuối (ngày đi + số ngày − 1).
    type TicketRow = (String, String, String, Option<i32>, Option<i32>, i64, i64, String);
    let ticket_rows: Vec<TicketRow> = store::sqlx::query_as(
        "SELECT c.direction, c.kind, c.name, c.depart_min, c.travel_min, c.price, i.est_amount, i.status
           FROM plan_items i JOIN service_catalog c ON c.id = i.catalog_id
          WHERE i.fund_id = $1 AND c.direction IS NOT NULL AND i.status <> 'cancelled'
          ORDER BY c.direction DESC",
    )
    .bind(fund_id)
    .fetch_all(&mut *conn)
    .await?;
    let tickets: Vec<Value> = ticket_rows
        .into_iter()
        .map(|(dir, kind, name, dep, travel, price, amount, st)| {
            // Chiều về: ngày cuối. Chiều đi: ngày đi, nhưng chuyến đêm (tới nơi hôm sau) thì lên tối hôm trước.
            let overnight = dep.unwrap_or(0) + travel.unwrap_or(0) >= 1440;
            let date = depart.map(|d| match dir.as_str() {
                "back" => d + Duration::days(i64::from(days.max(1) - 1)),
                _ if overnight => d - Duration::days(1),
                _ => d,
            });
            let dep = dep.unwrap_or(0);
            json!({ "direction": dir, "kind": kind, "name": name, "date_sim": date, "depart_min": dep,
                    "arrive_min": dep + travel.unwrap_or(0), "price": price, "amount": amount, "status": st })
        })
        .collect();
    let vote: Option<(Uuid, String, DateTime<Utc>, i64, i64)> = store::sqlx::query_as(
        "SELECT v.id, v.status, v.closes_at_sim,
                (SELECT COUNT(*) FROM ballots b WHERE b.vote_id = v.id AND b.choice = 'yes'),
                (SELECT COUNT(*) FROM ballots b WHERE b.vote_id = v.id AND b.choice = 'no')
           FROM votes v WHERE v.fund_id = $1 AND v.subject = 'plan' ORDER BY v.closes_at_sim DESC LIMIT 1",
    )
    .bind(fund_id)
    .fetch_optional(&mut *conn)
    .await?;
    let my_ballot: Option<(String,)> = match &vote {
        Some(v) => {
            store::sqlx::query_as("SELECT choice FROM ballots WHERE vote_id = $1 AND user_id = $2")
                .bind(v.0)
                .bind(ctx.user.0)
                .fetch_optional(&mut *conn)
                .await?
        }
        None => None,
    };
    let buffer_vote = option_vote(&mut conn, fund_id, "buffer", ctx.user.0).await?;
    // Phiếu đổi kế hoạch đang mở (quyết định 02/12): hiện ngay trên màn kế hoạch để bầu.
    let changes: Vec<(Uuid, String, String, i64, i64, Option<String>)> = store::sqlx::query_as(
        "SELECT v.id, c.summary, u.display_name,
                (SELECT COUNT(*) FROM ballots b WHERE b.vote_id = v.id AND b.choice = 'yes'),
                (SELECT COUNT(*) FROM ballots b WHERE b.vote_id = v.id AND b.choice = 'no'),
                (SELECT choice FROM ballots b WHERE b.vote_id = v.id AND b.user_id = $2)
           FROM votes v JOIN plan_changes c ON c.id = v.subject_id JOIN users u ON u.id = c.proposer_id
          WHERE v.fund_id = $1 AND v.subject = 'plan_change' AND v.status = 'open' ORDER BY v.closes_at_sim",
    )
    .bind(fund_id)
    .bind(ctx.user.0)
    .fetch_all(&mut *conn)
    .await?;
    let changes: Vec<Value> = changes
        .into_iter()
        .map(|(id, summary, by, yes, no, mine)| {
            json!({ "vote_id": id, "summary": summary, "by": by, "yes": yes, "no": no, "my_choice": mine })
        })
        .collect();
    let package_vote = option_vote(&mut conn, fund_id, "package", ctx.user.0).await?;
    let (accepted, mine): (i64, Option<DateTime<Utc>>) = store::sqlx::query_as(
        "SELECT COUNT(pact_accepted_at), MAX(CASE WHEN user_id = $2 THEN pact_accepted_at END)
           FROM fund_members WHERE fund_id = $1 AND left_at IS NULL",
    )
    .bind(fund_id)
    .bind(ctx.user.0)
    .fetch_one(&mut *conn)
    .await?;
    // Nhóm đang vote kế hoạch: ai cũng nhắn agent để đổi (quyết định 02/12), màn kế hoạch hiện lời nhắc.
    let can_edit = crate::routes::plan_edit::editable(&mut conn, &ctx, fund_id, false).await.is_ok();
    Ok(Json(json!({
        "can_edit": can_edit,
        "fund_id": fund_id, "status": status, "phase": phase, "origin": origin, "destination": destination,
        "people": people, "days": days, "budget_per_person": budget, "depart_sim": depart,
        "monthly_amount": monthly, "plan_days": plan_days,
        // Số kỳ góp: 1 = góp 1 lần (đi gần, quyết định 03/12).
        "pay_months": lock.map_or(0, |l| store::pay_dates(created, l).len()), "total": total, "estimated": true,
        "items": items.iter().map(|i| json!({ "category": i.0, "name": i.1, "est_amount": i.2,
                                              "bookable": i.3.is_some(), "status": i.4, "id": i.5 })).collect::<Vec<_>>(),
        "vote": vote.map(|v| json!({ "vote_id": v.0, "status": v.1, "closes_at_sim": v.2, "yes": v.3, "no": v.4,
                                     "my_choice": my_ballot.map(|b| b.0) })),
        "buffer_vote": buffer_vote, "package_vote": package_vote, "changes": changes,
        "tickets": tickets,
        "pact": pact, "pact_accepted": accepted, "pact_accepted_by_me": mine.is_some(),
    })))
}

/// Phiếu chọn phương án mới nhất của quỹ theo `subject` (dự phòng, chọn gói): số phiếu từng phương án, lựa chọn của
/// mình, kết quả. Bỏ hạng mục và lịch trình của gói khỏi phương án cho nhẹ (đã có ở kế hoạch tạm).
async fn option_vote(conn: &mut PgConnection, fund_id: Uuid, subject: &str, me: Uuid) -> ApiResult<Value> {
    let row: Option<(Uuid, String, Option<Value>, Option<String>)> = store::sqlx::query_as(
        "SELECT id, status, options, result FROM votes WHERE fund_id = $1 AND subject = $2
          ORDER BY closes_at_sim DESC LIMIT 1",
    )
    .bind(fund_id)
    .bind(subject)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((id, status, options, result)) = row else { return Ok(Value::Null) };
    let ballots: Vec<(Uuid, String)> = store::sqlx::query_as("SELECT user_id, choice FROM ballots WHERE vote_id = $1")
        .bind(id)
        .fetch_all(&mut *conn)
        .await?;
    let opts: Vec<Value> = options
        .and_then(|o| o.as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .map(|mut o| {
            let key = o.get("key").and_then(Value::as_str).unwrap_or_default().to_string();
            o["count"] = json!(ballots.iter().filter(|b| b.1 == key).count());
            if let Some(m) = o.as_object_mut() {
                m.remove("lines");
                m.remove("plan_days");
            }
            o
        })
        .collect();
    let mine = ballots.iter().find(|b| b.0 == me).map(|b| b.1.clone());
    Ok(json!({ "vote_id": id, "status": status, "result": result, "options": opts, "my_choice": mine }))
}

/// `POST /funds/:id/pact/accept`: thành viên đồng ý giao kèo. Bấm lại không đổi gì.
pub async fn accept_pact(State(state): State<AppState>, ctx: Ctx, Path(fund_id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    let row: Option<(Option<Value>,)> = store::sqlx::query_as(
        "SELECT t.pact FROM trips t JOIN funds f ON f.id = t.fund_id
           JOIN fund_members m ON m.fund_id = f.id AND m.user_id = $3 AND m.left_at IS NULL
          WHERE t.fund_id = $1 AND f.session_id = $2",
    )
    .bind(fund_id)
    .bind(ctx.session.id)
    .bind(ctx.user.0)
    .fetch_optional(&mut *tx)
    .await?;
    let (pact,) = row.ok_or(ApiError::NotFound("không tìm thấy chuyến đi"))?;
    if pact.is_none() {
        return Err(ApiError::Conflict("quỹ chưa lập, chưa có giao kèo"));
    }
    store::sqlx::query(
        "UPDATE fund_members SET pact_accepted_at = $3 WHERE fund_id = $1 AND user_id = $2 AND pact_accepted_at IS NULL",
    )
    .bind(fund_id)
    .bind(ctx.user.0)
    .bind(ctx.session.now())
    .execute(&mut *tx)
    .await?;
    let (accepted, total): (i64, i64) = store::sqlx::query_as(
        "SELECT COUNT(pact_accepted_at), COUNT(*) FROM fund_members WHERE fund_id = $1 AND left_at IS NULL",
    )
    .bind(fund_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "fund_id": fund_id, "accepted": accepted, "members": total })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhaseReq {
    to: String,
}

/// `POST /trips/:fund_id/phase {to}`: chủ quỹ chuyển chuyến đi sang pha kế tiếp, chỉ đi tới (BL §7.1, quyết định 30/11).
/// Lên kèo → lập quỹ đi qua luồng vote / xác nhận; ở đây chỉ collecting → pre_trip → traveling → settling.
pub async fn set_phase(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(fund_id): Path<Uuid>,
    Json(req): Json<PhaseReq>,
) -> ApiResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    let row: Option<(String, Uuid)> = store::sqlx::query_as(
        "SELECT t.phase, f.owner_id FROM trips t JOIN funds f ON f.id = t.fund_id
          WHERE t.fund_id = $1 AND f.session_id = $2 FOR UPDATE OF t",
    )
    .bind(fund_id)
    .bind(ctx.session.id)
    .fetch_optional(&mut *tx)
    .await?;
    let (phase, owner) = row.ok_or(ApiError::NotFound("không tìm thấy chuyến đi"))?;
    if owner != ctx.user.0 {
        return Err(ApiError::NotFound("không tìm thấy chuyến đi"));
    }
    let (next, text) = match phase.as_str() {
        "collecting" => ("pre_trip", "Đã chốt tiền, chuẩn bị lên đường."),
        "pre_trip" => (
            "traveling",
            "Chuyến đi bắt đầu! Chụp bill gửi vào quỹ ở tab Bill. Biểu quyết chi từ quỹ giờ hết hạn sau 1 giờ.",
        ),
        "traveling" => ("settling", "Chuyến đi đã kết thúc. Biểu quyết chi từ quỹ trở lại hạn 24 giờ."),
        _ => return Err(ApiError::Conflict("pha này không chuyển tay được")),
    };
    if req.to != next {
        return Err(ApiError::Unprocessable(format!("chỉ chuyển được sang pha kế tiếp: {next}")));
    }
    // 03/12: chưa ai góp đủ thì chưa bắt đầu chuyến được — người còn nợ kỳ đã mở, hoặc quỹ còn thiếu so với dự toán
    // (các kỳ chưa tới hạn mở).
    if next == "traveling" {
        let owing: Vec<(String, i64)> = store::sqlx::query_as(&format!(
            "SELECT u.display_name, SUM(o.amount_due - {paid})::BIGINT
               FROM obligations o JOIN periods pe ON pe.id = o.period_id JOIN users u ON u.id = o.user_id
              WHERE pe.fund_id = $1 AND o.parent_id IS NULL
                AND EXISTS (SELECT 1 FROM fund_members m
                             WHERE m.fund_id = pe.fund_id AND m.user_id = o.user_id AND m.left_at IS NULL)
              GROUP BY u.display_name HAVING SUM(o.amount_due - {paid}) > 0 ORDER BY u.display_name",
            paid = store::PAID_SQL
        ))
        .bind(fund_id)
        .fetch_all(&mut *tx)
        .await?;
        if !owing.is_empty() {
            let who: Vec<String> = owing.iter().map(|(n, a)| format!("{n} còn thiếu {}", store::fmt_vnd(*a))).collect();
            return Err(ApiError::Unprocessable(format!(
                "Chưa bắt đầu chuyến được: thành viên chưa góp đủ ({}). Nhắc mọi người góp xong rồi bắt đầu.",
                who.join(", ")
            )));
        }
        // So tổng đã góp (không phải số dư: bill đã chi từ quỹ trước ngày đi không làm thành "thiếu") với dự toán.
        let (total, contributed): (i64, i64) = store::sqlx::query_as(&format!(
            "SELECT (SELECT COALESCE(SUM(est_amount), 0) FROM plan_items WHERE fund_id = $1 AND status <> 'cancelled')::BIGINT,
                    (SELECT COALESCE(SUM({}), 0) FROM obligations o JOIN periods pe ON pe.id = o.period_id
                      WHERE pe.fund_id = $1 AND o.parent_id IS NULL)::BIGINT",
            store::PAID_SQL
        ))
        .bind(fund_id)
        .fetch_one(&mut *tx)
        .await?;
        let missing = plan::shortfall(total, contributed, 0);
        if missing > 0 {
            return Err(ApiError::Unprocessable(format!(
                "Chưa bắt đầu chuyến được: quỹ còn thiếu {} so với dự toán (còn kỳ góp chưa tới hạn). Góp đủ rồi bắt đầu.",
                store::fmt_vnd(missing)
            )));
        }
    }
    store::sqlx::query("UPDATE trips SET phase = $2 WHERE fund_id = $1")
        .bind(fund_id)
        .bind(next)
        .execute(&mut *tx)
        .await?;
    let m = NewMessage {
        session_id: ctx.session.id,
        fund_id,
        to_user: None,
        text,
        card: None,
        draft: false,
        at_sim: ctx.session.now(),
    };
    store::post_message(&mut tx, m).await?;
    // Bắt đầu đi: báo ngân sách sống ngay, sau đó 07:00 mỗi sáng (worker `allowance`).
    if next == "traveling" {
        let now = ctx.session.now();
        store::sqlx::query("UPDATE trips SET traveling_at_sim = $2 WHERE fund_id = $1")
            .bind(fund_id)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        store::schedule_job(&mut tx, ctx.session.id, Some(fund_id), "allowance", now, json!({ "fund_id": fund_id }))
            .await?;
    }
    // Sang pha tất toán là gửi bảng số dư luôn (quyết định 30/11).
    if next == "settling" {
        store::send_settlement(&mut tx, fund_id, ctx.session.now()).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "fund_id": fund_id, "phase": next })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(kind: &str, travel_min: Option<i32>) -> CatalogRow {
        CatalogRow {
            id: Uuid::new_v4(),
            kind: kind.into(),
            name: kind.into(),
            price: 1,
            destination: "X".into(),
            duration_min: None,
            area: None,
            travel_min,
            direction: None,
            depart_min: None,
            media: None,
        }
    }

    fn pricing(catalog: Vec<CatalogRow>) -> Pricing {
        Pricing { destination: "X".into(), catalog, per_day: vec![], stale: false }
    }

    #[test]
    fn transport_suggested_by_travel_time_unless_chosen() {
        // Đà Lạt: xe 7 giờ → xe; người lên kèo chọn bay → bay.
        let p = pricing(vec![row("bus", Some(420)), row("flight", Some(50))]);
        assert_eq!(pick_transport(&p, None).unwrap().kind, "bus");
        assert_eq!(pick_transport(&p, Some("flight")).unwrap().kind, "flight");
        // Đà Nẵng: xe 18 giờ → bay; chọn xe vẫn được.
        let p = pricing(vec![row("bus", Some(1080)), row("flight", Some(75))]);
        assert_eq!(pick_transport(&p, None).unwrap().kind, "flight");
        assert_eq!(pick_transport(&p, Some("bus")).unwrap().kind, "bus");
        // Phú Quốc: chỉ có máy bay; chọn xe thì vẫn bay.
        let p = pricing(vec![row("flight", Some(60))]);
        assert_eq!(pick_transport(&p, Some("bus")).unwrap().kind, "flight");
        // Xe xa mà không có máy bay → xe; xe chưa ghi thời gian → xe.
        assert_eq!(pick_transport(&pricing(vec![row("bus", Some(1080))]), None).unwrap().kind, "bus");
        let p = pricing(vec![row("bus", None), row("flight", Some(50))]);
        assert_eq!(pick_transport(&p, None).unwrap().kind, "bus");
        assert!(pick_transport(&pricing(vec![row("stay", None)]), None).is_none());
    }

    fn sight(name: &str, price: i64, minutes: i32) -> CatalogRow {
        CatalogRow { name: name.into(), price, duration_min: Some(minutes), ..row("ticket", None) }
    }

    #[test]
    fn packages_differ_in_stay_food_and_sights() {
        let p = pricing(vec![
            row("bus", Some(420)),
            sight("free", 0, 60),
            sight("cheap", 40_000, 60),
            sight("star", 1_000_000, 360),
            sight("mid", 250_000, 120),
        ]);
        let tiers: Vec<(String, i16, i64)> = [("stay", 100_000), ("food", 200_000)]
            .iter()
            .flat_map(|(c, base)| (1..=3).map(move |t| (c.to_string(), t, base * i64::from(t))))
            .collect();
        let list = build_packages(&p, &tiers, None, 4, 3).unwrap();
        let names = |pk: &Package| {
            pk.lines.iter().filter(|l| l.category == "activity").map(|l| l.name.clone()).collect::<Vec<_>>()
        };
        assert!(!names(&list[0]).iter().any(|n| n == "star" || n == "mid"), "tiết kiệm: chỉ điểm rẻ");
        assert!(names(&list[1]).contains(&"star".to_string()) && !names(&list[1]).contains(&"mid".to_string()));
        assert!(names(&list[2]).contains(&"star".to_string()) && names(&list[2]).contains(&"mid".to_string()));
        let totals: Vec<i64> = list.iter().map(package_total).collect();
        assert!(totals[0] < totals[1] && totals[1] < totals[2]);
        // Đề xuất: gói đắt nhất không vượt budget; không gói nào vừa thì gói rẻ nhất.
        assert_eq!(recommended(&list, totals[1]), 1);
        assert_eq!(recommended(&list, totals[2] + 1), 2);
        assert_eq!(recommended(&list, 1), 0);
        // Thiếu giá theo hạng → không lập gói.
        assert!(build_packages(&p, &tiers[..2], None, 4, 3).is_none());
    }

    #[test]
    fn recommendation_fits_budget_and_selection_respects_days() {
        let p = pricing(vec![
            row("bus", Some(420)),
            sight("free", 0, 60),
            sight("cheap", 40_000, 60),
            sight("star", 1_000_000, 360),
            sight("mid", 250_000, 120),
        ]);
        let tiers: Vec<(String, i16, i64)> = [("stay", 100_000), ("food", 200_000)]
            .iter()
            .flat_map(|(c, base)| (1..=3).map(move |t| (c.to_string(), t, base * i64::from(t))))
            .collect();
        let total = |t: u8, ids: &[Uuid]| {
            plan::estimate(
                &lines_for(&p, &tiers, t, t, None, None, ids, 4, 3).iter().map(|l| l.amount).collect::<Vec<_>>(),
                10,
            )
        };
        for budget in [3_000_000, 8_000_000, 30_000_000] {
            let (tier, ids) = recommend(&p, &tiers, 4, 3, budget);
            assert!(total(tier, &ids) <= budget || ids.is_empty(), "budget {budget}: tick sẵn phải vừa budget");
        }
        // Budget rộng: có cả điểm đinh; budget hẹp: không có.
        let star = p.catalog.iter().find(|c| c.name == "star").unwrap().id;
        assert!(recommend(&p, &tiers, 4, 3, 30_000_000).1.contains(&star));
        assert!(!recommend(&p, &tiers, 4, 3, 3_000_000).1.contains(&star));
        // 2 ngày (180' + 120') không chứa nổi điểm 360' → báo bỏ bớt, không tự bỏ.
        let sel =
            Selection { sight_ids: vec![star], stay_tier: 1, food_tier: 1, out_trip_id: None, back_trip_id: None };
        assert!(selection_plan(&p, &tiers, &sel, None, 4, 2).is_err());
        assert!(selection_plan(&p, &tiers, &sel, None, 4, 3).is_ok());
    }

    fn trip(kind: &str, depart: i32, minutes: i32) -> CatalogRow {
        CatalogRow { depart_min: Some(depart), ..row(kind, Some(minutes)) }
    }

    #[test]
    fn day_window_follows_tickets() {
        // Xe đêm 22:00 → 05:00: ngày đầu tham quan từ 8:00 (tới 05:00 + 1 giờ, sớm nhất 8:00), cả ngày.
        let w = TripWindow::new(&trip("bus", 22 * 60, 420), &trip("bus", 20 * 60, 420));
        assert_eq!((w.first_start, w.last_end), (8 * 60, 19 * 60));
        assert_eq!(w.capacity(1, 3), 360);
        // Xe ngày 07:30 → 14:30: tham quan từ 15:30 tới 17:30 = 2 giờ.
        let w = TripWindow::new(&trip("bus", 7 * 60 + 30, 420), &trip("flight", 16 * 60 + 10, 50));
        assert_eq!(w.first_start, 15 * 60 + 30);
        assert_eq!(w.capacity(1, 3), 120);
        // Bay về 16:10: ra sân bay trước 2 giờ → tham quan tới 14:10, trừ nghỉ trưa: 8:00–14:10 = 370 − 90 = 280.
        assert_eq!(w.last_end, 14 * 60 + 10);
        assert_eq!(w.capacity(3, 3), 280);
        // Lịch ngày đầu có giờ lên xe theo vé; ngày cuối có ra sân bay và giờ bay về.
        let mut days = vec![
            ai::planner::DayPlan { title: "1".into(), activities: vec![], stops: vec![] },
            ai::planner::DayPlan { title: "2".into(), activities: vec![], stops: vec![] },
        ];
        let (out, back) = (trip("bus", 7 * 60 + 30, 420), trip("flight", 16 * 60 + 10, 50));
        w.add_travel_rows(&mut days, &out, &back, "Đà Lạt");
        assert!(days[0]
            .activities
            .iter()
            .any(|x| x.time == "07:30" && x.end == "14:30" && x.title.starts_with("Lên xe")));
        assert!(days[1].activities.iter().any(|x| x.time == "14:10" && x.end == "16:10" && x.title == "Ra sân bay"));
        assert!(days[1].activities.iter().any(|x| x.time == "16:10" && x.title.starts_with("Lên máy bay về")));
    }

    #[test]
    fn activity_times_are_validated() {
        assert_eq!(valid_hhmm("7:05").as_deref(), Some("07:05"));
        assert_eq!(valid_hhmm(" 18:30 ").as_deref(), Some("18:30"));
        assert_eq!(valid_hhmm("25:00"), None);
        assert_eq!(valid_hhmm("chiều"), None);
    }

    #[test]
    fn exactly_one_transport_line() {
        let p = pricing(vec![row("bus", Some(420)), row("flight", Some(50)), row("stay", None)]);
        let lines = price_lines(&p, &[], &[], None, 4, 3);
        assert_eq!(lines.iter().filter(|l| l.category == "transport").count(), 1);
        assert_eq!(lines.iter().filter(|l| l.category == "stay").count(), 1);
    }
}
