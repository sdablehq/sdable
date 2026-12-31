#[cfg(test)]
use std::{fs, io};
pub(super) use worktree_git::lfs::*;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_objects_are_verified_and_damage_is_quarantined() {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().canonicalize().unwrap().join("lfs");
        let data = vec![17u8; 8 * 1024 * 1024];
        let ptr = copy_digest(&data[..], io::sink()).unwrap();
        ptr.save(&store, &data[..]).unwrap();
        fs::write(ptr.object(&store, false).unwrap(), b"bad").unwrap();
        assert!(ptr.verified(&store).is_err());
        ptr.save(&store, &data[..]).unwrap();
        assert!(ptr.verified(&store).is_ok());
        assert_eq!(
            fs::read(
                fs::read_dir(store.join("quarantine"))
                    .unwrap()
                    .next()
                    .unwrap()
                    .unwrap()
                    .path()
            )
            .unwrap(),
            b"bad"
        );
        assert!(
            Pointer::parse(
                b"version https://git-lfs.github.com/spec/v1\noid sha256:../bad\nsize 0\n"
            )
            .is_none()
        );
    }
}
