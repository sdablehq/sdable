#![cfg(test)]
#![cfg(unix)]
use super::*;
use sdable_core::managed_storage::WriterLease;
use std::{
    os::unix::{ffi::OsStrExt, fs::OpenOptionsExt},
    time::Duration,
};

#[test]
fn dropped_install_wait_keeps_use_and_writer_leases_until_success_or_failure_settles() {
    tauri::async_runtime::block_on(async {
        for fail_download in [false, true] {
            let root = tempfile::tempdir().unwrap();
            let mut owner = fixture(root.path());
            let (tasks, failures) = crate::managed_component_delivery::tests::task_owner();
            owner.delivery_tasks = Some(tasks.clone());
            let catalog = fs::read(root.path().join("catalog.json")).unwrap();
            let archive_path = root.path().join("source.tar.gz");
            let archive = fs::read(&archive_path).unwrap();
            if fail_download {
                fs::write(&archive_path, b"bad").unwrap();
            }
            let fifo = root.path().join("catalog-pause");
            let path = std::ffi::CString::new(fifo.as_os_str().as_bytes()).unwrap();
            assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
            owner.catalog_url = Some(format!("file://{}", fifo.display()));
            let worker = owner.clone();
            let guard = use_guard(&owner);
            let waiter = tokio::spawn(async move { worker.install(guard).await });
            let mut release = tokio::time::timeout(Duration::from_secs(10), async {
                loop {
                    match fs::OpenOptions::new()
                        .write(true)
                        .custom_flags(libc::O_NONBLOCK)
                        .open(&fifo)
                    {
                        Ok(file) => break file,
                        Err(error) if error.raw_os_error() == Some(libc::ENXIO) => {
                            tokio::time::sleep(Duration::from_millis(5)).await
                        }
                        Err(error) => panic!("could not release fixture Catalog: {error}"),
                    }
                }
            })
            .await
            .unwrap();
            waiter.abort();
            assert!(waiter.await.unwrap_err().is_cancelled());
            let registry = crate::preview_bundle::PreviewBundleRegistry::from_configuration(
                owner.root.with_extension("bundle-use"),
                crate::application_configuration::test_preview_configuration(),
            );
            assert!(registry.service_guard(true).is_err());
            assert!(
                tasks
                    .supervisor
                    .finish_work(Duration::from_millis(20))
                    .await
                    .is_err()
            );
            assert!(WriterLease::try_acquire(&owner.root.join("installation")).is_err());
            std::io::Write::write_all(&mut release, &catalog).unwrap();
            drop(release);
            tasks
                .supervisor
                .finish_work(Duration::from_secs(10))
                .await
                .unwrap();
            drop(registry.service_guard(true).unwrap());
            drop(WriterLease::try_acquire(&owner.root.join("installation")).unwrap());
            assert_eq!(failures.lock().unwrap().len(), usize::from(fail_download));
            assert_eq!(
                owner.report_status(false, false).await.unwrap().ready,
                !fail_download
            );
            if fail_download {
                fs::write(&archive_path, archive).unwrap();
                owner.catalog_url = Some(format!(
                    "file://{}",
                    root.path().join("catalog.json").display()
                ));
                assert!(owner.install(use_guard(&owner)).await.unwrap().ready);
            }
        }
    });
}
