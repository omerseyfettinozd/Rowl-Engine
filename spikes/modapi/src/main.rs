//! Scenario checks + a 1000-mod stress run for the resolver.
use modapi_spike::*;
use std::time::Instant;

fn m(json: &str) -> Manifest {
    serde_json::from_str(json).unwrap()
}

fn base(id: &str, extra: &str) -> Manifest {
    m(&format!(r#"{{"id":"{id}","version":"1.0.0","rowl_api":"^1.2"{extra}}}"#))
}

fn ids(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn main() {
    let mut pass = 0;
    let mut fail = 0;
    let mut check = |name: &str, ok: bool, note: String| {
        if ok { pass += 1 } else { fail += 1 }
        println!("MODAPI\t{}\t{name}\t{note}", if ok { "GECTI" } else { "KALDI" });
    };

    // 1. Dependencies decide order, not the user's list.
    let mods = vec![
        base("a.core", ""),
        base("b.addon", r#","depends":[{"id":"a.core","version":"^1"}]"#),
        base("c.extra", r#","depends":[{"id":"b.addon","version":">=1.0, <2"}]"#),
    ];
    let r = resolve(&mods, &ids(&["c.extra", "b.addon", "a.core"]));
    check("bagimlilik_sirasi", r.order == ids(&["a.core", "b.addon", "c.extra"]) && r.problems.is_empty(), format!("{:?}", r.order));

    // 2. Missing dependency disables the mod and everything above it.
    let r = resolve(&mods[1..], &ids(&["b.addon", "c.extra"]));
    check(
        "eksik_bagimlilik_zincir",
        r.order.is_empty()
            && r.problems.contains(&Problem::MissingDep { id: "b.addon".into(), dep: "a.core".into() })
            && r.problems.contains(&Problem::DisabledDependency { id: "c.extra".into(), dep: "b.addon".into() }),
        format!("{:?}", r.problems),
    );

    // 3. Version mismatch.
    let mods3 = vec![m(r#"{"id":"a.core","version":"2.1.0","rowl_api":"^1"}"#), base("b.addon", r#","depends":[{"id":"a.core","version":"^1"}]"#)];
    let r = resolve(&mods3, &ids(&["a.core", "b.addon"]));
    check("surum_uyusmazligi", r.order == ids(&["a.core"]) && matches!(r.problems[..], [Problem::DepVersion { .. }]), format!("{:?}", r.problems));

    // 4. Engine API.
    let r = resolve(&[m(r#"{"id":"x.new","version":"1.0.0","rowl_api":"^2.0"}"#)], &ids(&["x.new"]));
    check("motor_api_uyumsuz", matches!(r.problems[..], [Problem::ApiIncompatible { .. }]), format!("{:?}", r.problems));

    // 5. Declared conflict: both off, user chooses.
    let r = resolve(&[base("p.red", r#","conflicts":[{"id":"q.blue","version":"*"}]"#), base("q.blue", "")], &ids(&["p.red", "q.blue"]));
    check("catisma_ikisi_de_kapali", r.order.is_empty() && r.disabled.len() == 2, format!("{:?}", r.problems));

    // 6. Cycle through load_after.
    let r = resolve(&[base("a.one", r#","load_after":["b.two"]"#), base("b.two", r#","load_after":["a.one"]"#), base("c.free", "")], &ids(&["a.one", "b.two", "c.free"]));
    check("dongu", r.order == ids(&["c.free"]) && matches!(&r.problems[..], [Problem::Cycle { ids }] if ids.len() == 2), format!("{:?}", r.problems));

    // 7. Overrides: last one wins; intended when it declared load_after.
    let r = resolve(
        &[
            base("a.art", r#","overrides":["scene-1","img-9"]"#),
            base("b.art", r#","overrides":["scene-1"]"#),
            base("c.fix", r#","overrides":["img-9"],"load_after":["a.art"]"#),
        ],
        &ids(&["a.art", "b.art", "c.fix"]),
    );
    let s1 = r.overrides.iter().find(|o| o.uuid == "scene-1").unwrap();
    let i9 = r.overrides.iter().find(|o| o.uuid == "img-9").unwrap();
    check("ustune_yazma_raporu", s1.winner == "b.art" && !s1.intended && i9.winner == "c.fix" && i9.intended, format!("{:?}", r.overrides));

    // 8. Optional dependency missing: fine.
    let r = resolve(&[base("a.ui", r#","depends":[{"id":"z.theme","version":"^1","optional":true}]"#)], &ids(&["a.ui"]));
    check("istege_bagli_eksik", r.order == ids(&["a.ui"]) && r.problems.is_empty(), format!("{:?}", r.problems));

    // 9. Permissions.
    let r = resolve(&[base("a.bad", r#","permissions":["root"]"#), base("b.patch", r#","patches":["rowl.ui.choice_menu"]"#)], &ids(&["a.bad", "b.patch"]));
    check(
        "izinler",
        r.problems.iter().any(|p| matches!(p, Problem::UnknownPermission { .. })) && r.problems.iter().any(|p| matches!(p, Problem::PatchWithoutPermission { .. })),
        format!("{:?}", r.problems),
    );
    let r = resolve(&[base("b.patch", r#","permissions":["patch"],"patches":["rowl.ui.choice_menu"]"#)], &ids(&["b.patch"]));
    check("izinli_yama", r.problems.is_empty(), format!("{:?}", r.problems));

    // 10. Namespace: rowl.* is reserved for built-ins.
    let r = resolve(&[base("rowl.fake", "")], &ids(&["rowl.fake"]));
    check("ayrilmis_ad_alani", r.order.is_empty() && matches!(r.problems[..], [Problem::NamespaceViolation { .. }]), format!("{:?}", r.problems));
    let r = resolve(&[m(r#"{"id":"a.x","version":"bad","rowl_api":"^1"}"#)], &ids(&["a.x"]));
    check("bozuk_bildirim", matches!(r.problems[..], [Problem::BadManifest { .. }]), format!("{:?}", r.problems));

    // 11. Duplicate id.
    let r = resolve(&[base("a.x", ""), base("a.x", "")], &ids(&["a.x"]));
    check("yinelenen_kimlik", r.problems.contains(&Problem::DuplicateId { id: "a.x".into() }), format!("{:?}", r.problems));

    // 12. Save compatibility.
    let saved = vec![SavedMod { id: "a.core".into(), version: "1.3.0".into() }, SavedMod { id: "gone.mod".into(), version: "1.0.0".into() }];
    let active = vec![("a.core".to_string(), "2.0.0".to_string()), ("new.mod".to_string(), "1.0.0".to_string())];
    let v = check_save(&saved, &active);
    check(
        "kayit_uyumu",
        v.contains(&SaveIssue::Missing("gone.mod".into())) && v.contains(&SaveIssue::Added("new.mod".into())) && v.iter().any(|i| matches!(i, SaveIssue::MajorChanged { .. })),
        format!("{v:?}"),
    );

    // Stress: 1000 mods, random DAG, 5 overrides each over 2000 UUIDs.
    let mut seed = 0x9e3779b97f4a7c15u64;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let n = 1000;
    let mut big = Vec::new();
    for i in 0..n {
        let mut deps = Vec::new();
        for _ in 0..(rnd() % 4) {
            if i > 0 {
                deps.push(format!(r#"{{"id":"m.m{}","version":"^1"}}"#, rnd() as usize % i));
            }
        }
        let ov: Vec<String> = (0..5).map(|_| format!("\"u{}\"", rnd() % 2000)).collect();
        big.push(m(&format!(r#"{{"id":"m.m{i}","version":"1.{}.0","rowl_api":"^1.2","depends":[{}],"overrides":[{}]}}"#, rnd() % 9, deps.join(","), ov.join(","))));
    }
    let mut order: Vec<String> = (0..n).map(|i| format!("m.m{i}")).collect();
    order.reverse();
    let t = Instant::now();
    let r = resolve(&big, &order);
    let ms = t.elapsed().as_secs_f64() * 1e3;
    let deps_ok = r.order.iter().enumerate().all(|(i, id)| {
        let mm = big.iter().find(|x| &x.id == id).unwrap();
        mm.depends.iter().all(|d| r.order[..i].contains(&d.id))
    });
    check("stres_1000_mod", r.order.len() == n && deps_ok && r.problems.is_empty(), format!("{ms:.1} ms, {} üstüne yazma", r.overrides.len()));
    println!("MODAPI_SUMMARY {{\"pass\":{pass},\"fail\":{fail},\"stress_1000_ms\":{ms:.1}}}");
}
