use std::collections::HashMap;

use log::info;

use crate::domain::{
    Account, ClientId, DisputeState, Money, Transaction, TransactionId, TransactionKind,
};
use crate::io::input::TransactionRecord;
use crate::{Error, Result};

/// Core payment engine responsible for processing transactions for client accounts.
pub struct PaymentEngine {
    accounts: HashMap<ClientId, Account>,
    transactions: HashMap<TransactionId, Transaction>,
}

impl Default for PaymentEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl PaymentEngine {
    pub fn new() -> Self {
        Self {
            accounts: HashMap::new(),
            transactions: HashMap::new(),
        }
    }

    /// Processes a single transaction record, updating the respective client's account balance
    /// and record transaction history.
    ///
    /// This is the main entry point for the payment engine logic. Depending on the `TransactionKind`,
    /// it will delegate to specific handlers for deposits, withdrawals, disputes, resolves, or chargebacks.
    ///
    /// # Arguments
    ///
    /// * `record` - The transaction record
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// * The transaction ID already exists (for deposits and withdrawals)
    /// * The account is locked
    /// * There are insufficient funds for a withdrawal or dispute
    /// * A dispute, resolve, or chargeback refers to a non-existent or invalid transaction
    /// * There's a client ID mismatch during a dispute-related operation
    /// * The input amount is missing for deposits and withdrawals or amount is negative
    pub fn process_transaction_record(&mut self, record: TransactionRecord) -> Result<()> {
        match record.kind {
            TransactionKind::Deposit => self.process_deposit(record),
            TransactionKind::Withdrawal => self.process_withdrawal(record),
            TransactionKind::Dispute => self.process_dispute(record),
            TransactionKind::Resolve => self.process_resolve(record),
            TransactionKind::Chargeback => self.process_chargeback(record),
        }
    }

    /// Deposit amount to client's available funds and record tx
    fn process_deposit(&mut self, record: TransactionRecord) -> Result<()> {
        self.ensure_tx_not_exists(record.tx_id)?;

        let amount = self.require_amount(&record)?;
        let account = self.get_or_create_account_mut(record.client_id);
        account.deposit(amount)?;

        self.record_tx(record.tx_id, record.client_id, amount);
        Ok(())
    }

    /// Withdraw the client's available funds if sufficient and record tx
    fn process_withdrawal(&mut self, record: TransactionRecord) -> Result<()> {
        self.ensure_tx_not_exists(record.tx_id)?;

        let amount = self.require_amount(&record)?;
        let account = self.get_or_create_account_mut(record.client_id);
        account.withdraw(amount)?;

        self.record_tx(record.tx_id, record.client_id, amount);
        Ok(())
    }

    fn ensure_tx_not_exists(&self, tx_id: TransactionId) -> Result<()> {
        if self.transactions.contains_key(&tx_id) {
            Err(Error::TransactionAlreadyExsists { tx_id })
        } else {
            Ok(())
        }
    }

    fn require_amount(&self, record: &TransactionRecord) -> Result<Money> {
        record.amount.ok_or(Error::MissingAmount {
            tx_id: record.tx_id,
            kind: record.kind,
        })
    }

    fn record_tx(&mut self, tx_id: TransactionId, client_id: ClientId, amount: Money) {
        let tx = Transaction::new(tx_id, client_id, amount);
        self.transactions.insert(tx_id, tx);
        info!("Transaction {tx_id} recorded");
    }

    /// Process dispute, and holds funds for a transaction under dispute.
    fn process_dispute(&mut self, record: TransactionRecord) -> Result<()> {
        // ONLY dispute an undisputed tx, so ensure tx is NOT disputed yet
        let amount = self.require_disputed_amount(
            record.client_id,
            record.tx_id,
            DisputeExpectation::ExpectNotDisputed,
        )?;

        let account = self.get_or_create_account_mut(record.client_id);
        account.hold_funds(amount)?;

        self.update_tx_dispute_state(record.tx_id, Some(DisputeState::Disputed))?;
        Ok(())
    }

    /// Releases held funds after a dispute is resolved.
    fn process_resolve(&mut self, record: TransactionRecord) -> Result<()> {
        // ONLY resolve a disputed tx, so ensure tx is already disputed
        let amount = self.require_disputed_amount(
            record.client_id,
            record.tx_id,
            DisputeExpectation::ExpectDisputed,
        )?;

        let account = self.get_or_create_account_mut(record.client_id);
        account.release_held_funds(amount)?;

        self.update_tx_dispute_state(record.tx_id, None)?;
        Ok(())
    }

    /// Reverts a disputed transaction and locks the account.
    fn process_chargeback(&mut self, record: TransactionRecord) -> Result<()> {
        // ONLY chargeback a disputed tx, so ensure tx is already disputed
        let amount = self.require_disputed_amount(
            record.client_id,
            record.tx_id,
            DisputeExpectation::ExpectDisputed,
        )?;

        let account = self.get_or_create_account_mut(record.client_id);
        account.chargeback(amount)?;

        self.update_tx_dispute_state(record.tx_id, Some(DisputeState::ChargedBack))?;
        Ok(())
    }

    fn require_disputed_amount(
        &mut self,
        client_id: ClientId,
        tx_id: TransactionId,
        expect_dispute_state: DisputeExpectation,
    ) -> Result<Money> {
        let Some(tx) = self.transactions.get(&tx_id) else {
            return Err(Error::TransactionNotFound { tx_id });
        };

        // Verify the dispute is for the correct client
        if tx.client_id != client_id {
            return Err(Error::TransactionClientMismatch {
                tx_id,
                client_id: tx.client_id,
                dispute_client_id: client_id,
            });
        }

        match (expect_dispute_state, tx.is_disputed()) {
            (DisputeExpectation::ExpectNotDisputed, true) => {
                Err(Error::TransactionAlreadyDisputed { tx_id })
            }
            (DisputeExpectation::ExpectDisputed, false) => {
                Err(Error::TransactionNotDisputed { tx_id })
            }
            _ => Ok(tx.amount),
        }
    }

    fn update_tx_dispute_state(
        &mut self,
        tx_id: TransactionId,
        dispute_state: Option<DisputeState>,
    ) -> Result<()> {
        let tx = self
            .transactions
            .get_mut(&tx_id)
            .ok_or(Error::TransactionInvalidState { tx_id })?;
        tx.dispute_state = dispute_state;
        Ok(())
    }

    fn get_or_create_account_mut(&mut self, client_id: ClientId) -> &mut Account {
        self.accounts
            .entry(client_id)
            .or_insert_with(|| Account::new(client_id))
    }

    pub fn accounts_iter(&self) -> impl Iterator<Item = &Account> {
        self.accounts.values()
    }
}

#[derive(Debug, Clone, Copy)]
enum DisputeExpectation {
    ExpectDisputed,
    ExpectNotDisputed,
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn record(
        kind: TransactionKind,
        client_id: ClientId,
        tx_id: TransactionId,
        amount: Option<Money>,
    ) -> TransactionRecord {
        TransactionRecord {
            kind,
            client_id,
            tx_id,
            amount,
        }
    }

    #[test]
    fn test_engine_deposit_withdrawal_success() {
        let client_id = 1;
        let deposit_amount = Money::new(dec!(1.12345));

        let mut engine = PaymentEngine::default();
        // Deposit
        engine
            .process_transaction_record(record(
                TransactionKind::Deposit,
                client_id,
                1,
                Some(deposit_amount),
            ))
            .unwrap();
        // verify account balances
        let account = engine.get_or_create_account_mut(client_id);
        assert_eq!(account.available(), deposit_amount);
        assert_eq!(account.held(), Money::zero());
        assert_eq!(account.total(), deposit_amount);

        // Withdrawal
        let withdrawal_amount = Money::new(dec!(1.1));
        let result = engine.process_transaction_record(record(
            TransactionKind::Withdrawal,
            client_id,
            2,
            Some(withdrawal_amount),
        ));
        assert!(result.is_ok());

        // verify account balances
        let available = deposit_amount - withdrawal_amount;
        let account = engine.get_or_create_account_mut(client_id);
        assert_eq!(account.available(), available);
        assert_eq!(account.held(), Money::zero());
        assert_eq!(account.total(), available);
    }

    #[test]
    fn test_engine_withdrawal_err_insufficient_funds() {
        let client_id = 1;
        let tx_id = 1;
        let deposit_amount = Money::new(dec!(1.12345));

        let mut engine = PaymentEngine::default();
        // Deposit
        engine
            .process_transaction_record(record(
                TransactionKind::Deposit,
                client_id,
                tx_id,
                Some(deposit_amount),
            ))
            .unwrap();

        // Withdrawal
        let tx_id2 = 2;
        let withdrawal_amount = Money::new(dec!(2.12345));
        let result = engine.process_transaction_record(record(
            TransactionKind::Withdrawal,
            client_id,
            tx_id2,
            Some(withdrawal_amount),
        ));
        assert!(result.is_err());
    }

    #[test]
    fn test_engine_dispute_resolve() {
        let client_id = 1;
        let tx_id = 1;
        let amount = Money::new(dec!(1.1234));
        let zero_amount = Money::zero();

        let mut engine = PaymentEngine::new();
        engine
            .process_transaction_record(record(
                TransactionKind::Deposit,
                client_id,
                tx_id,
                Some(amount),
            ))
            .unwrap();

        // Dispute
        engine
            .process_transaction_record(record(TransactionKind::Dispute, client_id, tx_id, None))
            .unwrap();
        let account = engine.get_or_create_account_mut(client_id);
        assert_eq!(account.available(), zero_amount);
        assert_eq!(account.held(), amount);
        assert!(engine.transactions.get(&tx_id).unwrap().is_disputed());

        // Resolve
        engine
            .process_transaction_record(record(TransactionKind::Resolve, client_id, tx_id, None))
            .unwrap();
        let account = engine.get_or_create_account_mut(client_id);
        assert_eq!(account.available(), amount);
        assert_eq!(account.held(), zero_amount);
        assert!(!engine.transactions.get(&tx_id).unwrap().is_disputed());
    }

    #[test]
    fn test_engine_dispute_chargeback() {
        let client_id = 1;
        let tx_id = 1;
        let amount = Money::new(dec!(1.123));
        let zero_amount = Money::zero();

        let mut engine = PaymentEngine::new();
        engine
            .process_transaction_record(record(
                TransactionKind::Deposit,
                client_id,
                tx_id,
                Some(amount),
            ))
            .unwrap();

        // Dispute
        engine
            .process_transaction_record(record(TransactionKind::Dispute, client_id, tx_id, None))
            .unwrap();

        // Chargeback
        engine
            .process_transaction_record(record(TransactionKind::Chargeback, client_id, tx_id, None))
            .unwrap();
        let account = engine.get_or_create_account_mut(client_id);
        assert_eq!(account.available(), zero_amount);
        assert_eq!(account.held(), zero_amount);
        assert!(account.is_locked());

        // try deposit should fail
        let new_amount = Money::new(dec!(3.123));
        let result = engine.process_transaction_record(record(
            TransactionKind::Deposit,
            client_id,
            2,
            Some(new_amount),
        ));
        assert!(result.is_err());
        // verify balance unchanged
        let account = engine.get_or_create_account_mut(client_id);
        assert_eq!(account.available(), zero_amount);
        assert_eq!(account.held(), zero_amount);
        assert!(account.is_locked());
    }

    #[test]
    fn test_engine_deposit_err_duplicate_tx() {
        let client_id = 1;
        let tx_id = 1;
        let amount = Money::new(dec!(1.12));

        // Deposit
        let mut engine = PaymentEngine::new();
        engine
            .process_transaction_record(record(
                TransactionKind::Deposit,
                client_id,
                tx_id,
                Some(amount),
            ))
            .unwrap();

        let result = engine.process_transaction_record(record(
            TransactionKind::Deposit,
            client_id,
            tx_id, // dup tx
            Some(Money::new(dec!(1.23))),
        ));
        assert!(result.is_err());

        // Withdrawal
        let result = engine.process_transaction_record(record(
            TransactionKind::Withdrawal,
            client_id,
            tx_id, // dup tx
            Some(Money::new(dec!(1.234))),
        ));
        assert!(result.is_err());
    }

    #[test]
    fn test_engine_dispute_err_tx_not_found() {
        let client_id = 1;
        let tx_id = 1;
        let amount = Money::new(dec!(1.1));

        // Deposit
        let mut engine = PaymentEngine::new();
        engine
            .process_transaction_record(record(
                TransactionKind::Deposit,
                client_id,
                tx_id,
                Some(amount),
            ))
            .unwrap();

        // Dispute
        let result = engine.process_transaction_record(record(
            TransactionKind::Dispute,
            client_id,
            123, // tx_id not found
            Some(Money::new(dec!(1.2))),
        ));
        assert!(result.is_err());
    }

    #[test]
    fn test_engine_dispute_err_client_mismatch() {
        let client_id = 1;
        let tx_id = 1;
        let amount = Money::new(dec!(1.1));

        let mut engine = PaymentEngine::new();
        engine
            .process_transaction_record(record(
                TransactionKind::Deposit,
                client_id,
                tx_id,
                Some(amount),
            ))
            .unwrap();

        // Dispute by wrong client_id: 2
        let result =
            engine.process_transaction_record(record(TransactionKind::Dispute, 2, tx_id, None));
        assert!(result.is_err());

        // Setup a valid dispute for client_id: 1
        engine
            .process_transaction_record(record(TransactionKind::Dispute, client_id, tx_id, None))
            .unwrap();

        // Resolve by wrong client_id: 2
        let result =
            engine.process_transaction_record(record(TransactionKind::Resolve, 2, tx_id, None));
        assert!(result.is_err());

        // Chargeback by wrong client_id: 3
        let result =
            engine.process_transaction_record(record(TransactionKind::Chargeback, 3, tx_id, None));
        assert!(result.is_err());
    }

    #[test]
    fn test_engine_dispute_state_errors() {
        let client_id = 1;
        let tx_id = 1;
        let amount = Money::new(dec!(1.1));

        let mut engine = PaymentEngine::new();
        engine
            .process_transaction_record(record(
                TransactionKind::Deposit,
                client_id,
                tx_id,
                Some(amount),
            ))
            .unwrap();

        // Resolve an undisputed transaction -> got err: TransactionNotDisputed
        let result = engine.process_transaction_record(record(
            TransactionKind::Resolve,
            client_id,
            tx_id,
            None,
        ));
        assert!(result.is_err());

        // Chargeback an undisputed transaction -> got err: TransactionNotDisputed
        let result = engine.process_transaction_record(record(
            TransactionKind::Chargeback,
            client_id,
            tx_id,
            None,
        ));
        assert!(result.is_err());

        // Setup a valid dispute
        engine
            .process_transaction_record(record(TransactionKind::Dispute, client_id, tx_id, None))
            .unwrap();

        // Dispute an already disputed transaction -> got err: TransactionAlreadyDisputed
        let result = engine.process_transaction_record(record(
            TransactionKind::Dispute,
            client_id,
            tx_id,
            None,
        ));
        assert!(result.is_err());
    }
}
