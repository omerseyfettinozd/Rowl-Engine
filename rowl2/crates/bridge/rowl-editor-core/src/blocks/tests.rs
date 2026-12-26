use super::*;

/// Reads a script, writes it and says what became of it.
fn again(code: &str) -> String {
    assert!(check(code).is_none(), "{:?} in {code}", check(code));
    let (blocks, was, _) = read(code);
    let text = write(&blocks, &was).unwrap();
    assert!(check(&text).is_none(), "{text}");
    assert_eq!(read(&text).0, blocks, "{text}");
    text
}

fn kinds(code: &str) -> Vec<String> {
    fn add(blocks: &[Block], all: &mut Vec<String>) {
        for block in blocks {
            let json = serde_json::to_value(block).unwrap();
            all.push(json["kind"].as_str().unwrap().to_owned());
            match &block.act {
                Act::On { body, .. } | Act::Repeat { body, .. } | Act::Each { body, .. } => {
                    add(body, all);
                }
                Act::If { cases, otherwise } => {
                    cases.iter().for_each(|case| add(&case.body, all));
                    add(otherwise.as_deref().unwrap_or_default(), all);
                }
                _ => {}
            }
        }
    }
    let mut all = Vec::new();
    add(&read(code).0, &mut all);
    all
}

const STORY: &str = r#"-- What the lamp does.
local times = 0

function on_enter()
    times = times + 1
    if rowl.var_get("gold") >= 5 and not rowl.var_get("met") then
        rowl.var_change("bag", "push", "key")
        rowl.play("door.ogg", {channel = "sound", gain = 0.5})
    elseif has(rowl.var_get("bag"), "map") or #rowl.var_get("bag") > 3 then
        rowl.set("lamp", "sprite.opacity", 1, 0.5, "ease_out")
    else
        for i = 1, 3 do
            rowl.var_set("gold", rowl.var_get("gold") + math.random(1, 6))
        end
        return
    end

    for _, item in rowl.var_get("bag") do
        print("in the bag: " .. item)
    end
end

function on_line(line)
    if line == 2 then
        rowl.stop("music", {seconds = 2})
    end
end
"#;

#[test]
fn a_script_of_blocks_is_written_as_it_was() {
    assert_eq!(again(STORY), STORY);
    let kinds = kinds(STORY);
    assert!(!kinds.contains(&"code".to_owned()), "{kinds:?}");
    let expected = [
        "note", "local", "on", "set", "if", "call", "call", "call", "repeat", "call", "leave",
        "each", "call", "on", "if", "call",
    ];
    assert_eq!(kinds, expected);
}

#[test]
fn what_no_block_can_say_stays_as_it_is() {
    for (code, expected) in [
        ("--!strict\nprint(1)\n", &["code", "call"][..]),
        ("--[[ a\n   b ]]\nprint(1)\n", &["code", "call"]),
        ("local a, b = 1, 2\nprint(a)\n", &["code", "call"]),
        ("local a\nprint(1)\n", &["code", "call"]),
        (
            "while a do\n    if b then\n        c()\n    end\nend\nd()\n",
            &["code", "call"],
        ),
        ("repeat\n    a()\nuntil b\nc()\n", &["code", "call"]),
        ("repeat\n    a()\nuntil\n    b\nc()\n", &["code", "call"]),
        (
            "local x = if a then 1 else 2\nprint(x)\n",
            &["code", "call"],
        ),
        (
            "local x = if a then if b then 1 else 2 elseif c then 3 else if d then 4 else 5\nprint(x)\n",
            &["code", "call"],
        ),
        ("a = b\n    :c()\nprint(1)\n", &["code", "call"]),
        ("a = b ^ 2\nprint(1)\n", &["code", "call"]),
        ("a += 1\nprint(1)\n", &["code", "call"]),
        ("a = `x {b .. `y {c}`} }`\nprint(1)\n", &["code", "call"]),
        ("a = [[x\n  y]]\nprint(1)\n", &["code", "call"]),
        (
            "rowl.on(\"line\", function(event)\n    print(event.line)\nend)\nprint(1)\n",
            &["code", "call"],
        ),
        (
            "function f(a: number): number\n    return a\nend\nprint(1)\n",
            &["code", "call"],
        ),
        (
            "local function f()\n    return 1\nend\n\nf()\n",
            &["code", "call"],
        ),
        ("return 5\n", &["code"]),
        (
            "type A = {\n    x: number,\n}\nprint(1)\n",
            &["code", "call"],
        ),
        (
            "for i = 1, 10, 2 do\n    a()\nend\nb()\n",
            &["code", "call"],
        ),
        ("for i = 2, 10 do\n    a()\nend\nb()\n", &["code", "call"]),
        ("f({\n    -- why\n    1,\n})\ng()\n", &["code", "call"]),
        ("a = 1 -- why\n    + 2\ng()\n", &["code", "call"]),
        ("a = b + -- why\n    c ^ 2\ng()\n", &["code", "call"]),
        ("a = (f())\ng()\n", &["code", "call"]),
        ("a.b = 1\ng()\n", &["code", "call"]),
        ("f \"x\"\ng()\n", &["code", "call"]),
        ("a[1] = 2\ng()\n", &["code", "call"]),
        (
            "if a ^ 2 > 4 then\n    f()\nend\n",
            // Only its condition is code.
            &["if", "call"],
        ),
        ("if a then -- why\n    f()\nend\n", &["if", "note", "call"]),
        ("local x = f;\n(g)()\n", &["local", "code"]),
        ("f();\n(g)()\n", &["call", "code"]),
        ("if a then\n    f()\nend\n(g)()\n", &["if", "call", "code"]),
        ("a.b = function()\n    f()\nend\n(g)()\n", &["code", "code"]),
        ("f((g()))\nh()\n", &["code", "call"]),
        ("f({(g())})\nh()\n", &["code", "call"]),
        (
            "function f()\n    local a = `{ -- }\n1}`\n    local b = `end`\nend\ng()\n",
            &["on", "code", "code", "call"],
        ),
        (
            "local x = -- why\n    if a then 1 else 2\nlocal y = 3\n",
            &["code", "local"],
        ),
        (
            "local x = if a then 1 else -- why\n    if b then 2 else 3\nlocal y = 4\n",
            &["code", "local"],
        ),
        (
            "local x = if a then 1 else\n    2\nlocal y = 4\n",
            &["code", "local"],
        ),
        ("a.b = #\n    c\ng()\n", &["code", "call"]),
        (
            "function f()\n    return\n        g()\nend\nh()\n",
            &["on", "code", "call"],
        ),
        (
            "for k in\n    t do\n    f(k)\nend\ng()\n",
            &["code", "call"],
        ),
        ("while\n    a do\n    f()\nend\ng()\n", &["code", "call"]),
        ("type A = string |\n    number\ng()\n", &["code", "call"]),
        ("@native\nfunction f()\nend\ng()\n", &["code", "call"]),
        (
            "if (rowl.var_get(\"x\")) then\n    rowl.var_get(\"x\")\nend\n",
            &["if", "call"],
        ),
    ] {
        assert_eq!(kinds(code), expected, "{code}");
        if !code.contains("then -- why") {
            let text = again(code);
            assert!(is_same(&text, code, ""), "{text}");
            // Luau needs the `;`, but not where it stands.
            assert_eq!(text.replace("\n;(", "\n("), code.replace(";\n(", "\n("));
        }
    }
    let (blocks, ..) = read("if (if a then b else c) then f() end");
    let Act::If { cases, .. } = &blocks[0].act else {
        panic!("{blocks:?}");
    };
    let text = "(if a then b else c)".to_owned();
    assert_eq!(cases[0].when, Expr::Code { text });
}

#[test]
fn the_writing_becomes_tidy_and_means_the_same() {
    for (code, expected) in [
        ("", ""),
        ("f();g()", "f()\ng()\n"),
        ("f() g()", "f()\ng()\n"),
        ("if a then f() end", "if a then\n    f()\nend\n"),
        ("if a then else end", "if a then\nelse\nend\n"),
        ("f() -- why\n\n\n\ng()", "f()\n-- why\n\ng()\n"),
        // What stands in one line is kept, too.
        ("f( 'x' )\nx  =  0xff", "f( 'x' )\nx  =  0xff\n"),
        (
            "function f()\n  g({\n    1,\n    2,\n  })\nend",
            "function f()\n    g({\n      1,\n      2,\n    })\nend\n",
        ),
        (
            "function f()\n\tif a\n\t\tand b then\n\t\tg()\n\tend\nend",
            "function f()\n    if a\n    \tand b then\n        g()\n    end\nend\n",
        ),
    ] {
        assert_eq!(again(code), expected, "{code}");
        assert_eq!(again(expected), expected);
    }
}

#[test]
fn only_what_changes_is_written_anew() {
    let code = "f( 'x' )\ng( 'y' )\n";
    let (mut blocks, was, _) = read(code);
    blocks[1].act = Act::Call {
        name: "g".to_owned(),
        of: vec![Expr::Truth { value: true }],
    };
    assert_eq!(write(&blocks, &was).unwrap(), "f( 'x' )\ng(true)\n");
}

/// All values that can be made of these, up to some depth.
fn values(depth: usize) -> Vec<Expr> {
    let name = |name: &str| name.to_owned();
    let mut all = vec![
        Expr::Variable { name: name("a") },
        Expr::Number { value: name("-2") },
        Expr::Text { value: name("x\"") },
    ];
    if depth == 0 {
        return all;
    }
    let inside = values(depth - 1);
    for one in &inside {
        let of = || Box::new(one.clone());
        all.push(Expr::Not { of: of() });
        all.push(Expr::Count { of: of() });
        if !matches!(one, Expr::Number { value } if !value.starts_with('-')) {
            all.push(Expr::Negative { of: of() });
        }
        all.push(Expr::Field {
            name: name("b"),
            of: of(),
        });
        for other in inside.iter().step_by(1 + inside.len() / 12) {
            for (op, ..) in SIGNS {
                let (left, right) = (of(), Box::new(other.clone()));
                let of = vec![one.clone(), other.clone()];
                all.push(match op {
                    "and" => Expr::All { of },
                    "or" => Expr::Any { of },
                    op => Expr::Op {
                        op: name(op),
                        left,
                        right,
                    },
                });
            }
        }
    }
    all
}

#[test]
fn brackets_are_where_they_are_needed() {
    fn flat(value: Expr) -> Expr {
        // `(a and b) and c` is read as one chain, which is the same.
        let own = |of: Vec<Expr>, all: bool| {
            let mut new = Vec::new();
            for (at, one) in of.into_iter().map(flat).enumerate() {
                match one {
                    Expr::All { of } if all && at == 0 => new.extend(of),
                    Expr::Any { of } if !all && at == 0 => new.extend(of),
                    one => new.push(one),
                }
            }
            new
        };
        let boxed = |of: Box<Expr>| Box::new(flat(*of));
        match value {
            Expr::All { of } => Expr::All { of: own(of, true) },
            Expr::Any { of } => Expr::Any { of: own(of, false) },
            Expr::Not { of } => Expr::Not { of: boxed(of) },
            Expr::Negative { of } => Expr::Negative { of: boxed(of) },
            Expr::Count { of } => Expr::Count { of: boxed(of) },
            Expr::Field { name, of } => Expr::Field {
                name,
                of: boxed(of),
            },
            Expr::Op { op, left, right } => {
                let (left, right) = (boxed(left), boxed(right));
                Expr::Op { op, left, right }
            }
            value => value,
        }
    }
    let all = values(2);
    assert!(all.len() > 10_000, "{}", all.len());
    for value in all {
        let text = write_value(&value, true, 0).unwrap();
        assert_eq!(flat(read_condition(&text)), flat(value), "{text}");
        assert!(Condition::parse(&text).is_ok(), "{text}");
    }
}

/// The story itself has to group conditions the same way.
#[test]
fn conditions_give_the_same_with_and_without_blocks() {
    let numbers = BTreeMap::from([
        ("a".to_owned(), rowl_schema::Value::Int(7)),
        ("b".to_owned(), rowl_schema::Value::Int(3)),
        ("c".to_owned(), rowl_schema::Value::Bool(false)),
    ]);
    let given = |text: &str| {
        let condition = Condition::parse(text).unwrap();
        format!("{:?}", condition.value(|name| numbers.get(name)))
    };
    let signs = ["+", "-", "*", "/", "%", "..", "<", "==", "and", "or"];
    for first in signs {
        for second in signs {
            for third in signs {
                let text = format!("a {first} b {second} - a {third} not c {first} b");
                let value = read_condition(&text);
                assert!(!matches!(value, Expr::Code { .. }), "{text}");
                let new = write_value(&value, true, 0).unwrap();
                assert_eq!(given(&new), given(&text), "{text} -> {new}");
                let grouped = format!("(a {first} (b {second} a)) {third} b");
                let new = write_value(&read_condition(&grouped), true, 0).unwrap();
                assert_eq!(given(&new), given(&grouped), "{grouped} -> {new}");
            }
        }
    }
    for (text, expected) in [
        ("(a) and (b)", "a and b"),
        (
            "has(bag, 'key') and cat.name == 'Ada'",
            "has(bag, \"key\") and cat.name == \"Ada\"",
        ),
        ("math.max(a, 1) > 2", "math.max(a, 1) > 2"),
        ("a ^ 2 > 3", "a ^ 2 > 3"),
        ("(has(bag, 1)) == true", "has(bag, 1) == true"),
        ("f((g()))", "f((g()))"),
        ("name == '\"'", "name == '\"'"),
    ] {
        let new = write_value(&read_condition(text), true, 0).unwrap();
        assert_eq!(new, expected);
    }
}

#[test]
fn texts_come_back_as_they_are() {
    for text in [
        "",
        "a\"b",
        "a'b",
        "a'b\"c",
        "\\",
        "\n\t\r\0\u{1b}",
        "ışık 🦉",
        "{a}",
    ] {
        let quoted = quote(text);
        assert_eq!(unquote(&quoted).as_deref(), Some(text), "{quoted}");
        assert!(check_condition(&quoted).is_none(), "{quoted}");
    }
}

#[test]
fn what_is_too_deep_becomes_code() {
    let nested = |count: usize| {
        let (open, close) = ("if a then ".repeat(count), " end".repeat(count));
        format!("{open}f(){close}")
    };
    let sum = |count: usize| format!("x = {}1", "1 + ".repeat(count));
    let brackets = |count| format!("x = {}1{}", "-(".repeat(count), ")".repeat(count));
    let tables = |count| format!("x = {}1{}", "{a = ".repeat(count), "}".repeat(count));
    for count in [1, 5, 10, 20, 40, 90, 180] {
        let texts = |count| format!("x = {}1{}", "`{".repeat(count), "}`".repeat(count));
        let all = [nested(count), sum(count), brackets(count), tables(count)];
        // Luau itself refuses more of these.
        for code in all.into_iter().chain([texts(count.min(100))]) {
            let text = again(&code);
            assert_eq!(essence(&text), essence(&code));
            assert!(is_flat(&read(&code).0));
        }
    }
    assert!(!kinds(&nested(5)).contains(&"code".to_owned()));
}

#[test]
fn wrong_blocks_are_refused() {
    for blocks in [
        json!([{"kind": "call", "name": "a b", "of": []}]),
        json!([{"kind": "call", "name": "", "of": []}]),
        json!([{"kind": "local", "name": "end", "value": {"kind": "nothing"}}]),
        json!([{"kind": "set", "name": "a", "value": {"kind": "number", "value": "1 + 1"}}]),
        json!([{"kind": "set", "name": "a", "value": {"kind": "number", "value": ""}}]),
        json!([{"kind": "set", "name": "a", "value": {"kind": "number", "value": "--1"}}]),
        json!([{"kind": "set", "name": "a", "value": {"kind": "variable", "name": "x\")"}}]),
        json!([{"kind": "set", "name": "a", "value": {"kind": "op", "op": "and",
            "left": {"kind": "nothing"}, "right": {"kind": "nothing"}}}]),
        json!([{"kind": "if", "cases": []}]),
    ] {
        let read: Vec<Block> = serde_json::from_value(blocks.clone()).unwrap();
        assert!(write(&read, &BTreeMap::new()).is_err(), "{blocks}");
    }
}

/// Scripts put together by chance, and the same with some words lost or twice.
#[test]
fn no_script_is_harmed() {
    const LINES: [&str; 26] = [
        "f()",
        "f( 1,2 );",
        "(g)()",
        "local x = f",
        "x = (a or b) and c",
        "x = -(-1) - -a",
        "x = if a then b elseif c then d else if a then b else c",
        "a.b[1] = function(x) return x end",
        "a.b += 1",
        "g:h 'x' {1}",
        "-- why",
        "--[[ a\n end ]]",
        "--!strict",
        "x = `a {b .. `c {d}`} -- {'}'}`",
        "x = [==[ end\n ]] ]==]",
        "x = \"end\\\"\" .. 'a\\'b' .. 'c\\z   d'",
        "x = {a = 1, b = {1, 2}}",
        "x = {1; 2; f()}",
        "rowl.on('line', function(event) print(event.line) end)",
        "rowl.var_set('gold', rowl.var_get('gold') + 0x1F + 1_000 + .5 + 1e-3)",
        "x = a ^ 2 // 3 :: number",
        "local a, b = f()",
        "while a do f() break end",
        "repeat local z = f() until z",
        "type A = {x: number} | string",
        "x = #a == 2 ~= not b",
    ];
    const AROUND: [(&str, &str); 7] = [
        ("if a then", "end"),
        ("if a then f() elseif (b) then", "else end"),
        ("if a -- why\n and b then else", "end"),
        ("for i = 1, #a do", "end"),
        ("for _, item in a do", "end"),
        ("function f(a, b)", "end"),
        ("do", "end"),
    ];
    // The same numbers every time.
    let mut seed = 7_u64;
    let mut chance = |below: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        usize::try_from(seed >> 33).unwrap() % below
    };
    let (mut whole, mut right) = (0, 0);
    for round in 0..6000 {
        let mut code = String::new();
        let mut open = Vec::new();
        for _ in 0..=chance(9) {
            match chance(8) {
                0 | 1 => {
                    let (begin, end) = AROUND[chance(AROUND.len())];
                    code += begin;
                    open.push(end);
                }
                2 => code += open.pop().unwrap_or("return"),
                _ => code += LINES[chance(LINES.len())],
            }
            code += ["\n", "\n", "\n\n", " ", "\n\t"][chance(5)];
        }
        while let Some(end) = open.pop() {
            code = code + "\n" + end + "\n";
        }
        if round % 3 == 0 {
            let all = tokens(&code);
            let token = all[chance(all.len())].at.clone();
            match chance(2) {
                0 => code.replace_range(token, ""),
                _ => code.insert_str(token.start, &(code[token.clone()].to_owned() + " ")),
            }
        }
        // Reading must come to an end whatever it gets.
        let (blocks, was, _) = read(&code);
        let text = write(&blocks, &was).unwrap();
        if check(&code).is_some() {
            continue;
        }
        right += 1;
        assert!(check(&text).is_none(), "{code}\n----\n{text}");
        assert_eq!(essence(&text), essence(&code), "{code}\n----\n{text}");
        let same = read(&text);
        assert_eq!(write(&same.0, &same.1).unwrap(), text, "{code}");
        if Reader::new(&code, false).blocks(1) != blocks {
            whole += 1;
            eprintln!("=== whole\n{code}");
        }
    }
    assert!(right > 3000, "{right}");
    assert_eq!(whole, 0, "of {right}");
}

#[test]
fn a_comment_in_code_hides_nothing() {
    let code = |text: &str| json!({"kind": "code", "text": text});
    let blocks = json!([
        {"kind": "note", "text": "a\rprint(1)\r\nb"},
        {"kind": "if", "cases": [{"when": code("ok -- why"), "do": []}]},
        {"kind": "call", "name": "f", "of": [code("1 -- why"), code("2")]},
        {"kind": "set", "name": "x", "value": {"kind": "not", "of": code("a or b -- why")}},
    ]);
    let blocks: Vec<Block> = serde_json::from_value(blocks).unwrap();
    let text = write(&blocks, &Was::new()).unwrap();
    let expected = "-- aprint(1)\n-- b\nif ok -- why\n then\nend\nf(1 -- why\n, 2)\nx = not (a or b -- why\n)\n";
    assert_eq!(text, expected);
    assert!(check(&text).is_none());
}

#[test]
fn every_block_and_every_case_knows_its_line() {
    let code = "-- why\nfunction on_enter()\n    if a then\n        f()\n\n    elseif b then\n    \
        else\n        g()\n    end\n    x += 1\nend\nfor i = 1, 2, 3 do\n    f()\nend\n";
    assert_eq!(read(code).2, [1, 2, 3, 4, 6, 7, 8, 10, 12]);
}

#[test]
fn a_block_without_code_is_not_written() {
    let code = |text: &str| json!({"kind": "code", "text": text, "gap": true});
    let blocks = json!([code(""), code("x += 1"), code(" "), code("y += 1")]);
    let blocks: Vec<Block> = serde_json::from_value(blocks).unwrap();
    let text = write(&blocks, &BTreeMap::new()).unwrap();
    assert_eq!(text, "x += 1\n\ny += 1\n");
}

#[test]
fn a_function_can_be_left_before_its_end() {
    let leaves = |code: &str| {
        let (blocks, was, _) = read(code);
        assert_eq!(write(&blocks, &was).unwrap(), code);
        let blocks = serde_json::to_string(&blocks).unwrap();
        blocks.matches("leave").count()
    };
    assert_eq!(leaves("do return end\nf()\nreturn\n-- why\n"), 2);
    assert_eq!(leaves("if a then\n    return\nend\nf()\n"), 1);
    // At the end it is written without anything around it.
    assert_eq!(leaves("f()\ndo return end\n"), 0);
}
