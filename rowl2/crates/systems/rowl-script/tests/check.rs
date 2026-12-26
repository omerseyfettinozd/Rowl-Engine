//! What is said about scripts before they run.
#![deny(unsafe_code)]

use std::collections::BTreeMap;

use rowl_schema::{Value, VarOp};
use rowl_script::{Limits, LuauScripts, Mistake, check, check_condition, names};
use rowl_story::{Pace, SceneScript, ScriptHost, ScriptMoment, StoryScripts};
use rowl_util::Id;

#[test]
fn mistakes_have_a_line() {
    for right in ["", "local x = 1\nprint(`{x}`)", "function on_enter() end"] {
        assert_eq!(check(right), None, "{right}");
    }
    for (wrong, line) in [
        ("local x = 1\nlocal = 2", 2),
        ("x = \"open", 1),
        ("function on_enter()\n\nif x then\nend\n", 5),
        ("\n\n\n)", 4),
        ("break", 1),
    ] {
        let Mistake { line: at, what } = check(wrong).unwrap();
        assert_eq!(at, line, "{wrong}: {what}");
        assert!(
            !what.is_empty() && !what.starts_with(char::is_numeric),
            "{what}"
        );
        assert!(
            !what.contains("stack traceback") && !what.contains('\n'),
            "{what}"
        );
    }
}

#[test]
fn a_condition_is_one_expression() {
    for right in ["coin > 3", "has(bag, 'key')\nand x", "(a) == b -- why"] {
        assert_eq!(check_condition(right), None, "{right}");
    }
    for wrong in ["", "x = 1", "a, b", "a) or (b", "coin >"] {
        assert!(check_condition(wrong).is_some(), "{wrong}");
    }
}

/// Runs nothing but counts what it is asked for.
struct Nobody;

impl ScriptHost for Nobody {
    fn get(&self, _: &str) -> Option<Value> {
        None
    }

    fn set(&mut self, name: &str, value: &Value) -> Result<(), String> {
        assert_eq!((name, value), ("known", &Value::Bool(true)));
        Ok(())
    }

    fn apply(&mut self, name: &str, _: VarOp, _: &str, value: &Value) -> Result<(), String> {
        self.set(name, value)
    }

    fn scene(&self) -> &str {
        ""
    }

    fn look(&self, _: &str, _: &str) -> Result<Value, String> {
        Err(String::new())
    }

    fn change(&mut self, _: &str, _: &str, _: &Value, _: Pace<'_>) -> Result<(), String> {
        Ok(())
    }

    fn sound(&mut self, _: BTreeMap<String, Value>) {}

    fn dice(&mut self) -> u64 {
        0
    }
}

#[test]
fn every_name_is_there() {
    let all = names().unwrap();
    assert!(!all[""].iter().any(|name| name == "_G"));
    let mut code = String::from("local count = 0\nfor _ in rowl do count += 1 end\n");
    code += &format!("assert(count == {}, 'rowl has more')\n", all["rowl"].len());
    let lists = ["moments", "channels", "changes", "sound", "signatures"];
    assert_eq!(all["rowl"].len(), all["signatures"].len());
    for (library, inside) in all.iter().filter(|(name, _)| !lists.contains(&&***name)) {
        for name in inside {
            let place = [library.as_str(), name].join(if library.is_empty() { "" } else { "." });
            code += &format!("assert({place} ~= nil, '{place}')\n");
        }
    }
    for name in &all["moments"] {
        code += &format!("rowl.on('{name}', function() end)\n");
    }
    for name in &all["channels"] {
        code += &format!("rowl.play('a.ogg', {{channel = '{name}'}})\n");
    }
    code += "rowl.var_set('known', true)";
    assert!(
        all["math"].contains(&"random".to_owned())
            && !all["math"].contains(&"randomseed".to_owned())
    );
    assert!(all[""].contains(&"has".to_owned()) && all[""].contains(&"print".to_owned()));
    assert!(all["sound"].contains(&"gain".to_owned()));
    let scripts = LuauScripts::new(Limits::default(), |_| Err(String::new())).unwrap();
    let script = SceneScript {
        component: Id::new_v7(),
        owner: None,
        code,
        file: None,
        on_enter: String::new(),
        on_line: String::new(),
        on_exit: String::new(),
    };
    scripts
        .run(&script, ScriptMoment::Enter, &mut Nobody)
        .unwrap();
}
