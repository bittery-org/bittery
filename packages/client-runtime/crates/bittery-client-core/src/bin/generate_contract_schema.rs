//! Prints the schema of the contract that the first argument names.
fn main() {
    let contract = std::env::args().nth(1).expect("the name of a contract");
    if contract == "import-limits" {
        println!("{}", bittery_client_core::import_limits());
        return;
    }
    let schema = bittery_client_core::contract_schema(&contract);
    let schema = serde_json::to_string_pretty(&schema).expect("a schema is JSON");
    println!("{schema}");
}
