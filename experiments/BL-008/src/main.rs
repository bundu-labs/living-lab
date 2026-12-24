//! BL-008: OpenNTL and plain HTTP/1.1 over the same emulated poor links.
//! Run as root inside a network namespace; see `.github/workflows/bl-008.yml`.
//!
//! Usage: bl-008 <link> <repetition> <arm>...

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use ntl_core::signal::Signal;
use ntl_core::store::MemoryStore;
use ntl_core::{NodeConfig, NodeStore};
use ntl_net::runtime::{Event, Runtime, RuntimeConfig};
use serde_json::{Value, json};

type Fallible<T> = Result<T, Box<dyn std::error::Error>>;

const PAYLOADS: usize = 100;
const EVERY: Duration = Duration::from_millis(500);
const PATIENCE: Duration = Duration::from_secs(180);
const ARMS: [&str; 5] = [
    "http",
    "ntl",
    "ntl-redial",
    "ntl-best-effort",
    "ntl-best-effort-redial",
];

/// A link: the netem arguments, and an interruption as (kind, from second, to second).
struct Link {
    netem: &'static str,
    interruption: Option<(Interruption, u64, u64)>,
}

#[derive(Clone, Copy)]
enum Interruption {
    Blackout,
    Reset,
}

const TWO_G: &str = "delay 300ms loss 5% rate 128kbit";

fn link(name: &str) -> Option<Link> {
    let (netem, interruption) = match name {
        "clean" => ("", None),
        "3g" => ("delay 100ms loss 2% rate 1mbit", None),
        "2g" => (TWO_G, None),
        "harsh" => ("delay 300ms loss 15% rate 64kbit", None),
        "blackout" => (TWO_G, Some((Interruption::Blackout, 10, 40))),
        "reset" => (TWO_G, Some((Interruption::Reset, 10, 15))),
        _ => return None,
    };
    Some(Link {
        netem,
        interruption,
    })
}

fn sh(command: &str) -> Fallible<()> {
    let mut words = command.split_whitespace();
    let program = words.next().ok_or("an empty command")?;
    let out = Command::new(program).args(words).output()?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("{command}: {}", String::from_utf8_lossy(&out.stderr)).into())
    }
}

fn shape(netem: &str) -> Fallible<()> {
    // Absent on the first call, so a failure to delete is not an error.
    let _ = sh("tc qdisc del dev lo root");
    if netem.is_empty() {
        Ok(())
    } else {
        sh(&format!(
            "tc qdisc add dev lo root netem limit 10000 {netem}"
        ))
    }
}

const REJECT: &str = "INPUT -p tcp ! --tcp-flags RST RST -j REJECT --reject-with tcp-reset";

fn interrupt(kind: Interruption, on: bool) -> Fallible<()> {
    match (kind, on) {
        (Interruption::Blackout, true) => sh("iptables -I INPUT -j DROP"),
        (Interruption::Blackout, false) => sh("iptables -D INPUT -j DROP"),
        (Interruption::Reset, true) => sh(&format!("iptables -I {REJECT}")),
        (Interruption::Reset, false) => sh(&format!("iptables -D {REJECT}")),
    }
}

/// Bytes that left the loopback in this namespace: both directions, headers included.
fn wire_bytes() -> Fallible<u64> {
    let text = std::fs::read_to_string("/sys/class/net/lo/statistics/tx_bytes")?;
    Ok(text.trim().parse()?)
}

/// What arrived: for each payload, when it first did and how often.
#[derive(Default)]
struct Arrivals(Mutex<BTreeMap<usize, (Instant, u32)>>);

impl Arrivals {
    fn note(&self, index: usize) {
        let mut seen = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        seen.entry(index).or_insert_with(|| (Instant::now(), 0)).1 += 1;
    }

    fn count(&self) -> usize {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).len()
    }
}

/// Starts an arm. The returned function hands one payload over and never blocks for long.
type Hand = Box<dyn Fn(usize, Value) + Send>;

fn index_of(payload: &Value) -> Option<usize> {
    payload["index"].as_u64().and_then(|n| n.try_into().ok())
}

// ---- The baseline ----

fn serve(stream: TcpStream, arrivals: &Arrivals) -> Fallible<()> {
    let mut answer = stream.try_clone()?;
    let mut reader = BufReader::new(stream);
    loop {
        let mut length = 0;
        let mut line = String::new();
        loop {
            line.clear();
            if reader.read_line(&mut line)? == 0 {
                return Ok(());
            }
            if line.trim().is_empty() {
                break;
            }
            if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                length = n.trim().parse()?;
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body)?;
        if let Some(index) = index_of(&serde_json::from_slice(&body)?) {
            arrivals.note(index);
        }
        answer.write_all(b"HTTP/1.1 204 No Content\r\n\r\n")?;
    }
}

fn post(connection: &mut Option<TcpStream>, to: SocketAddr, body: &str) -> Fallible<()> {
    let mut stream = match connection.take() {
        Some(stream) => stream,
        None => {
            let stream = TcpStream::connect_timeout(&to, Duration::from_secs(30))?;
            stream.set_nodelay(true)?;
            stream.set_read_timeout(Some(Duration::from_secs(30)))?;
            stream
        }
    };
    let request = format!(
        "POST /notes HTTP/1.1\r\nHost: {to}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes())?;
    let mut answer = Vec::new();
    let mut byte = [0];
    while !answer.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte)?;
        answer.push(byte[0]);
    }
    if !answer.starts_with(b"HTTP/1.1 204") {
        return Err("not a 204".into());
    }
    *connection = Some(stream);
    Ok(())
}

fn http(arrivals: Arc<Arrivals>, stop: Arc<AtomicBool>) -> Fallible<Hand> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let to = listener.local_addr()?;
    thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            let arrivals = arrivals.clone();
            thread::spawn(move || serve(stream, &arrivals).map_err(|e| e.to_string()));
        }
    });
    let (queue, waiting) = mpsc::channel::<String>();
    thread::spawn(move || {
        let mut connection = None;
        for body in waiting {
            for attempt in 0..5 {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                if attempt > 0 {
                    thread::sleep(Duration::from_secs(1 << (attempt - 1)));
                }
                if post(&mut connection, to, &body).is_ok() {
                    break;
                }
            }
        }
    });
    Ok(Box::new(move |_, payload| {
        let _ = queue.send(payload.to_string());
    }))
}

// ---- OpenNTL ----

fn node() -> Fallible<(Runtime, tokio::sync::mpsc::Receiver<Event>)> {
    let store: Arc<dyn NodeStore> = Arc::new(MemoryStore::new());
    Ok(Runtime::new(
        store,
        RuntimeConfig {
            bind: SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
            bootstrap: Vec::new(),
            node: NodeConfig::default(),
        },
    )?)
}

fn ntl(
    tokio: &tokio::runtime::Runtime,
    arrivals: Arc<Arrivals>,
    arm: &str,
    notes: Arc<Mutex<BTreeMap<String, u64>>>,
) -> Fallible<Hand> {
    let count = move |what: &str| {
        let mut notes = notes.lock().unwrap_or_else(PoisonError::into_inner);
        *notes.entry(what.to_owned()).or_default() += 1;
    };
    let redial = arm.ends_with("-redial");
    let acknowledged = !arm.contains("best-effort");
    let handle = tokio.handle().clone();
    tokio.block_on(async move {
        let (receiver, mut received) = node()?;
        let (to, _) = receiver.listen().await?;
        let _maintenance = receiver.spawn_maintenance();
        let noted = count.clone();
        tokio::spawn(async move {
            // Owned here so that the node lives as long as the run.
            let _receiver = receiver;
            while let Some(event) = received.recv().await {
                match event {
                    Event::Handled { signal }
                    | Event::Released {
                        signal: Some(signal),
                        ..
                    } => {
                        if let Some(index) = index_of(&signal.payload) {
                            arrivals.note(index);
                        }
                    }
                    Event::Refused { reason, .. } => {
                        noted(&format!("receiver refused: {reason:?}"))
                    }
                    _ => {}
                }
            }
        });

        let (sender, mut sent) = node()?;
        let sender = Arc::new(sender);
        let _maintenance = sender.spawn_maintenance();
        sender.dial(to).await?;
        if sender.wait_for_peers(1, Duration::from_secs(60)).await == 0 {
            count("the first handshake did not complete in 60 s");
        }
        let dialler = sender.clone();
        let noted = count.clone();
        tokio::spawn(async move {
            while let Some(event) = sent.recv().await {
                match event {
                    Event::PeerDisconnected { .. } => {
                        noted("sender: peer disconnected");
                        if redial {
                            let dialler = dialler.clone();
                            let noted = noted.clone();
                            tokio::spawn(async move {
                                while dialler.connected_peers().await.is_empty() {
                                    noted("application dialled again");
                                    let _ = dialler.dial(to).await;
                                    dialler.wait_for_peers(1, Duration::from_secs(5)).await;
                                }
                            });
                        }
                    }
                    Event::Forwarded { peers: 0, .. } => noted("sender: signal sent to no peer"),
                    Event::ReceiptApplied { delivered, .. } => {
                        noted(if delivered {
                            "receipt: delivered"
                        } else {
                            "receipt: rejected"
                        });
                    }
                    _ => {}
                }
            }
        });
        let hand: Hand = Box::new(move |_, payload| {
            let sender = sender.clone();
            let count = count.clone();
            handle.spawn(async move {
                let mut signal = Signal::data("notes").with_payload(payload);
                if acknowledged {
                    signal = signal.acknowledged();
                }
                if let Err(e) = sender.emit(signal).await {
                    count(&format!("emit failed: {e}"));
                }
            });
        });
        Ok(hand)
    })
}

// ---- One run ----

fn run(arm: &str, link: &Link, repetition: usize) -> Fallible<Value> {
    let arrivals = Arc::new(Arrivals::default());
    let notes = Arc::new(Mutex::new(BTreeMap::new()));
    let stop = Arc::new(AtomicBool::new(false));
    let tokio = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    shape(link.netem)?;
    let before = wire_bytes()?;
    let hand = match arm {
        "http" => http(arrivals.clone(), stop.clone())?,
        _ => ntl(&tokio, arrivals.clone(), arm, notes.clone())?,
    };

    let payloads: Vec<Value> = living_lab_fixtures::notes(repetition as u64, PAYLOADS)
        .into_iter()
        .enumerate()
        .map(|(index, note)| json!({"index": index, "id": note.id, "body": format!("{} ", note.body).repeat(6)}))
        .collect();
    let started = Instant::now();
    let mut created = Vec::with_capacity(PAYLOADS);
    let mut interruption = link.interruption;
    let mut cut = false;
    let end = EVERY * u32::try_from(PAYLOADS)? + PATIENCE;
    let mut next = payloads.into_iter();
    while started.elapsed() < end && arrivals.count() < PAYLOADS {
        let due = started.elapsed() >= EVERY * u32::try_from(created.len())?;
        if due && let Some(payload) = next.next() {
            created.push(Instant::now());
            hand(created.len() - 1, payload);
        }
        if let Some((kind, from, to)) = interruption {
            let now = started.elapsed().as_secs();
            if !cut && now >= from {
                interrupt(kind, true)?;
                cut = true;
            } else if cut && now >= to {
                interrupt(kind, false)?;
                interruption = None;
            }
        }
        thread::sleep(Duration::from_millis(5));
    }
    let seconds = started.elapsed().as_secs_f64();
    if let (Some((kind, ..)), true) = (interruption, cut) {
        interrupt(kind, false)?;
    }
    let bytes = wire_bytes()? - before;
    stop.store(true, Ordering::Relaxed);
    drop(hand);
    tokio.shutdown_timeout(Duration::from_secs(1));
    shape("")?;

    let seen = arrivals.0.lock().unwrap_or_else(PoisonError::into_inner);
    let mut waits: Vec<u128> = seen
        .iter()
        .filter_map(|(index, (at, _))| Some(at.duration_since(*created.get(*index)?).as_millis()))
        .collect();
    waits.sort_unstable();
    let missing: Vec<usize> = (0..PAYLOADS).filter(|i| !seen.contains_key(i)).collect();
    Ok(json!({
        "arm": arm,
        "repetition": repetition,
        "delivered": seen.len(),
        "arrived_twice": seen.values().filter(|(_, times)| *times > 1).count(),
        "missing": missing,
        "wait_ms_median": waits.get(waits.len() / 2),
        "wait_ms_max": waits.last(),
        "bytes_on_wire": bytes,
        "seconds": (seconds * 10.0).round() / 10.0,
        "notes": *notes.lock().unwrap_or_else(PoisonError::into_inner),
    }))
}

fn main() -> Fallible<()> {
    // Arguments only select a link and a count; nothing here is a security decision.
    // nosemgrep: rust.lang.security.args-os.args-os
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let [name, repetition, arms @ ..] = args.as_slice() else {
        return Err("usage: bl-008 <link> <repetition> <arm>...".into());
    };
    let link = link(name).ok_or("no such link")?;
    let mut runs = Vec::new();
    for arm in arms {
        if !ARMS.contains(&arm.as_str()) {
            return Err(format!("no such arm: {arm}").into());
        }
        let record = run(arm, &link, repetition.parse()?)?;
        eprintln!("{name} {record}");
        runs.push(record);
    }
    let record = json!({
        "experiment": "BL-008",
        "link": name,
        "netem": link.netem,
        "payloads_per_run": PAYLOADS,
        "runs": runs,
    });
    println!("{}", serde_json::to_string_pretty(&record)?);
    Ok(())
}
