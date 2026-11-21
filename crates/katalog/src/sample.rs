//! A sample's code, read from the catalog's own source: the function that draws a sample is the code shown beside
//! it, so what is shown is what runs.

/// The body of the function `name` in `source` — what stands between its `{` and the `}` that closes it at the start
/// of a line —, one indent less, without the closing `.into_any_element()` every sample ends with.
pub fn code_of(source: &str, name: &str) -> String {
    // Lines end the same however the file was saved.
    let source = &source.replace("\r\n", "\n");
    let Some(start) = source.find(&format!("fn {name}(")) else {
        return String::new();
    };
    let Some(open) = source[start..].find("{\n").map(|at| start + at + 2) else {
        return String::new();
    };
    // The `}` at the start of a line closes it — at the file's end too, with no line after it.
    let close = source[open..]
        .find("\n}\n")
        .or_else(|| {
            source[open..]
                .ends_with("\n}")
                .then(|| source.len() - open - 2)
        })
        .map_or(source.len(), |at| open + at + 1);
    let body: Vec<&str> = source[open..close]
        .lines()
        .map(|line| line.strip_prefix(INDENT).unwrap_or(line))
        .collect();
    let body = body.join("\n");
    let body = body.trim_end();
    let body = body.strip_suffix(".into_any_element()").unwrap_or(body);
    body.trim_end().to_string()
}

/// One step of indent in the catalog's source.
const INDENT: &str = "    ";

#[cfg(test)]
mod tests {
    use super::code_of;

    #[test]
    fn a_samples_body_is_its_code() {
        let source = concat!(
            "fn other() {}\n\npub fn key(ctx: &Ctx) -> AnyElement {\n    Key::new(\"a\", \"A\")\n",
            "        .quiet()\n        .into_any_element()\n}\n\nfn next() {\n    1\n}\n",
        );
        assert_eq!(
            code_of(source, "key"),
            "Key::new(\"a\", \"A\")\n    .quiet()"
        );
        assert_eq!(code_of(source, "missing"), "");
        let windows = "fn key(ctx: &Ctx) -> AnyElement {\r\n    Key::new(\"a\", \"A\").into_any_element()\r\n}";
        assert_eq!(
            code_of(windows, "key"),
            "Key::new(\"a\", \"A\")",
            "CRLF, and no line after the last brace"
        );
    }
}
