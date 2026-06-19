use full_moon::tokenizer::{Lexer, Token, TokenType, LexerResult, StringLiteralQuoteType};
use full_moon::ast::LuaVersion;
use std::fmt::Write;

pub mod instrument;
/// Tokenizes lua code
pub fn tokenize(code: &str) -> LexerResult<Vec<Token>> {
    Lexer::new(code, LuaVersion::luau()).collect()
}
/// Converts lua tokens to strings
pub fn tokens_to_string(tokens: &[Token]) -> String {
    let mut result = String::new();
    for token in tokens {
        write!(result, "{}", token_to_string(token)).unwrap();
    }
    result
}

#[inline(always)]
pub fn token_to_string(token: &Token) -> String {
    match token.token_type() {
        TokenType::Whitespace { characters } => characters.to_string(),
        TokenType::SingleLineComment { comment } => {
            let mut s = String::with_capacity(2 + comment.len());
            s.push_str("--");
            s.push_str(comment);
            s
        },
        TokenType::MultiLineComment { comment, .. } => {
            let mut s = String::with_capacity(4 + comment.len());
            s.push_str("--[[");
            s.push_str(comment);
            s.push_str("]]");
            s
        },
        TokenType::Identifier { identifier } => identifier.to_string(),
        #[allow(unused_variables)]
        TokenType::StringLiteral { literal, quote_type, multi_line_depth } => {
            match quote_type {
                StringLiteralQuoteType::Single => {
                    let mut s = String::with_capacity(literal.len() + 2);
                    s.push('\'');
                    s.push_str(literal);
                    s.push('\'');
                    s
                },
                StringLiteralQuoteType::Double => {
                    let mut s = String::with_capacity(literal.len() + 2);
                    s.push('"');
                    s.push_str(literal);
                    s.push('"');
                    s
                },
                StringLiteralQuoteType::Brackets => {
                    let mut s = String::with_capacity(literal.len() + 4);
                    s.push_str("[[");
                    s.push_str(literal);
                    s.push_str("]]");
                    s
                },
                _ => literal.to_string(),
            }
        },
        TokenType::Number { text } => text.to_string(),
        TokenType::Symbol { symbol } => symbol.to_string(),
        _ => token.to_string(),
    }
}
/// Returns the type name of a token
pub fn token_type_name(token: &Token) -> &'static str {
    match token.token_type() {
        TokenType::Whitespace { .. } => "Whitespace",
        TokenType::SingleLineComment { .. } => "SingleLineComment",
        TokenType::MultiLineComment { .. } => "MultiLineComment",
        TokenType::Identifier { .. } => "Identifier",
        TokenType::StringLiteral { .. } => "StringLiteral",
        TokenType::Number { .. } => "Number",
        TokenType::Symbol { .. } => "Symbol",
        TokenType::Eof => "Eof",
        _ => "Unknown",
    }
}
/// Filters out insignificant tokens (white spaces, comments, etc)
pub fn filter_significant_tokens(tokens: &[Token]) -> Vec<Token> {
    tokens
        .iter()
        .filter(|token| match token.token_type() {
            TokenType::Whitespace { .. } => false,
            TokenType::SingleLineComment { .. } => false,
            TokenType::MultiLineComment { .. } => false,
            TokenType::Eof => false,
            _ => true,
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tokenize() {
        let code = "local x = 10";
        let tokens = tokenize(code).unwrap();
        assert!(tokens.len() > 0);
        let significant = filter_significant_tokens(&tokens);
        assert_eq!(significant.len(), 4);
    }

    #[test]
    fn test_tokens_to_string() {
        let code = "local x = 10";
        let tokens = tokenize(code).unwrap();
        let reconstructed = tokens_to_string(&tokens);
        assert_eq!(code, reconstructed);
    }
    
    #[test]
    fn test_complex_code() {
        let code = r#"
        function factorial(n)
            if n <= 1 then
                return 1
            else
                return n * factorial(n - 1)
            end
        end
        
        -- Calculate factorial of 5
        local result = factorial(5)
        print("Factorial of 5 is: " .. result)
        "#;
        
        let tokens = tokenize(code).unwrap();
        let reconstructed = tokens_to_string(&tokens);
        assert_eq!(code, reconstructed);

        let significant = filter_significant_tokens(&tokens);
        let identifiers_count = significant.iter()
            .filter(|token| matches!(token.token_type(), TokenType::Identifier { .. }))
            .count();
        assert!(identifiers_count > 0);

        let factorial_tokens: Vec<_> = significant.iter()
            .filter(|token| match token.token_type() {
                TokenType::Identifier { identifier } => identifier.to_string() == "factorial",
                _ => false,
            })
            .collect();
        assert!(!factorial_tokens.is_empty());
        
        let function_keywords = significant.iter()
            .filter(|token| match token.token_type() {
                TokenType::Symbol { symbol } => symbol.to_string() == "function",
                _ => false,
            })
            .count();
        
        let function_tokens_any_type = significant.iter()
            .filter(|token| {
                match token.token_type() {
                    TokenType::Symbol { symbol } => symbol.to_string() == "function",
                    TokenType::Identifier { identifier } => identifier.to_string() == "function",
                    _ => false,
                }
            })
            .count();
        
        assert!(function_tokens_any_type > 0 || function_keywords > 0);
    }
    
    #[test]
    fn test_token_type_name() {
        let code = "local x = 'hello' -- comment";
        let tokens = tokenize(code).unwrap();
        let types: Vec<_> = tokens.iter().map(token_type_name).collect();
        
        assert!(types[0] == "Symbol" || types[0] == "Identifier");
        assert_eq!(types[1], "Whitespace");
        assert_eq!(types[2], "Identifier");
        assert_eq!(types[3], "Whitespace");
        assert_eq!(types[4], "Symbol");
        assert_eq!(types[5], "Whitespace");
        assert_eq!(types[6], "StringLiteral");
        assert_eq!(types[7], "Whitespace");
        assert_eq!(types[8], "SingleLineComment");
    }
    
    #[test]
    fn test_comments() {
        let code = "local x = 10 -- This is a comment\n--[[ And this\nis a multi-line\ncomment --]]";
        let tokens = tokenize(code).unwrap();
        
        let comments: Vec<_> = tokens.iter()
            .filter(|token| matches!(token.token_type(), 
                TokenType::SingleLineComment { .. } | 
                TokenType::MultiLineComment { .. }
            ))
            .collect();
        
        assert_eq!(comments.len(), 2);
        
        let reconstructed = tokens_to_string(&tokens);
        assert_eq!(code, reconstructed);
        
        let significant = filter_significant_tokens(&tokens);
        assert_eq!(significant.len(), 4);
    }
    
    #[test]
    fn test_string_literals() {
        let code = r#"local single = 'single quoted'
        local double = "double quoted"
        local multi = [[
            This is a
            multi-line string
        ]]"#;
        
        let tokens = tokenize(code).unwrap();
        
        let strings: Vec<_> = tokens.iter()
            .filter(|token| matches!(token.token_type(), TokenType::StringLiteral { .. }))
            .collect();
        
        assert_eq!(strings.len(), 3);
        
        let reconstructed = tokens_to_string(&tokens);
        assert_eq!(code, reconstructed);
    }
    
    #[test]
    fn test_error_handling() {
        let invalid_code = "local x = 'unclosed string";
        let result = tokenize(invalid_code);
        match result {
            LexerResult::Fatal(_) => {},
            LexerResult::Recovered(_, _) => {},
            LexerResult::Ok(_) => panic!("Expected tokenization to fail for unclosed string"),
        }
        
        let luau_code = "local t: {number} = {1, 2, 3}";
        let result = tokenize(luau_code);
        match result {
            LexerResult::Ok(_) => {},
            LexerResult::Recovered(_, _) => {},
            LexerResult::Fatal(errors) => panic!("Expected tokenization to succeed for Luau code: {:?}", errors),
        }
    }
}
