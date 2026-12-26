//! What a plugin can do, and what it cannot.
#![deny(unsafe_code)]

use rowl_schema::Value;
use rowl_wasm::{Limits, Plugin, PluginError};

/// A test is not optimized, and all of them would take long.
const FEW: Limits = Limits {
    steps: 1_000_000,
    memory: 16 << 20,
};

/// Room is given at 1024. `body` stands beside it.
fn text(body: &str) -> String {
    format!(
        r#"(module
            (import "rowl" "fail" (func $fail (param i32 i32)))
            (memory (export "memory") 1)
            (func (export "rowl_alloc") (param i32) (result i32) i32.const 1024)
            {body})"#
    )
}

fn plugin(body: &str) -> Plugin {
    Plugin::new(&wat::parse_str(text(body)).unwrap(), Limits::default()).unwrap()
}

/// A function that returns `answer`, which lies at 16.
fn says(answer: &str) -> Plugin {
    let size = answer.len();
    let data = answer.replace('"', "\\22");
    plugin(&format!(
        r#"(data (i32.const 16) "{data}")
        (func (export "go") (param i32 i32) (result i64) i64.const {})"#,
        (16u64 << 32) | size as u64
    ))
}

#[test]
fn it_gets_the_arguments_and_answers() {
    // Gives back what it got.
    let echo = plugin(
        r#"(func (export "go") (param i32 i32) (result i64)
            (i64.or (i64.shl (i64.extend_i32_u (local.get 0)) (i64.const 32))
                (i64.extend_i32_u (local.get 1))))"#,
    );
    let all = [
        Value::Int(-3),
        Value::Float(0.5),
        Value::Text("ağaç \"1\"".into()),
        Value::List(vec![Value::Null, Value::Bool(true)]),
        Value::Map([("a".to_owned(), Value::Int(1))].into()),
    ];
    assert_eq!(echo.call("go", &all), Ok(Value::List(all.to_vec())));
    assert_eq!(echo.call("go", &[]), Ok(Value::List(Vec::new())));
    // A MiB with the brackets and quotes, and not a byte more.
    let long = |size: usize| [Value::Text("x".repeat(size - 4))];
    let big = Plugin::new(
        &wat::parse_str(
            text(
                r#"(func (export "go") (param i32 i32) (result i64) (i64.extend_i32_u (local.get 1)))"#,
            )
            .replace("\"memory\") 1", "\"memory\") 20"),
        )
        .unwrap(),
        Limits::default(),
    )
    .unwrap();
    assert!(matches!(
        big.call("go", &long(1 << 20)),
        Err(PluginError::Answer(_))
    ));
    assert_eq!(
        big.call("go", &long((1 << 20) + 1)),
        Err(PluginError::TooLarge)
    );
}

#[test]
fn an_answer_has_to_be_one() {
    let two = Value::List(vec![Value::Int(1), Value::Int(2)]);
    assert_eq!(says("[1,2]").call("go", &[]), Ok(two));
    let nothing = plugin(r#"(func (export "go") (param i32 i32) (result i64) i64.const 0)"#);
    assert_eq!(nothing.call("go", &[]), Ok(Value::Null));
    for wrong in ["{", "1 2"] {
        let answer = says(wrong).call("go", &[]);
        assert!(matches!(answer, Err(PluginError::Answer(_))), "{answer:?}");
    }
    let answer = |answer: u64| {
        plugin(&format!(
            r#"(func (export "go") (param i32 i32) (result i64) i64.const {})"#,
            answer.cast_signed()
        ))
        .call("go", &[])
    };
    // The memory ends at 65536.
    let outside = PluginError::Answer("it lies outside of the memory".to_owned());
    assert_eq!(answer((65_535 << 32) | 2), Err(outside.clone()));
    assert_eq!(answer((0xffff_ffff << 32) | 1), Err(outside));
    assert_eq!(answer((1 << 20) + 1), Err(PluginError::TooLarge));
}

#[test]
fn it_forgets_everything() {
    // Counts in its memory, and says how often: "1", "2".
    let count = plugin(
        r#"(data (i32.const 16) "0")
        (func (export "go") (param i32 i32) (result i64)
            (i32.store8 (i32.const 16) (i32.add (i32.load8_u (i32.const 16)) (i32.const 1)))
            i64.const 0x1000000001)"#,
    );
    for _ in 0..3 {
        assert_eq!(count.call("go", &[]), Ok(Value::Int(1)));
    }
    // What a compiler wants to be called first is called.
    let begun = plugin(
        r#"(data (i32.const 16) "0")
        (func (export "_initialize") (i32.store8 (i32.const 16) (i32.const 55)))
        (func (export "go") (param i32 i32) (result i64) i64.const 0x1000000001)"#,
    );
    assert_eq!(begun.call("go", &[]), Ok(Value::Int(7)));
}

#[test]
fn it_cannot_take_everything() {
    let few = |body: &str| Plugin::new(&wat::parse_str(text(body)).unwrap(), FEW).unwrap();
    let go = |body: &str| {
        few(&format!(
            r#"(func $go (export "go") (param i32 i32) (result i64) {body} i64.const 0)"#
        ))
        .call("go", &[])
    };
    assert_eq!(go("(loop $a (br $a))"), Err(PluginError::TooLong));
    let grow = |pages: u32| go(&format!("(drop (memory.grow (i32.const {pages})))"));
    assert_eq!(grow(255), Ok(Value::Null));
    assert_eq!(grow(256), Err(PluginError::TooMuchMemory));
    let deep = go("(drop (call $go (i32.const 0) (i32.const 0)))");
    assert!(matches!(deep, Err(PluginError::Stopped(_))), "{deep:?}");
    let stopped = go("unreachable");
    assert!(
        matches!(stopped, Err(PluginError::Stopped(_))),
        "{stopped:?}"
    );
    // Already before the first step.
    let large = text("").replace("\"memory\") 1", "\"memory\") 257");
    let large = Plugin::new(&wat::parse_str(large).unwrap(), FEW).unwrap();
    assert_eq!(large.call("go", &[]), Err(PluginError::TooMuchMemory));
    let start = few("(func $s (loop $a (br $a))) (start $s)");
    assert_eq!(start.call("go", &[]), Err(PluginError::TooLong));
}

#[test]
fn it_says_what_is_wrong() {
    let fails = |at: i32, size: i32| {
        plugin(&format!(
            r#"(data (i32.const 16) "no\0asuch card")
            (func (export "go") (param i32 i32) (result i64)
                (call $fail (i32.const {at}) (i32.const {size})) i64.const 0)"#
        ))
        .call("go", &[])
    };
    assert_eq!(
        fails(16, 12),
        Err(PluginError::Failed("no such card".into()))
    );
    let blank = "the plugin failed without a text";
    assert_eq!(fails(16, 0), Err(PluginError::Failed(blank.into())));
    assert_eq!(fails(-1, 12), Err(PluginError::Failed(blank.into())));
    let echo = plugin(r#"(func (export "one") (param i32) (result i32) i32.const 0)"#);
    for name in ["none", "one", "memory", "rowl_alloc"] {
        let missing = PluginError::NoFunction(name.to_owned());
        assert_eq!(echo.call(name, &[]), Err(missing));
    }
}

#[test]
fn only_a_plugin_is_read() {
    let new = |file: &[u8]| Plugin::new(file, Limits::default()).map(|_| ());
    assert!(matches!(new(b"nothing"), Err(PluginError::Broken(_))));
    let clock = r#"(module (import "wasi" "clock" (func)))"#;
    let clock = new(&wat::parse_str(clock).unwrap()).unwrap_err();
    assert_eq!(clock, PluginError::Import("wasi.clock".into()));
    // The right name, but of another kind.
    let fail = r#"(module (import "rowl" "fail" (func (param i64))))"#;
    let fail = Plugin::new(&wat::parse_str(fail).unwrap(), Limits::default()).unwrap();
    assert!(matches!(fail.call("go", &[]), Err(PluginError::Stopped(_))));
    assert_eq!(new(&vec![0; (8 << 20) + 1]), Err(PluginError::TooLarge));
}

#[test]
fn it_cannot_get_more_by_a_trick() {
    // There is no room for the arguments.
    let none = text(r#"(func (export "go") (param i32 i32) (result i64) i64.const 0)"#);
    let none = none.replace("i32.const 1024", "i32.const 0");
    let none = Plugin::new(&wat::parse_str(none).unwrap(), FEW).unwrap();
    assert_eq!(none.call("go", &[]), Err(PluginError::TooMuchMemory));
    // Several memories would each have the limit of one.
    let two = Plugin::new(&wat::parse_str(text("(memory 1)")).unwrap(), FEW);
    assert!(matches!(two, Err(PluginError::Broken(_))));
    // A reason that is as long as the memory.
    let long = plugin(
        r#"(func (export "go") (param i32 i32) (result i64)
            (memory.fill (i32.const 0) (i32.const 0x61) (i32.const 65536))
            (call $fail (i32.const 0) (i32.const 65536)) i64.const 0)"#,
    );
    let Err(PluginError::Failed(why)) = long.call("go", &[]) else {
        panic!("it does not fail");
    };
    assert!(why.starts_with("aaa") && why.len() < 1100, "{}", why.len());
}

/// Made of real Rust and not by hand: the plugin of the sample mod.
#[test]
fn the_plugin_of_the_sample_mod_works() {
    let file = include_bytes!("../../../../samples/signal/mod/assets/plugins/morse.wasm");
    let plugin = Plugin::new(file, Limits::default()).unwrap();
    let morse = |text: &str| plugin.call("morse", &[Value::Text(text.to_owned())]);
    for (text, code) in [
        ("SOS", "... --- ..."),
        ("Fener burada", "..-. . -. . .-. / -... ..- .-. .- -.. .-"),
        (
            "  çĞıİöşÜ \t\n 09 ",
            "-.-. --. .. .. --- ... ..- / ----- ----.",
        ),
        ("a\"\\/\u{1}🙂b", ".- -..."),
        ("a\u{c}b\u{a0}c", ".- / -... / -.-."),
        ("! ?", ""),
        ("", ""),
    ] {
        assert_eq!(morse(text), Ok(Value::Text(code.to_owned())), "{text:?}");
    }
    // Every letter and digit has a code of its own.
    let all: String = ('a'..='z').chain('0'..='9').collect();
    let Ok(Value::Text(codes)) = morse(&all) else {
        panic!("no text");
    };
    let codes: std::collections::BTreeSet<_> = codes.split(' ').collect();
    assert_eq!(codes.len(), 36);
    let wrong = Err(PluginError::Failed(
        "morse: one text is expected".to_owned(),
    ));
    let text = || Value::Text("a".to_owned());
    for arguments in [vec![], vec![Value::Int(1)], vec![text(), text()]] {
        assert_eq!(plugin.call("morse", &arguments), wrong, "{arguments:?}");
    }
    // The usual limits are enough for several pages.
    let codes = vec![".-"; 5_000].join(" ");
    assert_eq!(morse(&"a".repeat(5_000)), Ok(Value::Text(codes)));
}
