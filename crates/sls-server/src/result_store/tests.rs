use super::{ResultRows, ResultStore};
use crate::Failure;
use serde_json::{Value, json};
use std::io::Write;
use std::path::PathBuf;

struct StoreSpace {
    prefix: &'static str,
}

impl StoreSpace {
    fn new() -> Self {
        Self {
            prefix: "sls result store ",
        }
    }
    fn acquire(&self) -> Result<AcquiredStore, Failure> {
        let space = tempfile::Builder::new().prefix(self.prefix).tempdir()?;
        Ok(AcquiredStore {
            path: space.path().join("job.result"),
            _space: space,
        })
    }
}

struct AcquiredStore {
    path: PathBuf,
    _space: tempfile::TempDir,
}

impl AcquiredStore {
    fn store(&self) -> ResultStore<'_> {
        ResultStore::new(&self.path)
    }
    fn append(&self, row: &Value) {
        let mut appender = self.store().appender().expect("open appender");
        appender.append(row).expect("append row");
    }
    fn seed(&self) {
        self.append(&row(0));
        self.append(&row(1));
    }
    fn seeded(&self) -> ResultStore<'_> {
        self.seed();
        self.store()
    }
    fn rows(&self) -> Result<Vec<Value>, Failure> {
        self.store().reader()?.collect::<Result<Vec<_>, _>>()
    }
    fn corrupt(&self) -> Result<(), Failure> {
        std::fs::OpenOptions::new()
            .append(true)
            .open(&self.path)?
            .write_all(b"{broken\n")?;
        Ok(())
    }
}

fn row(tick: u64) -> Value {
    json!({"tick":tick,"t_s":0.0005 * tick as f64})
}

#[test]
fn appends_and_reads_rows_in_order() {
    let space = StoreSpace::new().acquire().expect("acquire store space");
    space.seed();
    assert_eq!(
        space.rows().expect("read rows"),
        vec![row(0), row(1)],
        "the store must return every appended row in append order"
    );
}

#[test]
fn rejects_a_malformed_row_line() {
    let space = StoreSpace::new().acquire().expect("acquire store space");
    space.seed();
    space.corrupt().expect("append malformed line");
    let items = ResultRows::open(&space.path)
        .expect("open reader")
        .collect::<Vec<_>>();
    assert!(
        matches!(items.as_slice(), [Ok(_), Ok(_), Err(_)]),
        "a malformed row line must surface a parse failure in line order; observed {items:?}"
    );
}

#[test]
fn reads_rows_one_at_a_time_without_buffering() {
    let space = StoreSpace::new().acquire().expect("acquire store space");
    let store = space.seeded();
    let mut lines = store.reader().expect("open reader");
    let first = lines.next().expect("first row").expect("first parses");
    space.append(&row(2));
    let rest = lines.collect::<Result<Vec<_>, _>>().expect("read rest");
    assert_eq!(
        (first, rest),
        (row(0), vec![row(1), row(2)]),
        "a reader must observe appends that happen after it opened, one row at a time"
    );
}

#[test]
fn discards_an_absent_store_without_error() {
    let space = StoreSpace::new().acquire().expect("acquire store space");
    space.store().discard().expect("discard absent store");
    assert!(
        !space.path.exists(),
        "discarding must tolerate a store that was never written"
    );
}

#[test]
fn reports_a_discard_failure() {
    let space = StoreSpace::new().acquire().expect("acquire store space");
    std::fs::create_dir(&space.path).expect("occupy the store path");
    let outcome = space.store().discard();
    assert!(
        outcome.is_err(),
        "discarding a path that cannot be removed must fail; observed {outcome:?}"
    );
}
