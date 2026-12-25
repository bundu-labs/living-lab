//! Real loopback OpenNTL, real Mzizi-produced fixture policy, sealed Cells and native graph memory.
//! Synthetic data only. A protocol receipt does not prove application durability.
use ntl_core::{
    NodeConfig, NodeStore,
    signal::{NodeId, Signal, SignalId},
    store::MemoryStore,
};
use ntl_net::runtime::{Event, Runtime, RuntimeConfig};
use serde_json::{Map, Value, json};
use siafudb_cell::{SigningKey, parse, seal, stringify, validate, verify_proof};
use siafudb_core::SiafuDB;
use std::{
    collections::BTreeMap,
    net::{Ipv4Addr, SocketAddr},
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    io::copy_bidirectional,
    net::{TcpListener, TcpStream},
    sync::mpsc,
    task::JoinHandle,
};

type Fallible<T> = Result<T, Box<dyn std::error::Error>>;
const OWNER: &str = "urn:synthetic:entity:001";
const WAIT: Duration = Duration::from_secs(8);

fn params(value: Value) -> Fallible<Map<String, Value>> {
    value
        .as_object()
        .cloned()
        .ok_or_else(|| "expected a JSON object".into())
}

fn policy(source: &str) -> Fallible<BTreeMap<i64, bool>> {
    let mut result = BTreeMap::new();
    for line in source.lines() {
        let (score, decision) = line
            .split_once(':')
            .ok_or("malformed Mzizi policy output")?;
        let score = score.parse::<i64>()?;
        let admit = decision.parse::<bool>()?;
        if result.insert(score, admit).is_some() {
            return Err("duplicate policy score".into());
        }
    }
    Ok(result)
}

fn signed_cell(key: &SigningKey, id: &str, score: i64) -> Value {
    seal(
        &json!({
            "@context": ["https://schema.org", "https://standards.bundu.org/cell/v0.1"],
            "@type": "NoteDigitalDocument", "@id": format!("urn:cell:{id}"),
            "name": "Synthetic neural observation", "ratingValue": score,
            "text": "Observation score {{ratingValue}}.", "cell:version": 1
        }),
        key,
    )
}

fn by_id(db: &SiafuDB, id: &str) -> Fallible<Option<String>> {
    let found = db.query_with_params(
        "MATCH (:ProbeEntity {id: $owner})-[:HAS_MEMORY]->(c:MemoryCell {id: $id}) RETURN c.cell",
        params(json!({"owner": OWNER,"id":id}))?,
    )?;
    match found.rows.as_slice() {
        [] => Ok(None),
        [row] => Ok(Some(
            row.first()
                .and_then(Value::as_str)
                .ok_or("memory is not text")?
                .to_owned(),
        )),
        _ => Err("duplicate memory rows".into()),
    }
}

fn reopen_verified(path: &Path, cell: &Value, key: &SigningKey) -> Fallible<bool> {
    let db = SiafuDB::open(path)?;
    let id = cell["@id"].as_str().ok_or("missing @id")?;
    let Some(bytes) = by_id(&db, id)? else {
        return Ok(false);
    };
    let after = parse(&bytes)?;
    Ok(bytes == stringify(cell)
        && after["cell:hash"] == cell["cell:hash"]
        && validate(&after, None).errors.is_empty()
        && verify_proof(&after, &key.verifying_key()))
}

fn decide(
    path: &Path,
    cell: &Value,
    key: &SigningKey,
    rules: &BTreeMap<i64, bool>,
    pending: bool,
) -> Fallible<(&'static str, bool)> {
    if !validate(cell, None).errors.is_empty() {
        return Ok(("invalid_cell", false));
    }
    if !verify_proof(cell, &key.verifying_key()) {
        return Ok(("untrusted_owner", false));
    }
    let score = cell["ratingValue"]
        .as_i64()
        .ok_or("not an integral score")?;
    let admitted = rules
        .get(&score)
        .ok_or("score not covered by the compiled Mzizi fixture policy")?;
    if !admitted {
        return Ok(("policy_rejected", false));
    }
    let id = cell["@id"].as_str().ok_or("missing @id")?;
    let hash = cell["cell:hash"].as_str().ok_or("missing hash")?;
    {
        let db = SiafuDB::open(path)?;
        if let Some(stored) = by_id(&db, id)? {
            if parse(&stored)?["cell:hash"] == hash {
                drop(db);
                if !reopen_verified(path, cell, key)? {
                    return Err("duplicate memory failed reopen verification".into());
                }
                return Ok(("duplicate", true));
            }
            return Ok(("conflict", false));
        }
        db.execute_with_params("MATCH (e:ProbeEntity {id: $owner}) CREATE (e)-[:HAS_MEMORY]->(:MemoryCell {id: $id, hash: $hash, cell: $cell, pending: $pending})", params(json!({"owner": OWNER,"id":id,"hash":hash,"cell":stringify(cell),"pending":pending}))?)?;
    }
    if !reopen_verified(path, cell, key)? {
        return Err("memory did not survive close and reopen".into());
    }
    Ok(("committed", true))
}

fn node() -> Fallible<(Runtime, mpsc::Receiver<Event>)> {
    let store: Arc<dyn NodeStore> = Arc::new(MemoryStore::new());
    Ok(Runtime::new(
        store,
        RuntimeConfig {
            bind: SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
            bootstrap: vec![],
            node: NodeConfig::default(),
        },
    )?)
}

#[derive(Default)]
struct Events {
    delivered: usize,
    rejected: usize,
    other: usize,
}

async fn receive(
    events: &mut mpsc::Receiver<Event>,
    wanted: SignalId,
    origin: &NodeId,
    stats: &mut Events,
) -> Fallible<Signal> {
    let received = tokio::time::timeout(WAIT, async {
        while let Some(event) = events.recv().await {
            match event {
                Event::Handled { signal }
                | Event::Released {
                    signal: Some(signal),
                    ..
                } => {
                    if signal.id == wanted && signal.origin == *origin {
                        return Some(*signal);
                    }
                    stats.other += 1;
                }
                Event::ReceiptApplied {
                    delivered: true, ..
                } => stats.delivered += 1,
                Event::ReceiptApplied {
                    delivered: false, ..
                } => stats.rejected += 1,
                _ => stats.other += 1,
            }
        }
        None
    })
    .await
    .map_err(|_| "timed out waiting for real transport event")?;
    received.ok_or_else(|| "event channel closed".into())
}

struct Case {
    name: &'static str,
    cell: Value,
    expected: &'static str,
    count: u64,
    broken_path: bool,
}

struct CaseContext<'a> {
    path: &'a Path,
    blocked: &'a Path,
    key: &'a SigningKey,
    rules: &'a BTreeMap<i64, bool>,
}
struct NeuralLink<'a> {
    sender: &'a Runtime,
    receiver: &'a Runtime,
    sender_events: &'a mut mpsc::Receiver<Event>,
    receiver_events: &'a mut mpsc::Receiver<Event>,
    sender_stats: &'a mut Events,
    receiver_stats: &'a mut Events,
}
async fn run_case(case: &Case, context: CaseContext<'_>, link: NeuralLink<'_>) -> Fallible<Value> {
    let CaseContext {
        path,
        blocked,
        key,
        rules,
    } = context;
    let NeuralLink {
        sender,
        receiver,
        sender_events,
        receiver_events,
        sender_stats,
        receiver_stats,
    } = link;
    let start = Instant::now();
    let signal = sender
        .emit(
            Signal::data("neural-probe-observation")
                .with_payload(json!({"case":case.name,"cell":case.cell}))
                .acknowledged(),
        )
        .await?;
    let arrived = receive(receiver_events, signal.id, &signal.origin, receiver_stats).await?;
    if arrived.payload != signal.payload {
        return Err("received signal payload differs".into());
    }
    let decision_path = if case.broken_path { blocked } else { path };
    let (status, durable, error) =
        match decide(decision_path, &arrived.payload["cell"], key, rules, false) {
            Ok((status, durable)) => (status, durable, None),
            Err(e) => ("storage_failure", false, Some(e.to_string())),
        };
    let response = json!({"request": signal.id.to_string(), "case":case.name,"status":status,"durable":durable,"cell_hash":if durable {case.cell["cell:hash"].clone()} else {Value::Null}});
    // Application feedback comes *after* the explicit reopen check, unlike NTL's transport receipt.
    let ack = receiver
        .emit(
            Signal::data("neural-probe-commit")
                .with_payload(response.clone())
                .acknowledged(),
        )
        .await?;
    let result = receive(sender_events, ack.id, &ack.origin, sender_stats).await?;
    let db = SiafuDB::open(path)?;
    let memory_count = db
        .query("MATCH (:ProbeEntity)-[:HAS_MEMORY]->(c:MemoryCell) RETURN count(c)")?
        .rows
        .first()
        .and_then(|r| r.first())
        .and_then(Value::as_u64)
        .ok_or("graph count not returned")?;
    let expected_durable = matches!(case.expected, "committed" | "duplicate");
    Ok(
        json!({"case":case.name, "expected":case.expected, "actual":status, "ack_matches":result.payload==response, "reopen_verified":durable, "graph_count":memory_count,"expected_graph_count":case.count,"elapsed_ms":start.elapsed().as_millis(),"error":error,"passed":status==case.expected && durable==expected_durable && result.payload==response && memory_count==case.count}),
    )
}

/// One connection only. Aborting the task closes both sockets, rather than simulating an offline flag.
async fn proxy(to: SocketAddr) -> Fallible<(SocketAddr, JoinHandle<()>)> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let address = listener.local_addr()?;
    let worker = tokio::spawn(async move {
        if let Ok((mut left, _)) = listener.accept().await
            && let Ok(mut right) = TcpStream::connect(to).await
        {
            let _ = copy_bidirectional(&mut left, &mut right).await;
        }
    });
    Ok((address, worker))
}

async fn wait_disconnected(sender: &Runtime, receiver: &Runtime) -> bool {
    tokio::time::timeout(WAIT, async {
        loop {
            if sender.connected_peers().await.is_empty()
                && receiver.connected_peers().await.is_empty()
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .is_ok()
}

fn seed(path: &Path) -> Fallible<()> {
    SiafuDB::open(path)?.execute_with_params(
        "CREATE (:ProbeEntity {id: $owner})",
        params(json!({"owner":OWNER}))?,
    )?;
    Ok(())
}

fn count(path: &Path) -> Fallible<u64> {
    let db = SiafuDB::open(path)?;
    db.query("MATCH (:ProbeEntity)-[:HAS_MEMORY]->(c:MemoryCell) RETURN count(c)")?
        .rows
        .first()
        .and_then(|r| r.first())
        .and_then(Value::as_u64)
        .ok_or_else(|| "no graph count".into())
}
fn pending_count(path: &Path) -> Fallible<u64> {
    let db = SiafuDB::open(path)?;
    db.query("MATCH (:ProbeEntity)-[:HAS_MEMORY]->(c:MemoryCell {pending: true}) RETURN count(c)")?
        .rows
        .first()
        .and_then(|r| r.first())
        .and_then(Value::as_u64)
        .ok_or_else(|| "no pending count".into())
}
fn pending_cell(path: &Path) -> Fallible<Value> {
    let db = SiafuDB::open(path)?;
    let found = db.query(
        "MATCH (:ProbeEntity)-[:HAS_MEMORY]->(c:MemoryCell {pending: true}) RETURN c.cell",
    )?;
    match found.rows.as_slice() {
        [r] => Ok(parse(
            r.first()
                .and_then(Value::as_str)
                .ok_or("pending Cell is not text")?,
        )?),
        _ => Err("expected exactly one pending Cell".into()),
    }
}
fn clear_pending(path: &Path, cell: &Value) -> Fallible<()> {
    SiafuDB::open(path)?.execute_with_params("MATCH (:ProbeEntity {id: $owner})-[:HAS_MEMORY]->(c:MemoryCell {id: $id, hash: $hash}) SET c.pending = false",params(json!({"owner":OWNER,"id":cell["@id"],"hash":cell["cell:hash"]}))?)?;
    Ok(())
}
fn synapse_weight(node: &Runtime, peer: &Runtime) -> Fallible<Option<f32>> {
    Ok(node
        .node()
        .store()
        .synapse_for_peer(peer.node().identity())?
        .map(|s| s.weight))
}

async fn replica_probe(
    dir: &Path,
    key: &SigningKey,
    rules: &BTreeMap<i64, bool>,
) -> Fallible<Value> {
    let device = dir.join("device.siafu");
    let cloud = dir.join("cloud.siafu");
    seed(&device)?;
    seed(&cloud)?;
    let (sender, mut sender_events) = node()?;
    let (receiver, mut receiver_events) = node()?;
    let (cloud_addr, listener) = receiver.listen().await?;
    let sender_maintenance = sender.spawn_maintenance();
    let receiver_maintenance = receiver.spawn_maintenance();
    let (bridge_addr, bridge) = proxy(cloud_addr).await?;
    sender.dial(bridge_addr).await?;
    let originally_connected =
        sender.wait_for_peers(1, WAIT).await == 1 && receiver.wait_for_peers(1, WAIT).await == 1;
    bridge.abort();
    let _ = bridge.await;
    let disconnected = wait_disconnected(&sender, &receiver).await;
    if !originally_connected || !disconnected {
        return Ok(
            json!({"passed":false,"originally_connected":originally_connected,"actual_socket_cut_observed":disconnected,"error":"real disconnect gate did not pass"}),
        );
    }
    let cell = signed_cell(key, "offline-one", 100);
    let local = decide(&device, &cell, key, rules, true)?;
    let local_verified = local == ("committed", true) && reopen_verified(&device, &cell, key)?;
    let initial_pending = pending_count(&device)?;
    let cloud_while_disconnected = count(&cloud)?;
    let (reconnection, reconnected_bridge) = proxy(cloud_addr).await?;
    sender.dial(reconnection).await?;
    let reconnected =
        sender.wait_for_peers(1, WAIT).await == 1 && receiver.wait_for_peers(1, WAIT).await == 1;
    if !reconnected {
        return Ok(
            json!({"passed":false,"actual_socket_cut_observed":disconnected,"local_verified":local_verified,"initial_pending":initial_pending,"cloud_while_disconnected":cloud_while_disconnected,"reconnected":false}),
        );
    }
    let mut tx_stats = Events::default();
    let mut rx_stats = Events::default();
    let weight_before = synapse_weight(&sender, &receiver)?;
    // Read persisted outbox, not the original in-memory object.
    let case = Case {
        name: "offline observation delivered on reconnect",
        cell: pending_cell(&device)?,
        expected: "committed",
        count: 1,
        broken_path: false,
    };
    let first = run_case(
        &case,
        CaseContext {
            path: &cloud,
            blocked: &cloud,
            key,
            rules,
        },
        NeuralLink {
            sender: &sender,
            receiver: &receiver,
            sender_events: &mut sender_events,
            receiver_events: &mut receiver_events,
            sender_stats: &mut tx_stats,
            receiver_stats: &mut rx_stats,
        },
    )
    .await?;
    // Simulate application loss of an ACK by intentionally not clearing the durable outbox.
    let pending_after_unrecorded_ack = pending_count(&device)?;
    let replay = Case {
        name: "retry after application ACK not recorded",
        cell: pending_cell(&device)?,
        expected: "duplicate",
        count: 1,
        broken_path: false,
    };
    let retry = run_case(
        &replay,
        CaseContext {
            path: &cloud,
            blocked: &cloud,
            key,
            rules,
        },
        NeuralLink {
            sender: &sender,
            receiver: &receiver,
            sender_events: &mut sender_events,
            receiver_events: &mut receiver_events,
            sender_stats: &mut tx_stats,
            receiver_stats: &mut rx_stats,
        },
    )
    .await?;
    if first["passed"] == true && retry["passed"] == true {
        clear_pending(&device, &replay.cell)?;
    }
    let final_pending = pending_count(&device)?;
    let d_count = count(&device)?;
    let c_count = count(&cloud)?;
    let matched = reopen_verified(&device, &cell, key)? && reopen_verified(&cloud, &cell, key)?;
    let weight_after = synapse_weight(&sender, &receiver)?;
    let passed = local_verified
        && initial_pending == 1
        && cloud_while_disconnected == 0
        && first["passed"] == true
        && pending_after_unrecorded_ack == 1
        && retry["passed"] == true
        && final_pending == 0
        && d_count == 1
        && c_count == 1
        && matched;
    reconnected_bridge.abort();
    listener.abort();
    sender_maintenance.abort();
    receiver_maintenance.abort();
    Ok(
        json!({"passed":passed,"originally_connected":originally_connected,"actual_socket_cut_observed":disconnected,"local_verified_before_reconnect":local_verified,"cloud_count_while_disconnected":cloud_while_disconnected,"initial_pending":initial_pending,"reconnected":reconnected,"first":first,"pending_after_unrecorded_ack":pending_after_unrecorded_ack,"retry":retry,"final_pending":final_pending,"device_count":d_count,"cloud_count":c_count,"reopened_signed_bytes_match":matched,"observed_transport_synapse_weight_before":weight_before,"observed_transport_synapse_weight_after":weight_after}),
    )
}

#[tokio::main]
async fn main() -> Fallible<()> {
    // The compiled fixture output is supplied on stdin, not an executable-path assumption.
    let source = std::io::read_to_string(std::io::stdin())?;
    let rules = policy(&source)?;
    let oracle = BTreeMap::from([(0, false), (49, false), (50, true), (100, true)]);
    let policy_passed = rules == oracle;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("memory.siafu");
    // A real impossible filesystem path: the parent is a regular file, not a directory.
    let bad_parent = dir.path().join("not-a-directory");
    std::fs::write(&bad_parent, b"failure control")?;
    let blocked = bad_parent.join("cannot-open.siafu");
    {
        let db = SiafuDB::open(&path)?;
        db.execute_with_params(
            "CREATE (:ProbeEntity {id: $owner})",
            params(json!({"owner":OWNER}))?,
        )?;
    }
    let key = SigningKey::from_bytes(&[7; 32]);
    let stranger = SigningKey::from_bytes(&[8; 32]);
    let good = signed_cell(&key, "accepted-one", 50);
    let mut tampered = signed_cell(&key, "tampered", 50);
    tampered["ratingValue"] = json!(100);
    let cases = [
        Case {
            name: "policy boundary below",
            cell: signed_cell(&key, "below", 49),
            expected: "policy_rejected",
            count: 0,
            broken_path: false,
        },
        Case {
            name: "valid boundary",
            cell: good.clone(),
            expected: "committed",
            count: 1,
            broken_path: false,
        },
        Case {
            name: "same signed Cell, new signal",
            cell: good,
            expected: "duplicate",
            count: 1,
            broken_path: false,
        },
        Case {
            name: "same ID, changed signed content",
            cell: signed_cell(&key, "accepted-one", 100),
            expected: "conflict",
            count: 1,
            broken_path: false,
        },
        Case {
            name: "tampered Cell in valid NTL signal",
            cell: tampered,
            expected: "invalid_cell",
            count: 1,
            broken_path: false,
        },
        Case {
            name: "valid seal from untrusted owner",
            cell: signed_cell(&stranger, "wrong-owner", 100),
            expected: "untrusted_owner",
            count: 1,
            broken_path: false,
        },
        Case {
            name: "real database open failure",
            cell: signed_cell(&key, "blocked", 100),
            expected: "storage_failure",
            count: 1,
            broken_path: true,
        },
        Case {
            name: "recovery with new valid Cell",
            cell: signed_cell(&key, "accepted-two", 100),
            expected: "committed",
            count: 2,
            broken_path: false,
        },
    ];
    let (sender, mut sender_events) = node()?;
    let (receiver, mut receiver_events) = node()?;
    let (address, listener) = receiver.listen().await?;
    let sender_maintenance = sender.spawn_maintenance();
    let receiver_maintenance = receiver.spawn_maintenance();
    sender.dial(address).await?;
    let connected =
        sender.wait_for_peers(1, WAIT).await == 1 && receiver.wait_for_peers(1, WAIT).await == 1;
    let mut records = Vec::new();
    let mut sender_stats = Events::default();
    let mut receiver_stats = Events::default();
    if connected && policy_passed {
        for case in cases {
            let record = match run_case(
                &case,
                CaseContext {
                    path: &path,
                    blocked: &blocked,
                    key: &key,
                    rules: &rules,
                },
                NeuralLink {
                    sender: &sender,
                    receiver: &receiver,
                    sender_events: &mut sender_events,
                    receiver_events: &mut receiver_events,
                    sender_stats: &mut sender_stats,
                    receiver_stats: &mut receiver_stats,
                },
            )
            .await
            {
                Ok(value) => value,
                Err(e) => {
                    json!({"case":case.name,"expected":case.expected,"passed":false,"error":e.to_string()})
                }
            };
            records.push(record);
        }
    }
    // Drain any late receipts without assigning them to individual messages: ReceiptApplied has no signal ID.
    tokio::time::sleep(Duration::from_millis(300)).await;
    for (events, stats) in [
        (&mut sender_events, &mut sender_stats),
        (&mut receiver_events, &mut receiver_stats),
    ] {
        while let Ok(event) = events.try_recv() {
            match event {
                Event::ReceiptApplied {
                    delivered: true, ..
                } => stats.delivered += 1,
                Event::ReceiptApplied {
                    delivered: false, ..
                } => stats.rejected += 1,
                _ => stats.other += 1,
            }
        }
    }
    listener.abort();
    sender_maintenance.abort();
    receiver_maintenance.abort();
    let initially_passed = connected
        && policy_passed
        && records.len() == 8
        && records.iter().all(|r| r["passed"] == true);
    let replica = if policy_passed {
        match replica_probe(dir.path(), &key, &rules).await {
            Ok(value) => value,
            Err(e) => json!({"passed":false,"error":e.to_string()}),
        }
    } else {
        json!({"passed":false,"error":"policy mismatch, not run"})
    };
    println!(
        "{}",
        serde_json::to_string_pretty(
            &json!({"experiment":"BL-010","synthetic_data_only":true,"transport":"real NTL loopback TCP","mzizi_policy_matches_rust_oracle":policy_passed,"mzizi_policy":rules,"connected":connected,"cases":records,"hop_receipts_aggregate":{"sender_delivered":sender_stats.delivered,"sender_rejected":sender_stats.rejected,"receiver_delivered":receiver_stats.delivered,"receiver_rejected":receiver_stats.rejected},"bounded_loop_passed":initially_passed,"two_local_replicas":replica,"not_tested":["GSP over NTL","real device/cloud WAN and multi-writer convergence","production NTL NodeStore adapter","whole-cell lifecycle","post-quantum","dynamic Mzizi host bindings","global learning or biological brain equivalence"]})
        )?
    );
    Ok(())
}
