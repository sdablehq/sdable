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
