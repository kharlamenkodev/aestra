use super::{Delivery, Failure, StreamedBody};
use std::io::Read;

fn damaged_body() -> StreamedBody {
    let rows: Vec<Result<Vec<u8>, Failure>> =
        vec![Ok(b"[1]".to_vec()), Err("damaged store row".into())];
    StreamedBody::new(
        b"[".to_vec(),
        Box::new(rows.into_iter()),
        b",",
        b"]".to_vec(),
    )
}

#[test]
fn serves_prefix_and_rows_until_the_store_yields_them() {
    let mut body = damaged_body();
    let mut prefix = [0u8; 1];
    let mut row = [0u8; 3];
    body.read_exact(&mut prefix).expect("read the prefix byte");
    body.read_exact(&mut row).expect("read the first row");
    assert_eq!(
        (prefix[0], row),
        (b'[', *b"[1]"),
        "the body must emit the prefix and the first row bytes in order"
    );
}

#[test]
fn surfaces_a_row_failure_instead_of_fabricating_bytes() {
    let mut body = damaged_body();
    let mut read = Vec::new();
    let outcome = body.read_to_end(&mut read);
    assert!(
        matches!(&outcome, Err(cause) if cause.to_string().contains("damaged store row")),
        "a failed row must abort the body with its cause; observed {outcome:?}"
    );
}

#[test]
fn classifies_a_mid_body_fault_as_connection_local() {
    let cause: Failure = "damaged store row".into();
    let outcome = Delivery::of(Err(std::io::Error::new(
        std::io::ErrorKind::InvalidData,
        cause,
    )));
    assert!(
        matches!(&outcome, Ok(Delivery::BodyFault(_))),
        "a mid-body row fault must classify as connection-local, not a service fault; observed {outcome:?}"
    );
}
