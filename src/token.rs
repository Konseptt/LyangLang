#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    OiMug,
    BolMug,
    Mug,
    Identifier(String),
    Number(i64),
    Decimal(f64),
    String(String),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Less,
    Greater,
    LessEq,
    GreaterEq,
    Bhan,
    Jod,
    Ghata,
    Guna,
    Bhag,
    Lai,
    Equals,
    Comma,
    IsEquals,
    NotEquals,
    Yedi,     // Replace If with Yedi
    Bhane,    // Replace Then with Bhane
    Sakiyo,   // Replace End with Sakiyo
    Babaal, // For true
    Laamo,  // For false
    Aile,  // New: for else if
    Feri,  // New: for "feri" keyword
}
