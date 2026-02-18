use std::io::Cursor;

use simple_payment_engine::{
    AccountRecordWriter, CsvAccountRecordWriter, CsvTransactionRecordReader, PaymentEngine,
    TransactionRecordReader,
};

/// Tests comprehensive payment flow including:
/// - Out-of-order client IDs (transactions alternate between clients)
/// - Complete dispute lifecycle (dispute → resolve, dispute → chargeback)
/// - Account locking after chargeback
/// - Rejection of transactions on locked accounts
/// - Duplicate transaction rejection
/// - Decimal precision handling (up to 4 places)
#[test]
fn test_e2e_full_flow() {
    let input = r#"
        type,       client, tx, amount
        deposit,    1,      1,  10.1
        deposit,    2,      2,  20.23
        deposit,    1,      3,  5.345
        withdrawal, 1,      4,  3.6789
        dispute,    1,      3,
        resolve,    1,      3,
        deposit,    1,      5,  8.110
        dispute,    1,      5,
        chargeback, 1,      5,
        deposit,    1,      6,  100.23
        withdrawal, 2,      7,  5.33
        deposit,    1,      1,  50.22
        deposit,    2,      8,  10.44
    "#;
    let output = run_engine(input);

    // Client 1 flow:
    // - deposit 10.1 (tx 1) → available: 10.1
    // - deposit 5.345 (tx 3) → available: 15.445
    // - withdrawal 3.6789 (tx 4) → available: 11.7661
    // - dispute tx 3 → available: 6.4211, held: 5.345
    // - resolve tx 3 → available: 11.7661, held: 0
    // - deposit 8.11 (tx 5) → available: 19.8761
    // - dispute tx 5 → available: 11.7661, held: 8.11
    // - chargeback tx 5 → available: 11.7661, held: 0, LOCKED
    // - deposit 100.23 (tx 6) → REJECTED (locked)
    // - duplicate deposit (tx 1) → REJECTED (duplicate)
    // Final: available: 11.7661, held: 0, total: 11.7661, locked: true

    // Client 2 flow (out-of-order with client 1):
    // - deposit 20.23 (tx 2) → available: 20.23
    // - withdrawal 5.33 (tx 7) → available: 14.9
    // - deposit 10.44 (tx 8) → available: 25.34
    // Final: available: 25.34, held: 0, total: 25.34, locked: false

    assert!(
        output.contains("1,11.7661,0,11.7661,true")
            || output.contains("1,11.7661,0.0000,11.7661,true")
    );
    assert!(
        output.contains("2,25.34,0,25.34,false")
            || output.contains("2,25.3400,0.0000,25.3400,false")
    );
}

/// Tests all possible dispute state transitions:
/// - Invalid transitions (resolve/chargeback on undisputed transactions)
/// - Double dispute rejection (already disputed)
/// - Valid state transitions (dispute → resolve → dispute → chargeback)
/// - All operations rejected on locked accounts after chargeback
#[test]
fn test_e2e_dispute_state_transitions() {
    let input = r#"
        type,       client, tx, amount
        deposit,    1,      1,  100
        deposit,    1,      2,  50.1
        deposit,    1,      3,  25.22
        resolve,    1,      1,
        chargeback, 1,      2,
        dispute,    1,      1,
        dispute,    1,      1,
        resolve,    1,      1,
        dispute,    1,      1,
        chargeback, 1,      1,
        dispute,    1,      3,
        resolve,    1,      3,
        dispute,    1,      3,
        chargeback, 1,      3,
    "#;
    let output = run_engine(input);

    // Client 1 flow:
    // - deposit 100 (tx 1) -> available: 100
    // - deposit 50.1 (tx 2) -> available: 150.1
    // - deposit 25.22 (tx 3) -> available: 175.32
    // - resolve tx 1 -> REJECTED (not disputed)
    // - chargeback tx 2 -> REJECTED (not disputed)
    // - dispute tx 1 -> available: 75.32, held: 100
    // - dispute tx 1 again -> REJECTED (already disputed)
    // - resolve tx 1 -> available: 175.32, held: 0
    // - dispute tx 1 again -> available: 75.32, held: 100
    // - chargeback tx 1 -> available: 75.32, held: 0, LOCKED
    // - dispute tx 3 -> REJECTED (account locked)
    // - resolve tx 3 -> REJECTED (account locked)
    // - dispute tx 3 -> REJECTED (account locked)
    // - chargeback tx 3 -> REJECTED (account locked)
    // Final: available: 75.32, held: 0, total: 75.32, locked: true

    assert!(
        output.contains("1,75.32,0,75.32,true") || output.contains("1,75.3200,0.0000,75.3200,true")
    );
}

/// Tests malformed input handling and decimal precision:
/// - Malformed rows (unknown types, missing amounts, spaces, invalid data types) - handled correctly
/// - Invalid amounts (negative, zero) - account created but transaction rejected
/// - Decimal precision (0-5 decimal places) - correctly rounded to 4 places
#[test]
fn test_e2e_malformed_input() {
    let input = r#"
        type,    client,   tx,   amount
        deposit,    1,     1,    10.0
        unknown, 1, 2, 10.0
        deposit, 2, 3,
        deposit, 3, 4, 30.0
        deposit, 4, 5, -5.1
        deposit, 5, 6, 0
        deposit, 6, 7, 15
        deposit, 7, 8, 1.1
        deposit, 8, 9, 2.22
        deposit, 9, 10, 3.333
        deposit, 10, 11, 4.4444
        deposit, 11, 12, 5.55555
        some_thing_unexpected
    "#;
    let output = run_engine(input);

    // 1: 10.0 success
    // unknown: skipped by CSV parser
    // 2: missing amount - skipped by CSV parser (empty string can't parse to Decimal)
    // 3: 30.0 success
    // 4: -5.0 rejected (negative) - account created but transaction fails
    // 5: 0 rejected (zero) - account created but transaction fails
    // 6: 15 success (0 decimal places, whole number)
    // 7: 1.1 success (1 decimal place)
    // 8: 2.22 success (2 decimal places)
    // 9: 3.333 success (3 decimal places)
    // 10: 4.4444 success (4 decimal places, exact)
    // 11: 5.55555 success (5 decimal places, rounded to 4)
    assert!(
        output.contains("1,10,0,10,false") || output.contains("1,10.0000,0.0000,10.0000,false")
    );
    assert!(
        output.contains("3,30,0,30,false") || output.contains("3,30.0000,0.0000,30.0000,false")
    );
    // Clients 4 and 5 exist with 0 balance (account created before validation)
    assert!(output.contains("4,0,0,0,false") || output.contains("4,0.0000,0.0000,0.0000,false"));
    assert!(output.contains("5,0,0,0,false") || output.contains("5,0.0000,0.0000,0.0000,false"));

    // Verify decimal precision handling
    assert!(
        output.contains("6,15,0,15,false") || output.contains("6,15.0000,0.0000,15.0000,false")
    );
    assert!(
        output.contains("7,1.1,0,1.1,false") || output.contains("7,1.1000,0.0000,1.1000,false")
    );
    assert!(
        output.contains("8,2.22,0,2.22,false") || output.contains("8,2.2200,0.0000,2.2200,false")
    );
    assert!(
        output.contains("9,3.333,0,3.333,false") || output.contains("9,3.3330,0.0000,3.3330,false")
    );
    assert!(
        output.contains("10,4.4444,0,4.4444,false")
            || output.contains("10,4.4444,0.0000,4.4444,false")
    );
    // 5.55555 should be rounded to 5.5556 (4 decimal places)
    assert!(
        output.contains("11,5.5556,0,5.5556,false")
            || output.contains("11,5.5556,0.0000,5.5556,false")
    );
}

/// Tests edge case error handling:
/// - Insufficient funds for withdrawal
/// - Duplicate transaction rejection
/// - Client ID mismatch in dispute operations
#[test]
fn test_e2e_edge_cases() {
    let input = r#"
        type, client, tx, amount
        deposit, 1, 1, 10.0
        withdrawal, 1, 2, 15.0
        deposit, 1, 1, 20.0
        dispute, 2, 1,
    "#;
    let output = run_engine(input);

    // Client 1:
    // 10.0 deposit success.
    // 15.0 withdrawal fails (insufficient).
    // Duplicate tx 1 ignored.
    // Dispute for tx 1 by client 2 fails (mismatch).
    assert!(
        output.contains("1,10,0,10,false") || output.contains("1,10.0000,0.0000,10.0000,false")
    );
    // Client 2 should not even exist or have 0
    assert!(!output.contains("2,"));
}

/// Tests that amounts provided in dispute, resolve, and chargeback records are ignored.
#[test]
fn test_e2e_dispute_amounts_ignored() {
    let input = r#"
        type,       client, tx, amount
        deposit,    1,      1,  100.0
        dispute,    1,      1,  50.0
        resolve,    1,      1,  200.0
        dispute,    1,      1,  999.9
        chargeback, 1,      1,  0.01
    "#;
    let output = run_engine(input);

    // Client 1 flow:
    // - deposit 100
    // - dispute tx 1 (amount 50 ignored) -> available: 0, held: 100
    // - resolve tx 1 (amount 200 ignored) -> available: 100, held: 0
    // - dispute tx 1 (amount 999.9 ignored) -> available: 0, held: 100
    // - chargeback tx 1 (amount 0.01 ignored) -> available: 0, held: 0, locked: true
    assert!(output.contains("1,0,0,0,true") || output.contains("1,0.0000,0.0000,0.0000,true"));
}

fn run_engine(csv_input: &str) -> String {
    let mut engine = PaymentEngine::new();
    let mut reader = CsvTransactionRecordReader::new(Cursor::new(csv_input)).unwrap();

    while let Ok(Some(record)) = reader.next_record() {
        let _ = engine.process_transaction_record(record);
    }

    let mut output = Vec::new();
    {
        let mut writer = CsvAccountRecordWriter::new(&mut output);
        // Sort accounts by client_id for deterministic output in tests
        let mut accounts: Vec<_> = engine.accounts_iter().collect();
        accounts.sort_by_key(|a| a.client_id());
        for account in accounts {
            writer.write_account(account).unwrap();
        }
        writer.flush().unwrap();
    }
    String::from_utf8(output).unwrap()
}

/// Tests the main CLI application end-to-end:
/// - Writes test CSV to /tmp/transactions.csv
/// - Runs `cargo run -- /tmp/transactions.csv > /tmp/accounts.csv`
/// - Validates the output CSV contents
#[test]
fn test_cli_integration() {
    use std::fs;
    use std::process::Command;

    // Create test input CSV
    let input_csv = r#"
        type,client,tx,amount
        deposit,1,1,10.5
        deposit,2,2,20.0
        withdrawal,1,3,2.5
        dispute,1,1,
        resolve,1,1,
    "#;

    let input_path = "/tmp/transactions.csv";
    let output_path = "/tmp/accounts.csv";

    // Write input CSV
    fs::write(input_path, input_csv).expect("Failed to write input CSV");

    // Run the CLI
    let output = Command::new("cargo")
        .args(["run", "--", input_path])
        .output()
        .expect("Failed to execute cargo run");

    // Write stdout to output file
    fs::write(output_path, &output.stdout).expect("Failed to write output CSV");

    // Read and validate output
    let output_csv = fs::read_to_string(output_path).expect("Failed to read output CSV");

    // Verify header
    assert!(output_csv.contains("client,available,held,total,locked"));

    // Verify client 1: 10.5 - 2.5 = 8.0 (dispute resolved)
    assert!(
        output_csv.contains("1,8,0,8,false") || output_csv.contains("1,8.0000,0.0000,8.0000,false")
    );

    // Verify client 2: 20.0
    assert!(
        output_csv.contains("2,20,0,20,false")
            || output_csv.contains("2,20.0000,0.0000,20.0000,false")
    );

    // Clean up
    let _ = fs::remove_file(input_path);
    let _ = fs::remove_file(output_path);
}
