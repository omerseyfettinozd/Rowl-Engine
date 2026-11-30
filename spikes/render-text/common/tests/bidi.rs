// Sağdan sola: tırnakların seviyesi ve görsel sırası (göz kontrolüne yardım).
#[test]
fn guillemets_levels() {
    let a = common::Assets::load();
    let mut fs = common::font_system(&a);
    let buf = common::layout(&mut fs, common::TEXT);
    for run in buf.layout_runs() {
        for g in run.glyphs {
            let ch = &run.text[g.start..g.end];
            if ch == "«" || ch == "»" || ch == "؟" || ch == ":" {
                println!("{ch:?} x={:.0} level={}", g.x, g.level.number());
            }
        }
    }
}
