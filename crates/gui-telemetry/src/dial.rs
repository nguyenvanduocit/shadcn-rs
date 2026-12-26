//! Which of the intake's addresses to connect to. ureq tries them one after another, each for a share of the time the
//! whole request has, so a network that announces IPv6 and drops its packets spends nearly all of it before the first
//! IPv4 address (cove T-158: no log left such a network). The addresses are raced instead (RFC 8305).

use std::net::{SocketAddr, TcpStream};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::NextTimeout;

/// How long an address may take before the next one is tried alongside it (RFC 8305).
const ATTEMPT_DELAY: Duration = Duration::from_millis(250);
/// How long the race may last. Past it, ureq is left to try the addresses and say why it could not.
const RACE: Duration = Duration::from_secs(10);

/// The system's resolver, with the address that answers a connection first put first.
#[derive(Debug, Default)]
pub(crate) struct FirstToAnswer(DefaultResolver);

impl Resolver for FirstToAnswer {
    fn resolve(&self, uri: &Uri, config: &Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let found = self.0.resolve(uri, config, timeout)?;
        // A proxy connects by itself; the intake may not be reachable from here.
        if found.len() < 2 || config.proxy().is_some() {
            return Ok(found);
        }
        let Some(first) = race(&in_turn(&found), connect) else {
            return Ok(found);
        };
        let mut addrs = self.empty();
        addrs.push(first);
        for addr in found.iter().filter(|addr| **addr != first) {
            addrs.push(*addr);
        }
        Ok(addrs)
    }
}

fn connect(addr: SocketAddr) -> bool {
    TcpStream::connect_timeout(&addr, RACE).is_ok()
}

/// `addrs` with the two families in turn, the one the system lists first leading.
fn in_turn(addrs: &[SocketAddr]) -> Vec<SocketAddr> {
    let leads = addrs.first().is_some_and(SocketAddr::is_ipv4);
    let (lead, other): (Vec<SocketAddr>, Vec<SocketAddr>) = addrs.iter().partition(|a| a.is_ipv4() == leads);
    let (mut lead, mut other) = (lead.into_iter(), other.into_iter());
    let mut turns = Vec::with_capacity(addrs.len());
    loop {
        let pair = [lead.next(), other.next()];
        if pair == [None, None] {
            return turns;
        }
        turns.extend(pair.into_iter().flatten());
    }
}

/// The first of `addrs` that `connect` reaches: each starts [`ATTEMPT_DELAY`] after the one before it, or as soon as
/// one has failed. An attempt that lost ends by itself.
fn race(addrs: &[SocketAddr], connect: fn(SocketAddr) -> bool) -> Option<SocketAddr> {
    let until = Instant::now().checked_add(RACE)?;
    let (tx, rx) = mpsc::channel();
    let mut waiting = addrs.iter().copied();
    let mut running = 0usize;
    loop {
        let next = waiting.next();
        if let Some(addr) = next {
            let tx = tx.clone();
            let attempt = std::thread::Builder::new()
                .name("telemetry dial".into())
                .spawn(move || tx.send((addr, connect(addr))));
            running = running.saturating_add(usize::from(attempt.is_ok()));
        } else if running == 0 {
            return None;
        }
        let left = until.saturating_duration_since(Instant::now());
        match rx.recv_timeout(if next.is_some() { ATTEMPT_DELAY.min(left) } else { left }) {
            Ok((addr, true)) => return Some(addr),
            Ok((_, false)) => running = running.saturating_sub(1),
            Err(RecvTimeoutError::Timeout) if !left.is_zero() => {}
            Err(_) => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// cove T-158: every IPv6 address drops its packets and comes first, and an IPv4 one answers.
    #[test]
    fn addresses_that_never_answer_do_not_hold_up_one_that_does() {
        let addrs: Vec<SocketAddr> = [
            "[2001:db8::1]:443",
            "[2001:db8::2]:443",
            "[2001:db8::3]:443",
            "192.0.2.1:443",
        ]
        .iter()
        .map(|a| a.parse().unwrap())
        .collect();
        let begun = Instant::now();
        let first = race(&in_turn(&addrs), |addr| {
            if addr.is_ipv6() {
                std::thread::sleep(RACE);
            }
            addr.is_ipv4()
        });
        assert_eq!(first, addrs.last().copied());
        assert!(begun.elapsed() < Duration::from_secs(2), "{:?}", begun.elapsed());
    }
}
