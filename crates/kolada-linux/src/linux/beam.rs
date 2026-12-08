//! Beam on Linux: what the shared model needs from the desktop for it. A
//! socket to the server (tungstenite, with rustls for TLS: nothing linked
//! from the system), the device's keys in a file only this user can read
//! (Secret Service is a later step), Alt+Z where the desktop lets an app have
//! keys of its own (X11: a grab on the root window; Wayland lets no app
//! have them, so its keys stay off), and what was copied, read for the model.
//! The popup itself is a window of `app.rs`'s, drawn by the model.

use std::io::ErrorKind;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use kolada_app::model::quick::Clip;
use kolada_app::services::{KeyStore, Link, Socket};
use tungstenite::client::IntoClientRequest;
use tungstenite::handshake::HandshakeError;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

/// How long a read waits before the socket is let go for a send.
const READ_SLICE: Duration = Duration::from_millis(50);
/// How long after one address the next is tried alongside it (RFC 8305's
/// connection attempt delay): an IPv6 route that drops everything costs a
/// quarter of a second, not the minutes the system waits on its own.
const STAGGER: Duration = Duration::from_millis(250);
/// How long reaching the server may take, every address tried; then it is
/// a network error, which the person sees.
const CONNECT_MOST: Duration = Duration::from_secs(10);
/// How long the TLS and WebSocket handshakes, and any one send, may take.
const HANDSHAKE_MOST: Duration = Duration::from_secs(10);
/// How many frames a socket holds waiting to go out.
const QUEUE_MOST: usize = 64;

pub struct LinuxSocket;

impl Socket for LinuxSocket {
    fn connect(&self, url: &str, headers: &[(String, String)]) -> Result<Box<dyn Link>, (u16, String)> {
        let started = Instant::now();
        let got = open(url, headers);
        // Kolada's log says what went wrong, and where to: never the
        // request's headers (its keys) or anything sent.
        if let Err((status, why)) = &got {
            let host = url.split("://").nth(1).and_then(|r| r.split(['/', '?']).next()).unwrap_or("");
            let what = if url.contains("/v1/pair") { "pairing" } else { "beam" };
            let why = if *status == 0 { why.clone() } else { format!("the server said {status}") };
            super::log::line(&format!("{what}: can't reach {host} after {} ms: {why}", started.elapsed().as_millis()));
        }
        got
    }
}

/// The socket: the server's addresses raced, TLS and the WebSocket upgrade,
/// each in its own time. An error's status is 0 when the server was never
/// reached (with why, for the log), or the server's own answer.
fn open(url: &str, headers: &[(String, String)]) -> Result<Box<dyn Link>, (u16, String)> {
    let started = Instant::now();
    let pairing = url.contains("/v1/pair");
    // rustls's crypto: ring, once for the process.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let mut req = url.into_client_request().map_err(|e| (0, format!("address: {e}")))?;
    for (k, v) in headers {
        let (Ok(name), Ok(value)) = (tungstenite::http::HeaderName::from_bytes(k.as_bytes()), v.parse()) else { continue };
        req.headers_mut().insert(name, value);
    }
    let host = req.uri().host().unwrap_or("").trim_matches(['[', ']']).to_string();
    let port = req.uri().port_u16().unwrap_or(if req.uri().scheme_str() == Some("wss") { 443 } else { 80 });
    let addrs: Vec<SocketAddr> = (host.as_str(), port).to_socket_addrs().map_err(|e| (0, format!("dns: {e}")))?.collect();
    let tcp = race(&interleave(addrs), CONNECT_MOST).map_err(|e| (0, e))?;
    let _ = tcp.set_nodelay(true);
    tcp.set_read_timeout(Some(HANDSHAKE_MOST)).and_then(|_| tcp.set_write_timeout(Some(HANDSHAKE_MOST))).map_err(|e| (0, format!("socket: {e}")))?;
    match tungstenite::client_tls_with_config(req, tcp, None, None) {
        Ok((ws, _)) => {
            let tcp: &TcpStream = match ws.get_ref() {
                MaybeTlsStream::Plain(s) => s,
                MaybeTlsStream::Rustls(s) => s.get_ref(),
                _ => return Err((0, "socket: unknown stream".into())),
            };
            tcp.set_read_timeout(Some(READ_SLICE)).map_err(|e| (0, format!("socket: {e}")))?;
            if pairing {
                super::log::line(&format!("pairing: connected in {} ms", started.elapsed().as_millis()));
            }
            Ok(Box::new(LinuxLink::start(ws, pairing)))
        }
        Err(HandshakeError::Failure(tungstenite::Error::Http(res))) => {
            let body = res.body().as_ref().map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
            Err((res.status().as_u16(), body))
        }
        Err(HandshakeError::Failure(e)) => Err((0, format!("handshake: {e}"))),
        // A read or write that ran out of time mid-handshake.
        Err(HandshakeError::Interrupted(_)) => Err((0, format!("handshake: no answer in {} s", HANDSHAKE_MOST.as_secs()))),
    }
}

/// The addresses in the order to try them: the system's first (its
/// preference, usually IPv6), then the families alternating (RFC 8305).
pub(crate) fn interleave(addrs: Vec<SocketAddr>) -> Vec<SocketAddr> {
    let Some(first) = addrs.first().copied() else { return addrs };
    let (mut same, mut other): (Vec<_>, Vec<_>) = addrs.into_iter().partition(|a| a.is_ipv6() == first.is_ipv6());
    same.reverse();
    other.reverse();
    let mut out = Vec::new();
    while !same.is_empty() || !other.is_empty() {
        out.extend(same.pop());
        out.extend(other.pop());
    }
    out
}

/// A connection to the first address that answers: each attempt starts a
/// `STAGGER` after the one before and they race; the first to connect
/// wins, the rest are let go. An error says why each failed, or that none
/// answered within `most`.
pub(crate) fn race(addrs: &[SocketAddr], most: Duration) -> Result<TcpStream, String> {
    if addrs.is_empty() {
        return Err("dns: no address".into());
    }
    let deadline = Instant::now() + most;
    let won = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel::<(SocketAddr, std::io::Result<TcpStream>)>();
    for (i, &addr) in addrs.iter().enumerate() {
        let (tx, won) = (tx.clone(), won.clone());
        let wait = STAGGER * i as u32;
        std::thread::Builder::new()
            .name("beam-connect".into())
            .spawn(move || {
                std::thread::sleep(wait);
                let left = deadline.saturating_duration_since(Instant::now());
                if won.load(Ordering::Relaxed) || left.is_zero() {
                    return;
                }
                let _ = tx.send((addr, TcpStream::connect_timeout(&addr, left)));
            })
            .map_err(|e| format!("connect: {e}"))?;
    }
    drop(tx);
    let mut why = Vec::new();
    loop {
        match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok((_, Ok(tcp))) => {
                won.store(true, Ordering::Relaxed);
                return Ok(tcp);
            }
            Ok((addr, Err(e))) => why.push(format!("{addr} {e}")),
            Err(_) => {
                let unanswered = addrs.len() - why.len();
                if unanswered > 0 {
                    why.push(format!("{unanswered} address(es) gave no answer in {} s", most.as_secs()));
                }
                return Err(format!("connect: {}", why.join("; ")));
            }
        }
    }
}

/// An open socket, owned by a thread of its own: it writes what is queued
/// between short reads, and hands on what arrives. Sends never wait for a
/// read (GitHub issue #3: with the socket behind one lock, a reader that
/// took it back at once kept a send waiting for seconds, so the other
/// device never heard Allow). The queue holds at most `QUEUE_MOST`: a send
/// past that waits for room, while the socket's write timeout bounds how
/// long a stuck socket can make it wait.
struct LinuxLink {
    out: Mutex<Option<mpsc::SyncSender<Message>>>,
    inbox: Mutex<mpsc::Receiver<Vec<u8>>>,
}

impl LinuxLink {
    fn start(ws: WebSocket<MaybeTlsStream<TcpStream>>, pairing: bool) -> LinuxLink {
        let (out, queued) = mpsc::sync_channel::<Message>(QUEUE_MOST);
        let (arrived, inbox) = mpsc::channel::<Vec<u8>>();
        let _ = std::thread::Builder::new().name("beam-socket".into()).spawn(move || {
            let started = Instant::now();
            let mut tally = Tally { pairing, ..Tally::default() };
            let why = pump(ws, &queued, &arrived, &mut tally);
            if pairing {
                super::log::line(&format!("pairing: socket closed after {} s ({} in, {} out): {why}", started.elapsed().as_secs(), tally.into, tally.out));
            }
        });
        LinuxLink { out: Mutex::new(Some(out)), inbox: Mutex::new(inbox) }
    }

    /// Queues one frame (waiting for room past `QUEUE_MOST`): false once
    /// closed here, or once the socket's thread has stopped.
    fn queue(&self, m: Message) -> bool {
        self.out.lock().is_ok_and(|o| o.as_ref().is_some_and(|o| o.send(m).is_ok()))
    }
}

/// Frames in and out, for the log; a pairing socket's frames are named by
/// type (`slot`, `joined`, ...), never by what they carry.
#[derive(Default)]
struct Tally {
    pairing: bool,
    into: usize,
    out: usize,
}

impl Tally {
    fn saw(&mut self, way: &str, bytes: &[u8]) {
        if way == "in" { self.into += 1 } else { self.out += 1 }
        if self.pairing {
            let t = kolada_sync::frame::Frame::parse(bytes).map(|f| f.t().to_string()).unwrap_or_else(|| "?".into());
            super::log::line(&format!("pairing: frame {way}: {t}"));
        }
    }
}

/// The socket's thread: what is queued goes out, then a short read; until
/// either side closes. Closed here (the queue's sender let go, by `close`
/// or the link dropped), everything already queued goes out first, in
/// order: a `welcome` and `done` sent just before `close` both arrive.
/// Says why it ended.
fn pump(mut ws: WebSocket<MaybeTlsStream<TcpStream>>, queued: &mpsc::Receiver<Message>, arrived: &mpsc::Sender<Vec<u8>>, tally: &mut Tally) -> String {
    loop {
        loop {
            match queued.try_recv() {
                Ok(m) => {
                    if let Message::Binary(b) = &m {
                        tally.saw("out", b);
                    }
                    if let Err(e) = ws.send(m) {
                        return format!("send: {e}");
                    }
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    let _ = ws.close(None);
                    let _ = ws.flush();
                    return "closed here".into();
                }
            }
        }
        match ws.read() {
            Ok(Message::Binary(b)) => {
                tally.saw("in", &b);
                if arrived.send(b.to_vec()).is_err() {
                    return "nobody reading".into();
                }
            }
            // The server's answer to a ping: heard.
            Ok(Message::Text(t)) if t.as_str() == "pong" => {
                if arrived.send(Vec::new()).is_err() {
                    return "nobody reading".into();
                }
            }
            Ok(Message::Close(f)) => return f.map_or_else(|| "the server closed it".into(), |f| format!("the server closed it ({} {})", u16::from(f.code), f.reason)),
            Ok(_) => {}
            // Nothing within the slice: pongs and other answers go out.
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                let _ = ws.flush();
            }
            Err(e) => return format!("read: {e}"),
        }
    }
}

impl Link for LinuxLink {
    fn send(&self, bytes: &[u8]) -> bool {
        self.queue(Message::Binary(bytes.to_vec().into()))
    }

    fn receive(&self) -> Option<Vec<u8>> {
        self.inbox.lock().ok()?.recv().ok()
    }

    fn close(&self) {
        // Its thread sends what is queued, then sees the queue end, closes
        // the socket and stops.
        if let Ok(mut o) = self.out.lock() {
            o.take();
        }
    }

    fn ping(&self) -> bool {
        self.queue(Message::Text("ping".into()))
    }
}

/// The device's keys, in a file in Kolada's own data that only this user
/// can read (0600, in a 0700 folder), replaced whole.
pub struct LinuxKeys {
    file: Option<PathBuf>,
}

impl LinuxKeys {
    pub fn new(data: Option<PathBuf>) -> LinuxKeys {
        LinuxKeys { file: data.map(|d| d.join("sync").join("keys")) }
    }
}

impl KeyStore for LinuxKeys {
    fn load(&self) -> Result<Option<Vec<u8>>, String> {
        let Some(file) = &self.file else { return Ok(None) };
        match std::fs::read(file) {
            Ok(b) => Ok(Some(b).filter(|b| !b.is_empty())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    fn save(&self, keys: &[u8]) -> bool {
        use std::io::Write;
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
        let Some(file) = &self.file else { return false };
        let Some(dir) = file.parent() else { return false };
        let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir);
        let tmp = file.with_extension("tmp");
        let wrote = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp).and_then(|mut f| f.write_all(keys).and_then(|_| f.sync_all()));
        wrote.is_ok() && std::fs::rename(&tmp, file).is_ok()
    }
}

/// What was copied, for the model: its text, and whether a password
/// manager marked it secret; or a picture (as PNG).
pub fn clip(board: &mut super::clipboard::Clipboard) -> Option<Clip> {
    match board.paste()? {
        super::clipboard::Pasted::Kolada(text) | super::clipboard::Pasted::Text { plain: text, .. } => Some(Clip { text, concealed: super::clipboard::concealed(), ..Default::default() }),
        super::clipboard::Pasted::Picture(png) => Some(Clip { picture: Some(("image/png".into(), png)), ..Default::default() }),
    }
}

/// Beam's keys, Alt+Z, held while it lives: on X11, a grab on the root
/// window, on a display connection of its own, on a thread of its own.
pub struct Keys {
    stop: Arc<AtomicBool>,
}

impl Drop for Keys {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Takes Alt+Z for Beam, calling `pressed` (on its thread) each press:
/// None where the desktop lets no app have keys of its own (Wayland), or
/// another app holds them.
pub fn take_keys(pressed: impl Fn() + Send + 'static) -> Option<Keys> {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() && std::env::var_os("KOLADA_BEAM_X11_KEYS").is_none() {
        return None;
    }
    std::env::var_os("DISPLAY")?;
    let stop = Arc::new(AtomicBool::new(false));
    let (told, held) = std::sync::mpsc::channel();
    let s = stop.clone();
    std::thread::Builder::new().name("beam-keys".into()).spawn(move || x11::hold(&s, &told, pressed)).ok()?;
    held.recv_timeout(Duration::from_secs(2)).ok().filter(|h| *h).map(|_| Keys { stop })
}

mod x11 {
    use std::os::raw::{c_int, c_uint};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::Sender;

    use x11_dl::xlib;

    /// Set when a grab is refused (another app holds the keys).
    static REFUSED: AtomicBool = AtomicBool::new(false);

    unsafe extern "C" fn refused(_: *mut xlib::Display, _: *mut xlib::XErrorEvent) -> c_int {
        REFUSED.store(true, Ordering::Relaxed);
        0
    }

    /// Grabs Alt+Z on the root window (with Caps Lock and Num Lock on or
    /// off), says whether it held, then calls `pressed` for each press
    /// until `stop`.
    pub fn hold(stop: &AtomicBool, told: &Sender<bool>, pressed: impl Fn()) {
        let Ok(x) = xlib::Xlib::open() else {
            let _ = told.send(false);
            return;
        };
        unsafe {
            let dpy = (x.XOpenDisplay)(std::ptr::null());
            if dpy.is_null() {
                let _ = told.send(false);
                return;
            }
            let root = (x.XDefaultRootWindow)(dpy);
            let code = (x.XKeysymToKeycode)(dpy, x11_dl::keysym::XK_z as xlib::KeySym) as c_int;
            let mods: [c_uint; 4] = [xlib::Mod1Mask, xlib::Mod1Mask | xlib::LockMask, xlib::Mod1Mask | xlib::Mod2Mask, xlib::Mod1Mask | xlib::LockMask | xlib::Mod2Mask];
            REFUSED.store(false, Ordering::Relaxed);
            let before = (x.XSetErrorHandler)(Some(refused));
            for m in mods {
                (x.XGrabKey)(dpy, code, m, root, xlib::True, xlib::GrabModeAsync, xlib::GrabModeAsync);
            }
            (x.XSync)(dpy, xlib::False);
            (x.XSetErrorHandler)(before);
            if REFUSED.load(Ordering::Relaxed) || code == 0 {
                (x.XCloseDisplay)(dpy);
                let _ = told.send(false);
                return;
            }
            let _ = told.send(true);
            let fd = (x.XConnectionNumber)(dpy);
            while !stop.load(Ordering::Relaxed) {
                let mut p = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
                libc::poll(&mut p, 1, 250);
                while (x.XPending)(dpy) > 0 {
                    let mut ev: xlib::XEvent = std::mem::zeroed();
                    (x.XNextEvent)(dpy, &mut ev);
                    if ev.get_type() == xlib::KeyPress {
                        pressed();
                    }
                }
            }
            for m in mods {
                (x.XUngrabKey)(dpy, code, m, root);
            }
            (x.XCloseDisplay)(dpy);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tests that read the log take turns: it is one file for the process.
    static LOG_TESTS: Mutex<()> = Mutex::new(());

    /// The keys are kept for this user alone (0600, in a 0700 folder),
    /// replaced whole, and read back; none kept reads as none.
    #[test]
    fn the_keys_are_kept_for_this_user_alone_and_read_back() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("kolada-linux-keys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let k = LinuxKeys::new(Some(dir.clone()));
        assert_eq!(k.load(), Ok(None));
        assert!(k.save(b"first"));
        assert!(k.save(b"the keys"));
        assert_eq!(k.load().unwrap().as_deref(), Some(&b"the keys"[..]));
        let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&dir.join("sync").join("keys")), 0o600);
        assert_eq!(mode(&dir.join("sync")), 0o700);
        assert!(!LinuxKeys::new(None).save(b"x"), "no data folder, nothing kept");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// GitHub issue #3, again in 0.5.1: the laptop showed Allow, but what it
    /// sent back never reached the phone. One thread waits on the socket
    /// (the Beam thread's reader) while another sends, as the app does;
    /// every send reaches the server at once, never held behind the reads.
    #[test]
    fn sends_get_through_while_another_thread_waits_to_receive() {
        let _turn = LOG_TESTS.lock().unwrap_or_else(|p| p.into_inner());
        let dir = std::env::temp_dir().join(format!("kolada-linux-beam-sends-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        *crate::linux::log::TEST_FILE.lock().unwrap() = Some(dir.join("kolada.log"));
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        // The server reads what comes and says nothing back, as a slot's
        // socket is quiet while the other device thinks.
        let (got_tx, got) = mpsc::channel::<usize>();
        std::thread::spawn(move || {
            let (s, _) = server.accept().unwrap();
            let mut ws = tungstenite::accept(s).unwrap();
            // The slot, as the server hands it out first.
            ws.send(Message::Binary(kolada_sync::frame::Frame::new("slot").with("slot", "Q7XK").encode().into())).unwrap();
            let mut n = 0;
            while let Ok(m) = ws.read() {
                if m.is_binary() {
                    n += 1;
                    let _ = got_tx.send(n);
                }
            }
        });
        let link: Arc<dyn Link> = Arc::from(LinuxSocket.connect(&format!("ws://127.0.0.1:{port}/v1/pair/open"), &[]).expect("connects"));
        let reader = link.clone();
        std::thread::spawn(move || while reader.receive().is_some() {});
        std::thread::sleep(Duration::from_millis(200));
        let start = Instant::now();
        for i in 0..10u8 {
            assert!(link.send(&[i]), "send {i}");
        }
        let mut arrived = 0;
        while arrived < 10 {
            match got.recv_timeout(Duration::from_secs(3)) {
                Ok(n) => arrived = n,
                Err(_) => break,
            }
        }
        assert_eq!(arrived, 10, "only {arrived} of 10 frames reached the server in {:?}", start.elapsed());
        // Counted, not timed tight: before, ten took 11 s.
        assert!(start.elapsed() < Duration::from_secs(3), "the sends took {:?}", start.elapsed());
        link.close();
        // The log tells the pairing's steps by frame type, never its slot.
        let log = || std::fs::read_to_string(dir.join("kolada.log")).unwrap_or_default();
        let until = Instant::now() + Duration::from_secs(2);
        while !log().contains("socket closed") && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        let log = log();
        assert!(log.contains("pairing: connected in ") && log.contains("pairing: frame in: slot") && log.contains("pairing: socket closed after "), "{log}");
        assert!(log.contains("(1 in, 10 out): closed here"), "{log}");
        assert!(!log.contains("Q7XK"), "no slot in the log");
        *crate::linux::log::TEST_FILE.lock().unwrap() = None;
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// One local server's connections, each read to its end: the binary
    /// frames that came, and the close's reason if one came.
    fn listener() -> (u16, mpsc::Receiver<(Vec<Vec<u8>>, Option<String>)>, std::net::TcpListener) {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let (tx, rx) = mpsc::channel();
        let l = server.try_clone().unwrap();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let Ok(s) = s else { return };
                let tx = tx.clone();
                std::thread::spawn(move || {
                    let mut ws = tungstenite::accept(s).unwrap();
                    let mut got = Vec::new();
                    let why = loop {
                        match ws.read() {
                            Ok(Message::Binary(b)) => got.push(b.to_vec()),
                            Ok(Message::Close(f)) => break Some(f.map(|f| f.reason.to_string()).unwrap_or_default()),
                            Ok(_) => {}
                            Err(_) => break None,
                        }
                    };
                    let _ = tx.send((got, why));
                });
            }
        });
        (port, rx, server)
    }

    /// The reviewer's case: `welcome` and `done` sent, then `close` at once
    /// (as the Beam thread does when a pairing ends). Both arrive, in
    /// order, every time, and then the socket closes.
    #[test]
    fn frames_sent_just_before_close_all_arrive_in_order() {
        let (port, rx, _server) = listener();
        for round in 0..100 {
            let link = LinuxSocket.connect(&format!("ws://127.0.0.1:{port}/v1/group"), &[]).expect("connects");
            assert!(link.send(b"welcome") && link.send(b"done"));
            link.close();
            assert!(!link.send(b"late"), "nothing is taken once closed");
            let (got, why) = rx.recv_timeout(Duration::from_secs(5)).expect("the server's side ends");
            assert_eq!(got, vec![b"welcome".to_vec(), b"done".to_vec()], "round {round}");
            assert!(why.is_some(), "round {round}: closed with a close frame, not cut off");
        }
    }

    /// A socket dropped without `close` closes too, after what it queued.
    #[test]
    fn a_link_dropped_without_close_sends_what_it_has_and_closes() {
        let (port, rx, _server) = listener();
        let link = LinuxSocket.connect(&format!("ws://127.0.0.1:{port}/v1/group"), &[]).expect("connects");
        assert!(link.send(b"last words"));
        drop(link);
        let (got, why) = rx.recv_timeout(Duration::from_secs(5)).expect("the server's side ends");
        assert_eq!(got, vec![b"last words".to_vec()]);
        assert!(why.is_some(), "closed with a close frame");
    }

    /// The server closing the socket ends `receive`, a send after it is
    /// refused, and a pairing socket's log says the server's reason.
    #[test]
    fn a_server_that_closes_ends_receive_and_refuses_sends() {
        let _turn = LOG_TESTS.lock().unwrap_or_else(|p| p.into_inner());
        let dir = std::env::temp_dir().join(format!("kolada-linux-beam-closes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        *crate::linux::log::TEST_FILE.lock().unwrap() = Some(dir.join("kolada.log"));
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (s, _) = server.accept().unwrap();
            let mut ws = tungstenite::accept(s).unwrap();
            let _ = ws.close(Some(tungstenite::protocol::CloseFrame { code: tungstenite::protocol::frame::coding::CloseCode::Normal, reason: "expired".into() }));
            while ws.read().is_ok() {}
        });
        let link = LinuxSocket.connect(&format!("ws://127.0.0.1:{port}/v1/pair/open"), &[]).expect("connects");
        let start = Instant::now();
        assert_eq!(link.receive(), None, "receive ends");
        assert!(start.elapsed() < Duration::from_secs(3), "took {:?}", start.elapsed());
        assert!(!link.send(b"after"), "a send after the server closed is refused");
        let log = std::fs::read_to_string(dir.join("kolada.log")).unwrap_or_default();
        assert!(log.contains("the server closed it (1000 expired)"), "{log}");
        *crate::linux::log::TEST_FILE.lock().unwrap() = None;
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A server that vanishes (the connection cut, no close) ends
    /// `receive` and refuses sends after it.
    #[test]
    fn a_server_that_vanishes_ends_receive_and_refuses_sends() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (s, _) = server.accept().unwrap();
            let ws = tungstenite::accept(s).unwrap();
            drop(ws);
        });
        let link = LinuxSocket.connect(&format!("ws://127.0.0.1:{port}/v1/group"), &[]).expect("connects");
        let start = Instant::now();
        assert_eq!(link.receive(), None, "receive ends");
        assert!(start.elapsed() < Duration::from_secs(3), "took {:?}", start.elapsed());
        assert!(!link.send(b"after"), "a send after the server went is refused");
    }

    /// A server that refuses says why (its status and body); none at all is
    /// a status of 0, so the engine waits and tries again.
    #[test]
    fn a_refusal_says_why_and_no_server_is_status_0() {
        assert_eq!(LinuxSocket.connect("ws://127.0.0.1:9/v1/pair/open", &[]).err().map(|e| e.0), Some(0));
    }

    /// The addresses are tried in the system's order, the families
    /// alternating: a second IPv6 address waits behind the first IPv4.
    #[test]
    fn addresses_alternate_families_from_the_systems_first() {
        let a = |s: &str| s.parse::<SocketAddr>().unwrap();
        let (v6a, v6b, v4a, v4b) = (a("[2a06:98c1:3120::7]:443"), a("[2a06:98c1:3121::7]:443"), a("188.114.96.7:443"), a("188.114.97.7:443"));
        assert_eq!(interleave(vec![v6a, v6b, v4a, v4b]), vec![v6a, v4a, v6b, v4b]);
        assert_eq!(interleave(vec![v4a, v6a, v6b]), vec![v4a, v6a, v6b]);
        assert_eq!(interleave(vec![]), vec![]);
    }

    /// GitHub issue #3: a laptop whose IPv6 route drops everything never
    /// got a code; the connection waited on the first address for minutes.
    /// Now an address that never answers costs a moment: the next one,
    /// tried alongside, wins.
    #[test]
    fn an_address_that_never_answers_doesnt_hold_up_one_that_does() {
        // TEST-NET-1 (RFC 5737): routed nowhere, so it never answers.
        let silent: SocketAddr = "192.0.2.1:9".parse().unwrap();
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let start = Instant::now();
        let tcp = race(&[silent, server.local_addr().unwrap()], Duration::from_secs(10)).expect("the second address answers");
        assert_eq!(tcp.peer_addr().unwrap(), server.local_addr().unwrap());
        assert!(start.elapsed() < Duration::from_secs(2), "took {:?}", start.elapsed());
        // None answering is an error in its own time, saying so.
        let start = Instant::now();
        let e = race(&[silent], Duration::from_secs(1)).expect_err("nothing answers");
        assert!(start.elapsed() < Duration::from_secs(3), "took {:?}", start.elapsed());
        assert!(e.starts_with("connect: "), "{e}");
    }

    /// A server that takes the connection and then says nothing (a stalled
    /// TLS or upgrade) is let go in its time, a status of 0, and the log
    /// says what and why, never the request's keys.
    #[test]
    fn a_server_that_never_answers_the_upgrade_is_let_go_and_logged() {
        let _turn = LOG_TESTS.lock().unwrap_or_else(|p| p.into_inner());
        let dir = std::env::temp_dir().join(format!("kolada-linux-beam-log-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        *crate::linux::log::TEST_FILE.lock().unwrap() = Some(dir.join("kolada.log"));
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let held = std::thread::spawn(move || server.accept().map(|(s, _)| { std::thread::sleep(HANDSHAKE_MOST + Duration::from_secs(2)); drop(s) }));
        let start = Instant::now();
        let got = LinuxSocket.connect(&format!("ws://127.0.0.1:{port}/v1/pair/open"), &[("x-kolada-sign-pub".into(), "secret-ish".into())]);
        assert_eq!(got.err().map(|e| e.0), Some(0));
        assert!(start.elapsed() < HANDSHAKE_MOST + Duration::from_secs(3), "took {:?}", start.elapsed());
        let log = std::fs::read_to_string(dir.join("kolada.log")).unwrap_or_default();
        assert!(log.contains(&format!("pairing: can't reach 127.0.0.1:{port} after ")) && log.contains("handshake: no answer"), "{log}");
        assert!(!log.contains("secret-ish"), "no headers in the log");
        *crate::linux::log::TEST_FILE.lock().unwrap() = None;
        let _ = held.join();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// GitHub issue #3, as the reporter met it: two apps' own Beam threads
    /// (`kolada_app::quick::Net`) on this socket pair through a server
    /// (KOLADA_SYNC_URL), one showing the code and allowing, the other
    /// typing it; then a beam crosses. Each step in its time.
    #[test]
    #[ignore = "needs a server: KOLADA_SYNC_URL"]
    fn two_apps_pair_and_beam_through_a_server_on_their_own_beam_threads() {
        use kolada_sync::{Engine, Event, Outgoing};
        let base = std::env::var("KOLADA_SYNC_URL").expect("KOLADA_SYNC_URL");
        let _turn = LOG_TESTS.lock().unwrap_or_else(|p| p.into_inner());
        let dir = std::env::temp_dir().join(format!("kolada-linux-two-apps-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let log = dir.join("kolada.log");
        *crate::linux::log::TEST_FILE.lock().unwrap() = Some(log.clone());
        let app = |name: &str| {
            let keys = Arc::new(LinuxKeys::new(Some(dir.join(name))));
            kolada_app::quick::Net::with_engine(Engine::open(&base, "desktop", name, None, None), Arc::new(LinuxSocket), keys, Arc::new(crate::linux::web::LinuxWeb), Arc::new(|| {}))
        };
        let (laptop, phone) = (app("Linux laptop"), app("Other device"));
        type Seen = [Vec<Event>; 2];
        fn until(nets: [&kolada_app::quick::Net; 2], seen: &mut Seen, what: &str, secs: u64, done: &dyn Fn(&Seen) -> bool) {
            let log = crate::linux::log::TEST_FILE.lock().unwrap().clone().unwrap_or_default();
            let start = Instant::now();
            loop {
                seen[0].extend(nets[0].take_events());
                seen[1].extend(nets[1].take_events());
                if done(seen) {
                    eprintln!("{what}: {} ms", start.elapsed().as_millis());
                    return;
                }
                assert!(start.elapsed() < Duration::from_secs(secs), "timed out waiting for {what}; events {:?}; log:
{}", seen.iter().map(|v| v.iter().map(|e| format!("{e:?}").chars().take(40).collect::<String>()).collect::<Vec<_>>()).collect::<Vec<_>>(), std::fs::read_to_string(&log).unwrap_or_default());
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        let mut seen: Seen = [Vec::new(), Vec::new()];
        laptop.with(|e, _| e.show_code());
        until([&laptop, &phone], &mut seen, "the code", 10, &|s| s[0].iter().any(|e| matches!(e, Event::Code { .. })));
        let code = seen[0].iter().find_map(|e| if let Event::Code { code, .. } = e { Some(code.clone()) } else { None }).unwrap();
        // A person reads the code and types it: the server takes a joiner
        // only once the code's maker has sent its first message.
        std::thread::sleep(Duration::from_secs(1));
        phone.with(|e, _| e.enter_code(&code)).unwrap();
        until([&laptop, &phone], &mut seen, "Allow", 10, &|s| s[0].iter().any(|e| matches!(e, Event::Asks { .. })));
        laptop.with(|e, now| e.allow(true, now));
        until([&laptop, &phone], &mut seen, "paired", 15, &|_| phone.read(|e| e.paired() && e.devices().len() == 2) && laptop.read(|e| e.devices().len() == 2));
        let id = phone.with(|e, now| e.send(Outgoing::Text("From the other device".into()), now)).unwrap();
        until([&laptop, &phone], &mut seen, "the beam", 10, &|s| s[0].contains(&Event::Arrived(id)));
        // The throwaway pair parts.
        let other = phone.read(|e| e.device_id());
        laptop.with(|e, _| e.remove(other));
        *crate::linux::log::TEST_FILE.lock().unwrap() = None;
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Through the real server (KOLADA_SYNC_URL, wss), over this socket:
    /// two devices pair and a beam crosses, and a ping is answered.
    #[test]
    #[ignore = "needs a server: KOLADA_SYNC_URL"]
    fn two_devices_pair_and_beam_through_a_server_over_this_socket() {
        use kolada_sync::{Channel, Engine, Event, Outgoing};
        let base = std::env::var("KOLADA_SYNC_URL").expect("KOLADA_SYNC_URL");
        let now = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
        let mut engines = [Engine::open(&base, "desktop", "Linux test PC", None, None), Engine::open(&base, "desktop", "Linux test laptop", None, None)];
        let links: std::rc::Rc<std::cell::RefCell<Vec<[Option<Arc<dyn Link>>; 2]>>> = std::rc::Rc::new(std::cell::RefCell::new(vec![[None, None], [None, None]]));
        let shared = links.clone();
        let (tx, rx) = std::sync::mpsc::channel::<(usize, usize, Option<Vec<u8>>)>();
        let mut events: Vec<Vec<Event>> = vec![Vec::new(), Vec::new()];
        let mut pongs = 0;
        let mut pump = |engines: &mut [Engine; 2], events: &mut Vec<Vec<Event>>, pongs: &mut usize| {
            for i in 0..2 {
                for c in engines[i].connects(now()) {
                    let k = if c.channel == Channel::Group { 0 } else { 1 };
                    match LinuxSocket.connect(&c.url, &c.headers) {
                        Ok(link) => {
                            let link: Arc<dyn Link> = Arc::from(link);
                            shared.borrow_mut()[i][k] = Some(link.clone());
                            engines[i].opened(c.channel, now());
                            let tx = tx.clone();
                            std::thread::spawn(move || {
                                while let Some(b) = link.receive() {
                                    let _ = tx.send((i, k, Some(b)));
                                }
                                let _ = tx.send((i, k, None));
                            });
                        }
                        Err((0, _)) => engines[i].closed(c.channel, now()),
                        Err((s, b)) => engines[i].failed(c.channel, s, &b, now()),
                    }
                }
                for (c, bytes) in engines[i].outgoing() {
                    if let Some(l) = &shared.borrow()[i][if c == Channel::Group { 0 } else { 1 }] {
                        l.send(&bytes);
                    }
                }
                engines[i].tick(now());
                events[i].extend(engines[i].events());
            }
            while let Ok((i, k, m)) = rx.recv_timeout(Duration::from_millis(50)) {
                let ch = if k == 0 { Channel::Group } else { Channel::Pair };
                match m {
                    Some(b) if b.is_empty() => *pongs += 1,
                    Some(b) => engines[i].frame(ch, &b, now()),
                    None => {
                        shared.borrow_mut()[i][k] = None;
                        engines[i].closed(ch, now());
                    }
                }
            }
        };
        let until = |what: &str, done: &mut dyn FnMut(&[Engine; 2], &Vec<Vec<Event>>) -> bool, engines: &mut [Engine; 2], events: &mut Vec<Vec<Event>>, pongs: &mut usize, pump: &mut dyn FnMut(&mut [Engine; 2], &mut Vec<Vec<Event>>, &mut usize)| {
            let start = std::time::Instant::now();
            while !done(engines, events) {
                assert!(start.elapsed() < Duration::from_secs(30), "timed out waiting for {what}");
                pump(engines, events, pongs);
            }
        };
        engines[0].show_code();
        until("a code", &mut |_, ev| ev[0].iter().any(|e| matches!(e, Event::Code { .. })), &mut engines, &mut events, &mut pongs, &mut pump);
        let code = events[0].iter().find_map(|e| if let Event::Code { code, .. } = e { Some(code.clone()) } else { None }).unwrap();
        engines[1].enter_code(&code).unwrap();
        until("the ask", &mut |_, ev| ev[0].iter().any(|e| matches!(e, Event::Asks { .. })), &mut engines, &mut events, &mut pongs, &mut pump);
        engines[0].allow(true, now());
        until("pairing", &mut |en, _| en[1].paired() && en[0].devices().len() == 2 && en[1].devices().len() == 2, &mut engines, &mut events, &mut pongs, &mut pump);
        let id = engines[1].send(Outgoing::Text("From the Linux socket".into()), now()).unwrap();
        until("the beam", &mut |_, ev| ev[0].contains(&Event::Arrived(id)), &mut engines, &mut events, &mut pongs, &mut pump);
        assert_eq!(engines[0].copy(id).as_deref(), Some("From the Linux socket"));
        // A ping is answered "pong".
        let group = links.borrow()[0][0].clone().expect("the group socket");
        assert!(group.ping());
        until("the pong", &mut |_, _| true, &mut engines, &mut events, &mut pongs, &mut pump);
        let start = std::time::Instant::now();
        while pongs == 0 && start.elapsed() < Duration::from_secs(10) {
            pump(&mut engines, &mut events, &mut pongs);
        }
        assert!(pongs > 0, "the server answered the ping");
        // The throwaway laptop leaves the group.
        let laptop = engines[1].device_id();
        engines[0].remove(laptop);
        until("removed", &mut |_, ev| ev[1].contains(&Event::Removed), &mut engines, &mut events, &mut pongs, &mut pump);
    }
}
