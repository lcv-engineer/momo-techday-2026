//! Vụ hoàn trả: state machine + lệnh hoàn tiền khép kín.

use serde::{Deserialize, Serialize};

use crate::{AccountId, Amount, UserId};

/// Kênh của giao dịch gốc.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    Wallet,
    Bank,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RefundState {
    Verifying,
    /// Người nhận là cửa hàng hoặc có lịch sử mua bán: chuyển sang khiếu nại giao dịch.
    Redirected,
    Requested,
    #[serde(rename = "REMINDED_1")]
    Reminded1,
    #[serde(rename = "REMINDED_2")]
    Reminded2,
    Declined,
    Escalated,
    Refunded,
    TrasoatDraft,
    TrasoatSubmitted,
    Resolved,
    Unresolved,
}

impl RefundState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Verifying => "VERIFYING",
            Self::Redirected => "REDIRECTED",
            Self::Requested => "REQUESTED",
            Self::Reminded1 => "REMINDED_1",
            Self::Reminded2 => "REMINDED_2",
            Self::Declined => "DECLINED",
            Self::Escalated => "ESCALATED",
            Self::Refunded => "REFUNDED",
            Self::TrasoatDraft => "TRASOAT_DRAFT",
            Self::TrasoatSubmitted => "TRASOAT_SUBMITTED",
            Self::Resolved => "RESOLVED",
            Self::Unresolved => "UNRESOLVED",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        ALL_STATES.iter().copied().find(|st| st.as_str() == s)
    }

    /// Người nhận còn bấm "Hoàn tiền" / "Từ chối" được không.
    pub fn awaiting_receiver(self) -> bool {
        matches!(self, Self::Requested | Self::Reminded1 | Self::Reminded2)
    }

    /// Khoảng thời gian (giờ, theo đồng hồ sandbox) tới hành động tự động kế tiếp.
    /// Mốc T+24h, T+72h, T+7 ngày tính từ lúc gửi yêu cầu.
    pub fn next_action_after_hours(self) -> Option<i64> {
        match self {
            Self::Requested => Some(24),
            Self::Reminded1 => Some(48),
            Self::Reminded2 => Some(96),
            Self::Declined => Some(0),
            _ => None,
        }
    }
}

pub const ALL_STATES: [RefundState; 12] = [
    RefundState::Verifying,
    RefundState::Redirected,
    RefundState::Requested,
    RefundState::Reminded1,
    RefundState::Reminded2,
    RefundState::Declined,
    RefundState::Escalated,
    RefundState::Refunded,
    RefundState::TrasoatDraft,
    RefundState::TrasoatSubmitted,
    RefundState::Resolved,
    RefundState::Unresolved,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefundEvent {
    VerifiedWallet,
    VerifiedBank,
    LooksLikePurchase,
    ReminderDue,
    ReceiverAccepted,
    ReceiverDeclined,
    Escalate,
    UserApprovedTrasoat,
    BankResolved,
    BankUnresolved,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("không thể chuyển từ {from:?} với sự kiện {event:?}")]
pub struct InvalidTransition {
    pub from: RefundState,
    pub event: RefundEvent,
}

/// Bảng chuyển trạng thái duy nhất của hệ thống. Mọi trường hợp khác là lỗi (API trả 409).
pub fn transition(from: RefundState, event: RefundEvent) -> Result<RefundState, InvalidTransition> {
    use RefundEvent as E;
    use RefundState as S;
    let to = match (from, event) {
        (S::Verifying, E::VerifiedWallet) => S::Requested,
        (S::Verifying, E::VerifiedBank) => S::TrasoatDraft,
        (S::Verifying, E::LooksLikePurchase) => S::Redirected,

        (S::Requested, E::ReminderDue) => S::Reminded1,
        (S::Reminded1, E::ReminderDue) => S::Reminded2,
        (S::Reminded2, E::ReminderDue) => S::Escalated,

        (S::Requested | S::Reminded1 | S::Reminded2, E::ReceiverAccepted) => S::Refunded,
        (S::Requested | S::Reminded1 | S::Reminded2, E::ReceiverDeclined) => S::Declined,
        (S::Declined, E::Escalate) => S::Escalated,

        (S::TrasoatDraft, E::UserApprovedTrasoat) => S::TrasoatSubmitted,
        (S::TrasoatSubmitted, E::BankResolved) => S::Resolved,
        (S::TrasoatSubmitted, E::BankUnresolved) => S::Unresolved,

        _ => return Err(InvalidTransition { from, event }),
    };
    Ok(to)
}

/// Giao dịch gốc bị chuyển nhầm (đọc từ DB).
#[derive(Debug, Clone, Copy)]
pub struct OriginalTx {
    pub from_account: AccountId,
    pub to_account: AccountId,
    pub amount: Amount,
}

/// Lệnh chuyển tiền hoàn trả. Chỉ [`accept`] tạo được giá trị này.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefundOrder {
    from: AccountId,
    to: AccountId,
    amount: Amount,
}

impl RefundOrder {
    pub fn from(&self) -> AccountId {
        self.from
    }
    pub fn to(&self) -> AccountId {
        self.to
    }
    pub fn amount(&self) -> Amount {
        self.amount
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum AcceptError {
    #[error("vụ việc không còn chờ người nhận phản hồi")]
    NotAwaitingReceiver,
    #[error("chỉ người nhận giao dịch gốc mới được hoàn tiền")]
    NotTheReceiver,
}

/// Người nhận bấm "Hoàn tiền 1 chạm".
///
/// Hàm này **cố ý không có tham số tài khoản đích hay số tiền**: lệnh luôn đi từ người
/// nhận về đúng `original.from_account`, đúng `original.amount`. Đây là luật cứng số 1.
pub fn accept(
    state: RefundState,
    actor_account: AccountId,
    original: &OriginalTx,
) -> Result<(RefundState, RefundOrder), AcceptError> {
    if !state.awaiting_receiver() {
        return Err(AcceptError::NotAwaitingReceiver);
    }
    if actor_account != original.to_account {
        return Err(AcceptError::NotTheReceiver);
    }
    let next = transition(state, RefundEvent::ReceiverAccepted)
        .map_err(|_| AcceptError::NotAwaitingReceiver)?;
    Ok((
        next,
        RefundOrder { from: original.to_account, to: original.from_account, amount: original.amount },
    ))
}

/// Ai đang thao tác, để ghi vào `case_events`.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Actor {
    pub user: Option<UserId>,
    pub system: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use uuid::Uuid;

    fn acct() -> AccountId {
        AccountId(Uuid::new_v4())
    }

    #[test]
    fn happy_path_wallet() {
        let s = transition(RefundState::Verifying, RefundEvent::VerifiedWallet).unwrap();
        let s = transition(s, RefundEvent::ReminderDue).unwrap();
        assert_eq!(s, RefundState::Reminded1);
        let original = OriginalTx { from_account: acct(), to_account: acct(), amount: Amount::new(2_000_000).unwrap() };
        let (s, order) = accept(s, original.to_account, &original).unwrap();
        assert_eq!(s, RefundState::Refunded);
        assert_eq!(order.to(), original.from_account);
    }

    #[test]
    fn cannot_accept_twice_or_by_stranger() {
        let original = OriginalTx { from_account: acct(), to_account: acct(), amount: Amount::new(1).unwrap() };
        assert_eq!(accept(RefundState::Refunded, original.to_account, &original), Err(AcceptError::NotAwaitingReceiver));
        assert_eq!(accept(RefundState::Requested, acct(), &original), Err(AcceptError::NotTheReceiver));
    }

    #[test]
    fn declined_never_moves_money() {
        let s = transition(RefundState::Requested, RefundEvent::ReceiverDeclined).unwrap();
        assert!(!s.awaiting_receiver());
        assert_eq!(transition(s, RefundEvent::Escalate).unwrap(), RefundState::Escalated);
    }

    #[test]
    fn state_strings_round_trip() {
        for s in ALL_STATES {
            assert_eq!(RefundState::parse(s.as_str()), Some(s));
            // Chuỗi trong DB (`as_str`) và chuỗi trong JSON (serde) phải trùng nhau.
            assert_eq!(serde_json::to_value(s).unwrap(), serde_json::Value::String(s.as_str().into()));
        }
    }

    proptest! {
        /// Luật cứng: lệnh hoàn luôn về đúng tài khoản gốc, đúng số tiền gốc.
        #[test]
        fn refund_goes_back_to_origin(v in 1i64..=crate::money::MAX_AMOUNT, st in 0usize..3) {
            let states = [RefundState::Requested, RefundState::Reminded1, RefundState::Reminded2];
            let original = OriginalTx { from_account: acct(), to_account: acct(), amount: Amount::new(v).unwrap() };
            let (_, order) = accept(states[st], original.to_account, &original).unwrap();
            prop_assert_eq!(order.to(), original.from_account);
            prop_assert_eq!(order.from(), original.to_account);
            prop_assert_eq!(order.amount(), original.amount);
        }
    }
}
