//! K3 köprü denemesi, ek iş: motor editörden AYRI süreçte çalışsaydı aynı işlemler
//! ne kadar sürerdi ve alt sürecin çökmesi ana süreci ne kadar etkilerdi?
//!
//! Tek ikili, iki rol:
//!   rowl_bridge_ipc bench <sahne.json> [N]   → ana süreç (ölçer, alt süreci yönetir)
//!   rowl_bridge_ipc child <soket>            → alt süreç (bridge_core::Scene tutar)
//!
//! Bağlantı: Unix domain socket. Her mesaj = 4 bayt uzunluk (LE) + gövde.
//! İstek gövdesi : 1 bayt işlem kodu + alanlar (u64 LE nesne, u32 LE uzunluk önekli UTF-8 dizgiler).
//! Yanıt gövdesi : 1 bayt durum (0 tamam, diğerleri BridgeError::code, 255 protokol) + dizgi
//!                 (değer ya da hata metni).
//! Alt süreç aynı bridge_core::Scene işlevlerini çağırır; ölçülen fark yalnız süreç sınırıdır.

#[cfg(unix)]
fn main() -> std::process::ExitCode {
    imp::main()
}

#[cfg(not(unix))]
fn main() -> std::process::ExitCode {
    eprintln!("rowl_bridge_ipc: bu platform desteklenmiyor (yalnız Unix domain socket olan Unix/Linux).");
    std::process::ExitCode::from(2)
}

#[cfg(unix)]
mod imp {
    use bridge_core::{BridgeError, Scene};
    use std::error::Error;
    use std::hint::black_box;
    use std::io::{self, BufReader, Read, Write};
    use std::net::Shutdown;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::os::unix::process::ExitStatusExt;
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, ExitCode, ExitStatus, Stdio};
    use std::time::{Duration, Instant};

    type Res<T> = Result<T, Box<dyn Error>>;

    // --- Protokol -------------------------------------------------------------------------

    const OP_NOOP: u8 = 0;
    const OP_SET: u8 = 1;
    const OP_GET: u8 = 2;
    const OP_PANIC: u8 = 3;
    const OP_ABORT: u8 = 4;
    /// Ek işlem kodu: sahneyi (yeniden) aç. Yeniden başlatmadan sonra durum geri yüklenebilsin
    /// ve açılış hatası metniyle birlikte ana sürece dönebilsin diye argüman yerine mesajla.
    const OP_OPEN: u8 = 5;

    const ST_OK: u8 = 0;
    const ST_PROTOCOL: u8 = 255;
    /// Bozuk uzunluk alanı belleği tüketmesin.
    const MAX_FRAME: usize = 64 << 20;

    const ROUNDS: usize = 5;
    const DEFAULT_N: usize = 200_000;
    /// Alt sürecin bağlanması için üst sınır (yeniden başlatma takılırsa ölçüm askıda kalmasın).
    const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

    /// Yeni çerçeve başlat: uzunluk için 4 bayt yer ayır.
    fn begin(out: &mut Vec<u8>) {
        out.clear();
        out.extend_from_slice(&[0; 4]);
    }

    fn put_u64(out: &mut Vec<u8>, v: u64) {
        out.extend_from_slice(&v.to_le_bytes());
    }

    fn put_bytes(out: &mut Vec<u8>, b: &[u8]) {
        out.extend_from_slice(&(b.len() as u32).to_le_bytes());
        out.extend_from_slice(b);
    }

    /// Çerçeve uzunluğunu başa yaz.
    fn finish(out: &mut [u8]) {
        let n = (out.len() - 4) as u32;
        out[..4].copy_from_slice(&n.to_le_bytes());
    }

    /// Bir çerçeve oku. Çerçeve sınırında EOF → Ok(false).
    fn read_frame(r: &mut impl Read, buf: &mut Vec<u8>) -> io::Result<bool> {
        let mut len = [0u8; 4];
        match r.read_exact(&mut len) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(false),
            Err(e) => return Err(e),
        }
        let n = u32::from_le_bytes(len) as usize;
        if n > MAX_FRAME {
            return Err(io::Error::new(io::ErrorKind::InvalidData, format!("çerçeve çok büyük: {n} bayt")));
        }
        buf.clear();
        buf.resize(n, 0);
        r.read_exact(buf)?;
        Ok(true)
    }

    /// Gövde okuyucu; eksik veri → None.
    struct Cursor<'a> {
        b: &'a [u8],
    }

    impl<'a> Cursor<'a> {
        fn take(&mut self, n: usize) -> Option<&'a [u8]> {
            if self.b.len() < n {
                return None;
            }
            let (head, tail) = self.b.split_at(n);
            self.b = tail;
            Some(head)
        }

        fn u8(&mut self) -> Option<u8> {
            self.take(1).map(|b| b[0])
        }

        fn u64(&mut self) -> Option<u64> {
            self.take(8).map(|b| u64::from_le_bytes(b.try_into().unwrap()))
        }

        fn bytes(&mut self) -> Option<&'a [u8]> {
            let n = u32::from_le_bytes(self.take(4)?.try_into().unwrap()) as usize;
            self.take(n)
        }
    }

    // --- Alt süreç ------------------------------------------------------------------------

    type Fail = (u8, String);

    fn bridge(e: BridgeError) -> Fail {
        (e.code() as u8, e.to_string())
    }

    fn protocol(what: &str) -> Fail {
        (ST_PROTOCOL, format!("protokol hatası: {what}"))
    }

    fn arg_u64(c: &mut Cursor<'_>) -> Result<u64, Fail> {
        c.u64().ok_or_else(|| protocol("u64 eksik"))
    }

    fn arg_str<'a>(c: &mut Cursor<'a>) -> Result<&'a str, Fail> {
        let b = c.bytes().ok_or_else(|| protocol("dizgi eksik"))?;
        std::str::from_utf8(b).map_err(|_| bridge(BridgeError::InvalidUtf8))
    }

    /// Bir isteği işle; başarılı dönüş değeri `val` içine yazılır.
    fn handle(req: &[u8], scene: &mut Option<Scene>, val: &mut Vec<u8>) -> Result<(), Fail> {
        val.clear();
        let mut c = Cursor { b: req };
        let op = c.u8().ok_or_else(|| protocol("boş gövde"))?;
        match op {
            OP_NOOP => Ok(()),
            OP_SET => {
                let obj = arg_u64(&mut c)?;
                let component = arg_str(&mut c)?;
                let field = arg_str(&mut c)?;
                let json = arg_str(&mut c)?;
                let s = scene.as_mut().ok_or_else(|| bridge(BridgeError::InvalidHandle))?;
                s.set_field(obj, component, field, json).map_err(bridge)
            }
            OP_GET => {
                let obj = arg_u64(&mut c)?;
                let component = arg_str(&mut c)?;
                let field = arg_str(&mut c)?;
                let s = scene.as_ref().ok_or_else(|| bridge(BridgeError::InvalidHandle))?;
                s.get_field_into(obj, component, field, val).map_err(bridge)
            }
            // Kasıtlı: catch_unwind YOK. Ana iş parçacığında panik → süreç 101 ile ölür.
            OP_PANIC => panic!("kasıtlı panik (çökme yalıtımı testi)"),
            OP_ABORT => std::process::abort(),
            OP_OPEN => {
                let path = arg_str(&mut c)?;
                // Açılış başarısızsa eski sahne korunur.
                *scene = Some(Scene::open(path).map_err(bridge)?);
                Ok(())
            }
            _ => Err(protocol(&format!("bilinmeyen işlem kodu {op}"))),
        }
    }

    fn child(sock: &Path) -> ExitCode {
        let stream = match UnixStream::connect(sock) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("alt süreç: sokete bağlanılamadı ({}): {e}", sock.display());
                return ExitCode::from(3);
            }
        };
        let mut writer = match stream.try_clone() {
            Ok(w) => w,
            Err(e) => {
                eprintln!("alt süreç: soket kopyalanamadı: {e}");
                return ExitCode::from(3);
            }
        };
        let mut reader = BufReader::new(stream);
        let mut scene: Option<Scene> = None;
        let (mut req, mut resp, mut val) = (Vec::new(), Vec::new(), Vec::new());
        loop {
            match read_frame(&mut reader, &mut req) {
                Ok(true) => {}
                Ok(false) => return ExitCode::SUCCESS, // ana süreç bağlantıyı kapattı
                Err(_) => return ExitCode::from(4),
            }
            begin(&mut resp);
            match handle(&req, &mut scene, &mut val) {
                Ok(()) => {
                    resp.push(ST_OK);
                    put_bytes(&mut resp, &val);
                }
                Err((code, msg)) => {
                    resp.push(code);
                    put_bytes(&mut resp, msg.as_bytes());
                }
            }
            finish(&mut resp);
            if writer.write_all(&resp).is_err() {
                return ExitCode::from(4);
            }
        }
    }

    // --- Ana süreç: alt süreç istemcisi ---------------------------------------------------

    struct Reply<'a> {
        status: u8,
        text: &'a str,
    }

    impl<'a> Reply<'a> {
        fn ok(self) -> Res<&'a str> {
            if self.status == ST_OK {
                Ok(self.text)
            } else {
                Err(format!("köprü hatası {}: {}", self.status, self.text).into())
            }
        }
    }

    struct Engine {
        proc: Child,
        reader: BufReader<UnixStream>,
        writer: UnixStream,
        req: Vec<u8>,
        resp: Vec<u8>,
    }

    impl Engine {
        /// Alt süreci başlat ve bağlantısını kabul et. Dinleyici bloklamasızdır; bekleme
        /// sırasında alt süreç ölürse askıda kalmadan hata dönülür.
        fn spawn(listener: &UnixListener, sock: &Path) -> Res<Engine> {
            let exe = std::env::current_exe()?;
            // stderr susturulur: kasıtlı panik iletisi tabloyu kirletmesin.
            let mut proc = Command::new(exe)
                .arg("child")
                .arg(sock)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()?;
            let deadline = Instant::now() + CONNECT_TIMEOUT;
            let stream = loop {
                match listener.accept() {
                    Ok((s, _)) => break s,
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        if let Some(st) = proc.try_wait()? {
                            return Err(format!("alt süreç bağlanmadan bitti: {}", describe(st)).into());
                        }
                        if Instant::now() > deadline {
                            let _ = proc.kill();
                            let _ = proc.wait();
                            return Err("alt süreç zamanında bağlanmadı".into());
                        }
                        std::thread::sleep(Duration::from_micros(20));
                    }
                    Err(e) => {
                        let _ = proc.kill();
                        let _ = proc.wait();
                        return Err(e.into());
                    }
                }
            };
            stream.set_nonblocking(false)?;
            let writer = stream.try_clone()?;
            Ok(Engine {
                proc,
                reader: BufReader::new(stream),
                writer,
                req: Vec::with_capacity(256),
                resp: Vec::with_capacity(256),
            })
        }

        /// `req` içindeki isteği gönder, yanıtı bekle. Alt süreç ölmüşse io hatası döner.
        fn call(&mut self) -> io::Result<Reply<'_>> {
            finish(&mut self.req);
            self.writer.write_all(&self.req)?;
            if !read_frame(&mut self.reader, &mut self.resp)? {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "alt süreç bağlantıyı kapattı"));
            }
            let bad = || io::Error::new(io::ErrorKind::InvalidData, "bozuk yanıt");
            let mut c = Cursor { b: &self.resp };
            let status = c.u8().ok_or_else(bad)?;
            let text = std::str::from_utf8(c.bytes().ok_or_else(bad)?).map_err(|_| bad())?;
            Ok(Reply { status, text })
        }

        fn op(&mut self, op: u8) -> io::Result<Reply<'_>> {
            begin(&mut self.req);
            self.req.push(op);
            self.call()
        }

        fn open(&mut self, path: &str) -> io::Result<Reply<'_>> {
            begin(&mut self.req);
            self.req.push(OP_OPEN);
            put_bytes(&mut self.req, path.as_bytes());
            self.call()
        }

        fn set_field(&mut self, obj: u64, component: &str, field: &str, json: &str) -> io::Result<Reply<'_>> {
            begin(&mut self.req);
            self.req.push(OP_SET);
            put_u64(&mut self.req, obj);
            put_bytes(&mut self.req, component.as_bytes());
            put_bytes(&mut self.req, field.as_bytes());
            put_bytes(&mut self.req, json.as_bytes());
            self.call()
        }

        fn get_field(&mut self, obj: u64, component: &str, field: &str) -> io::Result<Reply<'_>> {
            begin(&mut self.req);
            self.req.push(OP_GET);
            put_u64(&mut self.req, obj);
            put_bytes(&mut self.req, component.as_bytes());
            put_bytes(&mut self.req, field.as_bytes());
            self.call()
        }
    }

    impl Drop for Engine {
        fn drop(&mut self) {
            // EOF → alt süreç kendiliğinden çıkar; zombi kalmasın diye beklenir.
            let _ = self.writer.shutdown(Shutdown::Both);
            let _ = self.proc.wait();
        }
    }

    /// Soket dosyası iş bitince silinsin.
    struct SockPath(PathBuf);

    impl Drop for SockPath {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    fn describe(st: ExitStatus) -> String {
        if let Some(c) = st.code() {
            return format!("çıkış kodu {c}");
        }
        match st.signal() {
            Some(s) => {
                let name = match s {
                    6 => " (SIGABRT)",
                    9 => " (SIGKILL)",
                    11 => " (SIGSEGV)",
                    _ => "",
                };
                let core = if st.core_dumped() { ", çekirdek dökümü" } else { "" };
                format!("sinyal {s}{name}{core}")
            }
            None => "bilinmiyor".into(),
        }
    }

    fn ms(d: Duration) -> f64 {
        d.as_secs_f64() * 1000.0
    }

    /// Isınma 2 tur + ROUNDS tur; ortanca ns/çağrı.
    fn bench(n: usize, mut body: impl FnMut() -> Res<u64>) -> Res<f64> {
        black_box(body()?);
        black_box(body()?);
        let mut times = [0f64; ROUNDS];
        for t in &mut times {
            let t0 = Instant::now();
            black_box(body()?);
            *t = t0.elapsed().as_nanos() as f64 / n as f64;
        }
        times.sort_by(f64::total_cmp);
        Ok(times[ROUNDS / 2])
    }

    struct CrashRow {
        end: String,
        detect: Duration,
        total: Duration,
        verified: Result<String, String>,
    }

    /// Alt süreci `op` (panic/abort) ile öldür; algıla, yeniden başlat, sahneyi aç, doğrula.
    fn crash(engine: &mut Engine, listener: &UnixListener, sock: &Path, scene: &str, op: u8) -> Res<CrashRow> {
        let t0 = Instant::now();
        if let Ok(r) = engine.op(op) {
            return Err(format!("alt süreç ölmedi, yanıt verdi (durum {})", r.status).into());
        }
        // Beklenen: EOF ya da bağlantı sıfırlandı — ana süreç ayakta.
        let detect = t0.elapsed();
        let st = engine.proc.wait()?;
        *engine = Engine::spawn(listener, sock)?;
        engine.open(scene)?.ok()?;
        let verified = match engine.get_field(1, "Transform", "x")? {
            r if r.status == ST_OK => Ok(r.text.to_owned()),
            r => Err(format!("durum {}: {}", r.status, r.text)),
        };
        let total = t0.elapsed();
        Ok(CrashRow { end: describe(st), detect, total, verified })
    }

    fn run_bench(scene: &str, n: usize) -> Res<bool> {
        let sock = SockPath(std::env::temp_dir().join(format!("rowl-k3-ipc-{}.sock", std::process::id())));
        let _ = std::fs::remove_file(&sock.0);
        let listener = UnixListener::bind(&sock.0)?;
        listener.set_nonblocking(true)?;

        let t0 = Instant::now();
        let mut e = Engine::spawn(&listener, &sock.0)?;
        e.open(scene)?.ok()?;
        e.get_field(1, "Transform", "x")?.ok()?;
        let cold = t0.elapsed();

        // Doğruluk: masaüstü BridgeBench'teki temel durumların süreç sınırından geçtiğini göster.
        let mut failures = 0;
        let mut expect = |ok: bool, what: String| {
            if !ok {
                failures += 1;
                println!("  BAŞARISIZ: {what}");
            }
        };
        println!("# ipc doğruluk ({scene})");
        e.set_field(1, "Transform", "x", "42")?.ok()?;
        let v = e.get_field(1, "Transform", "x")?.ok()?.to_owned();
        expect(v == "42", format!("set/get 42: {v}"));
        let v = e.get_field(2, "Text", "value")?.ok()?.to_owned();
        expect(v == "\"Merhaba\"", format!("dosyadan okunan dizgi: {v}"));
        let utf = "\"ğüşıöç ✓ 漢字\"";
        e.set_field(2, "Text", "value", utf)?.ok()?;
        let v = e.get_field(2, "Text", "value")?.ok()?.to_owned();
        expect(v == utf, format!("UTF-8 gidiş-dönüş: {v}"));
        let big = format!("\"{}\"", "a".repeat(5000));
        e.set_field(1, "Sprite", "asset", &big)?.ok()?;
        let v = e.get_field(1, "Sprite", "asset")?.ok()?.to_owned();
        expect(v == big, "uzun dönüş (5000 bayt)".into());
        let r = e.set_field(99, "Transform", "x", "1")?;
        expect(r.status == 3 && r.text.contains("99"), format!("nesne yok hatası: {} {}", r.status, r.text));
        let r = e.set_field(1, "Transform", "x", "{bozuk")?;
        expect(r.status == 2 && r.text.contains("JSON"), format!("JSON hatası: {} {}", r.status, r.text));
        let r = e.get_field(1, "Transform", "yok")?;
        expect(r.status == 4, format!("alan yok: {} {}", r.status, r.text));
        let r = e.open("/yok/sahne.json")?;
        expect(r.status == 1 && r.text.contains("/yok/sahne.json"), format!("açma hatası: {} {}", r.status, r.text));
        // Başarısız açılış eski sahneyi bozmamalı.
        let v = e.get_field(1, "Transform", "x")?.ok()?.to_owned();
        expect(v == "42", format!("başarısız açılıştan sonra sahne korunur: {v}"));
        println!("{}", if failures == 0 { "doğruluk: TAMAM".to_owned() } else { format!("doğruluk: {failures} BAŞARISIZ") });

        println!();
        println!("# ölçüm: N={n}, {ROUNDS} tur, ortanca ns/çağrı (gidiş-dönüş, Unix domain socket, ayrı süreç)");
        println!("| aday | noop | set_field | get_field | set_field + 1 abone |");
        println!("|---|---|---|---|---|");
        let noop = bench(n, || {
            for _ in 0..n {
                e.op(OP_NOOP)?.ok()?;
            }
            Ok(0)
        })?;
        let set = bench(n, || {
            for _ in 0..n {
                e.set_field(1, "Transform", "x", "42")?.ok()?;
            }
            Ok(0)
        })?;
        let get = bench(n, || {
            let mut l = 0u64;
            for _ in 0..n {
                l += e.get_field(1, "Transform", "x")?.ok()?.len() as u64;
            }
            Ok(l)
        })?;
        println!("| ipc-unix-socket | {noop:.1} | {set:.1} | {get:.1} | — |");

        println!();
        println!("# çökme yalıtımı (alt süreç kasıtlı ölür; ana süreç algılar, yeniden başlatır, sahneyi açar, get_field ile doğrular)");
        println!("soğuk başlatma (başlat + bağlan + sahne aç + ilk yanıt): {:.2} ms", ms(cold));
        println!("| olay | alt süreç sonu | algılama (ms) | algılama + yeniden başlatma + ilk yanıt (ms) | doğrulama |");
        println!("|---|---|---|---|---|");
        let mut crash_ok = true;
        for (op, name) in [(OP_PANIC, "panic"), (OP_ABORT, "abort")] {
            match crash(&mut e, &listener, &sock.0, scene, op) {
                Ok(row) => {
                    let check = match &row.verified {
                        Ok(v) => format!("get_field(1,Transform,x) → {v} (TAMAM)"),
                        Err(m) => {
                            crash_ok = false;
                            format!("BAŞARISIZ: {m}")
                        }
                    };
                    println!("| {name} | {} | {:.2} | {:.2} | {check} |", row.end, ms(row.detect), ms(row.total));
                }
                Err(err) => {
                    crash_ok = false;
                    println!("| {name} | — | — | — | BAŞARISIZ: {err} |");
                }
            }
        }
        println!("not: yeniden başlatmada bellekteki değişiklikler (ör. x=42) kaybolur; sahne dosyadan yeniden açılır.");
        Ok(failures == 0 && crash_ok)
    }

    fn usage() -> ExitCode {
        eprintln!("kullanım:");
        eprintln!("  rowl_bridge_ipc bench <sahne.json> [N]   (N varsayılan {DEFAULT_N})");
        eprintln!("  rowl_bridge_ipc child <soket>            (iç kullanım: alt süreç)");
        ExitCode::from(2)
    }

    pub fn main() -> ExitCode {
        let args: Vec<String> = std::env::args().collect();
        match args.get(1).map(String::as_str) {
            Some("child") if args.len() == 3 => child(Path::new(&args[2])),
            Some("bench") if (3..=4).contains(&args.len()) => {
                let n = match args.get(3).map(|s| s.parse::<usize>()) {
                    None => DEFAULT_N,
                    Some(Ok(n)) if n > 0 => n,
                    Some(_) => {
                        eprintln!("geçersiz N: {}", args[3]);
                        return usage();
                    }
                };
                match run_bench(&args[2], n) {
                    Ok(true) => ExitCode::SUCCESS,
                    Ok(false) => ExitCode::from(1),
                    Err(e) => {
                        eprintln!("hata: {e}");
                        ExitCode::from(1)
                    }
                }
            }
            _ => usage(),
        }
    }
}
