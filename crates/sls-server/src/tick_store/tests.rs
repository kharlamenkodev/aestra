use super::{StreamedTicks, TickRejection, TickStore};
use crate::Failure;
use crate::workload::FrameContract;
use serde_json::{Value, json};
use std::io::Write;
use std::path::PathBuf;

struct StoreSpace {
    prefix: &'static str,
}

impl StoreSpace {
    fn new() -> Self {
        Self {
            prefix: "sls tick store ",
        }
    }
    fn acquire(&self) -> Result<AcquiredStore, Failure> {
        let space = tempfile::Builder::new().prefix(self.prefix).tempdir()?;
        Ok(AcquiredStore {
            path: space.path().join("job.ticks"),
            space,
        })
    }
}

struct AcquiredStore {
    path: PathBuf,
    space: tempfile::TempDir,
}

impl AcquiredStore {
    fn store(&self) -> TickStore<'_> {
        TickStore::new(&self.path)
    }
    fn append(&self, tick: &Value) {
        let mut appender = self.store().appender().expect("open appender");
        appender.append(tick).expect("append tick");
    }
    fn seed(&self) {
        self.append(&frame(100.0));
        self.append(&frame(100.005));
    }
    fn seeded(&self) -> TickStore<'_> {
        self.seed();
        self.store()
    }
    fn frames(&self) -> Result<Vec<Value>, Failure> {
        self.store().reader()?.collect::<Result<Vec<_>, _>>()
    }
    fn full_device_pending(&self) -> PathBuf {
        let pending = self.space.path().join("full.pending");
        std::os::unix::fs::symlink("/dev/full", &pending).expect("create full-device symlink");
        pending
    }
    fn corrupt(&self) -> Result<(), Failure> {
        std::fs::OpenOptions::new()
            .append(true)
            .open(&self.path)?
            .write_all(b"{broken\n")?;
        Ok(())
    }
}

fn frame(position: f64) -> Value {
    json!({"ue":{"position_m":[position,0.0,1.5],
        "orientation":{"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0}}})
}

fn nodes() -> Value {
    json!({"gnb":{"position_m":[0.0,0.0,25.0]},"ue":{}})
}

fn streamed(pending: PathBuf, declared: u64) -> StreamedTicks {
    StreamedTicks::new(pending, FrameContract::new(&nodes()), declared)
}

fn two_line_body() -> String {
    format!(
        "{}\n{}\n",
        serde_json::to_string(&frame(100.0)).expect("serialize tick"),
        serde_json::to_string(&frame(100.005)).expect("serialize tick")
    )
}

#[test]
fn appends_and_reads_ticks_in_order() {
    let space = StoreSpace::new().acquire().expect("acquire store space");
    space.seed();
    assert_eq!(
        space.frames().expect("read ticks"),
        vec![frame(100.0), frame(100.005)],
        "the store must return every appended tick in append order"
    );
}

#[test]
fn rejects_a_malformed_tick_line() {
    let space = StoreSpace::new().acquire().expect("acquire store space");
    space.seed();
    space.corrupt().expect("append malformed line");
    let store = space.store();
    let items = store.reader().expect("open reader").collect::<Vec<_>>();
    assert!(
        matches!(items.as_slice(), [Ok(_), Ok(_), Err(_)]),
        "a malformed tick line must surface a parse failure in line order; observed {items:?}"
    );
}

#[test]
fn reads_ticks_one_at_a_time_without_holding_the_whole_stream() {
    let space = StoreSpace::new().acquire().expect("acquire store space");
    let store = space.seeded();
    let mut lines = store.reader().expect("open reader");
    let first = lines.next().expect("first tick").expect("first parses");
    space.append(&frame(200.0));
    let rest = lines.collect::<Result<Vec<_>, _>>().expect("read rest");
    assert_eq!(
        (first, rest),
        (frame(100.0), vec![frame(100.005), frame(200.0)]),
        "a reader must observe appends that happen after it opened, one tick at a time"
    );
}

#[test]
fn admits_a_stream_matching_its_declared_count() {
    let space = StoreSpace::new().acquire().expect("acquire store space");
    let pending = space.space.path().join("stream.pending");
    let admitted = streamed(pending, 2).accept(&mut std::io::Cursor::new(two_line_body()));
    assert_eq!(
        admitted.expect("admit the stream"),
        2,
        "a stream whose line count matches the declared count must be admitted"
    );
}

#[test]
fn rejects_a_stream_whose_count_differs_from_the_declared() {
    let space = StoreSpace::new().acquire().expect("acquire store space");
    let pending = space.space.path().join("stream.pending");
    let body = format!(
        "{}\n",
        serde_json::to_string(&frame(100.0)).expect("serialize tick")
    );
    let outcome = streamed(pending.clone(), 2).accept(&mut std::io::Cursor::new(body));
    assert!(
        matches!(outcome, Err(TickRejection::Invalid(_))) && !pending.exists(),
        "a short stream must be rejected and its pending store discarded; observed {outcome:?}"
    );
}

fn one_line_body() -> String {
    format!(
        "{}\n",
        serde_json::to_string(&frame(100.0)).expect("serialize tick")
    )
}

#[test]
fn classifies_a_store_write_failure_as_storage() {
    let space = StoreSpace::new().acquire().expect("acquire store space");
    let outcome =
        streamed(space.full_device_pending(), 1).accept(&mut std::io::Cursor::new(one_line_body()));
    assert!(
        matches!(outcome, Err(TickRejection::Storage(_))),
        "a store write failure must classify as storage, not client validation; observed {outcome:?}"
    );
}

#[test]
fn publishes_a_pending_store_by_rename() {
    let space = StoreSpace::new().acquire().expect("acquire store space");
    let pending = space.space.path().join("done.pending");
    let mut appender = TickStore::new(&pending).appender().expect("open appender");
    appender.append(&frame(100.0)).expect("append tick");
    appender.sync().expect("sync store");
    space.store().publish(&pending).expect("publish store");
    assert_eq!(
        space.frames().expect("read published ticks"),
        vec![frame(100.0)],
        "a published pending store must become readable at the store path"
    );
}
