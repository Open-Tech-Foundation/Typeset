//! A small, strict JSON reader (RFC 8259) with limits.
//!
//! It reads the whole input into a [`Value`], which `convert` turns into
//! nodes. Input size, nesting and the number of values are all bounded, so
//! memory is bounded whatever the input, and it keeps open containers on a
//! heap stack, so call-stack use does not grow with nesting. Duplicate keys,
//! lone surrogates and numbers outside `f64` are errors.

use crate::error::Error;
use crate::limits::{Limit, Limits};

/// A JSON value. Objects keep their keys in order.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Value {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}

impl Value {
    /// The value's kind, for messages: "a string", "an object".
    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Bool(_) => "a boolean",
            Self::Number(_) => "a number",
            Self::String(_) => "a string",
            Self::Array(_) => "an array",
            Self::Object(_) => "an object",
        }
    }
}

/// How deep JSON may nest for a tree `depth` deep: each level of the tree is
/// an object in a `children` array, and a `style` object adds one more.
pub(crate) fn max_nesting(limits: &Limits) -> usize {
    limits.effective_depth().saturating_mul(2).saturating_add(1)
}

/// Reads `input` as one JSON value.
pub(crate) fn parse(input: &[u8], limits: &Limits) -> Result<Value, Error> {
    if input.len() > limits.max_input_bytes {
        return Err(Error::limit_exceeded(
            Limit::InputBytes,
            limits.max_input_bytes,
        ));
    }
    let text = std::str::from_utf8(input)
        .map_err(|e| Error::invalid(format!("JSON: not UTF-8 at byte {}", e.valid_up_to())))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut parser = Parser {
        text,
        bytes: text.as_bytes(),
        pos: 0,
        values: 0,
        limits,
        max_nesting: max_nesting(limits),
    };
    let value = parser.value()?;
    parser.skip_whitespace();
    if parser.pos < parser.bytes.len() {
        return Err(parser.error("unexpected text after the JSON value"));
    }
    Ok(value)
}

/// A container still being read.
enum Open {
    Array(Vec<Value>),
    Object {
        entries: Vec<(String, Value)>,
        /// The key whose value comes next.
        key: String,
        /// Where the object starts, for errors.
        start: usize,
    },
}

struct Parser<'a> {
    text: &'a str,
    bytes: &'a [u8],
    pos: usize,
    values: usize,
    limits: &'a Limits,
    max_nesting: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    /// An invalid-JSON error at the current position.
    fn error(&self, message: &str) -> Error {
        let before = self.text.get(..self.pos).unwrap_or("");
        let line = before.matches('\n').count() + 1;
        let column = before
            .rsplit('\n')
            .next()
            .map_or(0, |line| line.chars().count())
            + 1;
        Error::invalid(format!("JSON: {message} at line {line}, column {column}"))
    }

    fn expect(&mut self, byte: u8, message: &str) -> Result<(), Error> {
        if self.peek() == Some(byte) {
            self.pos += 1;
            Ok(())
        } else {
            Err(self.error(message))
        }
    }

    /// One value, read with an explicit stack of open containers: nesting
    /// costs heap, bounded by the limits, never call stack.
    fn value(&mut self) -> Result<Value, Error> {
        let mut open: Vec<Open> = Vec::new();
        loop {
            // Read the start of a value: a scalar, an empty container, or a
            // container left open on the stack.
            self.skip_whitespace();
            self.count_value()?;
            let mut done = match self.peek() {
                Some(b'{') => {
                    self.enter(open.len() + 1)?;
                    let start = self.pos;
                    self.pos += 1;
                    self.skip_whitespace();
                    if self.peek() == Some(b'}') {
                        self.pos += 1;
                        Value::Object(Vec::new())
                    } else {
                        let key = self.key()?;
                        open.push(Open::Object {
                            entries: Vec::new(),
                            key,
                            start,
                        });
                        continue;
                    }
                }
                Some(b'[') => {
                    self.enter(open.len() + 1)?;
                    self.pos += 1;
                    self.skip_whitespace();
                    if self.peek() == Some(b']') {
                        self.pos += 1;
                        Value::Array(Vec::new())
                    } else {
                        open.push(Open::Array(Vec::new()));
                        continue;
                    }
                }
                Some(b'"') => Value::String(self.string()?),
                Some(b't') => self.literal("true", Value::Bool(true))?,
                Some(b'f') => self.literal("false", Value::Bool(false))?,
                Some(b'n') => self.literal("null", Value::Null)?,
                Some(b'-' | b'0'..=b'9') => self.number()?,
                Some(_) => return Err(self.error("expected a value")),
                None => return Err(self.error("unexpected end of input")),
            };
            // Hand the finished value to its container, closing containers
            // as they end, until one wants another value.
            loop {
                let Some(container) = open.last_mut() else {
                    return Ok(done);
                };
                self.skip_whitespace();
                match container {
                    Open::Array(items) => {
                        items.push(done);
                        match self.peek() {
                            Some(b',') => {
                                self.pos += 1;
                                break;
                            }
                            Some(b']') => self.pos += 1,
                            _ => return Err(self.error("expected ',' or ']'")),
                        }
                    }
                    Open::Object { entries, key, .. } => {
                        entries.push((std::mem::take(key), done));
                        match self.peek() {
                            Some(b',') => {
                                self.pos += 1;
                                *key = self.key()?;
                                break;
                            }
                            Some(b'}') => self.pos += 1,
                            _ => return Err(self.error("expected ',' or '}'")),
                        }
                    }
                }
                done = match open.pop() {
                    Some(Open::Array(items)) => Value::Array(items),
                    Some(Open::Object { entries, start, .. }) => self.object(entries, start)?,
                    None => return Err(self.error("broken nesting")),
                };
            }
        }
    }

    fn count_value(&mut self) -> Result<(), Error> {
        self.values += 1;
        if self.values > self.limits.max_json_values {
            return Err(Error::limit_exceeded(
                Limit::JsonValues,
                self.limits.max_json_values,
            ));
        }
        Ok(())
    }

    fn enter(&self, depth: usize) -> Result<(), Error> {
        if depth > self.max_nesting {
            return Err(Error::limit_exceeded(Limit::Depth, self.limits.max_depth));
        }
        Ok(())
    }

    fn literal(&mut self, word: &str, value: Value) -> Result<Value, Error> {
        let end = self.pos + word.len();
        if self.bytes.get(self.pos..end) == Some(word.as_bytes()) {
            self.pos = end;
            Ok(value)
        } else {
            Err(self.error("expected a value"))
        }
    }

    /// An object key and its colon.
    fn key(&mut self) -> Result<String, Error> {
        self.skip_whitespace();
        if self.peek() != Some(b'"') {
            return Err(self.error("expected a string key"));
        }
        let key = self.string()?;
        self.skip_whitespace();
        self.expect(b':', "expected ':'")?;
        Ok(key)
    }

    /// A finished object, refused if a key appears twice. Sorting makes a
    /// large object cost n log n.
    fn object(&mut self, entries: Vec<(String, Value)>, start: usize) -> Result<Value, Error> {
        let mut keys: Vec<&str> = entries.iter().map(|(key, _)| key.as_str()).collect();
        keys.sort_unstable();
        if let Some(pair) = keys.windows(2).find(|pair| pair.first() == pair.get(1)) {
            let key = pair.first().copied().unwrap_or_default().to_owned();
            self.pos = start;
            return Err(self.error(&format!("key \"{key}\" appears twice in the object")));
        }
        Ok(Value::Object(entries))
    }

    fn string(&mut self) -> Result<String, Error> {
        self.pos += 1;
        let mut out = String::new();
        loop {
            let start = self.pos;
            while matches!(self.peek(), Some(byte) if byte != b'"' && byte != b'\\' && byte >= 0x20)
            {
                self.pos += 1;
            }
            // Both ends are at ASCII bytes, so this is always a char boundary.
            let run = self
                .text
                .get(start..self.pos)
                .ok_or_else(|| self.error("broken string"))?;
            out.push_str(run);
            match self.peek() {
                Some(b'"') => {
                    self.pos += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    self.pos += 1;
                    out.push(self.escape()?);
                }
                Some(_) => return Err(self.error("control character in a string")),
                None => return Err(self.error("unterminated string")),
            }
        }
    }

    fn escape(&mut self) -> Result<char, Error> {
        let byte = self.peek();
        self.pos += 1;
        Ok(match byte {
            Some(b'"') => '"',
            Some(b'\\') => '\\',
            Some(b'/') => '/',
            Some(b'b') => '\u{8}',
            Some(b'f') => '\u{c}',
            Some(b'n') => '\n',
            Some(b'r') => '\r',
            Some(b't') => '\t',
            Some(b'u') => {
                let unit = self.hex4()?;
                let code = match unit {
                    0xD800..=0xDBFF => {
                        if self.bytes.get(self.pos..self.pos + 2) != Some(b"\\u") {
                            return Err(self.error("lone surrogate in a string"));
                        }
                        self.pos += 2;
                        let low = self.hex4()?;
                        if !(0xDC00..=0xDFFF).contains(&low) {
                            return Err(self.error("lone surrogate in a string"));
                        }
                        0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00)
                    }
                    0xDC00..=0xDFFF => return Err(self.error("lone surrogate in a string")),
                    _ => unit,
                };
                char::from_u32(code).ok_or_else(|| self.error("bad \\u escape"))?
            }
            _ => {
                self.pos -= 1;
                return Err(self.error("bad escape in a string"));
            }
        })
    }

    fn hex4(&mut self) -> Result<u32, Error> {
        let digits = self
            .bytes
            .get(self.pos..self.pos + 4)
            .filter(|digits| digits.iter().all(u8::is_ascii_hexdigit))
            .ok_or_else(|| self.error("bad \\u escape"))?;
        let mut value = 0;
        for &digit in digits {
            // `is_ascii_hexdigit` held, so `to_digit` cannot fail.
            value = value * 16 + char::from(digit).to_digit(16).unwrap_or(0);
        }
        self.pos += 4;
        Ok(value)
    }

    fn digits(&mut self) -> usize {
        let start = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        self.pos - start
    }

    fn number(&mut self) -> Result<Value, Error> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                self.digits();
            }
            _ => return Err(self.error("bad number")),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if self.digits() == 0 {
                return Err(self.error("bad number"));
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if self.digits() == 0 {
                return Err(self.error("bad number"));
            }
        }
        let number = self
            .text
            .get(start..self.pos)
            .and_then(|text| text.parse::<f64>().ok())
            .filter(|number| number.is_finite());
        match number {
            Some(number) => Ok(Value::Number(number)),
            None => {
                self.pos = start;
                Err(self.error("number out of range"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorCode;

    fn read(input: &str) -> Result<Value, Error> {
        parse(input.as_bytes(), &Limits::default())
    }

    fn message(input: &str) -> String {
        read(input).unwrap_err().to_string()
    }

    #[test]
    fn scalars() {
        assert_eq!(read("null"), Ok(Value::Null));
        assert_eq!(read(" true "), Ok(Value::Bool(true)));
        assert_eq!(read("false"), Ok(Value::Bool(false)));
        assert_eq!(read("0"), Ok(Value::Number(0.0)));
        assert_eq!(read("-12.5e2"), Ok(Value::Number(-1250.0)));
        assert_eq!(read("1E-2"), Ok(Value::Number(0.01)));
        assert_eq!(read("\"hi\""), Ok(Value::String("hi".into())));
    }

    #[test]
    fn containers_keep_order() {
        assert_eq!(
            read(r#"{"b": [1, {}], "a": []}"#),
            Ok(Value::Object(vec![
                (
                    "b".into(),
                    Value::Array(vec![Value::Number(1.0), Value::Object(vec![])])
                ),
                ("a".into(), Value::Array(vec![])),
            ]))
        );
    }

    #[test]
    fn escapes_and_unicode() {
        assert_eq!(
            read(r#""a\"\\\/\b\f\n\r\t\u00e9\ud83d\ude00z""#),
            Ok(Value::String("a\"\\/\u{8}\u{c}\n\r\té😀z".into()))
        );
        assert_eq!(read("\"தமிழ்\""), Ok(Value::String("தமிழ்".into())));
    }

    #[test]
    fn byte_order_mark_is_skipped() {
        assert_eq!(read("\u{feff}1"), Ok(Value::Number(1.0)));
    }

    #[test]
    fn syntax_errors_say_where() {
        assert_eq!(
            message("{\n  \"a\": 1,\n  \"b\" 2}"),
            "ERR_TYPESET_INVALID: JSON: expected ':' at line 3, column 7"
        );
        for (input, expected) in [
            ("", "unexpected end of input"),
            ("[1,]", "expected a value"),
            ("[1 2]", "expected ',' or ']'"),
            ("{\"a\":1 \"b\":2}", "expected ',' or '}'"),
            ("{1:2}", "expected a string key"),
            ("tru", "expected a value"),
            ("1 2", "unexpected text after the JSON value"),
            ("01", "unexpected text after the JSON value"),
            ("-", "bad number"),
            ("1.", "bad number"),
            ("1e", "bad number"),
            ("1e999", "number out of range"),
            ("\"abc", "unterminated string"),
            ("\"a\u{1}\"", "control character in a string"),
            ("\"\\x\"", "bad escape in a string"),
            ("\"\\u12\"", "bad \\u escape"),
            ("\"\\u+123\"", "bad \\u escape"),
            ("\"\\ud800\"", "lone surrogate in a string"),
            ("\"\\ud800\\u0041\"", "lone surrogate in a string"),
            ("\"\\udc00\"", "lone surrogate in a string"),
            ("{\"a\":1,\"a\":2}", "key \"a\" appears twice in the object"),
            ("NaN", "expected a value"),
        ] {
            let error = read(input).unwrap_err();
            assert_eq!(error.code(), ErrorCode::Invalid, "{input:?}");
            assert!(
                error.message().contains(expected),
                "{input:?}: {}",
                error.message()
            );
        }
    }

    #[test]
    fn rejects_invalid_utf8() {
        let error = parse(b"\"a\xff\"", &Limits::default()).unwrap_err();
        assert_eq!(
            error.to_string(),
            "ERR_TYPESET_INVALID: JSON: not UTF-8 at byte 2"
        );
    }

    #[test]
    fn limit_input_bytes() {
        let limits = Limits::new().max_input_bytes(4);
        assert!(parse(b"1234", &limits).is_ok());
        let error = parse(b"12345", &limits).unwrap_err();
        assert_eq!(error.limit(), Some(Limit::InputBytes));
    }

    #[test]
    fn limit_json_values() {
        let limits = Limits::new().max_json_values(4);
        assert!(parse(b"[1, 2, 3]", &limits).is_ok());
        let error = parse(b"[1, 2, 3, 4]", &limits).unwrap_err();
        assert_eq!(error.limit(), Some(Limit::JsonValues));
        let error = parse(br#"{"a": {"b": {"c": [1]}}}"#, &limits).unwrap_err();
        assert_eq!(error.limit(), Some(Limit::JsonValues));
    }

    #[test]
    fn limit_nesting() {
        // max_depth 2 allows nesting 5.
        let limits = Limits::new().max_depth(2);
        assert!(parse(b"[[[[[]]]]]", &limits).is_ok());
        let error = parse(b"[[[[[[]]]]]]", &limits).unwrap_err();
        assert_eq!(error.limit(), Some(Limit::Depth));
        assert!(parse(br#"{"a":{"b":{"c":{"d":{}}}}}"#, &limits).is_ok());
        let error = parse(br#"{"a":{"b":{"c":{"d":{"e":{}}}}}}"#, &limits).unwrap_err();
        assert_eq!(error.limit(), Some(Limit::Depth));
    }

    #[test]
    fn deep_hostile_nesting_is_a_limit_not_a_stack_overflow() {
        let limits = Limits::new().max_depth(usize::MAX);
        let input = "[".repeat(1_000_000);
        let error = parse(input.as_bytes(), &limits).unwrap_err();
        assert_eq!(error.limit(), Some(Limit::Depth));
    }

    #[test]
    fn value_kinds() {
        let kinds: Vec<_> = [
            Value::Null,
            Value::Bool(true),
            Value::Number(1.0),
            Value::String(String::new()),
            Value::Array(vec![]),
            Value::Object(vec![]),
        ]
        .iter()
        .map(Value::kind)
        .collect();
        assert_eq!(
            kinds,
            [
                "null",
                "a boolean",
                "a number",
                "a string",
                "an array",
                "an object"
            ]
        );
    }
}
