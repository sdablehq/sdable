#![cfg(test)]
use super::*;

#[test]
fn save_preparation_is_observed_before_owner_allocation_and_tail_before_cleanup() {
    use crate::commands::definition_materials::DefinitionSteps;
    use std::cell::RefCell;
    struct Phases<'a> {
        source: &'a Path,
        workspace: RefCell<Option<PathBuf>>,
        events: RefCell<Vec<String>>,
    }
    impl DefinitionSteps for Phases<'_> {
        fn run<T>(
            &self,
            _key: &str,
            work: impl FnOnce() -> Result<T, ErrorInput>,
        ) -> Result<T, ErrorInput> {
            work()
        }
        fn begin(&self, key: &str) -> Result<(), ErrorInput> {
            if key == "prepareWorkspace" {
                assert!(
                    !self.source.join(".sdable/runtime/definition").exists(),
                    "begin precedes owner/lease/worktree setup"
                );
            } else {
                assert_eq!(key, "finish");
                assert!(
                    self.workspace.borrow().as_ref().unwrap().is_dir(),
                    "tail begins before actual cleanup"
                );
            }
            self.events.borrow_mut().push(format!("begin:{key}"));
            Ok(())
        }
        fn end(&self, key: &str) -> Result<(), ErrorInput> {
            self.events.borrow_mut().push(format!("end:{key}"));
            Ok(())
        }
    }
    let (root, commit) = repository();
    let phases = Phases {
        source: root.path(),
        workspace: RefCell::new(None),
        events: RefCell::new(vec![]),
    };
    with_material_and_steps(
        &test_git(),
        root.path(),
        "change:phases",
        &commit,
        "HEAD",
        &phases,
        |_, workspace, _executor| {
            assert_eq!(&*phases.events.borrow(), &["begin:prepareWorkspace"]);
            assert_eq!(git(workspace, &["rev-parse", "HEAD"]), commit);
            sdable_core::openspec::OpenSpecCatalog::read_baseline(workspace)
                .map_err(ErrorInput::source)?;
            phases.end("prepareWorkspace")?;
            *phases.workspace.borrow_mut() = Some(workspace.to_owned());
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(
        &*phases.events.borrow(),
        &[
            "begin:prepareWorkspace",
            "end:prepareWorkspace",
            "begin:finish"
        ]
    );
    assert!(!phases.workspace.borrow().as_ref().unwrap().exists());
}

#[test]
fn failed_worktree_preparation_retains_started_phase_and_never_announces_settlement() {
    use crate::commands::definition_materials::DefinitionSteps;
    use std::cell::RefCell;
    struct Phases(RefCell<Vec<String>>);
    impl DefinitionSteps for Phases {
        fn run<T>(
            &self,
            _key: &str,
            work: impl FnOnce() -> Result<T, ErrorInput>,
        ) -> Result<T, ErrorInput> {
            work()
        }
        fn begin(&self, key: &str) -> Result<(), ErrorInput> {
            self.0.borrow_mut().push(format!("begin:{key}"));
            Ok(())
        }
        fn end(&self, key: &str) -> Result<(), ErrorInput> {
            self.0.borrow_mut().push(format!("end:{key}"));
            Ok(())
        }
    }
    let (root, _commit) = repository();
    let phases = Phases(RefCell::new(vec![]));
    let entered = std::cell::Cell::new(false);
    let outcome = with_material_outcome_and_steps(
        &test_git(),
        root.path(),
        "change:bad-commit",
        &"f".repeat(40),
        "HEAD",
        &phases,
        |_, _, _| {
            entered.set(true);
            Ok(())
        },
    );
    assert!(outcome.operation.is_err());
    assert!(outcome.cleanup.is_ok());
    assert!(!entered.get());
    assert_eq!(&*phases.0.borrow(), &["begin:prepareWorkspace"]);
    assert!(outcome.into_result().is_err());
}
