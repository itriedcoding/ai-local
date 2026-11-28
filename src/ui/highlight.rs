//! Small hand-written syntax highlighter.
//!
//! Deliberately dependency-free: a full grammar engine would add megabytes to a
//! desktop binary for a cosmetic feature. This scanner handles comments,
//! strings, numbers, keywords and type/function names for the languages people
//! actually paste into a chat.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Token {
    Plain,
    Keyword,
    Str,
    Num,
    Comment,
    Type,
    Function,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    CLike,
    Python,
    Shell,
    Sql,
    Config,
    Markup,
    Unknown,
}

fn family(lang: &str) -> Family {
    match lang.to_lowercase().as_str() {
        "rust" | "go" | "c" | "cpp" | "c++" | "h" | "hpp" | "java" | "kotlin" | "kt"
        | "swift" | "csharp" | "cs" | "javascript" | "js" | "jsx" | "typescript" | "ts"
        | "tsx" | "php" | "dart" | "scala" => Family::CLike,
        "python" | "py" | "ruby" | "rb" | "elixir" | "ex" => Family::Python,
        "bash" | "sh" | "shell" | "zsh" | "powershell" | "ps1" | "dockerfile" | "makefile" => {
            Family::Shell
        }
        "sql" => Family::Sql,
        "json" | "jsonc" | "toml" | "yaml" | "yml" | "ini" | "cfg" | "conf" => Family::Config,
        "html" | "xml" | "svg" | "markdown" | "md" => Family::Markup,
        _ => Family::Unknown,
    }
}

fn line_comment(fam: Family) -> &'static [&'static str] {
    match fam {
        Family::CLike => &["//"],
        Family::Python | Family::Shell | Family::Config => &["#"],
        Family::Sql => &["--"],
        Family::Markup => &[],
        Family::Unknown => &["//", "#"],
    }
}

fn keywords(fam: Family) -> &'static [&'static str] {
    match fam {
        Family::CLike => &[
            "as", "async", "await", "break", "case", "catch", "class", "const", "continue",
            "crate", "default", "defer", "delete", "do", "dyn", "else", "enum", "export",
            "extends", "extern", "false", "final", "finally", "fn", "for", "from", "func",
            "function", "if", "impl", "import", "in", "instanceof", "interface", "is", "let",
            "loop", "match", "mod", "move", "mut", "new", "nil", "null", "package", "private",
            "pub", "public", "ref", "return", "self", "static", "struct", "super", "switch",
            "this", "throw", "throws", "trait", "true", "try", "type", "typeof", "unsafe",
            "use", "var", "void", "where", "while", "yield",
        ],
        Family::Python => &[
            "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del",
            "elif", "else", "except", "False", "finally", "for", "from", "global", "if", "import",
            "in", "is", "lambda", "None", "nonlocal", "not", "or", "pass", "raise", "return",
            "self", "True", "try", "while", "with", "yield",
        ],
        Family::Shell => &[
            "case", "do", "done", "elif", "else", "esac", "export", "fi", "for", "function", "if",
            "in", "local", "readonly", "return", "set", "then", "until", "while", "echo", "cd",
            "sudo", "source", "exit",
        ],
        Family::Sql => &[
            "ALTER", "AND", "AS", "ASC", "BEGIN", "BETWEEN", "BY", "CASE", "CREATE", "DELETE",
            "DESC", "DISTINCT", "DROP", "ELSE", "END", "EXISTS", "FROM", "GROUP", "HAVING", "IN",
            "INDEX", "INNER", "INSERT", "INTO", "JOIN", "LEFT", "LIMIT", "NOT", "NULL", "OFFSET",
            "ON", "OR", "ORDER", "OUTER", "PRIMARY", "REFERENCES", "RIGHT", "SELECT", "SET",
            "TABLE", "THEN", "UNION", "UPDATE", "VALUES", "WHEN", "WHERE", "WITH",
        ],
        Family::Config => &["true", "false", "null", "nil"],
        Family::Markup => &[],
        Family::Unknown => &[
            "if", "else", "for", "while", "return", "function", "class", "let", "const", "var",
            "true", "false", "null", "import", "export",
        ],
    }
}

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_' || c == '$'
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$' || c == '-'
}

/// Tokenize `code`, merging adjacent runs of the same kind.
pub fn tokenize(lang: &str, code: &str) -> Vec<(Token, String)> {
    let fam = family(lang);
    let keywords = keywords(fam);
    let line_markers = line_comment(fam);
    let chars: Vec<char> = code.chars().collect();
    let mut out: Vec<(Token, String)> = Vec::new();
    let mut plain = String::new();
    let mut i = 0usize;

    let push = |out: &mut Vec<(Token, String)>, plain: &mut String, kind: Token, text: String| {
        if !plain.is_empty() {
            out.push((Token::Plain, std::mem::take(plain)));
        }
        match out.last_mut() {
            Some((existing, buf)) if *existing == kind => buf.push_str(&text),
            _ => out.push((kind, text)),
        }
    };

    while i < chars.len() {
        let c = chars[i];

        // Block comment
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '*' && fam == Family::CLike {
            let start = i;
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(chars.len());
            push(&mut out, &mut plain, Token::Comment, chars[start..i].iter().collect());
            continue;
        }

        // Line comment
        let matched_marker = line_markers.iter().find(|m| {
            let m: Vec<char> = m.chars().collect();
            i + m.len() <= chars.len() && chars[i..i + m.len()] == m[..]
        });
        if let Some(marker) = matched_marker {
            let start = i;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            let before_is_word = start > 0 && is_ident_char(chars[start - 1]);
            if *marker == "#" && before_is_word {
                // `a#b` inside an identifier-ish context, not a comment.
                plain.push_str(&text);
            } else {
                push(&mut out, &mut plain, Token::Comment, text);
            }
            continue;
        }

        // Strings
        if c == '"' || c == '\'' || (c == '`' && fam == Family::CLike) {
            let quote = c;
            let start = i;
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' && fam != Family::Markup {
                    i += 2;
                    continue;
                }
                if chars[i] == quote {
                    i += 1;
                    break;
                }
                if chars[i] == '\n' && quote != '`' {
                    break;
                }
                i += 1;
            }
            let end = i.min(chars.len());
            push(&mut out, &mut plain, Token::Str, chars[start..end].iter().collect());
            continue;
        }

        // Numbers
        if c.is_ascii_digit() {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric()
                    || chars[i] == '.'
                    || chars[i] == '_'
                    || (chars[i] == '-' && i > start))
            {
                if chars[i] == '-' && !chars[start..i].iter().any(|c| matches!(c, 'e' | 'E')) {
                    break;
                }
                // Avoid swallowing `.method()` calls after an integer.
                if chars[i] == '.' && i + 1 < chars.len() && !chars[i + 1].is_ascii_digit() {
                    break;
                }
                i += 1;
            }
            push(&mut out, &mut plain, Token::Num, chars[start..i].iter().collect());
            continue;
        }

        // Identifiers
        if is_ident_start(c) {
            let start = i;
            while i < chars.len() && is_ident_char(chars[i]) {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let after = chars[i..].iter().find(|c| !c.is_whitespace());
            let is_call = after == Some(&'(');
            let kind = if keywords.iter().any(|k| k.eq_ignore_ascii_case(&word)) {
                Token::Keyword
            } else if is_call {
                Token::Function
            } else if word.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
                Token::Type
            } else {
                Token::Plain
            };
            if kind == Token::Plain {
                plain.push_str(&word);
            } else {
                push(&mut out, &mut plain, kind, word);
            }
            continue;
        }

        plain.push(c);
        i += 1;
    }

    if !plain.is_empty() {
        out.push((Token::Plain, plain));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(code: &str, lang: &str) -> Vec<Token> {
        tokenize(lang, code).into_iter().map(|(k, _)| k).collect()
    }

    #[test]
    fn rust_keywords_strings_and_comments() {
        let tokens = tokenize("rust", "fn main() { let s = \"hi\"; // note\n}");
        let texts: Vec<String> = tokens.iter().map(|(_, t)| t.clone()).collect();
        assert!(texts.iter().any(|t| t == "fn"));
        assert!(texts.iter().any(|t| t == "\"hi\""));
        assert!(texts.iter().any(|t| t.starts_with("// note")));
        let joined: String = texts.concat();
        assert_eq!(joined, "fn main() { let s = \"hi\"; // note\n}");
    }

    #[test]
    fn python_hash_comments_and_quotes() {
        let tokens = tokenize("python", "# just a comment\ndef f(x):\n    return 'v'");
        assert_eq!(tokens[0].0, Token::Comment);
        assert!(tokens.iter().any(|(k, t)| *k == Token::Keyword && t == "def"));
        assert!(tokens.iter().any(|(k, t)| *k == Token::Str && t == "'v'"));
    }

    #[test]
    fn numbers_do_not_eat_method_calls() {
        let tokens = tokenize("rust", "1.to_string() + 2.5e3");
        assert!(tokens.iter().any(|(k, t)| *k == Token::Num && t == "1"));
        assert!(tokens.iter().any(|(k, t)| *k == Token::Num && t == "2.5e3"));
    }

    #[test]
    fn call_identifiers_are_functions_and_caps_are_types() {
        let tokens = tokenize("rust", "Foo::build() bar");
        assert!(tokens.iter().any(|(k, t)| *k == Token::Type && t == "Foo"));
        assert!(tokens
            .iter()
            .any(|(k, t)| *k == Token::Function && t == "build"));
    }

    #[test]
    fn tokenizing_preserves_the_original_text_exactly() {
        let code = "SELECT * FROM t -- x\nWHERE a = 'b';";
        let joined: String = tokenize("sql", code).into_iter().map(|(_, t)| t).collect();
        assert_eq!(joined, code);
        assert!(!kinds(code, "sql").is_empty());
    }

    #[test]
    fn unterminated_strings_do_not_hang() {
        let joined: String = tokenize("rust", "let s = \"unterminated").into_iter().map(|(_, t)| t).collect();
        assert_eq!(joined, "let s = \"unterminated");
    }
}
