pub fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

fn byte_index_at_utf16(text: &str, offset: usize) -> Option<usize> {
    let mut units = 0;
    for (index, character) in text.char_indices() {
        if units == offset {
            return Some(index);
        }
        units += character.len_utf16();
        if units > offset {
            return None;
        }
    }
    (units == offset).then_some(text.len())
}

pub fn text_segments<'a>(text: &'a str, offsets: &[usize]) -> Option<Vec<&'a str>> {
    let mut segments = Vec::with_capacity(offsets.len() + 1);
    let mut start = 0;
    let mut previous = None;
    for offset in offsets {
        let byte = byte_index_at_utf16(text, *offset)?;
        if byte < start || previous.is_some_and(|value| *offset < value) {
            return None;
        }
        segments.push(&text[start..byte]);
        start = byte;
        previous = Some(*offset);
    }
    segments.push(&text[start..]);
    Some(segments)
}

pub fn validate_image_offsets(content: &str, image_count: usize, offsets: &[usize]) -> bool {
    if offsets.is_empty() {
        return true;
    }
    offsets.len() == image_count && text_segments(content, offsets).is_some()
}
