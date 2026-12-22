//! Strict whitelist HTML sanitizer for on-demand mail viewing.
//! Drops active/executable elements and their subtrees, strips all event handlers,
//! blocks dangerous URI schemes, and blocks remote images by default to prevent tracking pixels.

use tauri::Url;

const MAX_OUTPUT_BYTES: usize = 512 * 1024;
const MAX_NESTING_DEPTH: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SanitizedHtml {
    pub html: String,
    pub blocked_remote_images: usize,
    pub truncated: bool,
}

fn is_drop_content_tag(tag: &str) -> bool {
    matches!(
        tag,
        "script"
            | "style"
            | "iframe"
            | "frame"
            | "frameset"
            | "object"
            | "embed"
            | "applet"
            | "form"
            | "input"
            | "button"
            | "select"
            | "textarea"
            | "option"
            | "optgroup"
            | "svg"
            | "math"
            | "template"
            | "noscript"
            | "head"
            | "title"
            | "meta"
            | "base"
            | "link"
            | "audio"
            | "video"
            | "source"
            | "track"
            | "canvas"
            | "portal"
            | "dialog"
            | "details"
    )
}

fn is_raw_text_drop_tag(tag: &str) -> bool {
    matches!(tag, "script" | "style" | "textarea" | "title" | "noscript")
}

fn is_allowed_tag(tag: &str) -> bool {
    matches!(
        tag,
        "p" | "div"
            | "br"
            | "hr"
            | "blockquote"
            | "pre"
            | "code"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "ul"
            | "ol"
            | "li"
            | "dl"
            | "dt"
            | "dd"
            | "section"
            | "article"
            | "header"
            | "footer"
            | "main"
            | "aside"
            | "figure"
            | "figcaption"
            | "span"
            | "b"
            | "strong"
            | "i"
            | "em"
            | "u"
            | "s"
            | "del"
            | "ins"
            | "sub"
            | "sup"
            | "small"
            | "mark"
            | "abbr"
            | "cite"
            | "q"
            | "bdi"
            | "bdo"
            | "table"
            | "thead"
            | "tbody"
            | "tfoot"
            | "tr"
            | "th"
            | "td"
            | "caption"
            | "colgroup"
            | "col"
            | "a"
            | "img"
    )
}

fn is_void_tag(tag: &str) -> bool {
    matches!(
        tag,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

fn decode_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            if let Some(semi_rel) = bytes[i + 1..].iter().take(12).position(|&b| b == b';') {
                let entity = &input[i + 1..i + 1 + semi_rel];
                let decoded = match entity {
                    "amp" | "AMP" => Some('&'),
                    "lt" | "LT" => Some('<'),
                    "gt" | "GT" => Some('>'),
                    "quot" | "QUOT" => Some('"'),
                    "apos" => Some('\''),
                    "nbsp" => Some('\u{00A0}'),
                    "colon" => Some(':'),
                    "tab" => Some('\t'),
                    "newline" => Some('\n'),
                    _ if entity.starts_with('#') => {
                        let rest = &entity[1..];
                        let num = if let Some(hex) = rest.strip_prefix(['x', 'X']) {
                            u32::from_str_radix(hex, 16).ok()
                        } else {
                            rest.parse::<u32>().ok()
                        };
                        num.and_then(char::from_u32)
                    }
                    _ => None,
                };
                if let Some(ch) = decoded {
                    out.push(ch);
                    i += semi_rel + 2;
                    continue;
                }
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn push_escaped_text(out: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\0' => {}
            _ => out.push(ch),
        }
    }
}

fn push_escaped_attr(out: &mut String, value: &str) {
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\0' => {}
            _ => out.push(ch),
        }
    }
}

fn normalize_url_input(raw: &str) -> String {
    decode_entities(raw)
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_owned()
}

fn sanitize_link_href(raw: &str) -> Option<String> {
    let cleaned = normalize_url_input(raw);
    if cleaned.is_empty() || cleaned.len() > 2048 || cleaned.starts_with("//") {
        return None;
    }
    let url = Url::parse(&cleaned).ok()?;
    match url.scheme() {
        "https" | "http" => {
            if url.host_str().is_none_or(str::is_empty)
                || !url.username().is_empty()
                || url.password().is_some()
            {
                return None;
            }
            Some(url.to_string())
        }
        "mailto" => Some(url.to_string()),
        _ => None,
    }
}

enum ImageDecision {
    Allow(String),
    BlockRemote,
    DropUnsafe,
}

fn evaluate_image_src(raw: &str, allow_remote_images: bool) -> ImageDecision {
    let cleaned = normalize_url_input(raw);
    if cleaned.is_empty() || cleaned.len() > 2048 {
        return ImageDecision::DropUnsafe;
    }
    if cleaned.starts_with("//") {
        return ImageDecision::BlockRemote;
    }
    let Ok(url) = Url::parse(&cleaned) else {
        return ImageDecision::DropUnsafe;
    };
    match url.scheme() {
        "https" => {
            if url.host_str().is_none_or(str::is_empty)
                || !url.username().is_empty()
                || url.password().is_some()
            {
                return ImageDecision::DropUnsafe;
            }
            if allow_remote_images {
                ImageDecision::Allow(url.to_string())
            } else {
                ImageDecision::BlockRemote
            }
        }
        "http" => {
            if url.host_str().is_none_or(str::is_empty) {
                ImageDecision::DropUnsafe
            } else {
                // Never load plaintext remote images; always count as blocked remote content.
                ImageDecision::BlockRemote
            }
        }
        _ => ImageDecision::DropUnsafe,
    }
}

fn parse_attributes(input: &str) -> (Vec<(String, String)>, bool) {
    let mut attrs = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0;
    let mut self_closing = false;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i] == b'/' {
            self_closing = true;
            i += 1;
            continue;
        }
        let name_start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'='
            && bytes[i] != b'/'
        {
            i += 1;
        }
        let name = input[name_start..i].to_ascii_lowercase();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let value = if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let quote = bytes[i];
                i += 1;
                let val_start = i;
                while i < bytes.len() && bytes[i] != quote {
                    i += 1;
                }
                let val = input[val_start..i].to_owned();
                if i < bytes.len() {
                    i += 1;
                }
                val
            } else {
                let val_start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                input[val_start..i].to_owned()
            }
        } else {
            String::new()
        };
        if !name.is_empty() {
            attrs.push((name, value));
        }
    }
    (attrs, self_closing)
}

fn find_tag_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b'>' {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn find_raw_close(input: &str, from: usize, tag: &str) -> Option<(usize, usize)> {
    let bytes = input.as_bytes();
    let tag_bytes = tag.as_bytes();
    let mut i = from;
    while i + 2 + tag_bytes.len() < bytes.len() {
        if bytes[i] == b'<' && bytes[i + 1] == b'/' {
            let end_name = i + 2 + tag_bytes.len();
            if bytes[i + 2..end_name].eq_ignore_ascii_case(tag_bytes)
                && (bytes[end_name].is_ascii_whitespace()
                    || bytes[end_name] == b'>'
                    || bytes[end_name] == b'/')
            {
                if let Some(gt) = bytes[end_name..].iter().position(|&b| b == b'>') {
                    return Some((i, end_name + gt + 1));
                }
            }
        }
        i += 1;
    }
    None
}

/// Strictly sanitizes untrusted HTML using an explicit tag/attribute/protocol whitelist.
pub fn sanitize_html(input: &str, allow_remote_images: bool) -> SanitizedHtml {
    let mut out = String::with_capacity(input.len().min(MAX_OUTPUT_BYTES));
    let mut blocked_remote_images = 0usize;
    let mut truncated = false;
    let mut open_stack: Vec<String> = Vec::new();
    let mut drop_stack: Vec<String> = Vec::new();

    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if out.len() >= MAX_OUTPUT_BYTES {
            truncated = true;
            break;
        }
        if bytes[i] != b'<' {
            let next_lt = bytes[i..]
                .iter()
                .position(|&b| b == b'<')
                .unwrap_or(bytes.len() - i);
            if drop_stack.is_empty() {
                let decoded = decode_entities(&input[i..i + next_lt]);
                let budget = MAX_OUTPUT_BYTES.saturating_sub(out.len());
                if decoded.len() > budget {
                    let mut cut = budget;
                    while cut > 0 && !decoded.is_char_boundary(cut) {
                        cut -= 1;
                    }
                    push_escaped_text(&mut out, &decoded[..cut]);
                    truncated = true;
                    break;
                }
                push_escaped_text(&mut out, &decoded);
            }
            i += next_lt;
            continue;
        }

        // HTML comment: <!-- ... -->
        if input[i..].starts_with("<!--") {
            if let Some(end) = input[i + 4..].find("-->") {
                i += 4 + end + 3;
            } else {
                break;
            }
            continue;
        }
        // DOCTYPE, CDATA, or processing instruction
        if input[i..].starts_with("<!") || input[i..].starts_with("<?") {
            if let Some(gt) = bytes[i + 2..].iter().position(|&b| b == b'>') {
                i += 2 + gt + 1;
            } else {
                break;
            }
            continue;
        }

        let Some(tag_end) = find_tag_end(bytes, i + 1) else {
            // Unclosed `<`: emit escaped text if not dropping
            if drop_stack.is_empty() {
                push_escaped_text(&mut out, &input[i..]);
            }
            break;
        };
        let inner = input[i + 1..tag_end].trim();
        i = tag_end + 1;
        if inner.is_empty() {
            continue;
        }

        if let Some(closing) = inner.strip_prefix('/') {
            let name = closing
                .split(|c: char| c.is_ascii_whitespace() || c == '/')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            if !drop_stack.is_empty() {
                if let Some(pos) = drop_stack.iter().rposition(|t| t == &name) {
                    drop_stack.truncate(pos);
                }
                continue;
            }
            if is_allowed_tag(&name) && !is_void_tag(&name) {
                if let Some(pos) = open_stack.iter().rposition(|t| t == &name) {
                    while open_stack.len() > pos {
                        if let Some(popped) = open_stack.pop() {
                            out.push_str("</");
                            out.push_str(&popped);
                            out.push('>');
                        }
                    }
                }
            }
            continue;
        }

        // Opening tag
        let name_end = inner
            .find(|c: char| c.is_ascii_whitespace() || c == '/')
            .unwrap_or(inner.len());
        let name = inner[..name_end].to_ascii_lowercase();
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            continue;
        }
        let rest = &inner[name_end..];
        let (attrs, self_closing) = parse_attributes(rest);
        let void_or_self = self_closing || is_void_tag(&name);

        if !drop_stack.is_empty() {
            if !void_or_self && is_drop_content_tag(&name) {
                drop_stack.push(name);
            }
            continue;
        }

        if is_drop_content_tag(&name) {
            if !void_or_self {
                if is_raw_text_drop_tag(&name) {
                    if let Some((_, after_close)) = find_raw_close(input, i, &name) {
                        i = after_close;
                    } else {
                        break;
                    }
                } else {
                    drop_stack.push(name);
                }
            }
            continue;
        }

        if !is_allowed_tag(&name) {
            continue;
        }

        if name == "img" {
            let src = attrs
                .iter()
                .find(|(k, _)| k == "src")
                .map(|(_, v)| v.as_str())
                .unwrap_or("");
            match evaluate_image_src(src, allow_remote_images) {
                ImageDecision::Allow(safe_url) => {
                    out.push_str("<img src=\"");
                    push_escaped_attr(&mut out, &safe_url);
                    out.push('"');
                    if let Some((_, alt)) = attrs.iter().find(|(k, _)| k == "alt") {
                        let decoded = decode_entities(alt);
                        out.push_str(" alt=\"");
                        push_escaped_attr(&mut out, &decoded);
                        out.push('"');
                    }
                    for dim in ["width", "height"] {
                        if let Some((_, val)) = attrs.iter().find(|(k, _)| k == dim) {
                            if let Ok(n) = val.trim().parse::<u16>() {
                                if n > 0 && n <= 4096 {
                                    out.push(' ');
                                    out.push_str(dim);
                                    out.push_str("=\"");
                                    out.push_str(&n.to_string());
                                    out.push('"');
                                }
                            }
                        }
                    }
                    out.push_str(" referrerpolicy=\"no-referrer\">");
                }
                ImageDecision::BlockRemote => {
                    blocked_remote_images += 1;
                    out.push_str("<span data-blocked-image=\"true\"></span>");
                }
                ImageDecision::DropUnsafe => {}
            }
            continue;
        }

        if !void_or_self && open_stack.len() >= MAX_NESTING_DEPTH {
            continue;
        }

        out.push('<');
        out.push_str(&name);

        let mut safe_href = None;
        for (k, v) in &attrs {
            match k.as_str() {
                "dir" => {
                    let lowered = v.trim().to_ascii_lowercase();
                    if matches!(lowered.as_str(), "ltr" | "rtl" | "auto") {
                        out.push_str(" dir=\"");
                        out.push_str(&lowered);
                        out.push('"');
                    }
                }
                "lang" => {
                    let cleaned = v.trim();
                    if !cleaned.is_empty()
                        && cleaned.len() <= 32
                        && cleaned
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    {
                        out.push_str(" lang=\"");
                        out.push_str(cleaned);
                        out.push('"');
                    }
                }
                "title" => {
                    let decoded = decode_entities(v);
                    if !decoded.is_empty() && decoded.len() <= 256 {
                        out.push_str(" title=\"");
                        push_escaped_attr(&mut out, &decoded);
                        out.push('"');
                    }
                }
                "href" if name == "a" => {
                    if safe_href.is_none() {
                        safe_href = sanitize_link_href(v);
                    }
                }
                "colspan" | "rowspan" if matches!(name.as_str(), "td" | "th") => {
                    if let Ok(n) = v.trim().parse::<u8>() {
                        if (1..=99).contains(&n) {
                            out.push(' ');
                            out.push_str(k);
                            out.push_str("=\"");
                            out.push_str(&n.to_string());
                            out.push('"');
                        }
                    }
                }
                "align" if matches!(name.as_str(), "td" | "th" | "tr" | "table" | "p") => {
                    let lowered = v.trim().to_ascii_lowercase();
                    if matches!(lowered.as_str(), "left" | "center" | "right") {
                        out.push_str(" align=\"");
                        out.push_str(&lowered);
                        out.push('"');
                    }
                }
                _ => {}
            }
        }
        if let Some(href) = safe_href {
            out.push_str(" href=\"");
            push_escaped_attr(&mut out, &href);
            out.push_str(
                "\" rel=\"noopener noreferrer\" target=\"_blank\" data-external-link=\"true\"",
            );
        }
        out.push('>');
        if !void_or_self {
            open_stack.push(name);
        }
    }

    while let Some(popped) = open_stack.pop() {
        out.push_str("</");
        out.push_str(&popped);
        out.push('>');
    }

    SanitizedHtml {
        html: out,
        blocked_remote_images,
        truncated,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_active_elements_event_handlers_and_dangerous_uris() {
        let dirty = concat!(
            "<html><head><style>body{background:url(https://evil.invalid/track)}</style>",
            "<script>alert('xss')</script></head><body>",
            "<p onclick=\"alert(1)\" style=\"color:red\">Hello <b>World</b></p>",
            "<iframe src=\"https://evil.invalid\">secret</iframe>",
            "<object data=\"https://evil.invalid/x.swf\">obj</object>",
            "<form action=\"https://evil.invalid/steal\"><input name=\"pw\"></form>",
            "<svg onload=\"alert(2)\"><script>bad()</script></svg>",
            "<a href=\"&#106;avascript:alert(3)\">click</a>",
            "<a href=\"java\nscript:alert(4)\">click2</a>",
            "<a href=\"data:text/html,<script>alert(5)</script>\">data</a>",
            "<a href=\"https://example.org/doc?a=1&amp;b=2\">safe</a>",
            "<!-- <script>commented()</script> -->",
            "</body></html>"
        );
        let res = sanitize_html(dirty, false);
        assert!(!res.html.contains("script"));
        assert!(!res.html.contains("alert"));
        assert!(!res.html.contains("onclick"));
        assert!(!res.html.contains("iframe"));
        assert!(!res.html.contains("object"));
        assert!(!res.html.contains("form"));
        assert!(!res.html.contains("style"));
        assert!(!res.html.contains("svg"));
        assert!(!res.html.contains("javascript:"));
        assert!(!res.html.contains("data:text/html"));
        assert!(res.html.contains("<p>Hello <b>World</b></p>"));
        assert!(res
            .html
            .contains("href=\"https://example.org/doc?a=1&amp;b=2\""));
        assert!(res.html.contains("data-external-link=\"true\""));
    }

    #[test]
    fn blocks_remote_images_by_default_and_only_allows_https_when_opted_in() {
        let html = concat!(
            "<p>Body</p>",
            "<img src=\"https://tracker.invalid/pixel.gif\" width=\"1\" height=\"1\" onerror=\"alert(1)\">",
            "<img src=\"http://insecure.invalid/banner.png\">",
            "<img src=\"data:image/svg+xml,<svg onload=alert(1)>\">"
        );
        let blocked = sanitize_html(html, false);
        assert_eq!(blocked.blocked_remote_images, 2);
        assert!(!blocked.html.contains("<img"));
        assert!(!blocked.html.contains("tracker.invalid"));
        assert!(!blocked.html.contains("insecure.invalid"));

        let allowed = sanitize_html(html, true);
        assert_eq!(allowed.blocked_remote_images, 1);
        assert!(allowed
            .html
            .contains("<img src=\"https://tracker.invalid/pixel.gif\" width=\"1\" height=\"1\" referrerpolicy=\"no-referrer\">"));
        assert!(!allowed.html.contains("insecure.invalid"));
        assert!(!allowed.html.contains("onerror"));
        assert!(!allowed.html.contains("data:image"));
    }
}
