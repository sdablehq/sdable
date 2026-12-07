use sdable_core::{ProjectId, project_storage::ProjectDatabase};
use std::{error::Error, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let path = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("expected output database path")?,
    );
    ProjectDatabase::create(&path, &ProjectId::from("layout-probe".to_owned()))?;
    Ok(())
}
