use url::{Host, Url};

pub(crate) fn attr_allowed(name: &str, raw: &str, local: bool) -> bool {
    let name = name.to_ascii_lowercase();
    if name.starts_with("on") || name == "srcdoc" {
        return false;
    }
    if !matches!(
        name.as_str(),
        "href" | "xlink:href" | "src" | "poster" | "action" | "formaction"
    ) {
        return true;
    }
    if raw
        .bytes()
        .any(|byte| byte.is_ascii_control() || byte == b'\\')
    {
        return false;
    }
    let value = js_trim(raw);
    if value.is_empty() || value.starts_with("//") {
        return false;
    }

    let first_segment = value.split(['/', '?', '#']).next().unwrap_or_default();
    let Some((scheme, _)) = first_segment.split_once(':') else {
        return true;
    };
    let rest = &value[scheme.len() + 1..];
    match scheme.to_ascii_lowercase().as_str() {
        "https" | "http" => {
            if !rest.strip_prefix("//").is_some_and(|authority| {
                !authority.is_empty() && !authority.starts_with(['/', '?', '#'])
            }) {
                return false;
            }
            let Ok(url) = Url::parse(value) else {
                return false;
            };
            match (url.scheme(), url.host()) {
                ("https", Some(_)) => true,
                ("http", Some(host)) => local && is_local_host(host),
                _ => false,
            }
        }
        "mailto" | "tel" => {
            matches!(name.as_str(), "href" | "xlink:href") && !js_trim(rest).is_empty()
        }
        "data" => matches!(name.as_str(), "src" | "poster") && raster_image(rest),
        _ => false,
    }
}

fn js_trim(value: &str) -> &str {
    value.trim_matches(|ch: char| (ch.is_whitespace() && ch != '\u{85}') || ch == '\u{feff}')
}

fn is_local_host(host: Host<&str>) -> bool {
    match host {
        Host::Domain(host) => host == "localhost" || host.ends_with(".localhost"),
        Host::Ipv4(host) => host.octets() == [127, 0, 0, 1],
        Host::Ipv6(host) => host.is_loopback(),
    }
}

fn raster_image(value: &str) -> bool {
    let Some((mime, _)) = value.split_once(';') else {
        return false;
    };
    matches!(
        mime.to_ascii_lowercase().as_str(),
        "image/png"
            | "image/jpeg"
            | "image/jpg"
            | "image/gif"
            | "image/webp"
            | "image/avif"
            | "image/bmp"
            | "image/x-icon"
    )
}

#[cfg(test)]
mod tests {
    use super::attr_allowed;

    #[test]
    fn matches_all_47_js_url_security_checks() {
        // Same inputs and expected results as tests/url-security.test.js.
        for bad in [
            "javascript:alert(1)",
            "JavaScript:alert(1)",
            "java\tscript:alert(1)",
            "java\nscript:alert(1)",
            "vbscript:msgbox(1)",
            "data:text/html,<script>alert(1)</script>",
            "data:image/svg+xml,<svg onload=alert(1)>",
            "file:///etc/passwd",
            "ftp://cdn.example/a.jpg",
            "//evil.example/phish",
            "https:evil.example/sin-barras",
        ] {
            for name in ["href", "src"] {
                assert!(!attr_allowed(name, bad, false), "{name} = {bad:?}");
            }
        }

        for (name, value, local, expected) in [
            ("onclick", "alert(1)", false, false),
            ("ONLOAD", "alert(1)", false, false),
            ("srcdoc", "<p>x</p>", false, false),
            ("href", "mailto:hola@myhomly.com", false, true),
            ("href", "tel:+584141234567", false, true),
            ("src", "mailto:hola@myhomly.com", false, false),
            ("src", "tel:+584141234567", false, false),
            ("action", "mailto:hola@myhomly.com", false, false),
            ("src", "data:image/png;base64,AAAA", false, true),
            ("src", "data:image/gif;base64,R0lGODlh", false, true),
            ("href", "data:image/png;base64,AAAA", false, false),
            ("action", "data:image/png;base64,AAAA", false, false),
            ("href", "http://cdn.example/casa", false, false),
            ("src", "http://cdn.example/foto.webp", false, false),
            ("href", "http://cdn.example/casa", true, false),
            ("src", "http://cdn.example/foto.webp", true, false),
            ("src", "http://127.0.0.1:8190/foto.webp", false, false),
            ("src", "http://127.0.0.1:8190/foto.webp", true, true),
            ("href", "http://api.localhost:8190/x", true, true),
            ("href", "https://myhomly.com/inmueble/1", false, true),
            ("src", "https://cdn.myhomly.com/foto.webp", false, true),
            ("href", "/inmueble/1", false, true),
            ("src", "img/foto.webp", false, true),
            ("href", "#contactar", false, true),
            ("data-info", "javascript:texto", false, true),
        ] {
            assert_eq!(
                attr_allowed(name, value, local),
                expected,
                "{name} = {value:?}, local={local}"
            );
        }
    }

    #[test]
    fn checks_the_remaining_url_contexts_and_authorities() {
        for (name, value, local, expected) in [
            ("XLINK:HREF", "TEL:+584141234567", false, true),
            ("xlink:href", "DATA:IMAGE/PNG;base64,AAAA", false, false),
            ("poster", "DATA:IMAGE/WEBP;base64,AAAA", false, true),
            ("poster", "data:image/svg+xml;base64,AAAA", false, false),
            ("formaction", "tel:+584141234567", false, false),
            ("formaction", "https://example.com/submit", false, true),
            ("formaction", "http://[::1]:8080/submit", true, true),
            ("action", "http://[::1]:8080/submit", false, false),
            ("href", "http://localhost.example/x", true, false),
            ("href", "https:///example.com", false, false),
            ("href", "https://example.com:65536/x", false, false),
            ("href", "mailto:   ", false, false),
            ("href", "/a/b:c", false, true),
            ("href", "/a?b=c:d", false, true),
            ("href", "\x7f/path", false, false),
            ("href", "/path\0", false, false),
            ("href", r"\cdn.example", false, false),
            ("SRCDOC", "plain text", false, false),
        ] {
            assert_eq!(
                attr_allowed(name, value, local),
                expected,
                "{name} = {value:?}, local={local}"
            );
        }
    }
}
