use crate::domain::types::{ClientId, Money};
use crate::{Error, Result};

#[derive(Debug, Clone)]
pub struct Account {
    client_id: ClientId,
    available: Money,
    held: Money,
    locked: bool,
}

impl Account {
    pub fn new(client_id: ClientId) -> Self {
        Self {
            client_id,
            available: Money::zero(),
            held: Money::zero(),
            locked: false,
        }
    }

    pub fn deposit(&mut self, amount: Money) -> Result<()> {
        self.ensure_not_locked()?;
        if !amount.is_positive() {
            return Err(Error::NegativeAmount { amount });
        }

        self.available += amount;
        Ok(())
    }

    pub fn withdraw(&mut self, amount: Money) -> Result<()> {
        self.ensure_not_locked()?;
        self.ensure_sufficient_funds(self.available, amount)?;

        self.available -= amount;
        Ok(())
    }

    pub fn hold_funds(&mut self, amount: Money) -> Result<()> {
        self.ensure_not_locked()?;
        self.ensure_sufficient_funds(self.available, amount)?;

        self.available -= amount;
        self.held += amount;
        Ok(())
    }

    pub fn release_held_funds(&mut self, amount: Money) -> Result<()> {
        self.ensure_not_locked()?;
        self.ensure_sufficient_funds(self.held, amount)?;

        self.held -= amount;
        self.available += amount;
        Ok(())
    }

    pub fn chargeback(&mut self, amount: Money) -> Result<()> {
        self.ensure_not_locked()?;
        self.ensure_sufficient_funds(self.held, amount)?;

        self.held -= amount;
        self.locked = true;
        Ok(())
    }

    fn ensure_not_locked(&self) -> Result<()> {
        if self.locked {
            Err(Error::AccountLocked {
                client_id: self.client_id,
            })
        } else {
            Ok(())
        }
    }

    fn ensure_sufficient_funds(
        &self,
        available_amount: Money,
        required_amount: Money,
    ) -> Result<()> {
        if !required_amount.is_positive() {
            return Err(Error::NegativeAmount {
                amount: required_amount,
            });
        }
        // check if the funds is sufficient
        if available_amount < required_amount {
            return Err(Error::AccountInsufficientFunds {
                client_id: self.client_id,
                available: available_amount,
                required: required_amount,
            });
        }
        Ok(())
    }

    pub fn client_id(&self) -> ClientId {
        self.client_id
    }

    pub fn available(&self) -> Money {
        self.available
    }

    pub fn held(&self) -> Money {
        self.held
    }

    pub fn total(&self) -> Money {
        self.available + self.held
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn money(val: rust_decimal::Decimal) -> Money {
        Money::new(val)
    }

    // #[test]
    // fn test_account_new() {
    //     let account = Account::new(1);
    //     let zero = Money::zero();
    //     assert_eq!(account.client_id(), 1);
    //     assert_eq!(account.available(), zero);
    //     assert_eq!(account.held(), zero);
    //     assert_eq!(account.total(), zero);
    //     assert!(!account.is_locked());
    // }

    #[test]
    fn test_deposit_success() {
        let mut account = Account::new(123);
        account.deposit(money(dec!(10.1234))).unwrap();
        assert_eq!(account.available(), money(dec!(10.1234)));
        assert_eq!(account.total(), money(dec!(10.1234)));
    }

    #[test]
    fn test_deposit_err_negative_amount() {
        let mut account = Account::new(123);
        let result = account.deposit(money(dec!(-1.23456)));
        assert!(result.is_err());
    }

    #[test]
    fn test_deposit_err_account_locked() {
        let mut account = Account::new(123);
        account.locked = true;
        let result = account.deposit(money(dec!(1.234)));
        assert!(result.is_err());
    }

    #[test]
    fn test_withdraw_success() {
        let mut account = Account::new(123);
        account.deposit(money(dec!(2.5))).unwrap();
        account.withdraw(money(dec!(1.4))).unwrap();
        assert_eq!(account.available(), money(dec!(1.1)));
    }

    #[test]
    fn test_withdraw_err_negative_amount() {
        let mut account = Account::new(123);
        let result = account.withdraw(money(dec!(-3.12345)));
        assert!(result.is_err());
    }

    #[test]
    fn test_withdraw_err_insufficient_funds() {
        let mut account = Account::new(123);
        account.deposit(money(dec!(1.1234))).unwrap();
        let result = account.withdraw(money(dec!(1.1235)));
        assert!(result.is_err());
    }

    #[test]
    fn test_withdraw_err_account_locked() {
        let mut account = Account::new(123);
        account.deposit(money(dec!(5.1))).unwrap();
        account.locked = true;
        let result = account.withdraw(money(dec!(4.1)));
        assert!(result.is_err());
    }

    #[test]
    fn test_hold_funds_success() {
        let mut account = Account::new(123);
        account.deposit(money(dec!(10.2))).unwrap();
        account.hold_funds(money(dec!(4.1))).unwrap();
        assert_eq!(account.available(), money(dec!(6.1)));
        assert_eq!(account.held(), money(dec!(4.1)));
        assert_eq!(account.total(), money(dec!(10.2)));
    }

    #[test]
    fn test_hold_funds_err_insufficient_funds() {
        let mut account = Account::new(123);
        account.deposit(money(dec!(3.1))).unwrap();
        let result = account.hold_funds(money(dec!(4.1)));
        assert!(result.is_err());
    }

    #[test]
    fn test_release_held_funds_success() {
        let mut account = Account::new(123);
        account.deposit(money(dec!(10.2))).unwrap();
        account.hold_funds(money(dec!(4.1))).unwrap();
        account.release_held_funds(money(dec!(4.1))).unwrap();
        assert_eq!(account.available(), money(dec!(10.2)));
        assert_eq!(account.held(), money(dec!(0.0)));
    }

    #[test]
    fn test_release_held_funds_err_insufficient_funds() {
        let mut account = Account::new(123);
        account.deposit(money(dec!(10.2))).unwrap();
        account.hold_funds(money(dec!(4.1))).unwrap();
        let result = account.release_held_funds(money(dec!(5.1)));
        assert!(result.is_err());
    }

    #[test]
    fn test_chargeback_success() {
        let mut account = Account::new(123);
        account.deposit(money(dec!(10.2))).unwrap();
        account.hold_funds(money(dec!(4.1))).unwrap();
        account.chargeback(money(dec!(4.1))).unwrap();
        assert_eq!(account.available(), money(dec!(6.1)));
        assert_eq!(account.held(), money(dec!(0.0)));
        assert!(account.is_locked());
    }

    #[test]
    fn test_chargeback_err_insufficient_funds() {
        let mut account = Account::new(123);
        account.deposit(money(dec!(10.2))).unwrap();
        account.hold_funds(money(dec!(4.1))).unwrap();
        let result = account.chargeback(money(dec!(5.1)));
        assert!(result.is_err());
    }
}
