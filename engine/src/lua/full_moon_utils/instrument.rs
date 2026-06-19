use full_moon::tokenizer::{Token, TokenType, LexerResult};
use std::fmt::Write;
use super::{tokenize, token_to_string};

static TIMER_CALL_TEXT: &str = " __TIMER__();";
/// Injects timer into lua functions (and more)
pub fn instrument_functions(code: &str) -> Result<String, String> {
    let tokens = match tokenize(code) {
        LexerResult::Ok(tokens) => tokens,
        LexerResult::Recovered(tokens, _) => tokens,
        LexerResult::Fatal(errors) => {
            let mut error = String::with_capacity(128);
            error.push_str("Failed to tokenize Lua code: ");
            write!(&mut error, "{:?}", errors).unwrap();
            return Err(error);
        }
    };
    let mut result = String::with_capacity(code.len() + (code.len() / 20));
    let mut i = 0;

    while i < tokens.len() {
        let token = &tokens[i];
        let token_str = token_to_string(token);
        result.push_str(&token_str);

        if is_function_token_str(&token_str) {
            i += 1;
            let mut paren_depth = 0;
            let mut found_closing_paren = false;
            
            while i < tokens.len() {
                let tk = &tokens[i];
                let tk_str = token_to_string(tk);
                result.push_str(&tk_str);
                
                if let TokenType::Symbol { .. } = tk.token_type() {
                    if tk_str == "(" {
                        paren_depth += 1;
                    } else if tk_str == ")" {
                        paren_depth -= 1;
                        if paren_depth == 0 {
                            found_closing_paren = true;
                            i += 1;
                            break;
                        }
                    }
                }
                
                i += 1;
            }
            
            if !found_closing_paren {
                return Err(get_error_message("unclosed function parameter list"));
            }
            // Consume a Luau return type annotation if present.
            if i < tokens.len() {
                if let TokenType::Symbol { symbol } = tokens[i].token_type() {
                    if symbol.to_string() == ":" {
                        let colon_str = token_to_string(&tokens[i]);
                        result.push_str(&colon_str);
                        i += 1;
                        while i < tokens.len() {
                            match tokens[i].token_type() {
                                TokenType::Whitespace { .. } => {
                                    let ws_str = token_to_string(&tokens[i]);
                                    result.push_str(&ws_str);
                                    i += 1;
                                },
                                _ => break,
                            }
                        }
                        if i < tokens.len() {
                            let next_token_str = token_to_string(&tokens[i]);
                            result.push_str(&next_token_str);
                            i += 1;
                        }
                    }
                }
            }
            insert_timer_call_to_output(&mut result);
            continue;
        } else if is_do_token_str(&token_str) || is_repeat_token_str(&token_str) {
            insert_timer_call_to_output(&mut result);
        }
        
        i += 1;
    }
    Ok(result)
}

fn insert_timer_call_to_output(result: &mut String) {
    result.push_str(TIMER_CALL_TEXT);
}

fn is_function_token_str(token_str: &str) -> bool {
    token_str == "function"
}

fn is_do_token_str(token_str: &str) -> bool {
    token_str == "do"
}

fn is_repeat_token_str(token_str: &str) -> bool {
    token_str == "repeat"
}

fn get_error_message(msg: &str) -> String {
    static PREFIX: &str = "Syntax error: ";
    let mut error = String::with_capacity(PREFIX.len() + msg.len());
    error.push_str(PREFIX);
    error.push_str(msg);
    error
}

pub fn is_local_function(tokens: &[Token], pos: usize) -> bool {
    if pos + 2 >= tokens.len() {
        return false;
    }
    
    let pos_str = token_to_string(&tokens[pos]);
    let is_local = pos_str == "local";
    let mut next_pos = pos + 1;
    while next_pos < tokens.len() {
        match tokens[next_pos].token_type() {
            TokenType::Whitespace { .. } => next_pos += 1,
            _ => break,
        }
    }
    
    if next_pos >= tokens.len() {
        return false;
    }
    
    let next_str = token_to_string(&tokens[next_pos]);
    let is_function = next_str == "function";
    
    is_local && is_function
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_instrument_simple_function() {
        let code = "function test() return 1 end";
        let result = instrument_functions(code).unwrap();
        
        assert_eq!(result, "function test() __TIMER__(); return 1 end");
    }
    
    #[test]
    fn test_instrument_with_parameters() {
        let code = "function add(a, b) return a + b end";
        let result = instrument_functions(code).unwrap();
        
        assert_eq!(result, "function add(a, b) __TIMER__(); return a + b end");
    }
    
    #[test]
    fn test_instrument_with_whitespace() {
        let code = "function test()\n    return 1\nend";
        let result = instrument_functions(code).unwrap();
        
        assert_eq!(result, "function test() __TIMER__();\n    return 1\nend");
    }
    
    #[test]
    fn test_instrument_multiple_functions() {
        let code = "function foo() return 1 end\nfunction bar() return 2 end";
        let result = instrument_functions(code).unwrap();
        
        assert_eq!(result, "function foo() __TIMER__(); return 1 end\nfunction bar() __TIMER__(); return 2 end");
    }
    
    #[test]
    fn test_preserve_comments() {
        let code = "function test() -- Comment\n    return 1\nend";
        let result = instrument_functions(code).unwrap();
        
        assert_eq!(result, "function test() __TIMER__(); -- Comment\n    return 1\nend");
    }
    
    #[test]
    fn test_instrument_do_statement() {
        let code = "for i=1,10 do print(i) end";
        let result = instrument_functions(code).unwrap();
        
        assert_eq!(result, "for i=1,10 do __TIMER__(); print(i) end");
    }
    
    #[test]
    fn test_instrument_repeat_statement() {
        let code = "repeat print('loop') until false";
        let result = instrument_functions(code).unwrap();
        
        assert_eq!(result, "repeat __TIMER__(); print('loop') until false");
    }
    
    #[test]
    fn test_instrument_complex_loops() {
        let code = "for i=1,10 do\n    if i % 2 == 0 then\n        print('even')\n    end\nend";
        let result = instrument_functions(code).unwrap();
        
        assert_eq!(result, "for i=1,10 do __TIMER__();\n    if i % 2 == 0 then\n        print('even')\n    end\nend");
    }
    
    #[test]
    fn test_instrument_nested_statements() {
        let code = "function outer()\n    local x = 10\n    repeat\n        x = x - 1\n        if x == 5 then\n            for i=1,3 do print(i) end\n        end\n    until x <= 0\nend";
        let result = instrument_functions(code).unwrap();
        
        assert_eq!(result, "function outer() __TIMER__();\n    local x = 10\n    repeat __TIMER__();\n        x = x - 1\n        if x == 5 then\n            for i=1,3 do __TIMER__(); print(i) end\n        end\n    until x <= 0\nend");
    }

    #[test]
    fn test_instrument_luau_type_annotations() {
        let code = "function add(a: number, b: number) return a + b end";
        let result = instrument_functions(code).unwrap();
        assert_eq!(result, "function add(a: number, b: number) __TIMER__(); return a + b end");
    }
    
    #[test]
    fn test_instrument_luau_return_type() {
        let code = "function concat(a: string, b: string): string return a .. b end";
        let result = instrument_functions(code).unwrap();
        assert_eq!(result, "function concat(a: string, b: string): string __TIMER__(); return a .. b end");
    }
}