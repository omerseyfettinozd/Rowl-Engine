use rodio::{Decoder, Source};
fn main() {
    for f in ["sfx_0.ogg", "voice.ogg", "music_a.ogg"] {
        let p = common::asset(f);
        let d = Decoder::try_from(std::fs::File::open(&p).unwrap()).unwrap();
        let ch = d.channels();
        let n = d.count();
        let b = Decoder::try_from(std::fs::File::open(&p).unwrap()).unwrap().buffered();
        let c = b.clone();
        println!("{f}: ch={ch} decoder_samples={n} buffered_clone={} buffered_orig={}", c.count(), b.count());
    }
}
