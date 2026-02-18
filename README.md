# Simple Payment Engine

A toy payment processing engine written in Rust for learning purpose. It reads transaction records from a CSV file, updates client account balances, handles complex state transitions like disputes and chargebacks, and outputs the final account states as a CSV.

## Usage

To process a transaction file and output the account results:

```bash
cargo run -- transactions.csv > accounts.csv
```

The system reads from the file specified as the first argument and outputs the results in CSV format to standard output.

## Technical Design

### Precision and Safety
Financial calculations are performed using the `rust_decimal` crate. This ensures that all amounts are handled with fixed-point arithmetic (up to 4 decimal places of precision), avoiding the precision issues inherent in floating-point types.

### Memory Efficiency
The engine is designed to handle very large data sets. It streams transaction records one-by-one from the input source instead of loading the entire file into memory. This ensures that memory usage remains stable (proportional to the number of *clients*, not the number of *transactions*).

### Robust Architecture
- **State Management**: Uses a `HashMap` for efficient O(1) lookups of client accounts and transaction history.
- **State Encapsulation**: The `Account` domain model exposes strict methods (`deposit`, `withdraw`, `hold`, `chargeback`) rather than public fields. This enforces critical invariants (e.g., non-negative balances, locked account restrictions) at the type level, preventing invalid states.
- **Library + Binary Structure**: The core logic is implemented as a reusable library (`lib.rs`) with a thin CLI wrapper (`main.rs`). This design allows the engine to be easily embedded into other applications (e.g., a TCP server) while still providing a standalone CLI tool.
- **Error Handling**: Implements a strong error model using `thiserror` for internal domain errors and `anyhow` for context-rich error propagation at the application level.
- **Streaming Traits**: Abstracted input/output via the `TransactionRecordReader` and `AccountRecordWriter` traits, allowing for future extensions (e.g., reading from TCP streams or writing to a database).

### Concurrency and Scaling
The current `PaymentEngine` is designed as a single-threaded state machine. It is **not thread-safe** by itself (intentional for this library's scope), which avoids the overhead of internal mutexes or complex synchronization.

In a high-concurrency production environment (e.g., thousands of TCP streams), this engine would be scaled using the **Actor Pattern**:
- **Single Writer**: A single task (the "Actor") would own the `PaymentEngine` and its state.
- **Communication via Channels**: Concurrent input streams would send transaction records into a `tokio::sync::mpsc` channel.
- **Sequential Processing**: The Actor task would read records from the channel and process them sequentially, ensuring thread safety without lock contention.
- **Sharding**: For extreme scale, clients could be sharded across multiple Actors based on `ClientId`, allowing for truly parallel processing across CPU cores.

## Testing

The project implements a thorough testing strategy with a total of **30 tests** with 90% overall test coverage, ensuring correctness across all layers:

### Unit Tests (24)
- **Domain Logic**: Validates `Money` arithmetic, comparison, and 4-decimal rounding.
- **Account State**: Comprehensive coverage of deposits, withdrawals, fund holding, releasing, and chargebacks, including strict validation of locked account behavior.
- **Payment Engine**: Tests the high-level coordination of transactions, ensuring duplicate detection, proper dispute state management, and valid state transitions.

### Integration Tests (6)
- **End-to-End Flows**: `test_e2e_full_flow` simulates complex, multi-client scenarios with out-of-order records and full dispute lifecycles.
- **State Transitions**: `test_e2e_dispute_state_transitions` exhaustively tests all valid and invalid dispute operations.
- **Edge Cases**: Dedicated tests for insufficient funds, client mismatches, and duplicate rejection.
- **Data Integrity**: `test_e2e_dispute_amounts_ignored` verifies the system correctly ignores amounts in dispute-related records.
- **Malformed Input**: `test_e2e_malformed_input` validates rounding precision (0-5 places) and graceful handling of invalid/negative rows.
- **CLI Validation**: `test_cli_integration` runs the final binary with real CSV files to verify the command-line interface.

Run the test suite with:
```bash
# run tests
cargo test

# run tests with coverage report
cargo llvm-cov test --html --open
```

## Implementation Assumptions

1.  **Transaction Record Inputs**: The payment engine will ignore invalid input records and log them, and then keep processing.
2.  **Duplicate Transactions**: If a transaction ID (tx) for a deposit or withdrawal has already been processed, the system treats it as a duplicate and returns an error to ensure consistency.
3.  **Dispute Client Mismatch**: A dispute is only valid if the `client_id` in the dispute record matches the `client_id` of the original transaction.
4.  **Account Locking**: Once an account is locked due to a chargeback, all subsequent deposits and withdrawals for that client are rejected.
5.  **Transaction Chronology**: Transactions are assumed to occur chronologically as they appear in the file.
6.  **Dispute Amounts**: For dispute, resolve, and chargeback records, the `amount` field is ignored. The system uses the original transaction's amount.

## Declaration of AI Tool Usage

Used AI coding assistant for:
- Initial unit tests and integration tests scaffolding.
- Generate decriptions and comments in integration tests.
- Suggest a better naming for structs and traits.
- Added rustdoc in PaymentEngine.
- Generate README.md for the project.