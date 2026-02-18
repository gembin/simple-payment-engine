use thiserror::Error;

use crate::domain::{ClientId, Money, TransactionId, TransactionKind};

pub type Result<T> = anyhow::Result<T, Error>;

#[derive(Error, Debug)]
pub enum Error {
    #[error("Transaction {tx_id} ({kind:?}) is missing required amount")]
    MissingAmount {
        tx_id: TransactionId,
        kind: TransactionKind,
    },

    #[error("Amount {amount:?} must not be negative")]
    NegativeAmount { amount: Money },

    #[error("Account {client_id} is locked")]
    AccountLocked { client_id: ClientId },

    #[error(
        "Account {client_id} has insufficient funds: available {available}, required {required}"
    )]
    AccountInsufficientFunds {
        client_id: ClientId,
        available: Money,
        required: Money,
    },

    #[error("Transaction {tx_id} already exists")]
    TransactionAlreadyExsists { tx_id: TransactionId },

    #[error("Transaction {tx_id} not found")]
    TransactionNotFound { tx_id: TransactionId },

    #[error(
        "Client mismatch for transaction {tx_id}, expect client_id {client_id}, but was {dispute_client_id}"
    )]
    TransactionClientMismatch {
        tx_id: TransactionId,
        client_id: ClientId,
        dispute_client_id: ClientId,
    },

    #[error("Transaction {tx_id} already disputed")]
    TransactionAlreadyDisputed { tx_id: TransactionId },

    #[error("Transaction {tx_id} is not disputed")]
    TransactionNotDisputed { tx_id: TransactionId },

    #[error("Transaction {tx_id} must exist, but not found")]
    TransactionInvalidState { tx_id: TransactionId },

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("CSV error: {0}")]
    Csv(#[from] csv::Error),
}
