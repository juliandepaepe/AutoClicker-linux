//! A small D-Bus client: enough to talk to the desktop portals on the session bus.
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

const MAX_MESSAGE: usize = 16 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Byte(u8),
    Bool(bool),
    I16(i16),
    U16(u16),
    I32(i32),
    U32(u32),
    I64(i64),
    U64(u64),
    F64(f64),
    Str(String),
    Path(String),
    Sig(String),
    Variant(Box<Value>),
    /// Element signature and elements.
    Array(String, Vec<Value>),
    Struct(Vec<Value>),
    Entry(Box<Value>, Box<Value>),
}
use Value::*;

pub fn s(v: impl Into<String>) -> Value {
    Str(v.into())
}

/// An a{sv} dictionary.
pub fn dict(entries: Vec<(&str, Value)>) -> Value {
    Array("{sv}".into(), entries.into_iter().map(|(k, v)| Entry(Box::new(s(k)), Box::new(Variant(Box::new(v))))).collect())
}

impl Value {
    fn signature(&self) -> String {
        match self {
            Byte(_) => "y".into(),
            Bool(_) => "b".into(),
            I16(_) => "n".into(),
            U16(_) => "q".into(),
            I32(_) => "i".into(),
            U32(_) => "u".into(),
            I64(_) => "x".into(),
            U64(_) => "t".into(),
            F64(_) => "d".into(),
            Str(_) => "s".into(),
            Path(_) => "o".into(),
            Sig(_) => "g".into(),
            Variant(_) => "v".into(),
            Array(e, _) => format!("a{e}"),
            Struct(f) => format!("({})", f.iter().map(Value::signature).collect::<String>()),
            Entry(k, v) => format!("{{{}{}}}", k.signature(), v.signature()),
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Str(v) | Path(v) => Some(v),
            Variant(v) => v.as_str(),
            _ => None,
        }
    }

    pub fn as_u32(&self) -> Option<u32> {
        match self {
            U32(v) => Some(*v),
            Variant(v) => v.as_u32(),
            _ => None,
        }
    }

    pub fn items(&self) -> &[Value] {
        match self {
            Array(_, v) | Struct(v) => v,
            Variant(v) => v.items(),
            _ => &[],
        }
    }

    /// Looks a key up in an a{sv} dictionary.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.items().iter().find_map(|e| match e {
            Entry(k, v) if k.as_str() == Some(key) => Some(&**v),
            _ => None,
        })
    }
}

fn alignment(sig: u8) -> usize {
    match sig {
        b'y' | b'g' | b'v' => 1,
        b'n' | b'q' => 2,
        b'x' | b't' | b'd' | b'(' | b'{' => 8,
        _ => 4,
    }
}

fn pad(b: &mut Vec<u8>, n: usize) {
    b.resize(b.len().next_multiple_of(n), 0);
}

fn write_value(b: &mut Vec<u8>, v: &Value) {
    pad(b, alignment(v.signature().as_bytes()[0]));
    match v {
        Byte(x) => b.push(*x),
        Bool(x) => b.extend((*x as u32).to_le_bytes()),
        I16(x) => b.extend(x.to_le_bytes()),
        U16(x) => b.extend(x.to_le_bytes()),
        I32(x) => b.extend(x.to_le_bytes()),
        U32(x) => b.extend(x.to_le_bytes()),
        I64(x) => b.extend(x.to_le_bytes()),
        U64(x) => b.extend(x.to_le_bytes()),
        F64(x) => b.extend(x.to_le_bytes()),
        Str(x) | Path(x) => {
            b.extend((x.len() as u32).to_le_bytes());
            b.extend(x.as_bytes());
            b.push(0);
        }
        Sig(x) => {
            b.push(x.len() as u8);
            b.extend(x.as_bytes());
            b.push(0);
        }
        Variant(x) => {
            write_value(b, &Sig(x.signature()));
            write_value(b, x);
        }
        Array(e, items) => {
            let at = b.len();
            b.extend([0; 4]);
            pad(b, alignment(e.as_bytes()[0]));
            let start = b.len();
            items.iter().for_each(|i| write_value(b, i));
            let len = (b.len() - start) as u32;
            b[at..at + 4].copy_from_slice(&len.to_le_bytes());
        }
        Struct(f) => f.iter().for_each(|i| write_value(b, i)),
        Entry(k, x) => {
            write_value(b, k);
            write_value(b, x);
        }
    }
}

/// Reads values from a received message. None = the message is malformed.
struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    big_endian: bool,
}

/// Length of the first complete type in a signature.
fn type_len(sig: &[u8], depth: usize) -> Option<usize> {
    if depth > 32 {
        return None;
    }
    match *sig.first()? {
        b'a' => Some(1 + type_len(&sig[1..], depth + 1)?),
        open @ (b'(' | b'{') => {
            let close = if open == b'(' { b')' } else { b'}' };
            let mut i = 1;
            while *sig.get(i)? != close {
                i += type_len(&sig[i..], depth + 1)?;
            }
            (i > 1).then_some(i + 1)
        }
        c if b"ybnqiuxtdsogvh".contains(&c) => Some(1),
        _ => None,
    }
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let r = self.data.get(self.pos..self.pos.checked_add(n)?)?;
        self.pos += n;
        Some(r)
    }
    fn align(&mut self, n: usize) -> Option<()> {
        self.pos = self.pos.next_multiple_of(n);
        (self.pos <= self.data.len()).then_some(())
    }
    fn num<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.align(N)?;
        let mut a: [u8; N] = self.take(N)?.try_into().ok()?;
        if self.big_endian {
            a.reverse();
        }
        Some(a)
    }
    fn u32(&mut self) -> Option<u32> {
        self.num().map(u32::from_le_bytes)
    }
    fn text(&mut self, len: usize) -> Option<String> {
        let t = String::from_utf8(self.take(len)?.to_vec()).ok()?;
        self.take(1)?;
        Some(t)
    }

    fn value(&mut self, sig: &str, depth: usize) -> Option<Value> {
        if depth > 32 {
            return None;
        }
        Some(match sig.as_bytes()[0] {
            b'y' => Byte(self.take(1)?[0]),
            b'b' => Bool(self.u32()? != 0),
            b'n' => I16(i16::from_le_bytes(self.num()?)),
            b'q' => U16(u16::from_le_bytes(self.num()?)),
            b'i' => I32(i32::from_le_bytes(self.num()?)),
            b'u' | b'h' => U32(self.u32()?),
            b'x' => I64(i64::from_le_bytes(self.num()?)),
            b't' => U64(u64::from_le_bytes(self.num()?)),
            b'd' => F64(f64::from_le_bytes(self.num()?)),
            c @ (b's' | b'o') => {
                let n = self.u32()? as usize;
                let t = self.text(n)?;
                if c == b's' { Str(t) } else { Path(t) }
            }
            b'g' => {
                let n = self.take(1)?[0] as usize;
                Sig(self.text(n)?)
            }
            b'v' => {
                let n = self.take(1)?[0] as usize;
                let inner = self.text(n)?;
                if type_len(inner.as_bytes(), 0)? != inner.len() {
                    return None;
                }
                Variant(Box::new(self.value(&inner, depth + 1)?))
            }
            b'a' => {
                let len = self.u32()? as usize;
                self.align(alignment(sig.as_bytes()[1]))?;
                let end = self.pos.checked_add(len).filter(|e| *e <= self.data.len())?;
                let mut items = Vec::new();
                while self.pos < end {
                    items.push(self.value(&sig[1..], depth + 1)?);
                }
                if self.pos != end {
                    return None;
                }
                Array(sig[1..].into(), items)
            }
            c @ (b'(' | b'{') => {
                self.align(8)?;
                let mut f = self.values(&sig[1..sig.len() - 1], depth + 1)?;
                if c == b'(' {
                    Struct(f)
                } else {
                    let v = f.pop()?;
                    Entry(Box::new(f.pop()?), Box::new(v))
                }
            }
            _ => return None,
        })
    }

    fn values(&mut self, mut sig: &str, depth: usize) -> Option<Vec<Value>> {
        let mut out = Vec::new();
        while !sig.is_empty() {
            let n = type_len(sig.as_bytes(), 0)?;
            out.push(self.value(sig.get(..n)?, depth)?);
            sig = &sig[n..];
        }
        Some(out)
    }
}

const CALL: u8 = 1;
const REPLY: u8 = 2;
const ERROR: u8 = 3;
const SIGNAL: u8 = 4;
const NO_REPLY: u8 = 1;

#[derive(Clone, Debug, Default)]
pub struct Message {
    kind: u8,
    reply_serial: u32,
    pub path: String,
    pub interface: String,
    pub member: String,
    error: String,
    pub body: Vec<Value>,
}

fn encode(serial: u32, flags: u8, dest: &str, path: &str, interface: &str, member: &str, args: &[Value]) -> Vec<u8> {
    let mut body = Vec::new();
    args.iter().for_each(|a| write_value(&mut body, a));
    let field = |code: u8, v: Value| Struct(vec![Byte(code), Variant(Box::new(v))]);
    let mut fields = vec![field(1, Path(path.into())), field(2, s(interface)), field(3, s(member)), field(6, s(dest))];
    if !args.is_empty() {
        fields.push(field(8, Sig(args.iter().map(Value::signature).collect())));
    }
    let mut m = vec![b'l', CALL, flags, 1];
    m.extend((body.len() as u32).to_le_bytes());
    m.extend(serial.to_le_bytes());
    write_value(&mut m, &Array("(yv)".into(), fields));
    pad(&mut m, 8);
    m.extend(body);
    m
}

fn bad(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_string())
}

fn read_message(r: &mut impl Read) -> io::Result<Message> {
    let mut data = vec![0; 16];
    r.read_exact(&mut data)?;
    let big_endian = match data[0] {
        b'l' => false,
        b'B' => true,
        _ => return Err(bad("byte order")),
    };
    let num = |i: usize| {
        let a: [u8; 4] = data[i..i + 4].try_into().unwrap();
        (if big_endian { u32::from_be_bytes(a) } else { u32::from_le_bytes(a) }) as usize
    };
    let (body_len, fields_len) = (num(4), num(12));
    if body_len > MAX_MESSAGE || fields_len > MAX_MESSAGE {
        return Err(bad("message too large"));
    }
    let header = 16 + fields_len.next_multiple_of(8);
    data.resize(header + body_len, 0);
    r.read_exact(&mut data[16..])?;

    let mut m = Message { kind: data[1], ..Default::default() };
    let mut rd = Reader { data: &data[..header], pos: 12, big_endian };
    let fields = rd.value("a(yv)", 0).ok_or_else(|| bad("header"))?;
    let mut sig = String::new();
    for f in fields.items() {
        let [Byte(code), Variant(v)] = f.items() else { return Err(bad("header field")) };
        match (code, &**v) {
            (1, Path(v)) => m.path = v.clone(),
            (2, Str(v)) => m.interface = v.clone(),
            (3, Str(v)) => m.member = v.clone(),
            (4, Str(v)) => m.error = v.clone(),
            (5, U32(v)) => m.reply_serial = *v,
            (8, Sig(v)) => sig = v.clone(),
            _ => {}
        }
    }
    m.body = Reader { data: &data[header..], pos: 0, big_endian }.values(&sig, 0).ok_or_else(|| bad("body"))?;
    Ok(m)
}

fn connect_stream() -> io::Result<UnixStream> {
    let address = std::env::var("DBUS_SESSION_BUS_ADDRESS").ok().filter(|a| !a.is_empty()).or_else(|| {
        std::env::var("XDG_RUNTIME_DIR").ok().map(|d| format!("unix:path={d}/bus"))
    });
    let mut last = io::Error::new(io::ErrorKind::NotFound, "no session bus address");
    for a in address.unwrap_or_default().split(';') {
        let Some(rest) = a.strip_prefix("unix:") else { continue };
        for (k, v) in rest.split(',').filter_map(|kv| kv.split_once('=')) {
            let v = unescape(v);
            let r = match k {
                "path" => UnixStream::connect(&v),
                #[cfg(target_os = "linux")]
                "abstract" => {
                    use std::os::linux::net::SocketAddrExt;
                    std::os::unix::net::SocketAddr::from_abstract_name(v.as_bytes()).and_then(|a| UnixStream::connect_addr(&a))
                }
                _ => continue,
            };
            match r {
                Ok(s) => return Ok(s),
                Err(e) => last = e,
            }
        }
    }
    Err(last)
}

fn unescape(v: &str) -> String {
    let b = v.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn authenticate(stream: &mut UnixStream) -> io::Result<()> {
    // SAFETY: getuid has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() }.to_string();
    let hex: String = uid.bytes().map(|b| format!("{b:02x}")).collect();
    stream.write_all(format!("\0AUTH EXTERNAL {hex}\r\n").as_bytes())?;
    let mut line = Vec::new();
    while !line.ends_with(b"\r\n") {
        let mut b = [0];
        stream.read_exact(&mut b)?;
        line.push(b[0]);
        if line.len() > 512 {
            return Err(bad("authentication answer"));
        }
    }
    if !line.starts_with(b"OK ") {
        return Err(bad("the session bus refused the login"));
    }
    stream.write_all(b"BEGIN\r\n")
}

type Handler = Box<dyn Fn(&Message) + Send>;

/// Everything the reader thread hands out. Cleared when the connection ends, which wakes everyone who waits.
#[derive(Default)]
struct Routes {
    closed: bool,
    replies: HashMap<u32, Sender<Message>>,
    responses: HashMap<String, Sender<Message>>,
}

pub struct Bus {
    writer: Mutex<(UnixStream, u32)>,
    routes: Mutex<Routes>,
    handlers: Mutex<Vec<Handler>>,
    name: Mutex<String>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub const PORTAL: &str = "org.freedesktop.portal.Desktop";
pub const DESKTOP: &str = "/org/freedesktop/portal/desktop";
const REQUEST: &str = "org.freedesktop.portal.Request";
const SHORT: Option<Duration> = Some(Duration::from_secs(3));

impl Bus {
    pub fn connect() -> Result<Arc<Self>, String> {
        let setup = || -> io::Result<(UnixStream, UnixStream)> {
            let mut stream = connect_stream()?;
            stream.set_read_timeout(SHORT)?;
            authenticate(&mut stream)?;
            stream.set_read_timeout(None)?;
            Ok((stream.try_clone()?, stream))
        };
        let (mut reader, writer) = setup().map_err(|e| format!("session bus: {e}"))?;
        let bus = Arc::new(Bus {
            writer: Mutex::new((writer, 0)),
            routes: Mutex::default(),
            handlers: Mutex::default(),
            name: Mutex::default(),
        });
        let b = bus.clone();
        std::thread::spawn(move || {
            loop {
                match read_message(&mut reader) {
                    Ok(m) => b.route(m),
                    Err(e) => {
                        crate::log::warn(format!("Session bus connection ended: {e}"));
                        break;
                    }
                }
            }
            *lock(&b.routes) = Routes { closed: true, ..Default::default() };
            let lost = Message { kind: SIGNAL, member: "ConnectionLost".into(), ..Default::default() };
            lock(&b.handlers).iter().for_each(|h| h(&lost));
        });
        let hello = bus.call_to("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "Hello", &[], SHORT)?;
        *lock(&bus.name) = hello.first().and_then(Value::as_str).unwrap_or_default().into();
        for interface in [REQUEST, "org.freedesktop.portal.Session", "org.freedesktop.portal.GlobalShortcuts"] {
            let rule = format!("type='signal',sender='{PORTAL}',interface='{interface}'");
            bus.call_to("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "AddMatch", &[s(rule)], SHORT)?;
        }
        Ok(bus)
    }

    /// Runs on the reader thread for every signal, so it must not call the bus and wait.
    pub fn on_signal(&self, h: impl Fn(&Message) + Send + 'static) {
        lock(&self.handlers).push(Box::new(h));
    }

    fn route(&self, m: Message) {
        match m.kind {
            REPLY | ERROR => {
                let to = lock(&self.routes).replies.remove(&m.reply_serial);
                if let Some(to) = to {
                    let _ = to.send(m);
                }
            }
            SIGNAL if m.interface == REQUEST && m.member == "Response" => {
                let to = lock(&self.routes).responses.remove(&m.path);
                if let Some(to) = to {
                    let _ = to.send(m);
                }
            }
            SIGNAL => lock(&self.handlers).iter().for_each(|h| h(&m)),
            _ => {}
        }
    }

    fn send(&self, flags: u8, dest: &str, path: &str, interface: &str, member: &str, args: &[Value]) -> Result<Receiver<Message>, String> {
        let (tx, rx) = channel();
        let mut w = lock(&self.writer);
        w.1 = w.1.checked_add(1).unwrap_or(1);
        let serial = w.1;
        {
            let mut routes = lock(&self.routes);
            if routes.closed {
                return Err("the session bus connection is closed".into());
            }
            if flags & NO_REPLY == 0 {
                routes.replies.insert(serial, tx);
            }
        }
        w.0.write_all(&encode(serial, flags, dest, path, interface, member, args)).map_err(|e| format!("{member}: {e}"))?;
        Ok(rx)
    }

    fn call_to(&self, dest: &str, path: &str, interface: &str, member: &str, args: &[Value], timeout: Option<Duration>) -> Result<Vec<Value>, String> {
        let rx = self.send(0, dest, path, interface, member, args)?;
        let m = match timeout {
            Some(t) => rx.recv_timeout(t),
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match m {
            Ok(m) if m.kind == REPLY => Ok(m.body),
            Ok(m) => Err(format!("{member}: {}: {}", m.error, m.body.first().and_then(Value::as_str).unwrap_or(""))),
            Err(e) => Err(format!("{member}: {e}")),
        }
    }

    /// Calls a portal method and waits a few seconds for the answer.
    pub fn call(&self, path: &str, interface: &str, member: &str, args: &[Value]) -> Result<Vec<Value>, String> {
        self.call_to(PORTAL, path, interface, member, args, SHORT)
    }

    /// Fire and forget: never blocks the click loop.
    pub fn notify(&self, path: &str, interface: &str, member: &str, args: &[Value]) -> Result<(), String> {
        self.send(NO_REPLY, PORTAL, path, interface, member, args).map(|_| ())
    }

    /// Version of a portal; 0 = not available.
    pub fn version(&self, interface: &str) -> u32 {
        self.call(DESKTOP, "org.freedesktop.DBus.Properties", "Get", &[s(interface), s("version")])
            .ok().and_then(|b| b.first().and_then(Value::as_u32)).unwrap_or(0)
    }

    /// A portal request: calls the method and waits for its Response signal, as long as the user needs to answer.
    /// `args` gets the handle token that belongs in the options.
    pub fn request(&self, interface: &str, member: &str, args: impl FnOnce(&str) -> Vec<Value>) -> Result<(u32, Value), String> {
        let token = new_token();
        let sender = lock(&self.name).trim_start_matches(':').replace('.', "_");
        let path = format!("{DESKTOP}/request/{sender}/{token}");
        let (tx, rx) = channel();
        lock(&self.routes).responses.insert(path.clone(), tx); // before the call, so the answer can't be missed
        if let Err(e) = self.call_to(PORTAL, DESKTOP, interface, member, &args(&token), Some(Duration::from_secs(120))) {
            lock(&self.routes).responses.remove(&path);
            return Err(e);
        }
        let mut body = rx.recv().map_err(|_| format!("{member}: the connection was closed"))?.body.into_iter();
        match (body.next(), body.next()) {
            (Some(U32(code)), Some(results)) => Ok((code, results)),
            _ => Err(format!("{member}: unexpected answer")),
        }
    }
}

pub fn new_token() -> String {
    use std::hash::{BuildHasher, Hasher};
    let random = std::collections::hash_map::RandomState::new().build_hasher().finish();
    format!("autoclicker_{random:x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_round_trip() {
        let args = [
            Path("/a/b".into()),
            dict(vec![("types", U32(2)), ("token", s("é")), ("on", Bool(true))]),
            I32(-5),
            Array("(sa{sv})".into(), vec![Struct(vec![s("toggle"), dict(vec![("x", U64(7))])])]),
            Array("(sa{sv})".into(), vec![]),
            F64(1.5),
        ];
        let m = read_message(&mut &encode(9, 0, "org.x", "/p", "org.i", "M", &args)[..]).unwrap();
        assert_eq!((m.kind, m.path.as_str(), m.interface.as_str(), m.member.as_str()), (CALL, "/p", "org.i", "M"));
        assert_eq!(m.body, args);
        assert_eq!(m.body[1].get("types").and_then(Value::as_u32), Some(2));
        assert_eq!(m.body[1].get("none"), None);
    }

    #[test]
    fn damaged_messages_never_panic() {
        let good = encode(1, 0, "d", "/p", "i.i", "M", &[dict(vec![("k", s("value")), ("n", Array("s".into(), vec![s("a")]))]), U64(1)]);
        for i in 0..good.len() {
            let _ = read_message(&mut &good[..i]);
            for v in [0, 1, 7, 0x28, 0x61, 0x76, 0x7f, 0xff] {
                let mut m = good.clone();
                m[i] = v;
                let _ = read_message(&mut &m[..]);
            }
        }
        let deep = "a".repeat(100) + "s";
        assert_eq!(type_len(deep.as_bytes(), 0), None);
        assert_eq!(type_len(b"()", 0), None);
    }

    #[test]
    fn addresses() {
        assert_eq!(unescape("/tmp/a%20b%zz%"), "/tmp/a b%zz%");
    }
}
