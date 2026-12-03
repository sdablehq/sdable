#[path = "../host/src/agents/tool_contract.rs"]
mod tool_contract;
fn main() {
    print!("{}", tool_contract::typescript());
}
