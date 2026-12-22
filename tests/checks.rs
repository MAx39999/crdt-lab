use crdt_lab::{Cluster, Error, GCounter, OrSet, PNCounter, State};
use std::fmt::Debug;

fn join<S: State>(x: &S, y: &S) -> S {
    let mut z = x.clone();
    z.merge(y).unwrap();
    z
}
fn laws<S: State + Debug>(states: &[S]) {
    for (i, x) in states.iter().enumerate() {
        assert!(!states[..i].contains(x));
        assert_eq!(&join(x, x), x);
        for y in states {
            let xy = join(x, y);
            assert_eq!(xy, join(y, x));
            assert!(x.leq(&xy) && y.leq(&xy));
            for z in states {
                assert_eq!(join(&xy, z), join(x, &join(y, z)));
                if x.leq(z) && y.leq(z) {
                    assert!(xy.leq(z));
                }
            }
        }
    }
}

#[test]
fn g_laws() {
    let mut states = Vec::new();
    for a in 0..3 {
        for b in 0..3 {
            let mut c = Cluster::<GCounter>::new(2).unwrap();
            for (i, k) in [a, b].into_iter().enumerate() {
                let before = c.state(i).unwrap().clone();
                if k > 0 {
                    c.inc(i, k).unwrap();
                }
                assert!(before.leq(c.state(i).unwrap()));
            }
            c.round().unwrap();
            let x = c.state(0).unwrap();
            assert_eq!(x.value(), u128::from(a + b));
            states.push(x.clone());
        }
    }
    assert_eq!(states.len(), 9);
    laws(&states);
}

#[test]
fn pn_laws() {
    let mut states = Vec::new();
    for bits in 0_u32..16 {
        let mut c = Cluster::<PNCounter>::new(2).unwrap();
        let mut expected = 0;
        for i in 0..2 {
            let before = c.state(i).unwrap().clone();
            if bits & (1 << i) != 0 {
                c.inc(i, 1).unwrap();
                expected += 1;
            }
            let after = c.state(i).unwrap().clone();
            assert!(before.leq(&after));
            if bits & (4 << i) != 0 {
                c.dec(i, 1).unwrap();
                expected -= 1;
            }
            assert!(after.leq(c.state(i).unwrap()));
        }
        c.round().unwrap();
        let x = c.state(0).unwrap();
        assert_eq!(x.value(), expected);
        states.push(x.clone());
    }
    assert_eq!(states.len(), 16);
    laws(&states);
}

#[test]
fn or_laws() {
    let mut states = Vec::new();
    for a in 0..3 {
        for b in 0..3 {
            let mut c = Cluster::<OrSet>::new(2).unwrap();
            for (i, k) in [a, b].into_iter().enumerate() {
                let before = c.state(i).unwrap().clone();
                if k >= 1 {
                    c.add(i, "x").unwrap();
                }
                let after = c.state(i).unwrap().clone();
                assert!(before.leq(&after));
                if k == 2 {
                    c.remove(i, "x").unwrap();
                }
                assert!(after.leq(c.state(i).unwrap()));
            }
            c.round().unwrap();
            let x = c.state(0).unwrap();
            assert_eq!(x.contains("x"), a == 1 || b == 1);
            states.push(x.clone());
        }
    }
    assert_eq!(states.len(), 9);
    laws(&states);
}

#[test]
fn boundary_errors_are_atomic() {
    assert!(matches!(Cluster::<OrSet>::new(0), Err(Error::InvalidSize)));
    let mut c = Cluster::<GCounter>::new(2).unwrap();
    assert_eq!(c.inc(2, 1), Err(Error::InvalidNode));
    assert_eq!(c.inc(0, 0), Err(Error::ZeroAmount));
    for i in 0..2 {
        c.inc(i, u64::MAX).unwrap();
        assert_eq!(c.inc(i, 1), Err(Error::Overflow));
    }
    c.round().unwrap();
    let mut s = c.state(0).unwrap().clone();
    assert_eq!(s.merge(&GCounter::empty(1)), Err(Error::DifferentSizes));
    assert_eq!(s.value(), 2 * u128::from(u64::MAX));
    let mut c = Cluster::<PNCounter>::new(2).unwrap();
    c.dec(0, u64::MAX).unwrap();
    assert_eq!(c.dec(0, 1), Err(Error::Overflow));
    assert_eq!(c.state(0).unwrap().value(), -i128::from(u64::MAX));
}

#[test]
fn delayed_snapshot_is_immutable() {
    let mut c = Cluster::<GCounter>::new(2).unwrap();
    c.inc(0, 1).unwrap();
    let old = c.send(0, 1).unwrap();
    c.link(1, 0, false).unwrap();
    c.inc(0, 2).unwrap();
    assert_eq!(c.deliver(old), Err(Error::Disconnected));
    assert_eq!(c.send(1, 0), Err(Error::Disconnected));
    c.round().unwrap();
    assert_eq!(c.pending(), 1);
    c.link(1, 0, true).unwrap();
    c.deliver(old).unwrap();
    assert_eq!(c.state(1).unwrap().value(), 1);
    assert_eq!(c.deliver(old), Err(Error::UnknownMessage));
    c.round().unwrap();
    assert!(c.converged());
    assert_eq!(c.state(1).unwrap().value(), 3);
}

#[test]
fn all_orders_of_three_snapshots() {
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let mut c = Cluster::<OrSet>::new(3).unwrap();
        c.add(0, "x").unwrap();
        let a = c.send(0, 2).unwrap();
        c.remove(0, "x").unwrap();
        let b = c.send(0, 2).unwrap();
        c.add(1, "x").unwrap();
        let d = c.send(1, 2).unwrap();
        for index in order {
            c.deliver([a, b, d][index]).unwrap();
        }
        let x = c.state(2).unwrap();
        assert_eq!(x.counts(), (2, 1));
        assert!(x.contains("x"));
        let before = x.clone();
        c.round().unwrap();
        assert!(c.converged());
        assert_eq!(c.state(2).unwrap(), &before);
    }
}

#[test]
fn observed_delete_is_scoped_to_one_key() {
    let mut c = Cluster::<OrSet>::new(2).unwrap();
    c.remove(0, "x").unwrap();
    c.add(0, "y").unwrap();
    for i in 0..2 {
        c.add(i, "x").unwrap();
    }
    c.round().unwrap();
    c.remove(1, "x").unwrap();
    c.round().unwrap();
    let x = c.state(0).unwrap();
    assert_eq!(x.counts(), (3, 2));
    assert_eq!(x.visible().into_iter().collect::<Vec<_>>(), ["y"]);
    assert_eq!(c.add(0, "x").unwrap(), (0, 3));
    c.round().unwrap();
    assert!(c.state(1).unwrap().contains("x"));
}

#[test]
fn run_seven_scenarios() {
    let out = std::env::temp_dir().join(format!("crdt-lab-{}", std::process::id()));
    std::fs::create_dir(&out).unwrap();
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_crdt-lab"))
        .arg("demo")
        .arg(&out)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    let rows = std::fs::read_to_string(out.join("scenarios.tsv")).unwrap();
    assert_eq!(rows.lines().count(), 8);
    std::fs::remove_dir_all(out).unwrap();
}
