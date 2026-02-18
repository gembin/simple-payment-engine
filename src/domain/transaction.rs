use crate::domain::types::{ClientId, Money, TransactionId};

#[derive(Debug, Clone)]
pub struct Transaction {
    #[allow(dead_code)]
    pub id: TransactionId, // not used for now, but keeit it for completeness
    pub client_id: ClientId,
    pub amount: Money,
    pub dispute_state: Option<DisputeState>,
}

impl Transaction {
    pub fn new(id: TransactionId, client_id: ClientId, amount: Money) -> Self {
        Self {
            id,
            client_id,
            amount,
            dispute_state: None,
        }
    }

    pub fn is_disputed(&self) -> bool {
        matches!(self.dispute_state, Some(DisputeState::Disputed))
    }
}

/// Dispute state for a transaction
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisputeState {
    Disputed,
    ChargedBack,
}
