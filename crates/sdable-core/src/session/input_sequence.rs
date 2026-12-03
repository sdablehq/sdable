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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_text_at_utf16_offsets() {
        assert_eq!(text_segments("AB", &[]).unwrap(), vec!["AB"]);
        assert_eq!(text_segments("AB", &[1]).unwrap(), vec!["A", "B"]);
        assert_eq!(
            text_segments("图片", &[0, 2]).unwrap(),
            vec!["", "图片", ""]
        );
        assert_eq!(text_segments("", &[0, 0]).unwrap(), vec!["", "", ""]);
    }

    #[test]
    fn rejects_offsets_outside_grapheme_boundaries() {
        assert!(text_segments("😀", &[1]).is_none());
        assert!(text_segments("ab", &[2, 1]).is_none());
        assert!(text_segments("ab", &[3]).is_none());
    }

    #[test]
    fn validates_complete_image_positions() {
        assert!(validate_image_offsets("AB", 1, &[1]));
        assert!(!validate_image_offsets("AB", 2, &[1]));
        assert!(!validate_image_offsets("AB", 1, &[3]));
        assert!(!validate_image_offsets("AB", 0, &[2]));
        assert!(validate_image_offsets("AB", 1, &[]));
    }
}
