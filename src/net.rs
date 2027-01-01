//! Connections, encrypted or not.

use rustls::pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, ServerConfig, ServerConnection};
use rustls::{StreamOwned, SupportedProtocolVersion};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// A connection to a client or a server.
pub(crate) enum Stream {
    Plain(TcpStream),
    Server(Box<StreamOwned<ServerConnection, TcpStream>>),
    Client(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Stream {
    pub fn socket(&self) -> &TcpStream {
        match self {
            Stream::Plain(s) => s,
            Stream::Server(s) => &s.sock,
            Stream::Client(s) => &s.sock,
        }
    }

    /// Tells the other side that this is the end, and not that someone has cut the connection.
    pub fn close(&mut self) {
        match self {
            Stream::Plain(_) => {}
            Stream::Server(s) => s.conn.send_close_notify(),
            Stream::Client(s) => s.conn.send_close_notify(),
        }
        let _ = self.flush();
    }
}

impl Read for Stream {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        match self {
            Stream::Plain(s) => s.read(buffer),
            Stream::Server(s) => s.read(buffer),
            Stream::Client(s) => s.read(buffer),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match self {
            Stream::Plain(s) => s.write(bytes),
            Stream::Server(s) => s.write(bytes),
            Stream::Client(s) => s.write(bytes),
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        match self {
            Stream::Plain(_) => Ok(()),
            Stream::Server(s) => s.flush(),
            Stream::Client(s) => s.flush(),
        }
    }
}

const VERSIONS: &[&SupportedProtocolVersion] = rustls::DEFAULT_VERSIONS;

fn certificates(path: &Path) -> io::Result<Vec<CertificateDer<'static>>> {
    let bad = |e| io::Error::other(format!("{}: {e}", path.display()));
    let all = CertificateDer::pem_file_iter(path).map_err(bad)?.collect::<Result<Vec<_>, _>>();
    match all.map_err(bad)? {
        none if none.is_empty() => {
            Err(io::Error::other(format!("{}: no certificate", path.display())))
        }
        all => Ok(all),
    }
}

/// What a server needs for encryption: its certificate and its key.
pub(crate) fn identity(certificate: &Path, key: &Path) -> io::Result<Arc<ServerConfig>> {
    let private = PrivateKeyDer::from_pem_file(key)
        .map_err(|e| io::Error::other(format!("{}: {e}", key.display())))?;
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(VERSIONS)
        .map_err(io::Error::other)?
        .with_no_client_auth()
        .with_single_cert(certificates(certificate)?, private)
        .map_err(io::Error::other)?;
    Ok(Arc::new(config))
}

pub(crate) fn accept(stream: TcpStream, config: Arc<ServerConfig>) -> io::Result<Stream> {
    let conn = ServerConnection::new(config).map_err(io::Error::other)?;
    Ok(Stream::Server(Box::new(StreamOwned::new(conn, stream))))
}

/// A server to connect to.
#[derive(Clone, Default)]
pub struct Target {
    /// Name or number, and port.
    pub address: String,
    /// Who to log in as. `None` if the server has no users.
    pub login: Option<(String, String)>,
    /// A file with the certificates that the server must have one from. Without it, the connection
    /// is not encrypted.
    pub trust: Option<PathBuf>,
}

impl std::fmt::Debug for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.address) // Not the password.
    }
}

/// Puts a command into the form of the protocol.
pub(crate) fn command<S: AsRef<[u8]>>(words: &[S]) -> Vec<u8> {
    let mut bytes = format!("*{}\r\n", words.len()).into_bytes();
    for w in words {
        bytes.extend(format!("${}\r\n", w.as_ref().len()).bytes());
        bytes.extend(w.as_ref());
        bytes.extend(b"\r\n");
    }
    bytes
}

/// Reads a line, without its end.
pub(crate) fn line(input: &mut impl BufRead) -> io::Result<String> {
    let mut line = String::new();
    if input.by_ref().take(1 << 16).read_line(&mut line)? == 0 {
        return Err(io::Error::other("the server closed the connection"));
    }
    line.truncate(line.trim_end().len());
    Ok(line)
}

/// Sends a command whose reply is one line.
pub(crate) fn ask(stream: &mut BufReader<Stream>, words: &[&str]) -> io::Result<String> {
    stream.get_mut().write_all(&command(words))?;
    let reply = line(stream)?;
    match reply.strip_prefix('-') {
        Some(why) => Err(io::Error::other(why.to_string())),
        None => Ok(reply),
    }
}

impl Target {
    /// Connects and logs in. Nobody waits longer than `patience` for the other side.
    pub(crate) fn connect(&self, patience: Option<Duration>) -> io::Result<BufReader<Stream>> {
        let mut last = io::Error::other("unknown address");
        let mut found = None;
        for address in self.address.to_socket_addrs()? {
            match TcpStream::connect_timeout(&address, patience.unwrap_or(Duration::from_secs(10)))
            {
                Ok(s) => {
                    found = Some(s);
                    break;
                }
                Err(e) => last = e,
            }
        }
        let Some(tcp) = found else { return Err(last) };
        tcp.set_nodelay(true)?;
        tcp.set_read_timeout(patience)?;
        tcp.set_write_timeout(patience)?;
        let stream = match &self.trust {
            None => Stream::Plain(tcp),
            Some(path) => {
                let mut roots = RootCertStore::empty();
                for c in certificates(path)? {
                    roots.add(c).map_err(io::Error::other)?;
                }
                let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
                let config = ClientConfig::builder_with_provider(provider)
                    .with_protocol_versions(VERSIONS)
                    .map_err(io::Error::other)?
                    .with_root_certificates(roots)
                    .with_no_client_auth();
                let host = self.address.rsplit_once(':').map_or(&self.address[..], |a| a.0);
                let host = host.trim_start_matches('[').trim_end_matches(']').to_string();
                let name = ServerName::try_from(host).map_err(io::Error::other)?;
                let conn =
                    ClientConnection::new(Arc::new(config), name).map_err(io::Error::other)?;
                Stream::Client(Box::new(StreamOwned::new(conn, tcp)))
            }
        };
        let mut stream = BufReader::with_capacity(1 << 16, stream);
        if let Some((user, password)) = &self.login {
            ask(&mut stream, &["AUTH", user, password])?;
        }
        Ok(stream)
    }
}
