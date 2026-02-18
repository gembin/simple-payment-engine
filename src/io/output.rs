use std::io::Write;

use serde::{Serialize, Serializer};

use crate::Result;
use crate::domain::{Account, ClientId, Money};

/// Trait for writing account states to an output destination.
pub trait AccountRecordWriter {
    fn write_account(&mut self, account: &Account) -> Result<()>;
    fn flush(&mut self) -> Result<()>;
}

/// CSV writer for account record output
pub struct CsvAccountRecordWriter<W: Write> {
    writer: csv::Writer<W>,
}

impl<W: Write> CsvAccountRecordWriter<W> {
    pub fn new(writer: W) -> Self {
        Self {
            writer: csv::Writer::from_writer(writer),
        }
    }
}

impl<W: Write> AccountRecordWriter for CsvAccountRecordWriter<W> {
    fn write_account(&mut self, account: &Account) -> Result<()> {
        let record: AccountRecord = account.into();
        self.writer.serialize(record)?;
        Ok(())
    }

    fn flush(&mut self) -> Result<()> {
        self.writer.flush()?;
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct AccountRecord {
    #[serde(rename = "client")]
    pub client_id: ClientId,

    #[serde(serialize_with = "serialize_amount")]
    pub available: Money,

    #[serde(serialize_with = "serialize_amount")]
    pub held: Money,

    #[serde(serialize_with = "serialize_amount")]
    pub total: Money,

    pub locked: bool,
}

impl From<&Account> for AccountRecord {
    fn from(value: &Account) -> Self {
        Self {
            client_id: value.client_id(),
            available: value.available(),
            held: value.held(),
            total: value.total(),
            locked: value.is_locked(),
        }
    }
}

fn serialize_amount<S>(money: &Money, serializer: S) -> std::result::Result<S::Ok, S::Error>
where
    S: Serializer,
{
    serializer.serialize_str(&money.as_decimal().normalize().to_string())
}
