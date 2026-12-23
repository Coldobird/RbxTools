//! Bounds how many incoming connections are handled at once, in total and
//! from one network, so nobody can use up this computer's threads or memory.

use std::collections::HashMap;
use std::net::Ipv6Addr;
use std::sync::{Arc, Mutex};

/// Leading bytes of an address, the rest zero, and how many there are.
type Network = (usize, [u8; 8]);

/// The networks `ip` is in that count as one visitor: a provider gives each
/// home at least a /64, and some give out a whole /48.
fn networks_of(ip: &Ipv6Addr) -> [Network; 2] {
    [8, 6].map(|length| {
        let mut prefix = [0; 8];
        prefix[..length].copy_from_slice(&ip.octets()[..length]);
        (length, prefix)
    })
}

pub struct Gate {
    total: usize,
    per_network: usize,
    inside: Mutex<Inside>,
}

#[derive(Default)]
struct Inside {
    total: usize,
    by_network: HashMap<Network, usize>,
}

impl Gate {
    /// Lets `total` in, `per_network` of them from one /64 and twice that from one /48.
    pub fn new(total: usize, per_network: usize) -> Arc<Self> {
        Arc::new(Self { total, per_network, inside: Mutex::default() })
    }

    /// Lets a connection from `ip` in until the pass is dropped, or refuses it.
    pub fn enter(self: &Arc<Self>, ip: &Ipv6Addr) -> Option<Pass> {
        let networks = networks_of(ip);
        let mut inside = self.inside.lock().unwrap();
        let limits = [self.per_network, self.per_network * 2];
        let is_full = networks.iter().zip(limits).any(|(network, limit)| inside.by_network.get(network).is_some_and(|n| *n >= limit));
        if inside.total >= self.total || is_full {
            return None;
        }
        inside.total += 1;
        for network in networks {
            *inside.by_network.entry(network).or_default() += 1;
        }
        Some(Pass { gate: self.clone(), networks })
    }
}

/// One connection's place inside a [`Gate`].
pub struct Pass {
    gate: Arc<Gate>,
    networks: [Network; 2],
}

impl Drop for Pass {
    fn drop(&mut self) {
        let mut inside = self.gate.inside.lock().unwrap();
        inside.total -= 1;
        for network in &self.networks {
            if let Some(count) = inside.by_network.get_mut(network) {
                *count -= 1;
                if *count == 0 {
                    inside.by_network.remove(network);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_network_cannot_take_every_place() {
        let gate = Gate::new(3, 2);
        let (home, same_home, other) = ("2001:db8::1".parse().unwrap(), "2001:db8::2".parse().unwrap(), "2001:db8:0:1::1".parse().unwrap());
        let first = gate.enter(&home).unwrap();
        let _second = gate.enter(&same_home).unwrap();
        assert!(gate.enter(&home).is_none());
        let _third = gate.enter(&other).unwrap();
        assert!(gate.enter(&other).is_none(), "the gate is full");
        drop(first);
        assert!(gate.enter(&home).is_some());
    }

    #[test]
    fn one_site_with_many_networks_cannot_take_every_place() {
        let gate = Gate::new(10, 2);
        let passes: Vec<_> = (0..10u16).filter_map(|subnet| gate.enter(&Ipv6Addr::new(0x2001, 0xdb8, 0, subnet, 0, 0, 0, 1))).collect();
        assert_eq!(passes.len(), 4);
        assert!(gate.enter(&"2001:db8:1::1".parse().unwrap()).is_some());
    }
}
