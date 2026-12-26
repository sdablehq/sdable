#![cfg(test)]
use super::*;
use std::fs;

fn sample(format: ImageFormat) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(5, 4)
        .write_to(&mut bytes, format)
        .unwrap();
    bytes.into_inner()
}

#[test]
fn reads_session_relative_sibling_and_absolute_images_by_content() {
    let root = tempfile::tempdir().unwrap();
    let cwd = root.path().join("session");
    fs::create_dir(&cwd).unwrap();
    for format in [
        ImageFormat::Png,
        ImageFormat::Jpeg,
        ImageFormat::Gif,
        ImageFormat::WebP,
    ] {
        let data = sample(format);
        let outside = root.path().join("preview");
        fs::write(&outside, &data).unwrap();
        fs::write(cwd.join("截图 1.png"), &data).unwrap();
        for path in ["截图 1.png", "../preview", outside.to_str().unwrap()] {
            assert_eq!(read_image(&cwd, path).unwrap(), data);
        }
    }
}

#[test]
fn refuses_a_small_file_with_oversize_canvas_dimensions() {
    let root = tempfile::tempdir().unwrap();
    let mut data = sample(ImageFormat::Gif);
    // The logical screen size in a GIF precedes its (much smaller) individual frames.
    data[6..10].copy_from_slice(&[0xff; 4]);
    fs::write(root.path().join("huge.gif"), data).unwrap();
    assert!(read_image(root.path(), "huge.gif").is_err());
}

#[test]
fn refuses_non_images_network_paths_missing_and_oversize_files() {
    let root = tempfile::tempdir().unwrap();
    let cwd = root.path();
    fs::write(cwd.join("text.png"), b"not an image").unwrap();
    fs::write(cwd.join("broken.png"), b"\x89PNG\r\n\x1a\n").unwrap();
    fs::write(cwd.join("vector.svg"), b"<svg/>").unwrap();
    let large = fs::File::create(cwd.join("large.png")).unwrap();
    large.set_len(MAX_BYTES + 1).unwrap();
    for path in [
        ".",
        "missing",
        "text.png",
        "broken.png",
        "vector.svg",
        "large.png",
        "//host/image.png",
        r"\\host\image.png",
        "file://host/a.png",
        "C:relative.png",
        "C://host/file.png",
    ] {
        assert!(read_image(cwd, path).is_err(), "{path}");
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(cwd.join("text.png"), cwd.join("link.png")).unwrap();
        assert!(read_image(cwd, "link.png").is_err());
    }
}
