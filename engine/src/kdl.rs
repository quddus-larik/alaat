use crate::error::{EngineError, Result};

#[derive(Debug, Clone)]
pub struct KdlNode {
    pub name: String,
    pub args: Vec<String>,
    pub props: Vec<(String, String)>,
    pub children: Vec<KdlNode>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
enum TokenKind {
    Ident(String),
    Str(String),
    Equals,
    LBrace,
    RBrace,
    Newline,
    Semi,
}

#[derive(Debug, Clone)]
struct Token {
    kind: TokenKind,
    line: usize,
}

pub fn parse_kdl(input: &str) -> Result<Vec<KdlNode>> {
    let tokens = tokenize(input)?;
    let mut pos = 0;
    parse_nodes(&tokens, &mut pos, false)
}

fn tokenize(input: &str) -> Result<Vec<Token>> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    let mut line = 1;

    while i < chars.len() {
        let ch = chars[i];
        match ch {
            ' ' | '\t' | '\r' => i += 1,
            '\n' => {
                tokens.push(Token {
                    kind: TokenKind::Newline,
                    line,
                });
                line += 1;
                i += 1;
            }
            ';' => {
                tokens.push(Token {
                    kind: TokenKind::Semi,
                    line,
                });
                i += 1;
            }
            '{' => {
                tokens.push(Token {
                    kind: TokenKind::LBrace,
                    line,
                });
                i += 1;
            }
            '}' => {
                tokens.push(Token {
                    kind: TokenKind::RBrace,
                    line,
                });
                i += 1;
            }
            '=' => {
                tokens.push(Token {
                    kind: TokenKind::Equals,
                    line,
                });
                i += 1;
            }
            '/' if i + 1 < chars.len() && chars[i + 1] == '/' => {
                i += 2;
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            '/' if i + 1 < chars.len() && chars[i + 1] == '*' => {
                i += 2;
                let mut closed = false;
                while i + 1 < chars.len() {
                    if chars[i] == '\n' {
                        line += 1;
                    }
                    if chars[i] == '*' && chars[i + 1] == '/' {
                        i += 2;
                        closed = true;
                        break;
                    }
                    i += 1;
                }
                if !closed {
                    return Err(EngineError::KdlParse {
                        line,
                        message: "unclosed block comment".into(),
                    });
                }
            }
            '"' => {
                let start_line = line;
                i += 1;
                let mut s = String::new();
                let mut closed = false;
                while i < chars.len() {
                    let c = chars[i];
                    if c == '\\' && i + 1 < chars.len() {
                        let next = chars[i + 1];
                        match next {
                            'n' => s.push('\n'),
                            't' => s.push('\t'),
                            'r' => s.push('\r'),
                            '"' => s.push('"'),
                            '\\' => s.push('\\'),
                            other => s.push(other),
                        }
                        i += 2;
                        continue;
                    }
                    if c == '"' {
                        i += 1;
                        closed = true;
                        break;
                    }
                    if c == '\n' {
                        line += 1;
                    }
                    s.push(c);
                    i += 1;
                }
                if !closed {
                    return Err(EngineError::KdlParse {
                        line: start_line,
                        message: "unclosed string literal".into(),
                    });
                }
                tokens.push(Token {
                    kind: TokenKind::Str(s),
                    line: start_line,
                });
            }
            _ => {
                let start_line = line;
                let mut word = String::new();
                while i < chars.len() {
                    let c = chars[i];
                    if matches!(c, ' ' | '\t' | '\r' | '\n' | ';' | '{' | '}' | '=' | '"') {
                        break;
                    }
                    if c == '/' && i + 1 < chars.len() && (chars[i + 1] == '/' || chars[i + 1] == '*')
                    {
                        break;
                    }
                    word.push(c);
                    i += 1;
                }
                tokens.push(Token {
                    kind: TokenKind::Ident(word),
                    line: start_line,
                });
            }
        }
    }

    Ok(tokens)
}

fn parse_nodes(tokens: &[Token], pos: &mut usize, inside_block: bool) -> Result<Vec<KdlNode>> {
    let mut nodes = Vec::new();
    while *pos < tokens.len() {
        match &tokens[*pos].kind {
            TokenKind::Newline | TokenKind::Semi => {
                *pos += 1;
            }
            TokenKind::RBrace => {
                if inside_block {
                    *pos += 1;
                    return Ok(nodes);
                }
                return Err(EngineError::KdlParse {
                    line: tokens[*pos].line,
                    message: "unexpected '}'".into(),
                });
            }
            TokenKind::Ident(name) => {
                let node_name = name.clone();
                let node_line = tokens[*pos].line;
                *pos += 1;

                let mut args = Vec::new();
                let mut props = Vec::new();
                let mut children = Vec::new();

                while *pos < tokens.len() {
                    match &tokens[*pos].kind {
                        TokenKind::Newline | TokenKind::Semi => {
                            *pos += 1;
                            break;
                        }
                        TokenKind::RBrace => {
                            break;
                        }
                        TokenKind::LBrace => {
                            *pos += 1;
                            children = parse_nodes(tokens, pos, true)?;
                            break;
                        }
                        TokenKind::Str(s) => {
                            args.push(s.clone());
                            *pos += 1;
                        }
                        TokenKind::Ident(key) => {
                            let k = key.clone();
                            let k_line = tokens[*pos].line;
                            *pos += 1;
                            if *pos < tokens.len() && tokens[*pos].kind == TokenKind::Equals {
                                *pos += 1;
                                let val = match tokens.get(*pos) {
                                    Some(Token {
                                        kind: TokenKind::Str(v),
                                        ..
                                    })
                                    | Some(Token {
                                        kind: TokenKind::Ident(v),
                                        ..
                                    }) => {
                                        *pos += 1;
                                        v.clone()
                                    }
                                    _ => {
                                        return Err(EngineError::KdlParse {
                                            line: k_line,
                                            message: format!("expected value after '{}='", k),
                                        });
                                    }
                                };
                                props.push((k, val));
                            } else {
                                args.push(k);
                            }
                        }
                        TokenKind::Equals => {
                            return Err(EngineError::KdlParse {
                                line: tokens[*pos].line,
                                message: "unexpected '='".into(),
                            });
                        }
                    }
                }

                nodes.push(KdlNode {
                    name: node_name,
                    args,
                    props,
                    children,
                    line: node_line,
                });
            }
            other => {
                return Err(EngineError::KdlParse {
                    line: tokens[*pos].line,
                    message: format!("expected node name, got {:?}", other),
                });
            }
        }
    }

    if inside_block {
        return Err(EngineError::KdlParse {
            line: tokens.last().map(|t| t.line).unwrap_or(1),
            message: "unclosed '{'".into(),
        });
    }

    Ok(nodes)
}
