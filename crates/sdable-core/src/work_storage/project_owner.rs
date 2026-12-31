use super::records::TABLES;

pub(crate) fn is_work_table(table: &str) -> bool {
    TABLES.contains(&table)
        || matches!(
            table,
            "work_ready_requests"
                | "work_gate_results"
                | "work_gate_sequence"
                | "work_round_workflows"
                | "work_round_blockers"
        )
}
