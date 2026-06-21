/// RESP2 protocol encoder/decoder.
/// Request: array of bulk strings (e.g. "*3\r\n$3\r\nSET\r\n$1\r\nk\r\n$1\r\nv\r\n")
/// Reply: +simple / -ERR / :integer / $bulk / *array / $-1 (nil)

use std::fmt::Write as FmtWrite;

/// Parsed RESP value
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Simple(String),
    Error(String),
    Integer(i64),
    Bulk(Option<String>),
    Array(Vec<Value>),
}

/// Read until \r\n, return the line without the trailing \r\n.
fn read_line(buf: &[u8], pos: &mut usize) -> Option<String> {
    let start = *pos;
    for i in start..buf.len() - 1 {
        if buf[i] == b'\r' && buf[i + 1] == b'\n' {
            let line = String::from_utf8_lossy(&buf[start..i]).to_string();
            *pos = i + 2;
            return Some(line);
        }
    }
    None
}

/// Parse a RESP value from bytes. Returns (value, bytes_consumed) or None if incomplete.
pub fn parse(buf: &[u8], pos: &mut usize) -> Option<Value> {
    if *pos >= buf.len() {
        return None;
    }
    let ty = buf[*pos];
    *pos += 1;
    match ty {
        b'+' => {
            let line = read_line(buf, pos)?;
            Some(Value::Simple(line))
        }
        b'-' => {
            let line = read_line(buf, pos)?;
            Some(Value::Error(line))
        }
        b':' => {
            let line = read_line(buf, pos)?;
            Some(Value::Integer(line.parse().ok()?))
        }
        b'$' => {
            let line = read_line(buf, pos)?;
            let len: i64 = line.parse().ok()?;
            if len == -1 {
                return Some(Value::Bulk(None));
            }
            let len = len as usize;
            if *pos + len + 2 > buf.len() {
                return None; // incomplete
            }
            let data = String::from_utf8_lossy(&buf[*pos..*pos + len]).to_string();
            *pos += len + 2; // skip data + \r\n
            Some(Value::Bulk(Some(data)))
        }
        b'*' => {
            let line = read_line(buf, pos)?;
            let count: i64 = line.parse().ok()?;
            if count == -1 {
                return Some(Value::Array(vec![])); // null array → treat as empty
            }
            if count < 0 {
                return None;
            }
            let mut arr = Vec::with_capacity(count as usize);
            for _ in 0..count {
                arr.push(parse(buf, pos)?);
            }
            Some(Value::Array(arr))
        }
        _ => None,
    }
}

/// Encode a Value into RESP wire format.
pub fn encode(value: &Value) -> String {
    let mut out = String::new();
    encode_to(value, &mut out);
    out
}

fn encode_to(value: &Value, out: &mut String) {
    match value {
        Value::Simple(s) => {
            let _ = write!(out, "+{}\r\n", s);
        }
        Value::Error(s) => {
            let _ = write!(out, "-{}\r\n", s);
        }
        Value::Integer(n) => {
            let _ = write!(out, ":{}\r\n", n);
        }
        Value::Bulk(None) => {
            out.push_str("$-1\r\n");
        }
        Value::Bulk(Some(s)) => {
            let _ = write!(out, "${}\r\n{}\r\n", s.len(), s);
        }
        Value::Array(arr) => {
            let _ = write!(out, "*{}\r\n", arr.len());
            for v in arr {
                encode_to(v, out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_ping() {
        let data = b"*1\r\n$4\r\nPING\r\n";
        let mut pos = 0;
        let val = parse(data, &mut pos).unwrap();
        assert_eq!(
            val,
            Value::Array(vec![Value::Bulk(Some("PING".into()))])
        );
    }

    #[test]
    fn test_parse_set() {
        let data = b"*3\r\n$3\r\nSET\r\n$1\r\nk\r\n$1\r\nv\r\n";
        let mut pos = 0;
        let val = parse(data, &mut pos).unwrap();
        assert_eq!(
            val,
            Value::Array(vec![
                Value::Bulk(Some("SET".into())),
                Value::Bulk(Some("k".into())),
                Value::Bulk(Some("v".into())),
            ])
        );
    }

    #[test]
    fn test_encode_simple() {
        assert_eq!(encode(&Value::Simple("PONG".into())), "+PONG\r\n");
    }

    #[test]
    fn test_encode_bulk_nil() {
        assert_eq!(encode(&Value::Bulk(None)), "$-1\r\n");
    }

    #[test]
    fn test_encode_integer() {
        assert_eq!(encode(&Value::Integer(42)), ":42\r\n");
    }

    #[test]
    fn test_encode_bulk() {
        assert_eq!(
            encode(&Value::Bulk(Some("hello".into()))),
            "$5\r\nhello\r\n"
        );
    }

    #[test]
    fn test_roundtrip() {
        let v = Value::Array(vec![
            Value::Bulk(Some("SET".into())),
            Value::Bulk(Some("key".into())),
            Value::Bulk(Some("val".into())),
        ]);
        let encoded = encode(&v);
        let mut pos = 0;
        let decoded = parse(encoded.as_bytes(), &mut pos).unwrap();
        assert_eq!(v, decoded);
    }
}
