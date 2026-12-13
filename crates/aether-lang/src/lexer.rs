use aether_contracts::{PhysicalUnit, SourceSpanContract};

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    Ident(String),
    StringLit(String),
    Number { value: f64, unit: PhysicalUnit },
    Tolerance { value: f64, unit: PhysicalUnit },
    At,
    Pipe,   // |>
    Arrow,  // ->
    Plus,   // +
    Minus,  // -
    Star,   // *
    Slash,  // /
    Eq,     // =
    Tilde,  // ~
    AndAnd, // &&
    OrOr,   // ||
    Bang,   // !
    // WP-20.3: comparison operators for the `if` condition. They are new tokens, so no existing
    // `.aether` source is affected: `<`, `>`, `==` and `!=` were lexical errors before.
    Lt,       // <
    Gt,       // >
    Le,       // <=
    Ge,       // >=
    EqEq,     // ==
    Ne,       // !=
    Comma,    // ,
    Semi,     // ;
    Colon,    // :
    LParen,   // (
    RParen,   // )
    LBrace,   // {
    RBrace,   // }
    LBracket, // [
    RBracket, // ]
    Eof,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub lexeme: String,
    pub span: SourceSpanContract,
}

pub fn tokenize(src: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let bytes = src.as_bytes();
    let mut i = 0usize;
    let mut line = 1u32;
    let mut col = 1u32;

    let advance = |idx: &mut usize, ln: &mut u32, cl: &mut u32, count: usize| {
        for _ in 0..count {
            if bytes[*idx] == b'\n' {
                *ln += 1;
                *cl = 1;
            } else {
                *cl += 1;
            }
            *idx += 1;
        }
    };

    while i < bytes.len() {
        let b = bytes[i];
        // Whitespace
        if b.is_ascii_whitespace() {
            advance(&mut i, &mut line, &mut col, 1);
            continue;
        }
        // Single-line comment //
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                advance(&mut i, &mut line, &mut col, 1);
            }
            continue;
        }
        // Multi-line comment /* ... */
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            advance(&mut i, &mut line, &mut col, 2);
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                advance(&mut i, &mut line, &mut col, 1);
            }
            if i + 1 < bytes.len() {
                advance(&mut i, &mut line, &mut col, 2);
            }
            continue;
        }

        let start_byte = i;
        let start_line = line;
        let start_col = col;

        // Tolerance literal +-0.02mm
        if b == b'+' && i + 1 < bytes.len() && bytes[i + 1] == b'-' {
            advance(&mut i, &mut line, &mut col, 2);
            let num_start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                advance(&mut i, &mut line, &mut col, 1);
            }
            let val: f64 = src[num_start..i]
                .parse()
                .map_err(|_| format!("Invalid tolerance literal at line {}", start_line))?;
            let unit_start = i;
            while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                advance(&mut i, &mut line, &mut col, 1);
            }
            let unit = parse_unit_suffix(&src[unit_start..i]).map_err(|e| format!("{e} at line {}", start_line))?;
            tokens.push(Token {
                kind: TokenKind::Tolerance { value: val, unit },
                lexeme: src[start_byte..i].to_string(),
                span: SourceSpanContract {
                    start_byte,
                    end_byte: i,
                    start_line,
                    start_col,
                    end_line: line,
                    end_col: col,
                },
            });
            continue;
        }

        // String literal
        if b == b'"' {
            advance(&mut i, &mut line, &mut col, 1);
            let s_start = i;
            while i < bytes.len() && bytes[i] != b'"' {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    advance(&mut i, &mut line, &mut col, 2);
                } else {
                    advance(&mut i, &mut line, &mut col, 1);
                }
            }
            let val = src[s_start..i].to_string();
            if i < bytes.len() {
                advance(&mut i, &mut line, &mut col, 1);
            }
            tokens.push(Token {
                kind: TokenKind::StringLit(val),
                lexeme: src[start_byte..i].to_string(),
                span: SourceSpanContract {
                    start_byte,
                    end_byte: i,
                    start_line,
                    start_col,
                    end_line: line,
                    end_col: col,
                },
            });
            continue;
        }

        // Numeric literal with optional physical unit suffix
        if b.is_ascii_digit() {
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                advance(&mut i, &mut line, &mut col, 1);
            }
            let val: f64 = src[start_byte..i]
                .parse()
                .map_err(|_| format!("Invalid number at line {}", start_line))?;
            let unit_start = i;
            while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                advance(&mut i, &mut line, &mut col, 1);
            }
            let unit = parse_unit_suffix(&src[unit_start..i]).map_err(|e| format!("{e} at line {}", start_line))?;
            tokens.push(Token {
                kind: TokenKind::Number { value: val, unit },
                lexeme: src[start_byte..i].to_string(),
                span: SourceSpanContract {
                    start_byte,
                    end_byte: i,
                    start_line,
                    start_col,
                    end_line: line,
                    end_col: col,
                },
            });
            continue;
        }

        // Identifier / keyword
        if b.is_ascii_alphabetic() || b == b'_' {
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                advance(&mut i, &mut line, &mut col, 1);
            }
            let ident = src[start_byte..i].to_string();
            tokens.push(Token {
                kind: TokenKind::Ident(ident.clone()),
                lexeme: ident,
                span: SourceSpanContract {
                    start_byte,
                    end_byte: i,
                    start_line,
                    start_col,
                    end_line: line,
                    end_col: col,
                },
            });
            continue;
        }

        // Two-char operators
        let two = if i + 1 < bytes.len() {
            Some(&bytes[i..i + 2])
        } else {
            None
        };
        let two_kind = match two {
            Some(b"|>") => Some(TokenKind::Pipe),
            Some(b"->") => Some(TokenKind::Arrow),
            Some(b"&&") => Some(TokenKind::AndAnd),
            Some(b"||") => Some(TokenKind::OrOr),
            Some(b"<=") => Some(TokenKind::Le),
            Some(b">=") => Some(TokenKind::Ge),
            Some(b"==") => Some(TokenKind::EqEq),
            Some(b"!=") => Some(TokenKind::Ne),
            _ => None,
        };
        if let Some(kind) = two_kind {
            advance(&mut i, &mut line, &mut col, 2);
            tokens.push(Token {
                kind,
                lexeme: src[start_byte..i].to_string(),
                span: SourceSpanContract {
                    start_byte,
                    end_byte: i,
                    start_line,
                    start_col,
                    end_line: line,
                    end_col: col,
                },
            });
            continue;
        }

        // Single-char punctuation
        let single_kind = match b {
            b'@' => TokenKind::At,
            b'+' => TokenKind::Plus,
            b'-' => TokenKind::Minus,
            b'*' => TokenKind::Star,
            b'/' => TokenKind::Slash,
            b'=' => TokenKind::Eq,
            b'~' => TokenKind::Tilde,
            b'!' => TokenKind::Bang,
            b'<' => TokenKind::Lt,
            b'>' => TokenKind::Gt,
            b',' => TokenKind::Comma,
            b';' => TokenKind::Semi,
            b':' => TokenKind::Colon,
            b'(' => TokenKind::LParen,
            b')' => TokenKind::RParen,
            b'{' => TokenKind::LBrace,
            b'}' => TokenKind::RBrace,
            b'[' => TokenKind::LBracket,
            b']' => TokenKind::RBracket,
            other => {
                // S08: identifiers must be ASCII. A non-ASCII character outside a comment or
                // string used to surface as a generic "Unexpected character" with a raw byte;
                // report the actual character and the ASCII-only rule instead.
                if other >= 0x80 {
                    let ch = src[start_byte..].chars().next().unwrap_or('\u{FFFD}');
                    return Err(format!(
                        "Identifiers must be ASCII: unexpected non-ASCII character '{ch}' (U+{:04X}) at {}:{}; \
                         use ASCII letters, digits and underscores",
                        ch as u32, start_line, start_col
                    ));
                }
                return Err(format!(
                    "Unexpected character '{}' at {}:{}",
                    other as char, start_line, start_col
                ));
            }
        };
        advance(&mut i, &mut line, &mut col, 1);
        tokens.push(Token {
            kind: single_kind,
            lexeme: src[start_byte..i].to_string(),
            span: SourceSpanContract {
                start_byte,
                end_byte: i,
                start_line,
                start_col,
                end_line: line,
                end_col: col,
            },
        });
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        lexeme: String::new(),
        span: SourceSpanContract {
            start_byte: bytes.len(),
            end_byte: bytes.len(),
            start_line: line,
            start_col: col,
            end_line: line,
            end_col: col,
        },
    });
    Ok(tokens)
}

/// Map a numeric literal's unit suffix onto a contract unit.
///
/// S08: an unknown suffix used to fall through to `Dimensionless`, which the evaluator
/// then treated as millimetres — a silent unit conversion. Only the explicitly supported
/// suffixes are accepted; an empty suffix stays dimensionless (plain numbers are legal).
fn parse_unit_suffix(s: &str) -> Result<PhysicalUnit, String> {
    match s {
        "" => Ok(PhysicalUnit::Dimensionless),
        "mm" => Ok(PhysicalUnit::Millimeter),
        "cm" => Ok(PhysicalUnit::Centimeter),
        "m" => Ok(PhysicalUnit::Meter),
        "in" => Ok(PhysicalUnit::Inch),
        "deg" => Ok(PhysicalUnit::Degree),
        "rad" => Ok(PhysicalUnit::Radian),
        "N" => Ok(PhysicalUnit::Newton),
        "MPa" => Ok(PhysicalUnit::MegaPascal),
        other => Err(format!(
            "Unknown unit suffix '{other}': supported units are mm, cm, m, in, deg, rad, N, MPa \
             (numbers without a suffix are dimensionless); refusing to silently treat '{other}' as millimetres"
        )),
    }
}
