use std::fs::File;
use std::io::BufWriter;
use std::path::Path;
use std::{env, io, process};

use anyhow::anyhow;
use log::{error, info};

use simple_payment_engine::{
    AccountRecordWriter, CsvAccountRecordWriter, CsvTransactionRecordReader, PaymentEngine,
    TransactionRecordReader,
};

fn main() -> anyhow::Result<()> {
    let mut args = env::args();
    let program = args.next().expect("expect program");
    let input = match args.next() {
        Some(p) => p,
        None => {
            eprintln!("Usage: {program} <transactions.csv> > accounts.csv");
            process::exit(2);
        }
    };
    let file = File::open(Path::new(&input))
        .map_err(|e| anyhow!("Failed to open input file '{input}': {e}"))?;

    // init from RUST_LOG env var
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .format_timestamp_secs()
        .init();

    info!("START: payment transaction processing");
    let mut reader = CsvTransactionRecordReader::new(file)?;
    let writer = BufWriter::new(io::stdout().lock());
    let mut writer = CsvAccountRecordWriter::new(writer);

    let mut engine = PaymentEngine::new();

    // Read tx records from input
    while let Some(record) = reader.next_record()? {
        // continue processing if any invalid record found
        let tx_id = record.tx_id;
        if let Err(e) = engine.process_transaction_record(record) {
            error!("Failed to process transaction record {tx_id}: {e}");
        }
    }

    // Write result to output
    let mut accounts: Vec<_> = engine.accounts_iter().collect();
    accounts.sort_by_key(|acc| acc.client_id());
    for account in accounts {
        writer.write_account(account)?;
    }
    writer.flush()?;

    info!("COMPLETED: payment transaction processing");
    Ok(())
}
