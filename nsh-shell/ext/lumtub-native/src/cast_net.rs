//! What casting needs of the local network (lib/cast/cast_net.dart): this
//! computer's IPv4 addresses, a search that goes out on each of them, and
//! plain HTTP to a device with a limit on what it may send back
//! (SECURE-CODING rules 13 and 14: no redirects, nothing read past the
//! limit).

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use reqwest::Url;

/// The most bytes of a device's reply read; a longer one is not read at all.
const MAX_REPLY: usize = 512 * 1024;
/// The most a reply's head may take.
const MAX_HEAD: usize = 16 * 1024;
/// How often a search asks again.
const ASK_EVERY: Duration = Duration::from_secs(2);

/// The addresses of this computer's IPv4 interfaces that can reach a LAN,
/// so a search goes out on each of them (a VPN or virtual adapter alone
/// would otherwise take the multicast); the default route when none is
/// found.
pub(crate) fn local_addresses() -> Vec<Ipv4Addr> {
    let mut found: Vec<Ipv4Addr> = Vec::new();
    for address in interfaces() {
        if !address.is_loopback() && !address.is_link_local() && !found.contains(&address) {
            found.push(address);
        }
    }
    if found.is_empty() {
        found.push(Ipv4Addr::UNSPECIFIED);
    }
    found
}

#[cfg(any(
    target_os = "linux",
    target_os = "android",
    target_os = "ios",
    target_os = "macos"
))]
fn interfaces() -> Vec<Ipv4Addr> {
    let mut found = Vec::new();
    let mut list: *mut libc::ifaddrs = std::ptr::null_mut();
    // SAFETY: getifaddrs fills `list` with a chain that is read only until
    // freeifaddrs releases it below; every entry's address is checked for
    // null and for its family before it is read as a sockaddr_in.
    unsafe {
        if libc::getifaddrs(&mut list) != 0 {
            return found;
        }
        let mut at = list;
        while !at.is_null() {
            let entry = &*at;
            if !entry.ifa_addr.is_null() && i32::from((*entry.ifa_addr).sa_family) == libc::AF_INET
            {
                let address = &*entry.ifa_addr.cast::<libc::sockaddr_in>();
                found.push(Ipv4Addr::from(u32::from_be(address.sin_addr.s_addr)));
            }
            at = entry.ifa_next;
        }
        libc::freeifaddrs(list);
    }
    found
}

#[cfg(windows)]
fn interfaces() -> Vec<Ipv4Addr> {
    use windows_sys::Win32::Foundation::ERROR_BUFFER_OVERFLOW;
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
        GetAdaptersAddresses, IP_ADAPTER_ADDRESSES_LH,
    };
    use windows_sys::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};

    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size = 16 * 1024u32;
    // u64 units, so the buffer is aligned for the structures written in it.
    let mut buffer: Vec<u64> = Vec::new();
    for _ in 0..3 {
        buffer = vec![0; size as usize / 8 + 1];
        // SAFETY: `buffer` holds at least `size` bytes, which is what the
        // call is told; it writes no more.
        let status = unsafe {
            GetAdaptersAddresses(
                u32::from(AF_INET),
                flags,
                std::ptr::null(),
                buffer.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if status == 0 {
            break;
        }
        if status != ERROR_BUFFER_OVERFLOW {
            return Vec::new();
        }
    }
    let mut found = Vec::new();
    let mut adapter = buffer.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
    // SAFETY: GetAdaptersAddresses wrote a chain of adapters, each holding a
    // chain of addresses, inside `buffer`, which lives to the end of this
    // function; every pointer is checked for null before it is read, and
    // an address is read as a SOCKADDR_IN only when its family says so.
    unsafe {
        while !adapter.is_null() {
            let mut unicast = (*adapter).FirstUnicastAddress;
            while !unicast.is_null() {
                let socket = (*unicast).Address.lpSockaddr;
                if !socket.is_null() && (*socket).sa_family == AF_INET {
                    let address = &*socket.cast::<SOCKADDR_IN>();
                    found.push(Ipv4Addr::from(u32::from_be(address.sin_addr.S_un.S_addr)));
                }
                unicast = (*unicast).Next;
            }
            adapter = (*adapter).Next;
        }
    }
    found
}

#[cfg(not(any(
    target_os = "linux",
    target_os = "android",
    target_os = "ios",
    target_os = "macos",
    windows
)))]
fn interfaces() -> Vec<Ipv4Addr> {
    Vec::new()
}

/// Sends [query] to [target] from each local address every two seconds,
/// for [timeout] or until [stop], and hands every reply with its sender to
/// [on_reply]. The question goes out from a high port, so replies come
/// back unicast and nothing has to share a well-known port with the
/// system's own.
pub(crate) fn search(
    query: &[u8],
    target: SocketAddr,
    timeout: Duration,
    stop: &AtomicBool,
    mut on_reply: impl FnMut(&[u8], SocketAddr),
) {
    let sockets: Vec<UdpSocket> = local_addresses()
        .into_iter()
        .filter_map(|address| {
            let socket = UdpSocket::bind((address, 0)).and_then(|s| {
                s.set_read_timeout(Some(Duration::from_millis(100)))
                    .map(|()| s)
            });
            socket
                .inspect_err(|e| crate::app_warn!("cast discovery cannot use {address}: {e}"))
                .ok()
        })
        .collect();
    let end = Instant::now() + timeout;
    let mut asked: Option<Instant> = None;
    let mut reply = vec![0u8; 64 * 1024];
    while Instant::now() < end && !stop.load(Ordering::Relaxed) {
        if asked.is_none_or(|at| at.elapsed() >= ASK_EVERY) {
            for socket in &sockets {
                // That interface may not be usable now.
                let _ = socket.send_to(query, target);
            }
            asked = Some(Instant::now());
        }
        for socket in &sockets {
            if let Ok((length, from)) = socket.recv_from(&mut reply) {
                on_reply(&reply[..length], from);
            }
        }
    }
}

/// A device's answer to an HTTP request.
pub(crate) struct Reply {
    pub(crate) status: u16,
    pub(crate) body: String,
}

/// Asks the device at [url] with [method]: [body] with its `SOAPACTION`
/// for a SOAP call. Redirects are not followed.
pub(crate) fn http(
    method: &str,
    url: &Url,
    soap: Option<(&str, &str)>,
    timeout: Duration,
) -> Result<Reply, String> {
    let host = url.host_str().ok_or("no host")?;
    let port = url.port_or_known_default().unwrap_or(80);
    let address = (host.trim_matches(['[', ']']), port)
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or("no address")?;
    let deadline = Instant::now() + timeout;
    let mut stream = TcpStream::connect_timeout(&address, timeout).map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(timeout))
        .and_then(|()| stream.set_read_timeout(Some(Duration::from_millis(500))))
        .map_err(|e| e.to_string())?;
    let mut request = format!(
        "{method} {}{} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n",
        url.path(),
        url.query().map_or(String::new(), |q| format!("?{q}")),
    );
    match soap {
        Some((action, body)) => request.push_str(&format!(
            "Content-Type: text/xml; charset=\"utf-8\"\r\nSOAPACTION: \"{action}\"\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )),
        None => request.push_str("\r\n"),
    }
    stream
        .write_all(request.as_bytes())
        .map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        if let Some(reply) = read_reply(&bytes).filter(|r| r.complete) {
            return Ok(reply.reply);
        }
        if bytes.len() > MAX_REPLY + MAX_HEAD {
            return Err("The reply is too long".to_owned());
        }
        if Instant::now() >= deadline {
            return Err("timed out".to_owned());
        }
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => bytes.extend_from_slice(&chunk[..n]),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    read_reply(&bytes)
        .map(|r| r.reply)
        .ok_or_else(|| "The reply could not be read".to_owned())
}

struct Parsed {
    reply: Reply,
    /// The body is all there: by its length, or its last chunk.
    complete: bool,
}

/// The reply in [bytes] so far; none until its head is whole.
fn read_reply(bytes: &[u8]) -> Option<Parsed> {
    let split = bytes.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&bytes[..split]).into_owned();
    let mut lines = head.lines();
    let status = lines.next()?.split_whitespace().nth(1)?.parse().ok()?;
    let header = |name: &str| {
        lines
            .clone()
            .filter_map(|l| l.split_once(':'))
            .find(|(n, _)| n.trim().eq_ignore_ascii_case(name))
            .map(|(_, v)| v.trim().to_owned())
    };
    let body = &bytes[split + 4..];
    let (body, complete) = if header("transfer-encoding").is_some_and(|v| v.contains("chunked")) {
        unchunk(body)
    } else if let Some(length) = header("content-length").and_then(|v| v.parse::<usize>().ok()) {
        (
            body[..body.len().min(length)].to_vec(),
            body.len() >= length,
        )
    } else {
        (body.to_vec(), false)
    };
    Some(Parsed {
        reply: Reply {
            status,
            body: String::from_utf8_lossy(&body).into_owned(),
        },
        complete,
    })
}

/// The bytes of a chunked body, and whether its last chunk has come.
fn unchunk(mut body: &[u8]) -> (Vec<u8>, bool) {
    let mut out = Vec::new();
    loop {
        let Some(end) = body.windows(2).position(|w| w == b"\r\n") else {
            return (out, false);
        };
        let size = String::from_utf8_lossy(&body[..end]);
        let Ok(size) = usize::from_str_radix(size.split(';').next().unwrap_or("").trim(), 16)
        else {
            return (out, true);
        };
        body = &body[end + 2..];
        if size == 0 {
            return (out, true);
        }
        if body.len() < size {
            out.extend_from_slice(body);
            return (out, false);
        }
        out.extend_from_slice(&body[..size]);
        body = body.get(size + 2..).unwrap_or_default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reply_with_a_length_is_whole_at_that_length() {
        let part = b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhel";
        assert!(!read_reply(part).unwrap().complete);
        let whole = read_reply(b"HTTP/1.1 500 Oops\r\nContent-Length: 5\r\n\r\nhello!").unwrap();
        assert!(whole.complete);
        assert_eq!(
            (whole.reply.status, whole.reply.body.as_str()),
            (500, "hello")
        );
    }

    #[test]
    fn a_chunked_reply_is_joined_and_ends_at_its_last_chunk() {
        let part = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2";
        assert!(!read_reply(part).unwrap().complete);
        let whole = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2;x=1\r\nde\r\n0\r\n\r\n";
        let read = read_reply(whole).unwrap();
        assert!(read.complete);
        assert_eq!(read.reply.body, "abcde");
    }

    #[test]
    fn a_reply_without_a_length_waits_for_the_end() {
        let read = read_reply(b"HTTP/1.0 200 OK\r\n\r\nbody").unwrap();
        assert!(!read.complete);
        assert_eq!(read.reply.body, "body");
        assert!(read_reply(b"HTTP/1.1 200 OK\r\nContent-").is_none());
        assert!(read_reply(b"garbage\r\n\r\n").is_none());
    }

    #[test]
    fn local_addresses_are_never_empty() {
        assert!(!local_addresses().is_empty());
    }
}
