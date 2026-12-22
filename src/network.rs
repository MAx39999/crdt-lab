use crate::{Error, GCounter, OrSet, PNCounter, Result, State, Tag};
use std::collections::{BTreeMap, BTreeSet};

struct Replica<S> {
    state: S,
    serial: u64,
}
#[derive(Clone)]
struct Message {
    from: usize,
    to: usize,
    bytes: Vec<u8>,
}

/// Номер узла совпадает с его неизменной позицией в nodes.
/// Очередь доступна по номеру сообщения, порядок доставки задаёт сценарий.
pub struct Cluster<S> {
    nodes: Vec<Replica<S>>,
    blocked: BTreeSet<(usize, usize)>,
    pending: BTreeMap<usize, Message>,
    next: usize,
    trace: Option<Vec<String>>,
}

impl<S: State> Cluster<S> {
    pub fn new(n: usize) -> Result<Self> {
        if n == 0 {
            return Err(Error::InvalidSize);
        }
        Ok(Self {
            nodes: (0..n)
                .map(|_| Replica {
                    state: S::empty(n),
                    serial: 0,
                })
                .collect(),
            blocked: BTreeSet::new(),
            pending: BTreeMap::new(),
            next: 0,
            trace: None,
        })
    }
    pub fn start_trace(&mut self) {
        self.trace = Some(Vec::new());
    }
    pub fn log(&self) -> &[String] {
        self.trace.as_deref().unwrap_or(&[])
    }
    fn record(&mut self, action: &str, node: usize, peer: Option<usize>, id: Option<usize>) {
        if let Some(trace) = &mut self.trace {
            let state = String::from_utf8(self.nodes[node].state.snapshot()).unwrap();
            let step = trace.len() + 1;
            let col = |num: Option<usize>| num.map(|i| i.to_string()).unwrap_or_default();
            trace.push(format!(
                "{step}\t{action}\t{node}\t{}\t{}\t{state}",
                col(peer),
                col(id)
            ));
        }
    }
    fn node(&mut self, i: usize) -> Result<&mut Replica<S>> {
        self.nodes.get_mut(i).ok_or(Error::InvalidNode)
    }
    pub fn state(&self, i: usize) -> Result<&S> {
        self.nodes
            .get(i)
            .map(|n| &n.state)
            .ok_or(Error::InvalidNode)
    }
    pub fn converged(&self) -> bool {
        self.nodes.iter().all(|n| n.state == self.nodes[0].state)
    }
    pub fn pending(&self) -> usize {
        self.pending.len()
    }
    pub fn link(&mut self, a: usize, b: usize, up: bool) -> Result<()> {
        self.state(a)?;
        self.state(b)?;
        for edge in [(a, b), (b, a)] {
            if up {
                self.blocked.remove(&edge);
            } else {
                self.blocked.insert(edge);
            }
        }
        self.record(if up { "heal" } else { "cut" }, a, Some(b), None);
        Ok(())
    }
    fn enqueue(&mut self, msg: Message) -> usize {
        self.next += 1;
        self.pending.insert(self.next, msg);
        self.next
    }
    pub fn send(&mut self, from: usize, to: usize) -> Result<usize> {
        self.state(to)?;
        if self.blocked.contains(&(from, to)) {
            return Err(Error::Disconnected);
        }
        let bytes = self.state(from)?.snapshot();
        let id = self.enqueue(Message { from, to, bytes });
        self.record("send", from, Some(to), Some(id));
        Ok(id)
    }
    pub fn duplicate(&mut self, id: usize) -> Result<usize> {
        let msg = self.pending.get(&id).ok_or(Error::UnknownMessage)?.clone();
        let (from, to) = (msg.from, msg.to);
        let copy = self.enqueue(msg);
        self.record(&format!("copy({id})"), from, Some(to), Some(copy));
        Ok(copy)
    }
    pub fn lose(&mut self, id: usize) -> Result<()> {
        let msg = self.pending.remove(&id).ok_or(Error::UnknownMessage)?;
        self.record("lose", msg.from, Some(msg.to), Some(id));
        Ok(())
    }
    pub fn deliver(&mut self, id: usize) -> Result<()> {
        let msg = self.pending.get(&id).ok_or(Error::UnknownMessage)?;
        let (from, to) = (msg.from, msg.to);
        if self.blocked.contains(&(from, to)) {
            return Err(Error::Disconnected);
        }
        let snapshot = serde_json::from_slice(&msg.bytes).map_err(|_| Error::Codec)?;
        self.nodes[to].state.merge(&snapshot)?;
        self.pending.remove(&id);
        self.record("receive", to, Some(from), Some(id));
        Ok(())
    }
    /// Передаёт только новые снимки. Старые сообщения остаются в очереди.
    pub fn round(&mut self) -> Result<()> {
        let mut batch = Vec::new();
        for from in 0..self.nodes.len() {
            for to in 0..self.nodes.len() {
                if from != to && !self.blocked.contains(&(from, to)) {
                    batch.push(self.send(from, to)?);
                }
            }
        }
        for id in batch {
            self.deliver(id)?;
        }
        Ok(())
    }
}
impl Cluster<GCounter> {
    pub fn inc(&mut self, i: usize, k: u64) -> Result<()> {
        self.node(i)?.state.inc(i, k)?;
        self.record(&format!("+{k}"), i, None, None);
        Ok(())
    }
}
impl Cluster<PNCounter> {
    pub fn inc(&mut self, i: usize, k: u64) -> Result<()> {
        self.node(i)?.state.p.inc(i, k)?;
        self.record(&format!("+{k}"), i, None, None);
        Ok(())
    }
    pub fn dec(&mut self, i: usize, k: u64) -> Result<()> {
        self.node(i)?.state.n.inc(i, k)?;
        self.record(&format!("-{k}"), i, None, None);
        Ok(())
    }
}
impl Cluster<OrSet> {
    pub fn add(&mut self, i: usize, x: &str) -> Result<Tag> {
        let replica = self.node(i)?;
        replica.serial = replica.serial.checked_add(1).ok_or(Error::Overflow)?;
        let tag = (i, replica.serial);
        replica.state.add(x, tag);
        self.record(&format!("add({x:?})"), i, None, None);
        Ok(tag)
    }
    pub fn remove(&mut self, i: usize, x: &str) -> Result<()> {
        self.node(i)?.state.remove(x);
        self.record(&format!("remove({x:?})"), i, None, None);
        Ok(())
    }
}
