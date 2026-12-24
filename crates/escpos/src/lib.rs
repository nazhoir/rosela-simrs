// SPDX-License-Identifier: AGPL-3.0-or-later
//! ESC/POS for receipt and ticket printers (58 and 80 mm thermal
//! printers): a small line markup the web app sends, its encoding into
//! printer bytes, and sending them to a network printer (raw TCP, usually
//! port 9100) or a printer device or share the operating system exposes
//! (`/dev/usb/lp0`, `COM3`, `\\localhost\POS58`).
//!
//! The markup is one line per entry:
//!
//! - `# text`: centred, double size, bold (a queue number)
//! - `## text`: centred, bold (a heading)
//! - `^ text`: centred
//! - `* text`: bold
//! - `---`: a rule across the paper
//! - `|barcode:VALUE`: a CODE128 barcode with its text under it
//! - anything else: plain text, wrapped to the paper width
//!
//! Text is printed in the printer's default code page, so letters outside
//! ASCII are replaced by their plain form or `?`.

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

const ESC: u8 = 0x1b;
const GS: u8 = 0x1d;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    Text(String),
    Bold(String),
    Center(String),
    Heading(String),
    Big(String),
    Rule,
    Barcode(String),
}

/// Paper width in characters of the normal font.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Paper {
    /// 58 mm paper, 32 characters.
    #[default]
    Mm58,
    /// 80 mm paper, 48 characters.
    Mm80,
}

impl Paper {
    pub fn columns(self) -> usize {
        match self {
            Paper::Mm58 => 32,
            Paper::Mm80 => 48,
        }
    }
}

/// Where the printer is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Target {
    /// A network printer that takes raw ESC/POS on a TCP port.
    Network { host: String, port: u16 },
    /// A printer device or share the operating system exposes as a file.
    Device { path: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Printer {
    pub target: Target,
    #[serde(default)]
    pub paper: Paper,
    /// Cut the paper after each print (printers with a cutter).
    #[serde(default = "yes")]
    pub cut: bool,
}

fn yes() -> bool {
    true
}

/// Reads the markup the web app sends.
pub fn parse(lines: &[String]) -> Vec<Line> {
    lines
        .iter()
        .map(|l| {
            let l = l.trim_end();
            if let Some(v) = l.strip_prefix("|barcode:") {
                Line::Barcode(v.trim().to_owned())
            } else if let Some(v) = l.strip_prefix("## ") {
                Line::Heading(v.to_owned())
            } else if let Some(v) = l.strip_prefix("# ") {
                Line::Big(v.to_owned())
            } else if let Some(v) = l.strip_prefix("^ ") {
                Line::Center(v.to_owned())
            } else if let Some(v) = l.strip_prefix("* ") {
                Line::Bold(v.to_owned())
            } else if l == "---" {
                Line::Rule
            } else {
                Line::Text(l.to_owned())
            }
        })
        .collect()
}

/// Replaces what the default code page cannot print.
pub fn plain(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            ' '..='~' => c,
            'á' | 'à' | 'â' | 'ä' | 'ã' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'É' | 'È' => 'E',
            'ñ' => 'n',
            '–' | '—' => '-',
            '‘' | '’' => '\'',
            '“' | '”' => '"',
            '·' | '•' => '-',
            _ => '?',
        })
        .collect()
}

/// Wraps text to a width at spaces; longer words are cut.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let mut word = word.to_owned();
        while word.chars().count() > width {
            if !line.is_empty() {
                out.push(std::mem::take(&mut line));
            }
            let head: String = word.chars().take(width).collect();
            word = word.chars().skip(width).collect();
            out.push(head);
        }
        if line.is_empty() {
            line = word;
        } else if line.chars().count() + 1 + word.chars().count() <= width {
            line.push(' ');
            line.push_str(&word);
        } else {
            out.push(std::mem::replace(&mut line, word));
        }
    }
    if !line.is_empty() || out.is_empty() {
        out.push(line);
    }
    out
}

/// Encodes lines into ESC/POS bytes.
pub fn encode(lines: &[Line], paper: Paper, cut: bool) -> Vec<u8> {
    let width = paper.columns();
    let mut b = vec![ESC, b'@'];
    let align = |b: &mut Vec<u8>, n: u8| b.extend_from_slice(&[ESC, b'a', n]);
    let bold = |b: &mut Vec<u8>, on: bool| b.extend_from_slice(&[ESC, b'E', u8::from(on)]);
    let size = |b: &mut Vec<u8>, double: bool| {
        b.extend_from_slice(&[GS, b'!', if double { 0x11 } else { 0x00 }]);
    };
    for line in lines {
        match line {
            Line::Text(t) => {
                for l in wrap(&plain(t), width) {
                    b.extend_from_slice(l.as_bytes());
                    b.push(b'\n');
                }
            }
            Line::Bold(t) => {
                bold(&mut b, true);
                for l in wrap(&plain(t), width) {
                    b.extend_from_slice(l.as_bytes());
                    b.push(b'\n');
                }
                bold(&mut b, false);
            }
            Line::Center(t) | Line::Heading(t) => {
                align(&mut b, 1);
                let heading = matches!(line, Line::Heading(_));
                bold(&mut b, heading);
                for l in wrap(&plain(t), width) {
                    b.extend_from_slice(l.as_bytes());
                    b.push(b'\n');
                }
                bold(&mut b, false);
                align(&mut b, 0);
            }
            Line::Big(t) => {
                align(&mut b, 1);
                bold(&mut b, true);
                size(&mut b, true);
                for l in wrap(&plain(t), width / 2) {
                    b.extend_from_slice(l.as_bytes());
                    b.push(b'\n');
                }
                size(&mut b, false);
                bold(&mut b, false);
                align(&mut b, 0);
            }
            Line::Rule => {
                b.extend(std::iter::repeat_n(b'-', width));
                b.push(b'\n');
            }
            Line::Barcode(v) => {
                let data: Vec<u8> = plain(v).bytes().take(60).collect();
                align(&mut b, 1);
                // Height 60 dots, width 2, text below.
                b.extend_from_slice(&[GS, b'h', 60, GS, b'w', 2, GS, b'H', 2]);
                // CODE128 with code set B: GS k 73 n {B data.
                let n = u8::try_from(data.len() + 2).unwrap_or(u8::MAX);
                b.extend_from_slice(&[GS, b'k', 73, n, b'{', b'B']);
                b.extend_from_slice(&data);
                b.push(b'\n');
                align(&mut b, 0);
            }
        }
    }
    // Feed past the tear bar, then cut.
    b.extend_from_slice(&[ESC, b'd', 4]);
    if cut {
        b.extend_from_slice(&[GS, b'V', 66, 0]);
    }
    b
}

/// Sends bytes to the printer.
pub fn send(target: &Target, bytes: &[u8]) -> std::io::Result<()> {
    match target {
        Target::Network { host, port } => {
            let addr = (host.as_str(), *port)
                .to_socket_addrs()?
                .next()
                .ok_or_else(|| {
                    std::io::Error::new(std::io::ErrorKind::NotFound, "printer address not found")
                })?;
            let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(5))?;
            s.set_write_timeout(Some(Duration::from_secs(10)))?;
            s.write_all(bytes)?;
            s.flush()
        }
        Target::Device { path } => {
            let mut f = std::fs::OpenOptions::new().write(true).open(path)?;
            f.write_all(bytes)?;
            f.flush()
        }
    }
}

/// Parses, encodes and sends lines of markup.
pub fn print(printer: &Printer, lines: &[String]) -> Result<(), String> {
    if lines.is_empty() {
        return Err("nothing to print".into());
    }
    let bytes = encode(&parse(lines), printer.paper, printer.cut);
    send(&printer.target, &bytes).map_err(|e| format!("printer: {e}"))
}

/// A short test page.
pub fn test_page() -> Vec<String> {
    vec![
        "## Rosela-SIMRS".into(),
        "^ Uji printer".into(),
        "---".into(),
        "# A-001".into(),
        "|barcode:00-12-48-35".into(),
        "Bila tulisan dan barcode terbaca, printer siap dipakai.".into(),
    ]
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use std::io::Read;

    #[test]
    fn markup() {
        let l = parse(&[
            "# PD-015".into(),
            "## RS Contoh".into(),
            "^ tengah".into(),
            "* tebal".into(),
            "---".into(),
            "|barcode:00-12-48-35".into(),
            "biasa".into(),
        ]);
        assert_eq!(
            l,
            [
                Line::Big("PD-015".into()),
                Line::Heading("RS Contoh".into()),
                Line::Center("tengah".into()),
                Line::Bold("tebal".into()),
                Line::Rule,
                Line::Barcode("00-12-48-35".into()),
                Line::Text("biasa".into()),
            ]
        );
    }

    #[test]
    fn wrapping_and_plain_text() {
        assert_eq!(wrap("satu dua tiga", 8), ["satu dua", "tiga"]);
        assert_eq!(wrap("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        assert_eq!(wrap("", 4), [""]);
        assert_eq!(plain("José · Rp 5.000 €"), "Jose - Rp 5.000 ?");
    }

    #[test]
    fn encoding() {
        let b = encode(
            &[Line::Big("A-1".into()), Line::Barcode("123".into())],
            Paper::Mm58,
            true,
        );
        assert_eq!(&b[..2], &[ESC, b'@']);
        assert!(b.windows(3).any(|w| w == [GS, b'!', 0x11]));
        // CODE128: GS k 73, length 5 ({B + 3 digits).
        assert!(b.windows(6).any(|w| w == [GS, b'k', 73, 5, b'{', b'B']));
        assert!(b.ends_with(&[GS, b'V', 66, 0]));
        let rule = encode(&[Line::Rule], Paper::Mm80, false);
        assert!(rule.windows(48).any(|w| w.iter().all(|c| *c == b'-')));
        assert!(!rule.ends_with(&[GS, b'V', 66, 0]));
    }

    #[test]
    fn sends_to_a_network_printer() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let got = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = Vec::new();
            s.read_to_end(&mut buf).unwrap();
            buf
        });
        let printer = Printer {
            target: Target::Network {
                host: "127.0.0.1".into(),
                port,
            },
            paper: Paper::Mm58,
            cut: true,
        };
        print(&printer, &["# A-001".into()]).unwrap();
        let bytes = got.join().unwrap();
        assert!(bytes.windows(5).any(|w| w == b"A-001"));
        assert!(print(&printer, &[]).is_err());
    }

    #[test]
    fn writes_to_a_device_file() {
        let path = std::env::temp_dir().join(format!("rosela-escpos-{}", std::process::id()));
        std::fs::write(&path, b"").unwrap();
        let printer = Printer {
            target: Target::Device {
                path: path.to_string_lossy().into_owned(),
            },
            paper: Paper::Mm80,
            cut: false,
        };
        print(&printer, &test_page()).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.windows(13).any(|w| w == b"Rosela-SIMRS\n"));
        std::fs::remove_file(&path).unwrap();
    }
}
