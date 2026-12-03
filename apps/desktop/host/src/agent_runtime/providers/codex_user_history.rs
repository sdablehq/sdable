use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use sdable_core::session::utf16_len;

const MARKER_OPEN: &str = "[@image](";

struct Marker {
    original_start: usize,
    original_end: usize,
    clean_offset: usize,
    image: String,
}

pub(super) fn expand(
    text: String,
    images: Vec<String>,
    image_offsets: &[usize],
) -> (String, Vec<String>, Vec<usize>) {
    let mut markers = Vec::new();
    let mut clean = String::with_capacity(text.len());
    let mut cursor = 0;
    let mut text_start = 0;
    let mut original_utf16 = 0;
    let mut clean_utf16 = 0;
    while let Some(relative) = text[cursor..].find(MARKER_OPEN) {
        let marker_start = cursor + relative;
        let target_start = marker_start + MARKER_OPEN.len();
        let Some(target_end) = text[target_start..].find(')') else {
            break;
        };
        let marker_end = target_start + target_end + 1;
        cursor = marker_end;
        let Some((mime_type, data)) =
            embedded_image(&text[target_start..target_start + target_end])
        else {
            continue;
        };
        let prefix = &text[text_start..marker_start];
        clean.push_str(prefix);
        original_utf16 += utf16_len(prefix);
        clean_utf16 += utf16_len(prefix);
        let marker_text = &text[marker_start..marker_end];
        markers.push(Marker {
            original_start: original_utf16,
            original_end: original_utf16 + utf16_len(marker_text),
            clean_offset: clean_utf16,
            image: format!("data:{mime_type};base64,{data}"),
        });
        original_utf16 += utf16_len(marker_text);
        text_start = marker_end;
    }
    if markers.is_empty() {
        return (text, images, image_offsets.to_vec());
    }
    clean.push_str(&text[text_start..]);

    if images.len() != image_offsets.len() {
        let mut expanded = markers
            .into_iter()
            .map(|marker| marker.image)
            .collect::<Vec<_>>();
        expanded.extend(images);
        return (clean, expanded, Vec::new());
    }

    let mut entries = images
        .into_iter()
        .zip(image_offsets.iter().copied())
        .map(|(image, offset)| (offset, map_offset(offset, &markers), image))
        .collect::<Vec<_>>();
    entries.extend(
        markers
            .into_iter()
            .map(|marker| (marker.original_start, marker.clean_offset, marker.image)),
    );
    entries.sort_by_key(|(original, _, _)| *original);
    let (images, offsets) = entries
        .into_iter()
        .map(|(_, offset, image)| (image, offset))
        .unzip();
    (clean, images, offsets)
}

fn map_offset(offset: usize, markers: &[Marker]) -> usize {
    let mut removed = 0;
    for marker in markers {
        if offset < marker.original_start {
            break;
        }
        if offset < marker.original_end {
            return marker.clean_offset;
        }
        removed += marker.original_end - marker.original_start;
    }
    offset - removed
}

fn embedded_image(target: &str) -> Option<(&str, &str)> {
    let (scheme, payload) = target.split_once(':')?;
    if !scheme.eq_ignore_ascii_case("data") {
        return None;
    }
    let (metadata, data) = payload.split_once(',')?;
    let (mime_type, encoding) = metadata.split_once(';')?;
    if !encoding.eq_ignore_ascii_case("base64") || data.is_empty() {
        return None;
    }
    if !mime_type
        .get(.."image/".len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("image/"))
        || mime_type.len() == "image/".len()
    {
        return None;
    }
    BASE64.decode(data).ok()?;
    Some((mime_type, data))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &str = "data:image/png;base64,aGVsbG8=";

    fn expand_text(text: &str) -> (String, Vec<String>, Vec<usize>) {
        expand(text.to_owned(), Vec::new(), &[])
    }

    #[test]
    fn complete_markers_expand_in_place_with_original_mime_and_data() {
        let text = format!("A 🟢 [@image]({PNG}) B [@image](data:image/jpeg;base64,d29ybGQ=)");
        let (clean, images, offsets) = expand_text(&text);
        assert_eq!(clean, "A 🟢  B ");
        assert_eq!(
            images,
            [
                "data:image/png;base64,aGVsbG8=",
                "data:image/jpeg;base64,d29ybGQ=",
            ]
        );
        assert_eq!(offsets, [5, 8]);
    }

    #[test]
    fn a_single_or_adjacent_markers_each_produce_one_image() {
        assert_eq!(
            expand_text(&format!("[@image]({PNG})")),
            (String::new(), vec![PNG.to_owned()], vec![0])
        );
        assert_eq!(
            expand_text(&format!("A[@image]({PNG})B[@image]({PNG})C")),
            (
                "ABC".into(),
                vec![PNG.to_owned(), PNG.to_owned()],
                vec![1, 2]
            )
        );
        assert_eq!(
            expand_text("[@image](DATA:IMAGE/PNG;BASE64,aGVsbG8=)"),
            (
                String::new(),
                vec!["data:IMAGE/PNG;base64,aGVsbG8=".to_owned()],
                vec![0]
            )
        );
    }

    #[test]
    fn invalid_references_stay_literal() {
        let text = format!(
            "A [@image](http://example.test/a.png) [@image]() [@image](file:///tmp/a.png) [@image](data:image/png;base64,%%%) [@image](data:text/plain;base64,aGVsbG8=) B"
        );
        assert_eq!(expand_text(&text), (text.clone(), Vec::new(), Vec::new()));
    }

    #[test]
    fn valid_marker_next_to_invalid_references_keeps_the_unconverted_text() {
        let text = format!("A [@image](http://example.test/a.png) [@image]({PNG}) B");
        let (clean, images, offsets) = expand_text(&text);
        assert_eq!(clean, "A [@image](http://example.test/a.png)  B");
        assert_eq!(images, [PNG]);
        assert_eq!(
            &clean[..offsets[0]],
            "A [@image](http://example.test/a.png) "
        );
    }

    #[test]
    fn typed_images_keep_their_original_order_around_markers() {
        let text = format!("A [@image]({PNG}) B");
        let typed_after = utf16_len(&text);
        let (clean, images, offsets) = expand(
            text,
            vec!["typed-before".into(), "typed-after".into()],
            &[0, typed_after],
        );
        assert_eq!(clean, "A  B");
        assert_eq!(images, ["typed-before", PNG, "typed-after"]);
        assert_eq!(offsets, [0, 2, 4]);
    }

    #[test]
    fn unpositioned_typed_images_fall_back_to_a_grouped_projection() {
        let text = format!("A [@image]({PNG}) B");
        let (clean, images, offsets) = expand(text, vec!["typed".into()], &[]);
        assert_eq!(clean, "A  B");
        assert_eq!(images, [PNG, "typed"]);
        assert!(offsets.is_empty());
    }

    #[test]
    fn plain_text_is_returned_untouched() {
        let text = "ordinary [link](file:///tmp/a.png) and ![image](https://example.test/b.png)";
        assert_eq!(expand_text(text), (text.into(), Vec::new(), Vec::new()));
    }
}
