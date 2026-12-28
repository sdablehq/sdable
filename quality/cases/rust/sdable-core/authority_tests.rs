#![cfg(test)]
use super::*;

fn project() -> ProjectId {
    ProjectId::from("project:test".to_string())
}

fn definition_documents() -> DefinitionDocuments {
    DefinitionDocuments {
        references: Vec::new(),
        files: Vec::new(),
        contexts: Vec::new(),
        proposal: "# Proposal".into(),
        specs: Vec::new(),
        design: "# Design".into(),
        tasks: "# Tasks".into(),
    }
}

#[path = "authority_tests/context_changes.rs"]
mod context_changes;
#[path = "authority_tests/definition_lifecycle.rs"]
mod definition_lifecycle;
#[path = "authority_tests/execution_lifecycle.rs"]
mod execution_lifecycle;
#[path = "authority_tests/material_revision.rs"]
mod material_revision;
#[path = "authority_tests/persistence.rs"]
mod persistence;

#[path = "authority_tests/change_deletion.rs"]
mod change_deletion;

#[path = "authority_tests/temporal.rs"]
mod temporal;

#[path = "authority_tests/definition_freshness.rs"]
mod definition_freshness;
