//! Real GSP relay core and signed NTL frame bridge. Only synthetic data; no production protocol claim.
use gsp_relay::{Auth, Config, DirStore, Fsync, Relay};
use gsp_wire::Message;
use ntl_core::{
    NodeConfig, NodeStore,
    propagation::PropagationScope,
    signal::{NodeId, Signal, SignalId},
    store::MemoryStore,
};
use ntl_net::runtime::{Event, Runtime, RuntimeConfig};
use serde_json::{Value, json};
use siafudb_cell::{SigningKey, parse, seal, stringify, validate, verify_proof};
use siafudb_core::SiafuDB;
use siafudb_gsp::SyncedDb;
use std::{
    collections::BTreeMap,
    net::{Ipv4Addr, SocketAddr},
    path::Path,
    sync::Arc,
    time::Duration,
};
use tokio::sync::mpsc;
type Fallible<T> = Result<T, Box<dyn std::error::Error>>;
const MARKER: &str = "SYNTHETIC-NEURAL-MEMORY-4567";
const ORIGIN: &str = "https://relay.test";
const NOW: u64 = 1_800_000_000_000;
const WAIT: Duration = Duration::from_secs(10);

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
async fn wait(
    events: &mut mpsc::Receiver<Event>,
    id: SignalId,
    sender: &NodeId,
) -> Fallible<Signal> {
    tokio::time::timeout(WAIT, async {
        while let Some(event) = events.recv().await {
            if let Event::Handled { signal }
            | Event::Released {
                signal: Some(signal),
                ..
            } = event
                && signal.id == id
                && signal.origin == *sender
            {
                return Some(*signal);
            }
        }
        None
    })
    .await
    .map_err(|_| "timed out waiting for targeted signed frame")?
    .ok_or_else(|| "events closed".into())
}
fn frame_bytes(frame: &Message) -> Fallible<Vec<u8>> {
    frame
        .to_bytes()
        .map_err(|e| format!("GSP encode: {e:?}").into())
}
fn decode(frame: &[u8]) -> Fallible<Message> {
    Message::from_bytes(frame).map_err(|e| format!("GSP decode: {e:?}").into())
}
fn no_marker(bytes: &[u8]) -> bool {
    !bytes.windows(MARKER.len()).any(|w| w == MARKER.as_bytes())
}

/// Fixture's authorization is provisioned out of band to the expected peer. Never send/token-log it.
async fn call(
    link: &mut Link<'_>,
    relay: &Relay,
    frame: Vec<u8>,
    sealed: &mut bool,
) -> Fallible<Message> {
    let Link {
        client,
        events: client_events,
        relay_node,
        relay_events,
        auth,
    } = link;
    *sealed &= no_marker(&frame);
    let request = client
        .emit(
            Signal::data("gsp-frame")
                .with_scope(PropagationScope::Targeted {
                    destination: relay_node.node().identity().clone(),
                })
                .with_payload(json!({"frame":hex::encode(&frame)}))
                .acknowledged(),
        )
        .await?;
    let arrived = wait(relay_events, request.id, client.node().identity()).await?;
    let received = hex::decode(arrived.payload["frame"].as_str().ok_or("frame absent")?)?;
    if received != frame {
        return Err("frame changed in NTL transport".into());
    }
    let reply = match decode(&received)? {
        Message::Push {
            fragment_id,
            sealed,
        } => relay.push(auth, &fragment_id, &sealed),
        Message::Pull {
            fragment_id,
            after,
            limit,
        } => relay.pull_now(&auth.token, &fragment_id, after, limit),
        _ => return Err("unexpected request frame".into()),
    }
    .map_err(|reject| format!("relay rejected: {} {}", reject.status, reject.message))?;
    let bytes = frame_bytes(&reply)?;
    *sealed &= no_marker(&bytes);
    let sent = relay_node
        .emit(
            Signal::data("gsp-response")
                .with_scope(PropagationScope::Targeted {
                    destination: client.node().identity().clone(),
                })
                .with_payload(json!({"request":request.id.to_string(),"frame":hex::encode(&bytes)}))
                .acknowledged(),
        )
        .await?;
    let answered = wait(client_events, sent.id, relay_node.node().identity()).await?;
    if answered.payload["request"] != request.id.to_string() {
        return Err("mismatched GSP application reply".into());
    }
    let back = hex::decode(
        answered.payload["frame"]
            .as_str()
            .ok_or("response absent")?,
    )?;
    if back != bytes {
        return Err("GSP response bytes changed".into());
    }
    decode(&back)
}

struct Link<'a> {
    client: &'a Runtime,
    events: &'a mut mpsc::Receiver<Event>,
    relay_node: &'a Runtime,
    relay_events: &'a mut mpsc::Receiver<Event>,
    auth: &'a Auth,
}
impl Link<'_> {
    async fn exchange(
        &mut self,
        relay: &Relay,
        frame: Vec<u8>,
        sealed: &mut bool,
    ) -> Fallible<Message> {
        call(self, relay, frame, sealed).await
    }
    async fn sync(
        &mut self,
        db: &mut SyncedDb,
        relay: &Relay,
        now: u64,
        sealed: &mut bool,
    ) -> Fallible<()> {
        for round in 0..32 {
            let Some(frame) = db.push_frame()? else { break };
            let reply = self.exchange(relay, frame, sealed).await?;
            db.accept_ack(&frame_bytes(&reply)?)?;
            if round == 31 {
                return Err("unbounded push".into());
            }
        }
        for round in 0..32 {
            let reply = self.exchange(relay, db.pull_frame()?, sealed).await?;
            let outcome = db.ingest_batch(&frame_bytes(&reply)?, now)?;
            if !outcome.more {
                return Ok(());
            }
            if round == 31 {
                return Err("unbounded pull".into());
            }
        }
        Err("pull limit reached".into())
    }
}
fn memory(db: &mut SyncedDb, key: &SigningKey, id: &str, clock: u64) -> Fallible<()> {
    let cell = seal(
        &json!({"@context":"https://schema.org","@type":"NoteDigitalDocument","@id":format!("urn:cell:{id}"),"name":MARKER,"text":"Observation {{name}}.","cell:version":1}),
        key,
    );
    db.db().execute_with_params(
        "CREATE (:MemoryCell {id: $id, cell: $cell})",
        json!({"id":id,"cell":stringify(&cell)})
            .as_object()
            .ok_or("params")?
            .clone(),
    )?;
    db.commit_local(clock)?;
    Ok(())
}
fn memories(db: &SyncedDb, key: &SigningKey) -> Fallible<BTreeMap<String, String>> {
    let rows = db
        .db()
        .query("MATCH (c:MemoryCell) RETURN c.id, c.cell")?
        .rows;
    let mut out = BTreeMap::new();
    for row in rows {
        let id = row
            .first()
            .and_then(Value::as_str)
            .ok_or("missing graph id")?;
        let bytes = row
            .get(1)
            .and_then(Value::as_str)
            .ok_or("missing cell bytes")?;
        let value = parse(bytes)?;
        if !validate(&value, None).errors.is_empty() || !verify_proof(&value, &key.verifying_key())
        {
            return Err("replicated Cell proof invalid".into());
        }
        if out.insert(id.into(), bytes.into()).is_some() {
            return Err("duplicate graph node".into());
        }
    }
    Ok(out)
}
fn clean(db: &SyncedDb) -> Fallible<Value> {
    let s = db.status().ok_or("no GSP state")?;
    Ok(
        json!({"outbox":s.outbox,"pending":s.pending,"rejected":s.rejected,"dropped_local":s.dropped_local,"skipped_remote":s.skipped_remote,"cursor":s.cursor,"clean":s.outbox==0&&s.pending==0&&s.rejected==0&&s.dropped_local==0&&s.skipped_remote==0}),
    )
}
fn marker_absent_in_dir(path: &Path) -> Fallible<bool> {
    for entry in std::fs::read_dir(path)? {
        let p = entry?.path();
        if p.is_dir() {
            if !marker_absent_in_dir(&p)? {
                return Ok(false);
            }
        } else if !no_marker(&std::fs::read(p)?) {
            return Ok(false);
        }
    }
    Ok(true)
}

async fn probe() -> Fallible<Value> {
    let dir = tempfile::tempdir()?;
    let relay_dir = dir.path().join("relay");
    let mut relay = Relay::new(
        Config::default(),
        DirStore::open(&relay_dir, Fsync::Always)?,
    )?;
    let key = SigningKey::from_bytes(&[7; 32]);
    let mut device = SyncedDb::new(SiafuDB::in_memory()?);
    let mut cloud = SyncedDb::new(SiafuDB::in_memory()?);
    let pairing = device.sync_create(NOW)?;
    cloud.sync_join(pairing.as_str(), NOW + 1)?;
    drop(pairing);
    let d_token = device.relay_token(ORIGIN)?;
    let c_token = cloud.relay_token(ORIGIN)?;
    if *d_token != *c_token {
        return Err("synthetic pairing derived different relay authorization".into());
    }
    let auth = Auth::token(*blake3::hash(d_token.as_bytes()).as_bytes());
    drop(d_token);
    drop(c_token);
    let (d_node, mut d_events) = node()?;
    let (c_node, mut c_events) = node()?;
    let (r_node, mut r_events) = node()?;
    let (address, _listener) = r_node.listen().await?;
    let _dm = d_node.spawn_maintenance();
    let _cm = c_node.spawn_maintenance();
    let _rm = r_node.spawn_maintenance();
    d_node.dial(address).await?;
    c_node.dial(address).await?;
    if d_node.wait_for_peers(1, WAIT).await != 1
        || c_node.wait_for_peers(1, WAIT).await != 1
        || r_node.wait_for_peers(2, WAIT).await != 2
    {
        return Err("three-node handshake not complete".into());
    }
    memory(&mut device, &key, "device-one", NOW + 2)?;
    let mut sealed = true;
    let first = device.push_frame()?.ok_or("missing initial GSP push")?;
    let reply1 = {
        let mut link = Link {
            client: &d_node,
            events: &mut d_events,
            relay_node: &r_node,
            relay_events: &mut r_events,
            auth: &auth,
        };
        link.exchange(&relay, first.clone(), &mut sealed).await?
    };
    // Actual directory reopening after accepted push; intentionally don't apply first ACK.
    drop(relay);
    relay = Relay::new(
        Config::default(),
        DirStore::open(&relay_dir, Fsync::Always)?,
    )?;
    let reply2 = {
        let mut link = Link {
            client: &d_node,
            events: &mut d_events,
            relay_node: &r_node,
            relay_events: &mut r_events,
            auth: &auth,
        };
        link.exchange(&relay, first, &mut sealed).await?
    };
    let ack_equal = reply1 == reply2;
    device.accept_ack(&frame_bytes(&reply2)?)?;
    for i in 0..2 {
        {
            let mut link = Link {
                client: &d_node,
                events: &mut d_events,
                relay_node: &r_node,
                relay_events: &mut r_events,
                auth: &auth,
            };
            link.sync(&mut device, &relay, NOW + 3 + i, &mut sealed)
                .await?;
        }
        {
            let mut link = Link {
                client: &c_node,
                events: &mut c_events,
                relay_node: &r_node,
                relay_events: &mut r_events,
                auth: &auth,
            };
            link.sync(&mut cloud, &relay, NOW + 3 + i, &mut sealed)
                .await?;
        }
    }
    let first_replication =
        memories(&device, &key)? == memories(&cloud, &key)? && memories(&cloud, &key)?.len() == 1;
    memory(&mut cloud, &key, "cloud-two", NOW + 20)?;
    for i in 0..2 {
        {
            let mut link = Link {
                client: &c_node,
                events: &mut c_events,
                relay_node: &r_node,
                relay_events: &mut r_events,
                auth: &auth,
            };
            link.sync(&mut cloud, &relay, NOW + 21 + i, &mut sealed)
                .await?;
        }
        {
            let mut link = Link {
                client: &d_node,
                events: &mut d_events,
                relay_node: &r_node,
                relay_events: &mut r_events,
                auth: &auth,
            };
            link.sync(&mut device, &relay, NOW + 21 + i, &mut sealed)
                .await?;
        }
    }
    // Atomic graph+replica serialization and reload (synthetic local memory, not encrypted device storage).
    device = SyncedDb::from_bytes(&device.to_bytes()?)?;
    cloud = SyncedDb::from_bytes(&cloud.to_bytes()?)?;
    let d = memories(&device, &key)?;
    let c = memories(&cloud, &key)?;
    let d_status = clean(&device)?;
    let c_status = clean(&cloud)?;
    let disk_sealed = marker_absent_in_dir(&relay_dir)?;
    let passed = ack_equal
        && first_replication
        && d == c
        && d.len() == 2
        && d_status["clean"] == true
        && c_status["clean"] == true
        && sealed
        && disk_sealed;
    Ok(
        json!({"experiment":"BL-010-stage3","passed":passed,"three_signed_ntl_nodes_connected":true,"real_gsp_relay":"DirStore Fsync::Always","relay_reopened_and_duplicate_ack_equal":ack_equal,"first_cell_replicated":first_replication,"device_cells":d.len(),"cloud_cells":c.len(),"snapshot_reopened_signed_bytes_match":d==c,"device_status":d_status,"cloud_status":c_status,"plaintext_marker_absent_in_frames":sealed,"plaintext_marker_absent_in_relay_files":disk_sealed,"limitations":["fixture token authorized out of band","no production GSPN auth","clean core reopen not abrupt power loss","no WAN or real devices","synthetic data only; no key material logged"]}),
    )
}
#[tokio::main]
async fn main() -> Fallible<()> {
    let result = match probe().await {
        Ok(v) => v,
        Err(e) => json!({"experiment":"BL-010-stage3","passed":false,"error":e.to_string()}),
    };
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
