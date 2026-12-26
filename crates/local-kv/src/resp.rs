// SPDX-License-Identifier: AGPL-3.0-or-later
//! RESP2, the Redis wire protocol: requests are arrays of bulk strings (or
//! inline commands typed by hand), replies are the five RESP2 types.

use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt};

/// Largest bulk string accepted from a client.
const MAX_BULK: usize = 64 * 1024 * 1024;
/// Largest number of arguments in one command.
const MAX_ARGS: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Simple(&'static str),
    Error(String),
    Int(i64),
    Bulk(Vec<u8>),
    Nil,
    Array(Vec<Reply>),
    NilArray,
}

impl Reply {
    pub fn ok() -> Self {
        Reply::Simple("OK")
    }

    pub fn err(message: impl Into<String>) -> Self {
        Reply::Error(message.into())
    }

    pub fn bulk(value: impl Into<Vec<u8>>) -> Self {
        Reply::Bulk(value.into())
    }

    pub fn encode(&self, out: &mut Vec<u8>) {
        match self {
            Reply::Simple(s) => {
                out.push(b'+');
                out.extend_from_slice(s.as_bytes());
                out.extend_from_slice(b"\r\n");
            }
            Reply::Error(e) => {
                out.push(b'-');
                // An error is one line: drop any line break a message carries.
                out.extend(e.bytes().filter(|b| *b != b'\r' && *b != b'\n'));
                out.extend_from_slice(b"\r\n");
            }
            Reply::Int(n) => {
                out.extend_from_slice(format!(":{n}\r\n").as_bytes());
            }
            Reply::Bulk(b) => {
                out.extend_from_slice(format!("${}\r\n", b.len()).as_bytes());
                out.extend_from_slice(b);
                out.extend_from_slice(b"\r\n");
            }
            Reply::Nil => out.extend_from_slice(b"$-1\r\n"),
            Reply::Array(items) => {
                out.extend_from_slice(format!("*{}\r\n", items.len()).as_bytes());
                for item in items {
                    item.encode(out);
                }
            }
            Reply::NilArray => out.extend_from_slice(b"*-1\r\n"),
        }
    }
}

#[derive(Debug)]
pub enum ReadError {
    /// The client closed the connection.
    Closed,
    /// The client sent something that is not RESP.
    Protocol(&'static str),
    Io(std::io::Error),
}

impl From<std::io::Error> for ReadError {
    fn from(e: std::io::Error) -> Self {
        if e.kind() == std::io::ErrorKind::UnexpectedEof {
            ReadError::Closed
        } else {
            ReadError::Io(e)
        }
    }
}

async fn read_line<R: AsyncBufRead + Unpin>(reader: &mut R) -> Result<Vec<u8>, ReadError> {
    let mut line = Vec::new();
    let n = reader.read_until(b'\n', &mut line).await?;
    if n == 0 {
        return Err(ReadError::Closed);
    }
    if line.len() > MAX_BULK {
        return Err(ReadError::Protocol("line too long"));
    }
    while matches!(line.last(), Some(b'\n' | b'\r')) {
        line.pop();
    }
    Ok(line)
}

fn parse_len(bytes: &[u8]) -> Result<i64, ReadError> {
    std::str::from_utf8(bytes)
        .ok()
        .and_then(|s| s.parse::<i64>().ok())
        .ok_or(ReadError::Protocol("invalid length"))
}

/// Reads one command. Empty lines are skipped.
pub async fn read_command<R: AsyncBufRead + Unpin>(
    reader: &mut R,
) -> Result<Vec<Vec<u8>>, ReadError> {
    loop {
        let line = read_line(reader).await?;
        if line.is_empty() {
            continue;
        }
        if line[0] != b'*' {
            // Inline command, as typed in a terminal.
            let args: Vec<Vec<u8>> = line
                .split(|b| b.is_ascii_whitespace())
                .filter(|part| !part.is_empty())
                .map(<[u8]>::to_vec)
                .collect();
            if args.is_empty() {
                continue;
            }
            return Ok(args);
        }
        let count = parse_len(&line[1..])?;
        if count <= 0 {
            continue;
        }
        let count = usize::try_from(count).map_err(|_| ReadError::Protocol("invalid length"))?;
        if count > MAX_ARGS {
            return Err(ReadError::Protocol("too many arguments"));
        }
        let mut args = Vec::with_capacity(count.min(64));
        for _ in 0..count {
            let header = read_line(reader).await?;
            if header.first() != Some(&b'$') {
                return Err(ReadError::Protocol("expected a bulk string"));
            }
            let len = usize::try_from(parse_len(&header[1..])?)
                .map_err(|_| ReadError::Protocol("invalid length"))?;
            if len > MAX_BULK {
                return Err(ReadError::Protocol("bulk string too long"));
            }
            let mut value = vec![0u8; len + 2];
            reader.read_exact(&mut value).await?;
            if &value[len..] != b"\r\n" {
                return Err(ReadError::Protocol("missing line end"));
            }
            value.truncate(len);
            args.push(value);
        }
        return Ok(args);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn reads_array_and_inline_commands() {
        let input: &[u8] = b"*2\r\n$3\r\nGET\r\n$1\r\nk\r\n\r\nPING hello\r\n";
        let mut reader = tokio::io::BufReader::new(input);
        let first = read_command(&mut reader).await.ok();
        assert_eq!(first, Some(vec![b"GET".to_vec(), b"k".to_vec()]));
        let second = read_command(&mut reader).await.ok();
        assert_eq!(second, Some(vec![b"PING".to_vec(), b"hello".to_vec()]));
        assert!(matches!(
            read_command(&mut reader).await,
            Err(ReadError::Closed)
        ));
    }

    #[test]
    fn encodes_nested_replies() {
        let mut out = Vec::new();
        Reply::Array(vec![Reply::Int(1), Reply::bulk("a"), Reply::Nil]).encode(&mut out);
        assert_eq!(out, b"*3\r\n:1\r\n$1\r\na\r\n$-1\r\n");
    }
}
