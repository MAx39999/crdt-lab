use crdt_lab::{Cluster, GCounter, OrSet, PNCounter, State};
use std::fmt::Write;
use std::path::Path;
use std::{env, fs, io};

fn report<S: State>(id: usize, c: &Cluster<S>, log: &mut String, summary: &mut String) {
    assert!(c.converged());
    assert_eq!(c.pending(), 0);
    for line in c.log() {
        writeln!(log, "{id}\t{line}").unwrap();
    }
    let state = String::from_utf8(c.state(0).unwrap().snapshot()).unwrap();
    writeln!(summary, "{id}\t{}\t{state}", c.log().len()).unwrap();
    println!("S{id} OK  {state}");
}

fn scenarios(out: &Path) -> io::Result<()> {
    let mut trace = String::from("case\tstep\taction\tnode\tpeer\tmessage\tstate\n");
    let mut summary = String::from("case\tevents\tfinal_state\n");
    for id in 1..=2 {
        let mut c = Cluster::<GCounter>::new(2).unwrap();
        c.start_trace();
        c.inc(0, 10).unwrap();
        c.round().unwrap();
        c.link(0, 1, false).unwrap();
        c.inc(0, 2).unwrap();
        if id == 1 {
            c.inc(1, 3).unwrap();
        }
        c.link(0, 1, true).unwrap();
        if id == 2 {
            let msg = c.send(0, 1).unwrap();
            c.deliver(msg).unwrap();
            c.inc(1, 1).unwrap();
        }
        assert_eq!(
            (c.state(0).unwrap().value(), c.state(1).unwrap().value()),
            (12, 13)
        );
        c.round().unwrap();
        let k = if id == 1 { 3 } else { 1 };
        assert_eq!(c.state(0).unwrap().components(), [12, k]);
        assert_eq!(c.state(0).unwrap().value(), 12 + u128::from(k));
        report(id, &c, &mut trace, &mut summary);
    }
    let mut c = Cluster::<GCounter>::new(2).unwrap();
    c.start_trace();
    c.inc(0, 2).unwrap();
    let old = c.send(0, 1).unwrap();
    c.inc(0, 3).unwrap();
    let new = c.send(0, 1).unwrap();
    let dup = c.duplicate(new).unwrap();
    for msg in [new, dup, old] {
        c.deliver(msg).unwrap();
        assert_eq!(c.state(1).unwrap().value(), 5);
    }
    report(3, &c, &mut trace, &mut summary);

    let mut c = Cluster::<PNCounter>::new(2).unwrap();
    c.start_trace();
    c.link(0, 1, false).unwrap();
    c.inc(0, 7).unwrap();
    c.dec(1, 4).unwrap();
    c.link(0, 1, true).unwrap();
    c.round().unwrap();
    assert!(c.converged());
    assert_eq!(c.state(0).unwrap().value(), 3);
    c.dec(1, 5).unwrap();
    c.round().unwrap();
    assert_eq!(c.state(0).unwrap().value(), -2);
    report(4, &c, &mut trace, &mut summary);

    for id in 5..=6 {
        let mut c = Cluster::<OrSet>::new(2).unwrap();
        c.start_trace();
        c.add(0, "x").unwrap();
        c.round().unwrap();
        c.link(0, 1, false).unwrap();
        c.remove(0, "x").unwrap();
        c.add(1, "x").unwrap();
        c.link(0, 1, true).unwrap();
        c.round().unwrap();
        assert!(c.converged());
        assert_eq!(c.state(0).unwrap().counts(), (2, 1));
        assert!(c.state(0).unwrap().contains("x"));
        if id == 6 {
            let old = c.send(1, 0).unwrap();
            c.remove(0, "x").unwrap();
            c.deliver(old).unwrap();
            assert!(!c.state(0).unwrap().contains("x"));
            c.round().unwrap();
            assert_eq!(c.state(1).unwrap().counts(), (2, 2));
            assert!(c.state(1).unwrap().visible().is_empty());
        }
        report(id, &c, &mut trace, &mut summary);
    }

    let mut c = Cluster::<GCounter>::new(3).unwrap();
    c.start_trace();
    c.link(0, 2, false).unwrap();
    c.inc(0, 2).unwrap();
    let msg = c.send(0, 1).unwrap();
    c.lose(msg).unwrap();
    c.inc(0, 3).unwrap();
    for (a, b) in [(0, 1), (1, 2)] {
        let msg = c.send(a, b).unwrap();
        c.deliver(msg).unwrap();
    }
    assert_eq!(c.state(2).unwrap().value(), 5);
    report(7, &c, &mut trace, &mut summary);
    fs::write(out.join("trace.tsv"), trace)?;
    fs::write(out.join("scenarios.tsv"), summary)
}

fn measure(out: &Path) -> io::Result<()> {
    let mut csv = String::from("type,n,cycles,adds,tombstones,value,bytes\n");
    for n in [2, 4, 8, 16, 32, 64] {
        let mut g = Cluster::<GCounter>::new(n).unwrap();
        let mut pn = Cluster::<PNCounter>::new(n).unwrap();
        for i in 0..n {
            g.inc(i, 1).unwrap();
            pn.inc(i, 1).unwrap();
            pn.dec(i, 1).unwrap();
        }
        g.round().unwrap();
        pn.round().unwrap();
        assert!(g.converged() && pn.converged());
        let g = g.state(0).unwrap();
        let pn = pn.state(0).unwrap();
        assert_eq!(g.value(), n as u128);
        assert_eq!(pn.value(), 0);
        writeln!(csv, "G,{n},,,,{},{}", g.value(), g.snapshot().len()).unwrap();
        writeln!(csv, "PN,{n},,,,{},{}", pn.value(), pn.snapshot().len()).unwrap();
    }
    let mut c = Cluster::<OrSet>::new(2).unwrap();
    let mut previous = 0;
    for m in [0, 10, 100, 1000, 10000] {
        for _ in previous..m {
            c.add(0, "x").unwrap();
            c.remove(0, "x").unwrap();
        }
        previous = m;
        c.round().unwrap();
        let s = c.state(1).unwrap();
        assert!(c.converged());
        assert_eq!(s.counts(), (m, m));
        let visible = s.visible().len();
        assert_eq!(visible, 0);
        let (a, t) = s.counts();
        writeln!(csv, "OR,2,{m},{a},{t},{visible},{}", s.snapshot().len()).unwrap();
    }
    print!("{csv}");
    fs::write(out.join("sizes.csv"), csv)
}

fn main() -> io::Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let mode = args.first().map_or("all", String::as_str);
    if args.len() > 2 || !matches!(mode, "demo" | "measure" | "all") {
        eprintln!("crdt-lab [demo|measure|all] [output-directory]");
        std::process::exit(2);
    }
    let out = Path::new(args.get(1).map_or("results", String::as_str));
    fs::create_dir_all(out)?;
    if mode != "measure" {
        scenarios(out)?;
    }
    if mode != "demo" {
        measure(out)?;
    }
    Ok(())
}
