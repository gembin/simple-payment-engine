mod domain;
pub use domain::{Account, ClientId, Money, TransactionId, TransactionKind};

mod error;
pub use error::{Error, Result};

mod engine;
pub use engine::PaymentEngine;

mod io;
pub use io::{
    input::CsvTransactionRecordReader, input::TransactionRecord, input::TransactionRecordReader,
    output::AccountRecordWriter, output::CsvAccountRecordWriter,
};
