use std::fmt;
use std::fmt::{Display, Formatter};
use std::ops::{Add, AddAssign, Sub, SubAssign};

use rust_decimal::Decimal;
use serde::Deserialize;

/// Account client ID
pub type ClientId = u16;

/// Transaction ID
pub type TransactionId = u32;

/// Decimal value with a precision of up to four places past the decimal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Money(Decimal);

impl Money {
    pub fn new(value: Decimal) -> Self {
        let rounded = value.round_dp(4);
        Self(rounded)
    }

    pub fn zero() -> Self {
        Self(Decimal::ZERO)
    }

    pub fn is_positive(self) -> bool {
        self.0 > Decimal::ZERO
    }

    pub fn as_decimal(&self) -> &Decimal {
        &self.0
    }
}

impl Add for Money {
    type Output = Money;
    fn add(self, rhs: Money) -> Money {
        Money(self.0 + rhs.0)
    }
}

impl Sub for Money {
    type Output = Money;
    fn sub(self, rhs: Money) -> Money {
        Money(self.0 - rhs.0)
    }
}

impl AddAssign for Money {
    fn add_assign(&mut self, rhs: Money) {
        self.0 += rhs.0;
    }
}

impl SubAssign for Money {
    fn sub_assign(&mut self, rhs: Money) {
        self.0 -= rhs.0;
    }
}

impl Default for Money {
    fn default() -> Self {
        Self(Decimal::ZERO)
    }
}

impl Display for Money {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TransactionKind {
    Deposit,
    Withdrawal,
    Dispute,
    Resolve,
    Chargeback,
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn test_money_rounding() {
        let m1 = Money::new(dec!(10.123456));
        assert_eq!(m1.as_decimal().to_string(), "10.1235");

        let m2 = Money::new(dec!(10.12344));
        assert_eq!(m2.as_decimal().to_string(), "10.1234");
    }

    #[test]
    fn test_money_ops() {
        let m1 = Money::new(dec!(10.5));
        let m2 = Money::new(dec!(5.25));

        assert_eq!(m1 + m2, Money::new(dec!(15.75)));
        assert_eq!(m1 - m2, Money::new(dec!(5.25)));

        let mut m3 = m1;
        m3 += m2;
        assert_eq!(m3, Money::new(dec!(15.75)));

        m3 -= m2;
        assert_eq!(m3, m1);
    }

    #[test]
    fn test_money_comparison() {
        let m1 = Money::new(dec!(10.1));
        let m2 = Money::new(dec!(20.2));
        let m3 = Money::new(dec!(10.1));

        assert!(m1 < m2);
        assert!(m2 > m1);

        assert_eq!(m1, m3);
        assert!(m1 <= m3);
        assert!(m1 >= m3);
    }
}
