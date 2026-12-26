//! The only way of the editor into the network (K58): HTTPS, only when somebody asked for it.
//! Games do not have this; layers.toml sees to that.
#![deny(unsafe_code)]

use std::fmt;
use std::io::{self, Read};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use ureq::http::{Method, Response, StatusCode, Uri, header};
use ureq::tls::{Certificate, RootCerts, TlsConfig};
use ureq::{Agent, Body, Error, SendBody};

/// Nobody waits longer for a sign of life.
const QUIET: Duration = Duration::from_secs(60);
/// The other side may have a lot to do with what it got.
const WORK: Duration = Duration::from_secs(600);
const REDIRECTS: usize = 5;
/// Services for git look at the beginning of this.
const AGENT: &str = "git/2.0 (rowl)";

/// Why something did not work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnlineError {
    /// There is no way to the other side.
    Offline(String),
    /// The other side does not show that it is the one it says.
    Unsafe(String),
    /// It wants to know who asks, or does not let them in.
    Refused,
    /// There is nothing.
    NotFound,
    /// It answered with this.
    Status(u16),
    /// An address that cannot be asked.
    Address(String),
}

impl fmt::Display for OnlineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Offline(why) => write!(f, "no connection: {why}"),
            Self::Unsafe(why) => write!(f, "the connection is not safe: {why}"),
            Self::Refused => f.write_str("access was refused"),
            Self::NotFound => f.write_str("there is nothing at this address"),
            Self::Status(status) => write!(f, "the server answered with {status}"),
            Self::Address(address) => write!(f, "{address} cannot be asked"),
        }
    }
}

impl std::error::Error for OnlineError {}

impl From<Error> for OnlineError {
    fn from(error: Error) -> Self {
        match error {
            Error::Tls(_) | Error::Rustls(_) | Error::Pem(_) => Self::Unsafe(error.to_string()),
            // What goes wrong while two sides greet each other comes as one of the system.
            Error::Io(ref inner)
                if inner.get_ref().is_some_and(|one| one.is::<rustls::Error>()) =>
            {
                Self::Unsafe(error.to_string())
            }
            Error::BadUri(address) | Error::RequireHttpsOnly(address) => Self::Address(address),
            _ => Self::Offline(error.to_string()),
        }
    }
}

/// A name and a secret; they only ever go to the host that they are for.
#[derive(Clone, PartialEq, Eq)]
pub struct Login {
    /// Some services do not look at it.
    pub name: String,
    /// A password, or what the service gives instead of one.
    pub secret: String,
}

impl fmt::Debug for Login {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Login").finish_non_exhaustive()
    }
}

/// What is sent.
pub struct Sending<'a> {
    /// What it is.
    pub kind: &'a str,
    /// How long it is.
    pub length: u64,
    /// Where it comes from.
    pub from: Box<dyn Read + 'a>,
}

/// What came back.
pub struct Answer {
    /// Where it came from in the end: somebody may have moved.
    pub address: String,
    /// What it is.
    pub kind: String,
    /// It comes while it is read.
    pub body: Box<dyn Read + Send + Sync>,
}

impl fmt::Debug for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Answer")
            .field("address", &self.address)
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

/// Whether this can be asked: without encryption only what runs on this device.
pub fn is_safe(address: &str) -> bool {
    let Ok(uri) = address.parse::<Uri>() else {
        return false;
    };
    match uri.scheme_str() {
        Some("https") => uri.host().is_some_and(|host| !host.is_empty()),
        Some("http") => matches!(uri.host(), Some("localhost" | "127.0.0.1" | "[::1]")),
        _ => false,
    }
}

fn certificates() -> Vec<Certificate<'static>> {
    let found = rustls_native_certs::load_native_certs().certs;
    #[cfg(target_os = "android")]
    let found = {
        let mut found = found;
        // Newer systems bring them as a part that can be renewed alone.
        for place in [
            "/apex/com.android.conscrypt/cacerts",
            "/system/etc/security/cacerts",
        ] {
            if found.is_empty() {
                let place = std::path::Path::new(place);
                found = rustls_native_certs::load_certs_from_paths(None, Some(place)).certs;
            }
        }
        found
    };
    let own = |one: &_| Certificate::from_der(AsRef::<[u8]>::as_ref(one)).to_owned();
    found.iter().map(own).collect()
}

#[expect(
    deprecated,
    reason = "the other provider needs CMake and an assembler for every system we build for"
)]
fn agent() -> &'static Agent {
    static AGENT_OF_ALL: OnceLock<Agent> = OnceLock::new();
    AGENT_OF_ALL.get_or_init(|| {
        let ring = Arc::new(rustls::crypto::ring::default_provider());
        let tls = TlsConfig::builder()
            .root_certs(RootCerts::Specific(Arc::new(certificates())))
            .unversioned_rustls_crypto_provider(ring)
            .build();
        Agent::config_builder()
            .tls_config(tls)
            .user_agent(AGENT)
            // Done here, so that a secret goes to nobody else.
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_per_read(Some(QUIET))
            .timeout_per_write(Some(QUIET))
            .timeout_recv_response(Some(WORK))
            .build()
            .new_agent()
    })
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let all = three.iter().chain([&0, &0]).take(3);
        let number = all.fold(0_u32, |number, byte| (number << 8) | u32::from(*byte));
        for at in 0..4 {
            let letter = LETTERS[(number >> (18 - 6 * at) & 63) as usize];
            text.push(if at <= three.len() {
                char::from(letter)
            } else {
                '='
            });
        }
    }
    text
}

fn same_host(one: &Uri, other: &Uri) -> bool {
    one.authority() == other.authority() && one.scheme() == other.scheme()
}

/// Whether who may know a login for `one` may know it for `other`, too.
pub fn is_same_host(one: &str, other: &str) -> bool {
    match (one.parse(), other.parse()) {
        (Ok(one), Ok(other)) => same_host(&one, &other),
        _ => false,
    }
}

/// Where a redirect leads, and whether that is the same host.
fn next(from: &Uri, answer: &Response<Body>) -> Result<(Uri, bool), OnlineError> {
    let to = answer.headers().get(header::LOCATION);
    let to = to.and_then(|to| to.to_str().ok()).unwrap_or_default();
    let bad = || OnlineError::Address(to.to_owned());
    let full = match to.starts_with('/') && !to.starts_with("//") {
        true => format!(
            "{}://{}{to}",
            from.scheme_str().unwrap_or_default(),
            from.authority().map_or("", |one| one.as_str())
        ),
        false => to.to_owned(),
    };
    let there: Uri = full.parse().map_err(|_| bad())?;
    // Who is asked over there must not send anybody to what listens only here.
    let is_worse = from.scheme() != there.scheme() && there.scheme_str() == Some("http");
    if !is_safe(&full) || is_worse {
        return Err(bad());
    }
    let same = same_host(&there, from);
    Ok((there, same))
}

/// Asks an address. Something that is sent goes to one place only: who moved has to be asked
/// without that first.
pub fn ask(
    address: &str,
    accept: &str,
    login: Option<&Login>,
    send: Option<Sending<'_>>,
) -> Result<Answer, OnlineError> {
    if !is_safe(address) {
        return Err(OnlineError::Address(address.to_owned()));
    }
    let bad = |_| OnlineError::Address(address.to_owned());
    let mut uri: Uri = address.parse().map_err(bad)?;
    let mut login = login;
    let mut send = send;
    for _ in 0..=REDIRECTS {
        let method = if send.is_some() {
            Method::POST
        } else {
            Method::GET
        };
        let mut request = ureq::http::Request::builder()
            .method(method)
            .uri(uri.clone())
            .header(header::ACCEPT, accept);
        if let Some(login) = login {
            let both = format!("{}:{}", login.name, login.secret);
            request = request.header(
                header::AUTHORIZATION,
                format!("Basic {}", base64(both.as_bytes())),
            );
        }
        let bad = |_| OnlineError::Address(address.to_owned());
        let sent = send.is_some();
        let answer = match send.take() {
            Some(mut send) => {
                let request = request
                    .header(header::CONTENT_TYPE, send.kind)
                    .header(header::CONTENT_LENGTH, send.length)
                    .body(SendBody::from_reader(&mut send.from))
                    .map_err(bad)?;
                agent().run(request)?
            }
            None => agent().run(request.body(()).map_err(bad)?)?,
        };
        let status = answer.status();
        if status.is_redirection() && !sent {
            let (there, same) = next(&uri, &answer)?;
            uri = there;
            login = login.filter(|_| same);
            continue;
        }
        return match status {
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(OnlineError::Refused),
            StatusCode::NOT_FOUND | StatusCode::GONE => Err(OnlineError::NotFound),
            _ if !status.is_success() => Err(OnlineError::Status(status.as_u16())),
            _ => {
                let kind = answer.headers().get(header::CONTENT_TYPE);
                let kind = kind.and_then(|kind| kind.to_str().ok()).unwrap_or_default();
                let kind = kind.to_owned();
                let body = answer.into_body().into_with_config().limit(u64::MAX);
                Ok(Answer {
                    address: uri.to_string(),
                    kind,
                    body: Box::new(body.reader()),
                })
            }
        };
    }
    Err(OnlineError::Address(uri.to_string()))
}

/// Tells of every part that goes through, and ends when nobody wants it any more.
pub struct Counted<R, F> {
    from: R,
    told: F,
}

impl<R, F> fmt::Debug for Counted<R, F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Counted").finish_non_exhaustive()
    }
}

impl<R: Read, F: FnMut(usize) -> bool> Counted<R, F> {
    /// `told` gets the length of each part, and answers whether it goes on.
    pub fn new(from: R, told: F) -> Self {
        Self { from, told }
    }
}

impl<R: Read, F: FnMut(usize) -> bool> Read for Counted<R, F> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let count = self.from.read(buf)?;
        match (self.told)(count) {
            true => Ok(count),
            false => Err(io::Error::other("stopped")),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::thread::{self, JoinHandle};

    use super::*;

    /// Gives these answers, one after another, and tells what it was asked.
    fn serve(answers: Vec<String>) -> (String, JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let asked = thread::spawn(move || {
            let mut asked = Vec::new();
            for answer in answers {
                let (stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream);
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") {
                    assert!(reader.read_line(&mut head).unwrap() > 0);
                }
                let length = head.lines().find_map(|line| {
                    let (name, value) = line.split_once(": ")?;
                    let is = name.eq_ignore_ascii_case("content-length");
                    is.then(|| value.parse::<usize>().unwrap())
                });
                let mut body = vec![0; length.unwrap_or_default()];
                reader.read_exact(&mut body).unwrap();
                head.push_str(&String::from_utf8(body).unwrap());
                asked.push(head);
                reader.get_mut().write_all(answer.as_bytes()).unwrap();
            }
            asked
        });
        (address, asked)
    }

    fn ok(body: &str) -> String {
        let length = body.len();
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/x\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
        )
    }

    fn status(status: &str) -> String {
        format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
    }

    fn login() -> Login {
        Login {
            name: "ada".to_owned(),
            secret: "x:y".to_owned(),
        }
    }

    fn text(answer: Answer) -> String {
        io::read_to_string(answer.body).unwrap()
    }

    #[test]
    fn letters_for_bytes() {
        for (bytes, text) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob~?", "Zm9vYn4/"),
        ] {
            assert_eq!(base64(bytes.as_bytes()), text);
        }
    }

    #[test]
    fn a_secret_goes_only_over_a_safe_way() {
        for safe in [
            "https://example.org/a.git",
            "http://localhost:3000/a",
            "http://127.0.0.1/a",
            "http://[::1]:80/a",
        ] {
            assert!(is_safe(safe), "{safe}");
        }
        for other in [
            "http://example.org/a",
            "http://localhost.example.org/",
            "ssh://a/b",
            "/home/a",
            "a b",
            "",
            "ftp://localhost/",
        ] {
            assert!(!is_safe(other), "{other}");
            let error = ask(other, "*/*", None, None).unwrap_err();
            assert_eq!(error, OnlineError::Address(other.to_owned()));
        }
        assert!(!format!("{:?}", login()).contains("x:y"));
    }

    #[test]
    fn asks_and_sends() {
        let (address, asked) = serve(vec![ok("one"), ok("two")]);
        let one = ask(&format!("{address}/a?b=c"), "text/x", Some(&login()), None).unwrap();
        assert_eq!(
            (one.kind.as_str(), one.address.as_str()),
            ("text/x", &*format!("{address}/a?b=c"))
        );
        assert_eq!(text(one), "one");
        let send = Sending {
            kind: "text/y",
            length: 4,
            from: Box::new(&b"much"[..]),
        };
        assert_eq!(text(ask(&address, "*/*", None, Some(send)).unwrap()), "two");
        let asked = asked.join().unwrap();
        let low = asked[0].to_lowercase();
        assert!(
            asked[0].starts_with("GET /a?b=c HTTP/1.1\r\n"),
            "{}",
            asked[0]
        );
        assert!(asked[0].contains("Basic YWRhOng6eQ=="), "{}", asked[0]);
        assert!(
            low.contains("accept: text/x\r\n") && low.contains("user-agent: git/"),
            "{low}"
        );
        assert!(
            asked[1].starts_with("POST / HTTP/1.1\r\n") && asked[1].ends_with("\r\n\r\nmuch"),
            "{}",
            asked[1]
        );
        assert!(!asked[1].contains("Basic"));
    }

    #[test]
    fn who_moved_is_found_but_a_secret_stays_with_its_host() {
        let (there, other) = serve(vec![ok("there")]);
        let moved = |to: &str| status(&format!("301 Moved\r\nLocation: {to}"));
        let (address, asked) = serve(vec![moved("/new"), moved(&format!("{there}/x"))]);
        let answer = ask(&format!("{address}/old"), "*/*", Some(&login()), None).unwrap();
        assert_eq!(answer.address, format!("{there}/x"));
        assert_eq!(text(answer), "there");
        let asked = asked.join().unwrap();
        assert!(asked[1].starts_with("GET /new ") && asked[1].contains("Basic"));
        assert!(!other.join().unwrap()[0].contains("Basic"));

        let (address, asked) = serve(vec![moved("http://example.org/")]);
        let error = ask(&address, "*/*", None, None).unwrap_err();
        assert_eq!(
            error,
            OnlineError::Address("http://example.org/".to_owned())
        );
        asked.join().unwrap();
        let (address, asked) = serve(vec![moved("/again"); 6]);
        assert!(matches!(
            ask(&address, "*/*", None, None),
            Err(OnlineError::Address(_))
        ));
        asked.join().unwrap();
    }

    #[test]
    fn why_it_does_not_work() {
        for (said, error) in [
            ("401 No", OnlineError::Refused),
            ("403 No", OnlineError::Refused),
            ("404 No", OnlineError::NotFound),
            ("500 No", OnlineError::Status(500)),
        ] {
            let (address, asked) = serve(vec![status(said)]);
            assert_eq!(ask(&address, "*/*", None, None).unwrap_err(), error);
            asked.join().unwrap();
        }
        let gone = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        let error = ask(&format!("http://{gone}"), "*/*", None, None).unwrap_err();
        assert!(matches!(error, OnlineError::Offline(_)), "{error}");
        // Somebody who does not speak it.
        let (address, asked) = serve(vec![]);
        let error = ask(&address.replace("http:", "https:"), "*/*", None, None).unwrap_err();
        assert!(
            matches!(error, OnlineError::Offline(_) | OnlineError::Unsafe(_)),
            "{error}"
        );
        asked.join().unwrap();
    }

    #[test]
    fn what_goes_through_can_be_stopped() {
        let mut all = 0;
        let mut counted = Counted::new(&b"abcdef"[..], |count| {
            all += count;
            all < 5
        });
        let mut part = [0; 3];
        assert_eq!(counted.read(&mut part).unwrap(), 3);
        assert!(counted.read(&mut part).is_err());
        assert_eq!(all, 6);
    }
}
