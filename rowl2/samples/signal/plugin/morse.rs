//! Turns a text into Morse code: a plugin for the scripts of the mod.
//!
//! What a plugin has to look like stands in `crates/systems/rowl-wasm/src/lib.rs`. `build.sh`
//! makes `mod/assets/plugins/morse.wasm` of this file; nothing else is needed.

use std::alloc::{Layout, alloc};

#[link(wasm_import_module = "rowl")]
// SAFETY: The host import reads the message and traps instead of returning.
unsafe extern "C" {
    fn fail(at: i32, size: i32);
}

// SAFETY: No other function of the plugin has this name.
#[unsafe(no_mangle)]
pub extern "C" fn rowl_alloc(size: i32) -> i32 {
    let unsigned = size as u32 as usize;
    let wanted = if unsigned == 0 { 1 } else { unsigned };
    let layout = match Layout::from_size_align(wanted, 1) {
        Ok(layout) => layout,
        Err(_) => return 0,
    };
    // SAFETY: The layout has a non-zero size and unit alignment.
    let ptr = unsafe { alloc(layout) };
    if ptr.is_null() {
        0
    } else {
        ptr as usize as i32
    }
}

// SAFETY: No other function of the plugin has this name.
#[unsafe(no_mangle)]
pub extern "C" fn morse(at: i32, size: i32) -> i64 {
    let at_unsigned = at as u32 as usize;
    let size_unsigned = size as u32 as usize;
    let bytes: &[u8] = if size_unsigned == 0 {
        &[]
    } else {
        // SAFETY: The host supplies a valid buffer of this length.
        unsafe { core::slice::from_raw_parts(at_unsigned as *const u8, size_unsigned) }
    };
    let json = match core::str::from_utf8(bytes) {
        Ok(json) => json,
        Err(_) => fail_text("morse: one text is expected"),
    };
    let output = match translate(json) {
        Some(output) => output,
        None => fail_text("morse: one text is expected"),
    };
    // The memory of a call ends with it, so nobody has to free the answer.
    let output: &'static [u8] = output.into_bytes().leak();
    ((output.as_ptr() as usize as i64) << 32) | output.len() as i64
}

fn fail_text(message: &str) -> ! {
    // SAFETY: The host import reads these bytes and traps instead of returning.
    unsafe {
        fail(message.as_ptr() as usize as i32, message.len() as i32);
        core::arch::wasm32::unreachable()
    }
}

/// The arguments and the answer are JSON; `None` if they are not one text.
fn translate(json: &str) -> Option<String> {
    let chars: Vec<char> = json.chars().collect();
    let mut pos = 0usize;
    skip_ws(&chars, &mut pos);
    if chars.get(pos) != Some(&'[') {
        return None;
    }
    pos += 1;
    skip_ws(&chars, &mut pos);
    if chars.get(pos) != Some(&'"') {
        return None;
    }
    pos += 1;
    let mut text = String::new();
    loop {
        let c = *chars.get(pos)?;
        pos += 1;
        match c {
            '"' => break,
            '\\' => {
                let escaped = *chars.get(pos)?;
                pos += 1;
                match escaped {
                    '"' => text.push('"'),
                    '\\' => text.push('\\'),
                    '/' => text.push('/'),
                    'b' => text.push('\u{0008}'),
                    'f' => text.push('\u{000c}'),
                    'n' => text.push('\n'),
                    'r' => text.push('\r'),
                    't' => text.push('\t'),
                    'u' => {
                        let unit = parse_hex4(&chars, pos)?;
                        pos += 4;
                        if (0xd800..=0xdbff).contains(&unit) {
                            if chars.get(pos) != Some(&'\\') {
                                return None;
                            }
                            if chars.get(pos + 1) != Some(&'u') {
                                return None;
                            }
                            pos += 2;
                            let low = parse_hex4(&chars, pos)?;
                            if !(0xdc00..=0xdfff).contains(&low) {
                                return None;
                            }
                            pos += 4;
                            let value = 0x10000 + ((unit - 0xd800) << 10) + (low - 0xdc00);
                            text.push(char::from_u32(value)?);
                        } else if (0xdc00..=0xdfff).contains(&unit) {
                            return None;
                        } else {
                            text.push(char::from_u32(unit)?);
                        }
                    }
                    _ => return None,
                }
            }
            c if c < '\u{0020}' => return None,
            c => text.push(c),
        }
    }
    skip_ws(&chars, &mut pos);
    if chars.get(pos) != Some(&']') {
        return None;
    }
    pos += 1;
    skip_ws(&chars, &mut pos);
    if pos != chars.len() {
        return None;
    }
    let mut result = String::new();
    let mut in_word = false;
    let mut word_break = false;
    for c in text.chars() {
        if c.is_whitespace() {
            if in_word {
                in_word = false;
                word_break = true;
            }
            continue;
        }
        let code = match morse_code(c) {
            Some(code) => code,
            None => continue,
        };
        if in_word {
            result.push(' ');
        } else if word_break {
            result.push_str(" / ");
            word_break = false;
            in_word = true;
        } else {
            in_word = true;
        }
        result.push_str(code);
    }
    Some(format!("\"{result}\""))
}

fn morse_code(c: char) -> Option<&'static str> {
    let code = match c {
        'A' | 'a' => ".-",
        'B' | 'b' => "-...",
        'C' | 'c' | 'Ç' | 'ç' => "-.-.",
        'D' | 'd' => "-..",
        'E' | 'e' => ".",
        'F' | 'f' => "..-.",
        'G' | 'g' | 'Ğ' | 'ğ' => "--.",
        'H' | 'h' => "....",
        'I' | 'i' | 'İ' | 'ı' => "..",
        'J' | 'j' => ".---",
        'K' | 'k' => "-.-",
        'L' | 'l' => ".-..",
        'M' | 'm' => "--",
        'N' | 'n' => "-.",
        'O' | 'o' | 'Ö' | 'ö' => "---",
        'P' | 'p' => ".--.",
        'Q' | 'q' => "--.-",
        'R' | 'r' => ".-.",
        'S' | 's' | 'Ş' | 'ş' => "...",
        'T' | 't' => "-",
        'U' | 'u' | 'Ü' | 'ü' => "..-",
        'V' | 'v' => "...-",
        'W' | 'w' => ".--",
        'X' | 'x' => "-..-",
        'Y' | 'y' => "-.--",
        'Z' | 'z' => "--..",
        '0' => "-----",
        '1' => ".----",
        '2' => "..---",
        '3' => "...--",
        '4' => "....-",
        '5' => ".....",
        '6' => "-....",
        '7' => "--...",
        '8' => "---..",
        '9' => "----.",
        _ => return None,
    };
    Some(code)
}

fn parse_hex4(chars: &[char], start: usize) -> Option<u32> {
    let mut value = 0u32;
    let mut offset = 0usize;
    while offset < 4 {
        let index = start.checked_add(offset)?;
        let c = *chars.get(index)?;
        let digit = match c {
            '0'..='9' => c as u32 - '0' as u32,
            'a'..='f' => c as u32 - 'a' as u32 + 10,
            'A'..='F' => c as u32 - 'A' as u32 + 10,
            _ => return None,
        };
        value = value * 16 + digit;
        offset += 1;
    }
    Some(value)
}

fn skip_ws(chars: &[char], pos: &mut usize) {
    while let Some(&c) = chars.get(*pos) {
        if c == ' ' || c == '\t' || c == '\n' || c == '\r' {
            *pos += 1;
        } else {
            break;
        }
    }
}
