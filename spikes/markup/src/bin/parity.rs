//! Differential test: the Rust port vs the old engine's `RowlEngine_ParseMarkup` (libRowlEngineCore.so).
//!   parity <path to libRowlEngineCore.so> [cases]
//! Compares the JSON documents byte for byte; prints the first mismatches.

use markup_spike::parser;
use std::ffi::{c_char, CString};

type ParseFn = unsafe extern "C" fn(*const c_char, *mut c_char, u32, *mut u32) -> i32;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn pick<'a>(&mut self, v: &[&'a str]) -> &'a str {
        v[(self.next() % v.len() as u64) as usize]
    }
}

/// Random markup made of tag-ish fragments, text in several scripts, broken bytes and edge values.
fn gen(r: &mut Rng) -> Vec<u8> {
    let frags = [
        "<b>", "</b>", "<i>", "</i>", "<u>", "</u>", "<B>", "</I>", "<color=red>", "<color='#F00'>", "<color=\"#00ff7f\">", "<color=#GGG>",
        "<color=blurple>", "<color=#12345>", "</color>", "<size=24>", "<size=0>", "<size=512>", "<size=512.5>", "<size=-3>", "<size=1e2>",
        "</size>", "<br>", "<br/>", "<br />", "</br>", "<BR>", "<speed=2.0>", "<speed=0>", "<speed=100>", "<speed=nan>", "<speed 2>",
        "</speed>", "<pause=0.5>", "<pause=60>", "<pause=61>", "<pause=1.0/>", "</pause>", "<pause=.25>", "<shake intensity=3>",
        "<shake>", "<shake intensity=3 intensity=4>", "</shake>", "<wave speed=2 amplitude=4>", "<wave amplitude=1 speed=0.5>",
        "<wave speed=2>", "</wave>", "<dragon>", "<>", "< b>", "<b foo=1>", "<b hello", "a < b", "<3", "\\<b>", "\\", "<", ">",
        "</", "</x>", "\r\n", "\r", "\n", " ", "merhaba", "çğıöşü İ", "مرحبا", "日本語", "👍🏽", "👨‍👩‍👧", "e\u{301}", "\t", "=", "'", "\"",
        "<size = 12 >", "<COLOR = Lime>", "<speed=1.5e1>", "<pause=-0>", "<size=0x10>", "<size=1,5>",
    ];
    let mut out = Vec::new();
    for _ in 0..(1 + r.next() % 24) {
        if r.next() % 23 == 0 {
            // Invalid UTF-8 byte (never NUL: the C ABI takes a C string).
            out.push([0xff, 0xc3, 0x80, 0xe2, 0xed][(r.next() % 5) as usize]);
        } else {
            out.extend_from_slice(r.pick(&frags).as_bytes());
        }
    }
    out
}

fn old_json(f: &ParseFn, input: &[u8]) -> Option<String> {
    let c = CString::new(input.to_vec()).ok()?;
    let mut need = 0u32;
    // SAFETY: size query with a null buffer per the caller-buffer contract.
    let rc = unsafe { f(c.as_ptr(), std::ptr::null_mut(), 0, &mut need) };
    if rc != 0 && need == 0 {
        return None;
    }
    let mut buf = vec![0u8; need as usize + 1];
    // SAFETY: buffer holds `need + 1` bytes; the callee writes at most `bufferSize`.
    let rc = unsafe { f(c.as_ptr(), buf.as_mut_ptr() as *mut c_char, buf.len() as u32, &mut need) };
    if rc != 0 {
        return None;
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    Some(String::from_utf8_lossy(&buf[..end]).into_owned())
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let lib_path = a.first().expect("libRowlEngineCore.so yolu");
    let n: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(100_000);
    // SAFETY: loading the old engine library; only the pure, handle-free markup entry point is called.
    let lib = unsafe { libloading::Library::new(lib_path) }.expect("kütüphane");
    let f: libloading::Symbol<ParseFn> = unsafe { lib.get(b"RowlEngine_ParseMarkup\0") }.expect("sembol");
    let f: ParseFn = *f;
    let mut r = Rng(0x2545_f491_4f6c_dd1d);
    let (mut same, mut diff, mut skipped) = (0u64, 0u64, 0u64);
    let mut shown = 0;
    let mut fixed: Vec<Vec<u8>> = ["", "<b>hello", "<b><i></b></i>x", "a<pause=1>", "<pause=1><pause=2>", "\\<b>x", "<wave speed=1 amplitude=2>~"]
        .iter()
        .map(|s| s.as_bytes().to_vec())
        .collect();
    // Edges the random fragments never reach: size limit, diagnostic cap, number formatting.
    fixed.push("a".repeat(256 * 1024).into_bytes());
    fixed.push(format!("{}<b>", "x".repeat(256 * 1024)).into_bytes());
    fixed.push("<dragon>".repeat(5000).into_bytes());
    fixed.push("</b>\u{ff}".repeat(3000).into_bytes());
    let mut nums = String::new();
    for v in ["0.1", "1e-3", "12.345678", "3.4028235e38", "1e39", "0.000001", "7", "99.99999", "1.5e+1", "00012", "-0.0", "+2", "2.", ".5"] {
        nums += &format!("<size={v}>a</size><speed={v}>b</speed><pause={v}>c<wave speed={v} amplitude={v}>d</wave><shake intensity={v}>e</shake>");
    }
    fixed.push(nums.into_bytes());
    fixed.push("👨‍👩‍👧".repeat(20000).into_bytes());
    fixed.push([0xf0u8, 0x9f, 0x98].repeat(100));
    fixed.push(vec![0xed, 0xa0, 0x80, b'<', b'b', b'>', 0xc0, 0xaf, 0xf4, 0x90, 0x80, 0x80]);
    for i in 0..n + fixed.len() as u64 {
        let input = if (i as usize) < fixed.len() { fixed[i as usize].clone() } else { gen(&mut r) };
        let Some(want) = old_json(&f, &input) else {
            // The old C ABI rejects input over 256 KiB with INVALID_ARGUMENT (c_api_markup.cpp).
            println!("ATLANDI eski ABI reddetti: {} bayt", input.len());
            skipped += 1;
            continue;
        };
        let got = parser::markup_document_to_json(&parser::parse_markup(&input));
        if got == want {
            same += 1;
        } else {
            diff += 1;
            if shown < 5 {
                shown += 1;
                let p = want.bytes().zip(got.bytes()).position(|(x, y)| x != y).unwrap_or(want.len().min(got.len()));
                let lo = p.saturating_sub(80);
                println!("FARK girdi={:?}", String::from_utf8_lossy(&input));
                println!("  eski: …{}", String::from_utf8_lossy(&want.as_bytes()[lo..(p + 80).min(want.len())]));
                println!("  yeni: …{}", String::from_utf8_lossy(&got.as_bytes()[lo.min(got.len())..(p + 80).min(got.len())]));
            }
        }
    }
    println!("MARKUP_PARITY {}", serde_json::json!({"cases": same + diff, "same": same, "different": diff, "skipped": skipped}));
}
