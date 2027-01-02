//! The window of `draft open --show`: the person's browser is told the address, and a drawing that is open already shows there.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::time::Duration;

/// How long a program on this computer may take to say what it is.
const ASKED: Duration = Duration::from_secs(3);

/// Opens the address in the browser the person has chosen.
pub fn browser(url: &str) -> Result<(), String> {
    let (opener, before) = opener(std::env::consts::OS);
    let done = Command::new(opener)
        .args(before)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    match done {
        Ok(status) if status.success() => Ok(()),
        // The address holds the token, so neither is said.
        Ok(_) => Err(format!("the browser did not open: {opener} failed")),
        Err(e) => Err(format!("the browser did not open: {opener}: {e}")),
    }
}

/// What opens an address on a system, and what it is told before the address. On Windows no shell reads it: one would cut it at an `&`.
fn opener(system: &str) -> (&'static str, &'static [&'static str]) {
    match system {
        "macos" => ("open", &[]),
        "windows" => ("rundll32", &["url.dll,FileProtocolHandler"]),
        _ => ("xdg-open", &[]),
    }
}

/// Whether the program that answers at this port has this drawing: one of ours, and it takes the drawing's own token. It is
/// asked without the token first, as another program that has the port now must not see it.
pub fn has(port: u16, token: &str) -> bool {
    let refused = |more: &str| ask(port, more).map(|said| said.contains(ludwig_local::NO_TOKEN));
    refused("").is_ok_and(|yes| yes) && refused(&format!("Authorization: Bearer {token}\r\n")).is_ok_and(|no| !no)
}

/// What is said at this port to a question that changes nothing.
fn ask(port: u16, more: &str) -> std::io::Result<String> {
    let mut line = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), ASKED)?;
    line.set_read_timeout(Some(ASKED))?;
    line.set_write_timeout(Some(ASKED))?;
    write!(line, "GET /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n{more}\r\n")?;
    let mut said = Vec::new();
    line.take(4096).read_to_end(&mut said)?;
    Ok(String::from_utf8_lossy(&said).into_owned())
}

/// Whether nothing listens at this port.
pub fn free(port: u16) -> bool {
    TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::opener;

    #[test]
    fn each_system_opens_an_address_in_its_own_way() {
        assert_eq!(["macos", "linux", "windows"].map(|s| opener(s).0), ["open", "xdg-open", "rundll32"]);
    }
}
