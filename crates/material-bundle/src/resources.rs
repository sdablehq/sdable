use super::{Encoding, Engine, File, STANDARD, invalid};
use html5ever::tokenizer::{
    BufferQueue, StartTag, Token, TokenSink, TokenSinkResult, Tokenizer, states::RawKind,
};
use pulldown_cmark::{Event, Options, Parser, Tag};
use regex::Regex;
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    io,
    sync::LazyLock,
};

type Files<'a> = BTreeMap<&'a str, &'a File>;

pub fn check_resources(entry: &str, files: &[File]) -> io::Result<()> {
    let index: Files = files
        .iter()
        .map(|file| (file.path.as_str(), file))
        .collect();
    let text = &index
        .get(entry)
        .ok_or_else(|| invalid("Missing document"))?
        .content;
    if entry.to_ascii_lowercase().ends_with(".md") {
        for event in Parser::new_ext(
            text,
            Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS,
        ) {
            if let Event::Start(Tag::Image { dest_url, .. }) = event {
                check_image(&index, entry, &dest_url)?;
            }
        }
        return Ok(());
    }
    let input = BufferQueue::default();
    input.push_back(text.as_str().into());
    let tokenizer = Tokenizer::new(Page::default(), Default::default());
    let _ = tokenizer.feed(&input);
    tokenizer.end();
    let page = tokenizer.sink;
    for url in page.images.into_inner() {
        check_image(&index, entry, &url)?;
    }
    for url in page.sources.into_inner() {
        lookup(&index, entry, &url)?;
    }
    for css in page.styles.into_inner() {
        check_css(&index, entry, &css)?;
    }
    let mut checked = BTreeSet::new();
    for url in page.sheets.into_inner() {
        let sheet = lookup(&index, entry, &url)?;
        if !checked.insert(&sheet.path) {
            continue;
        }
        if sheet.encoding == Some(Encoding::Base64) {
            let bytes = STANDARD
                .decode(&sheet.content)
                .map_err(|_| invalid("Invalid stylesheet"))?;
            check_css(
                &index,
                &sheet.path,
                std::str::from_utf8(&bytes).map_err(|_| invalid("Invalid stylesheet text"))?,
            )?;
        } else {
            check_css(&index, &sheet.path, &sheet.content)?;
        }
    }
    Ok(())
}

fn lookup<'a>(files: &Files<'a>, entry: &str, url: &str) -> io::Result<&'a File> {
    let mut parts: Vec<String> = entry.split('/').map(String::from).collect();
    parts.pop();
    let path = url.trim().split(['?', '#']).next().unwrap_or_default();
    for raw in path.split('/') {
        let piece = percent_encoding::percent_decode_str(raw)
            .decode_utf8()
            .map_err(|_| invalid("Invalid URL encoding"))?;
        match piece.as_ref() {
            "." => (),
            ".." => {
                parts
                    .pop()
                    .ok_or_else(|| invalid("Resource outside the bundle"))?;
            }
            "" => return Err(invalid("Missing or absolute resource URL")),
            segment if segment.contains(['/', ':', '\\']) => {
                return Err(invalid("Expected a bundled resource URL"));
            }
            _ => parts.push(piece.into_owned()),
        }
    }
    files
        .get(parts.join("/").as_str())
        .copied()
        .ok_or_else(|| invalid("Referenced material is missing"))
}

fn check_image(files: &Files<'_>, entry: &str, url: &str) -> io::Result<()> {
    if let Some((kind, body)) = url.split_once(',')
        && kind.starts_with("data:image/")
        && kind.ends_with(";base64")
        && !body.is_empty()
        && STANDARD.decode(body).is_ok()
    {
        return Ok(());
    }
    // Bundlers also emit inline SVG as UTF-8 with percent escapes.
    if let Some((kind, body)) = url.split_once(',')
        && (kind.eq_ignore_ascii_case("data:image/svg+xml")
            || kind.eq_ignore_ascii_case("data:image/svg+xml;charset=utf-8"))
    {
        let text = percent_encoding::percent_decode_str(body)
            .decode_utf8()
            .map_err(|_| invalid("Expected a UTF-8 SVG image"))?;
        if text.trim_start().strip_prefix("<svg").is_some_and(|rest| {
            rest.starts_with('>') || rest.starts_with("/>") || rest.starts_with(char::is_whitespace)
        }) {
            return Ok(());
        }
        return Err(invalid("Expected an inline SVG image"));
    }
    let image = lookup(files, entry, url)?;
    let extension = image
        .path
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !matches!(
        extension.as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" | "avif" | "ico"
    ) || image.content.is_empty()
    {
        return Err(invalid("Image cannot be displayed"));
    }
    Ok(())
}

fn check_css(files: &Files<'_>, entry: &str, css: &str) -> io::Result<()> {
    static REFS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?is)/\*.*?\*/|(@import\b)|url\(\s*(?:"([^"]*)"|'([^']*)'|([^'")]*))\s*\)"#)
            .unwrap()
    });
    for hit in REFS.captures_iter(css) {
        if hit.get(1).is_some() {
            return Err(invalid("Use a bundled stylesheet instead of @import"));
        }
        if let Some(url) = (2..=4).find_map(|n| hit.get(n)).map(|m| m.as_str().trim()) {
            if url.starts_with('#') {
                continue;
            }
            if url.starts_with("data:") {
                check_image(files, entry, url)?;
            } else {
                lookup(files, entry, url)?;
            }
        }
    }
    Ok(())
}

#[derive(Default)]
struct Page {
    images: RefCell<Vec<String>>,
    sources: RefCell<Vec<String>>,
    sheets: RefCell<Vec<String>>,
    styles: RefCell<Vec<String>>,
    style_body: Cell<bool>,
}

impl TokenSink for Page {
    type Handle = ();
    fn process_token(&self, token: Token, _: u64) -> TokenSinkResult<()> {
        match token {
            Token::TagToken(tag) if tag.kind == StartTag => {
                let attr = |name: &str| {
                    tag.attrs
                        .iter()
                        .find(|a| a.name.local.as_ref() == name)
                        .map(|a| a.value.to_string())
                };
                if let Some(style) = attr("style") {
                    self.styles.borrow_mut().push(style)
                }
                if let Some(poster) = attr("poster") {
                    self.images.borrow_mut().push(poster)
                }
                match tag.name.as_ref() {
                    "img" | "image" => {
                        if let Some(src) = attr("src")
                            .or_else(|| attr("href"))
                            .or_else(|| attr("xlink:href"))
                        {
                            self.images.borrow_mut().push(src)
                        }
                    }
                    "script" | "video" | "audio" | "input" | "source" => {
                        if let Some(src) = attr("src") {
                            self.sources.borrow_mut().push(src)
                        }
                        if tag.name.as_ref() == "script" {
                            return TokenSinkResult::RawData(RawKind::ScriptData);
                        }
                    }
                    "link" if attr("rel").is_some_and(|s| s.eq_ignore_ascii_case("stylesheet")) => {
                        self.sheets
                            .borrow_mut()
                            .push(attr("href").unwrap_or_default());
                    }
                    "style" => {
                        self.styles.borrow_mut().push(String::new());
                        self.style_body.set(true);
                        return TokenSinkResult::RawData(RawKind::Rawtext);
                    }
                    "textarea" | "title" => return TokenSinkResult::RawData(RawKind::Rcdata),
                    _ => (),
                }
            }
            Token::TagToken(_) => self.style_body.set(false),
            Token::CharacterTokens(value) if self.style_body.get() => {
                if let Some(style) = self.styles.borrow_mut().last_mut() {
                    style.push_str(&value)
                }
            }
            _ => (),
        }
        TokenSinkResult::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn file(path: &str, content: &str) -> File {
        File {
            path: path.into(),
            content: content.into(),
            encoding: None,
        }
    }

    #[test]
    fn images_are_required_but_navigation_links_and_code_examples_are_not() {
        let report = file(
            "report/read.md",
            "[prototype](sdable-artifact:a)\n\n`![code](none)`\n\n![proof][shot]\n\n[shot]: ../media/A%201.png",
        );
        assert!(check_resources(&report.path, std::slice::from_ref(&report)).is_err());
        let files = [report, file("media/A 1.png", "example")];
        check_resources("report/read.md", &files).unwrap();
    }

    #[test]
    fn encoded_svg_is_a_local_image_but_other_payloads_are_not() {
        let check = |url: &str| {
            check_resources(
                "index.html",
                &[file(
                    "index.html",
                    &format!("<style>a{{background:url('{url}')}}</style>"),
                )],
            )
        };
        check("data:image/svg+xml,%3Csvg%20viewBox=%220%200%201%201%22%3E%3C/svg%3E").unwrap();
        check(r#"data:image/svg+xml,<svg xmlns="http://www.w3.org/2000/svg">%0A</svg>"#).unwrap();
        assert!(check("data:text/html,%3Csvg/%3E").is_err());
        assert!(check("data:image/svg+xml,%3Cscript%3E").is_err());
        assert!(check("https://example.invalid/icon.svg").is_err());
    }

    #[test]
    fn scripts_styles_and_nested_images_resolve_offline() {
        let page = file(
            "index.html",
            "<link rel=stylesheet href=css/site.css><script src=app.js></script><script>let demo='<img src=missing>'</script>",
        );
        let mut files = vec![
            page,
            file("app.js", "run()"),
            file("css/site.css", "body{background:url('../logo.png')}"),
        ];
        assert!(check_resources("index.html", &files).is_err());
        files.push(file("logo.png", "example"));
        check_resources("index.html", &files).unwrap();
        for html in [
            "<script src=//example.org/a></script>",
            "<img src=https://example.org/a>",
            "<style>p{background:url(bad)}</style>",
            "<img src=../logo.png>",
        ] {
            files[0] = file("index.html", html);
            assert!(check_resources("index.html", &files).is_err());
        }
    }
}
