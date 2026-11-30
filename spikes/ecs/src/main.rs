//! K2 — ECS temeli denemesi. Aynı görevler üç ECS'te ölçülür.
//! Çalıştır: `cargo run --release`
mod bevy_backend;
mod common;
mod flecs_backend;
mod hecs_backend;
mod model;

use std::time::Instant;

use common::Backend;
use model::*;

fn ms(d: std::time::Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn p99(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[(v.len() * 99) / 100]
}

fn run(mut b: Box<dyn Backend>, big_json: &str, big: &Scene, small_a: &Scene, small_b: &Scene) {
    println!("\n## {}", b.name());
    b.register_dynamic(&weather_schema());

    // 1) 10 bin nesne: sorgu + güncelleme
    b.spawn_movers(10_000);
    for _ in 0..50 {
        b.tick_movers();
    }
    let mut t = Vec::new();
    for _ in 0..1000 {
        let s = Instant::now();
        b.tick_movers();
        t.push(ms(s.elapsed()));
    }
    println!("10k nesne güncelleme: medyan {:.4} ms, p99 {:.4} ms", median(t.clone()), p99(t));
    b.clear();

    // 2) ~1 MB sahne: ayrıştır + yükle, sonra kaydet + yaz; gidiş-dönüş eşitliği
    let mut parse = Vec::new();
    let mut spawn = Vec::new();
    let mut extract = Vec::new();
    let mut write = Vec::new();
    let mut equal = true;
    for _ in 0..20 {
        let s = Instant::now();
        let sc: Scene = serde_json::from_str(big_json).unwrap();
        parse.push(ms(s.elapsed()));
        let s = Instant::now();
        b.load(&sc);
        spawn.push(ms(s.elapsed()));
        let s = Instant::now();
        let out = b.save(&big.title, &big.id);
        extract.push(ms(s.elapsed()));
        let s = Instant::now();
        let txt = serde_json::to_string(&out).unwrap();
        write.push(ms(s.elapsed()));
        equal &= &out == big && txt.len() > 0;
        b.clear();
    }
    let (p, sp, ex, w) = (median(parse), median(spawn), median(extract), median(write));
    println!(
        "1 MB sahne: ayrıştır {p:.2} + yükle {sp:.2} + çıkar {ex:.2} + yaz {w:.2} = {:.2} ms (medyan); gidiş-dönüş eşit: {equal}",
        p + sp + ex + w
    );

    // 3) Sahne değişimi (40 nesne): temizle + yeni sahneyi yükle
    b.load(small_a);
    let mut sw = Vec::new();
    for i in 0..2000 {
        let next = if i % 2 == 0 { small_b } else { small_a };
        let s = Instant::now();
        b.clear();
        b.load(next);
        sw.push(ms(s.elapsed()));
    }
    println!("Sahne değişimi (40 nesne, ayrıştırma hariç): medyan {:.4} ms, p99 {:.4} ms", median(sw.clone()), p99(sw));

    // 4) Mod bileşeni: çalışırken kaydedilen türe sorgu + değişiklik (büyük sahnede)
    b.clear();
    b.load(big);
    let n = b.bump_dynamic("acme.weather");
    let mut bd = Vec::new();
    for _ in 0..1000 {
        let s = Instant::now();
        b.bump_dynamic("acme.weather");
        bd.push(ms(s.elapsed()));
    }
    println!("Mod bileşeni sorgusu ({n} adet): medyan {:.4} ms", median(bd));
    println!("Güvenlik: {}", b.safety_note());
}

fn main() {
    let big = generate_scene(1, 1000);
    let big_json = serde_json::to_string_pretty(&big).unwrap();
    let small_a = generate_scene(2, 40);
    let small_b = generate_scene(3, 40);
    println!("Büyük sahne: {} nesne, {:.2} MB JSON", big.objects.len(), big_json.len() as f64 / 1_048_576.0);

    let only = std::env::args().nth(1);
    let pick = |n: &str| only.as_deref().map_or(true, |o| o == n);
    if pick("bevy") {
        run(Box::new(bevy_backend::BevyBackend::new()), &big_json, &big, &small_a, &small_b);
    }
    if pick("hecs") {
        run(Box::new(hecs_backend::HecsBackend::new()), &big_json, &big, &small_a, &small_b);
    }
    if pick("flecs") {
        run(Box::new(flecs_backend::FlecsBackend::new()), &big_json, &big, &small_a, &small_b);
    }
}
