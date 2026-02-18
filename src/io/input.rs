use std::fs::File;
use std::io;
use std::io::BufReader;
use std::net::TcpStream;
use std::path::Path;

use csv::DeserializeRecordsIntoIter;
use log::warn;
use rust_decimal::Decimal;
use serde::{Deserialize, Deserializer, de};

use crate::Result;
use crate::domain::{ClientId, Money, TransactionId, TransactionKind};

/// Trait for reading transaction records from an input source
pub trait TransactionRecordReader {
    /// Read the next transaction record, or None if stream is exhausted
    fn next_record(&mut self) -> Result<Option<TransactionRecord>>;
}

/// CSV transaction records reader
pub struct CsvTransactionRecordReader<R>
where
    R: io::Read,
{
    iter: DeserializeRecordsIntoIter<BufReader<R>, TransactionRecord>,
}

impl<R> CsvTransactionRecordReader<R>
where
    R: io::Read,
{
    pub fn new(reader: R) -> Result<Self> {
        let iter = csv::ReaderBuilder::new()
            .trim(csv::Trim::All)
            .from_reader(BufReader::new(reader))
            .into_deserialize();
        Ok(Self { iter })
    }
}

impl<R> TransactionRecordReader for CsvTransactionRecordReader<R>
where
    R: io::Read,
{
    fn next_record(&mut self) -> Result<Option<TransactionRecord>> {
        loop {
            match self.iter.next() {
                Some(Ok(record)) => return Ok(Some(record)),
                Some(Err(e)) => {
                    warn!("Failed to parse record: {e}");
                    continue; // skip bad row and continue reading
                }
                None => return Ok(None),
            }
        }
    }
}

/// Read from CSV File
impl CsvTransactionRecordReader<File> {
    pub fn from_path<P: AsRef<Path>>(path: P) -> Result<Self> {
        let file = File::open(path.as_ref())?;
        Self::new(file)
    }
}

/// Read from TCP Stream (NOT USED in current impl)
impl CsvTransactionRecordReader<TcpStream> {
    pub fn from_stream(stream: TcpStream) -> Result<Self> {
        Self::new(stream)
    }
}

#[derive(Debug, Deserialize, Clone)]
pub struct TransactionRecord {
    #[serde(rename = "type")]
    pub kind: TransactionKind,

    #[serde(rename = "client")]
    pub client_id: ClientId,

    #[serde(rename = "tx")]
    pub tx_id: TransactionId,

    /// Present for deposit/withdrawal
    /// Absent for dispute/resolve/chargeback
    #[serde(deserialize_with = "deserialize_optional_amount")]
    pub amount: Option<Money>,
}

fn deserialize_optional_amount<'de, D>(
    deserializer: D,
) -> std::result::Result<Option<Money>, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = Option::<String>::deserialize(deserializer)?;
    match opt {
        None => Ok(None),
        Some(s) => {
            let s = s.trim();
            if s.is_empty() {
                Ok(None)
            } else {
                let amount = s
                    .parse::<Decimal>()
                    .map_err(|e| de::Error::custom(format!("invalid amount {s}: {e}")))?;
                Ok(Some(Money::new(amount)))
            }
        }
    }
}
