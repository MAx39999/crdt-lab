use crate::{Error, Result};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::BTreeSet;

pub trait State: Clone + Eq + Serialize + DeserializeOwned {
    fn empty(n: usize) -> Self;
    fn merge(&mut self, other: &Self) -> Result<()>;
    fn leq(&self, other: &Self) -> bool;
    fn snapshot(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("состояние должно представляться в JSON")
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct GCounter(Vec<u64>);

impl GCounter {
    pub(crate) fn inc(&mut self, id: usize, k: u64) -> Result<()> {
        if k == 0 {
            return Err(Error::ZeroAmount);
        }
        let slot = self.0.get_mut(id).ok_or(Error::InvalidNode)?;
        *slot = slot.checked_add(k).ok_or(Error::Overflow)?;
        Ok(())
    }
    pub fn value(&self) -> u128 {
        self.0.iter().map(|&v| u128::from(v)).sum()
    }
    pub fn components(&self) -> &[u64] {
        &self.0
    }
}

impl State for GCounter {
    fn empty(n: usize) -> Self {
        Self(vec![0; n])
    }
    fn merge(&mut self, other: &Self) -> Result<()> {
        if self.0.len() != other.0.len() {
            return Err(Error::DifferentSizes);
        }
        for (x, y) in self.0.iter_mut().zip(&other.0) {
            *x = (*x).max(*y);
        }
        Ok(())
    }
    fn leq(&self, other: &Self) -> bool {
        self.0.len() == other.0.len() && self.0.iter().zip(&other.0).all(|(x, y)| x <= y)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PNCounter {
    pub(crate) p: GCounter,
    pub(crate) n: GCounter,
}
impl PNCounter {
    pub fn value(&self) -> i128 {
        // Число компонент ограничено длиной Vec<u64> на целевой платформе.
        i128::try_from(self.p.value()).unwrap() - i128::try_from(self.n.value()).unwrap()
    }
    pub fn components(&self) -> (&[u64], &[u64]) {
        (self.p.components(), self.n.components())
    }
}
impl State for PNCounter {
    fn empty(n: usize) -> Self {
        Self {
            p: GCounter::empty(n),
            n: GCounter::empty(n),
        }
    }
    fn merge(&mut self, other: &Self) -> Result<()> {
        if self.n.0.len() != other.n.0.len() {
            return Err(Error::DifferentSizes);
        }
        self.p.merge(&other.p)?;
        self.n.merge(&other.n)
    }
    fn leq(&self, other: &Self) -> bool {
        self.p.leq(&other.p) && self.n.leq(&other.n)
    }
}

pub type Tag = (usize, u64);
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, Default)]
pub struct OrSet {
    a: BTreeSet<(String, Tag)>,
    t: BTreeSet<Tag>,
}
impl OrSet {
    pub(crate) fn add(&mut self, x: &str, tag: Tag) {
        self.a.insert((x.to_owned(), tag));
    }
    pub(crate) fn remove(&mut self, x: &str) {
        for (name, tag) in &self.a {
            if name == x {
                self.t.insert(*tag);
            }
        }
    }
    pub fn contains(&self, x: &str) -> bool {
        self.a
            .iter()
            .any(|(name, tag)| name == x && !self.t.contains(tag))
    }
    pub fn visible(&self) -> BTreeSet<&str> {
        self.a
            .iter()
            .filter(|(_, tag)| !self.t.contains(tag))
            .map(|(x, _)| x.as_str())
            .collect()
    }
    pub fn counts(&self) -> (usize, usize) {
        (self.a.len(), self.t.len())
    }
}
impl State for OrSet {
    fn empty(_: usize) -> Self {
        Self::default()
    }
    fn merge(&mut self, other: &Self) -> Result<()> {
        self.a.extend(other.a.iter().cloned());
        self.t.extend(other.t.iter().copied());
        Ok(())
    }
    fn leq(&self, other: &Self) -> bool {
        self.a.is_subset(&other.a) && self.t.is_subset(&other.t)
    }
}
