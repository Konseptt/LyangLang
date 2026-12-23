use crate::error::NepalError;
use crate::token::Token;

pub struct Lexer {
    input: Vec<char>,
    position: usize,
    /// Source line of each token, parallel to the `tokenize` result.
    pub lines: Vec<usize>,
}

impl Lexer {
    pub fn new(input: &str) -> Self {
        Lexer {
            input: input.chars().collect(),
            position: 0,
            lines: Vec::new(),
        }
    }

    pub fn tokenize(&mut self) -> Result<Vec<Token>, NepalError> {
        let mut tokens = Vec::new();
        let (mut line, mut counted) = (1, 0);
        while self.position < self.input.len() {
            self.skip_whitespace();
            if self.position >= self.input.len() {
                break;
            }

            line += self.input[counted..self.position].iter().filter(|c| **c == '\n').count();
            counted = self.position;

            // Skip comments
            if self.position + 1 < self.input.len() 
                && self.input[self.position] == '/' 
                && self.input[self.position + 1] == '/' {
                self.skip_until_newline();
                continue;
            }

            // Try to match keywords from longest to shortest to avoid partial matches
            // peek_char returns None only at end-of-input, which is already
            // excluded by the bounds check above; the None arm is defensive.
            let current_char = match self.peek_char() {
                Some(c) => c,
                None => break,
            };
            match current_char {
                'b' if self.match_keyword("bhane") => tokens.push(Token::Bhane),
                'b' if self.match_keyword("bhag") => tokens.push(Token::Bhag),
                'b' if self.match_keyword("babaal") => tokens.push(Token::Babaal),
                'b' if self.match_keyword("bol mug") => tokens.push(Token::BolMug),
                'b' if self.match_keyword("bhan") => tokens.push(Token::Bhan),
                'o' if self.match_keyword("oi mug") => tokens.push(Token::OiMug),
                'm' if self.match_keyword("mug") => tokens.push(Token::Mug),
                'j' if self.match_keyword("jod") => tokens.push(Token::Jod),
                'g' if self.match_keyword("ghata") => tokens.push(Token::Ghata),
                'g' if self.match_keyword("guna") => tokens.push(Token::Guna),
                'l' if self.match_keyword("lai") => tokens.push(Token::Lai),
                'l' if self.match_keyword("laamo") => tokens.push(Token::Laamo),
                'y' if self.match_keyword("yadi") => tokens.push(Token::Yedi),
                'y' if self.match_keyword("yedi") => tokens.push(Token::Yedi),
                's' if self.match_keyword("sakiyo") => tokens.push(Token::Sakiyo),
                'a' if self.match_keyword("aile") => tokens.push(Token::Aile),
                'f' if self.match_keyword("feri") => tokens.push(Token::Feri),
                '=' => {
                    self.position += 1;
                    if self.position < self.input.len() && self.input[self.position] == '=' {
                        self.position += 1;
                        tokens.push(Token::IsEquals);
                    } else {
                        tokens.push(Token::Equals);
                    }
                }
                '!' => {
                    self.position += 1;
                    if self.position < self.input.len() && self.input[self.position] == '=' {
                        self.position += 1;
                        tokens.push(Token::NotEquals);
                    } else {
                        return Err(NepalError::at("Lexical", line, "Expected '=' after '!'"));
                    }
                }
                '+' => {
                    self.position += 1;
                    tokens.push(Token::Plus);
                }
                '<' | '>' => {
                    self.position += 1;
                    let or_equal = self.peek_char() == Some('=');
                    self.position += or_equal as usize;
                    tokens.push(match (current_char, or_equal) {
                        ('<', false) => Token::Less,
                        ('<', true) => Token::LessEq,
                        (_, false) => Token::Greater,
                        (_, true) => Token::GreaterEq,
                    });
                }
                '-' | '*' | '/' | '%' | '(' | ')' | '[' | ']' => {
                    self.position += 1;
                    tokens.push(match current_char {
                        '-' => Token::Minus,
                        '*' => Token::Star,
                        '/' => Token::Slash,
                        '%' => Token::Percent,
                        '(' => Token::LParen,
                        ')' => Token::RParen,
                        '[' => Token::LBracket,
                        _ => Token::RBracket,
                    });
                }
                ',' => {
                    self.position += 1;
                    tokens.push(Token::Comma);
                }
                '"' => {
                    tokens.push(Token::String(self.read_string().map_err(|m| NepalError::at("Lexical", line, m))?));
                }
                c if c.is_alphabetic() || c == '_' => {
                    tokens.push(Token::Identifier(self.read_identifier()));
                }
                c if c.is_numeric() => {
                    tokens.push(self.read_number().map_err(|m| NepalError::at("Lexical", line, m))?);
                }
                '\n' | '\r' => {
                    self.position += 1;
                    continue;
                }
                _ => {
                    return Err(NepalError::at(
                        "Lexical",
                        line,
                        format!("Invalid character found: '{}'", current_char),
                    ))
                }
            }
            self.lines.resize(tokens.len(), line);
        }
        Ok(tokens)
    }

    fn peek_char(&self) -> Option<char> {
        self.input.get(self.position).copied()
    }

    fn match_keyword(&mut self, keyword: &str) -> bool {
        let chars: Vec<char> = keyword.chars().collect();
        if self.input[self.position..].starts_with(&chars) {
            // Ensure the keyword ends on an identifier boundary: the char
            // immediately following the matched run must not be an identifier
            // continuation char (alphanumeric or '_'). Otherwise a run like
            // `babaalx` would wrongly tokenize as keyword `babaal` + `x`.
            // Multi-word keywords (e.g. "bol mug") embed a space, which is not
            // an identifier char, so their internal boundary is unaffected.
            let next = self.input.get(self.position + chars.len());
            if let Some(c) = next {
                if c.is_alphanumeric() || *c == '_' {
                    return false;
                }
            }
            self.position += chars.len();
            true
        } else {
            false
        }
    }

    fn skip_whitespace(&mut self) {
        while self.position < self.input.len() && self.input[self.position].is_whitespace() {
            self.position += 1;
        }
    }

    fn read_identifier(&mut self) -> String {
        let start = self.position;
        while self.position < self.input.len() {
            let c = self.input[self.position];
            if c.is_alphanumeric() || c == '_' {
                self.position += 1;
            } else {
                break;
            }
        }
        self.input[start..self.position].iter().collect()
    }

    fn read_number(&mut self) -> Result<Token, &'static str> {
        let start = self.position;
        while self.position < self.input.len() && self.input[self.position].is_numeric() {
            self.position += 1;
        }
        let digit = |c: Option<&char>| c.is_some_and(|c| c.is_ascii_digit());
        let decimal = self.peek_char() == Some('.') && digit(self.input.get(self.position + 1));
        if decimal {
            self.position += 1;
            while digit(self.input.get(self.position)) {
                self.position += 1;
            }
        }
        let num_str: String = self.input[start..self.position].iter().collect();
        if decimal {
            return match num_str.parse::<f64>() {
                Ok(d) if d.is_finite() => Ok(Token::Decimal(d)),
                _ => Err("Invalid number"),
            };
        }
        num_str.parse().map(Token::Number).map_err(|_| "Invalid number")
    }

    fn read_string(&mut self) -> Result<String, &'static str> {
        self.position += 1; // Skip opening quote
        let start = self.position;
        while self.position < self.input.len() && self.input[self.position] != '"' {
            self.position += 1;
        }
        if self.position >= self.input.len() {
            return Err("Unterminated string");
        }
        let result = self.input[start..self.position].iter().collect();
        self.position += 1; // Skip closing quote
        Ok(result)
    }

    fn skip_until_newline(&mut self) {
        while self.position < self.input.len() && !matches!(self.input[self.position], '\n' | '\r') {
            self.position += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yadi_maps_to_same_token_as_yedi() {
        let mut a = Lexer::new("yadi");
        let mut b = Lexer::new("yedi");
        assert_eq!(a.tokenize().unwrap(), vec![Token::Yedi]);
        assert_eq!(b.tokenize().unwrap(), vec![Token::Yedi]);
    }

    #[test]
    fn identifier_allows_digits_and_underscore() {
        let mut l = Lexer::new("num_1 num2");
        assert_eq!(
            l.tokenize().unwrap(),
            vec![
                Token::Identifier("num_1".into()),
                Token::Identifier("num2".into()),
            ]
        );
    }

    #[test]
    fn guna_bhag_keywords() {
        let mut l = Lexer::new("guna bhag");
        assert_eq!(l.tokenize().unwrap(), vec![Token::Guna, Token::Bhag]);
    }
}
