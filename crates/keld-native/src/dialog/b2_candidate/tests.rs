use super::*;
use frame::{MAX_FRAME, Meta, decode, derivative_name, encode};
use keld_ipc::window::{WindowGeneration, WindowId};
use std::{fs, path::Path};

const XML: &[u8] = b"<mxGraphModel><root/></mxGraphModel>";
fn accepted(s: &str) -> bool {
    s.as_bytes() == XML
}
const NONCE: [u8; 40] = *b"1234567890123456789012345678901234567890";

fn meta() -> Meta<'static> {
    Meta {
        base: "sample.drawio",
        nonce: NONCE,
        generation: [0x47; 16],
        operation: [0x4f; 16],
        revision: 1,
    }
}

fn fixture() -> PathBuf {
    let root = PathBuf::from("/private/tmp");
    let mut nonce = [0; 16];
    getrandom::fill(&mut nonce).unwrap();
    let dir = root.join(format!("keld-b2-inspector-fixture-{}", hex(&nonce)));
    fs::create_dir(&dir).unwrap();
    dir
}
fn observed_owner() -> OwnerObservation {
    OwnerObservation {
        window: WindowRef {
            id: WindowId(5),
            incarnation: WindowGeneration(6),
        },
        navigation: 7,
        generation: [8; 16],
    }
}
fn fixture_session(observed: OwnerObservation) -> (Machine, Owner) {
    let mut machine = Machine::new().expect("bounded native fixture session");
    let owner = machine.admit(observed).expect("modeled admission");
    (machine, owner)
}
fn key(owner: Owner, purpose: Purpose, sequence: u64) -> Key {
    Key {
        owner,
        operation: [u8::try_from(sequence).expect("bounded fixture sequence"); 16],
        sequence,
        purpose,
    }
}
fn fixture_key(purpose: Purpose, sequence: u64) -> (Machine, Key) {
    let (machine, owner) = fixture_session(observed_owner());
    (machine, key(owner, purpose, sequence))
}
fn new_session_for(key: Key) -> (Machine, Key) {
    let (machine, owner) = fixture_session(key.owner.observation());
    (machine, Key { owner, ..key })
}
fn start(m: &mut Machine, k: Key, hint: &Path, now: Instant, payload: Option<Vec<u8>>) -> Stamp {
    let picker = m
        .begin(k, 1, CorrelationId(10), now, now + DEADLINE, payload)
        .unwrap();
    assert!(!m.capture_discovery(k, now));
    assert!(!m.inspect_open(k, now));
    assert!(m.picker_drained(picker, Discovery::Hint(hint.into()), now));
    assert!(m.capture_discovery(k, now));
    picker
}
fn show(m: &mut Machine, nonce: u64, now: Instant) -> Review {
    m.review(
        nonce,
        CorrelationId(u32::try_from(nonce).expect("bounded fixture nonce") + 10),
        now,
    )
    .unwrap()
}

#[test]
fn exact_frame_matches_independent_golden_and_strict_layout() {
    // Independent Python struct.pack/hashlib golden fixed in evidence.
    const GOLDEN_HEX: &str = "4b454c444232443131323334353637383930313233343536373839303132333435363738393031323334353637383930000d73616d706c652e64726177696f474747474747474747474747474747474f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f0000000000000001000000244df78bc37cb85a28f49a41e3eab09d493e8c605db8e82fffd21f140dff05e27c3c6d7847726170684d6f64656c3e3c726f6f742f3e3c2f6d7847726170684d6f64656c3e4b454c44454e4431f6b8fddcabb6b8e32330f96f2ea0cbb8010438914783315aa7ac74d2a2663143";
    let m = meta();
    let name = derivative_name(m.base, &m.nonce).unwrap();
    assert_eq!(
        name,
        ".$sample.drawio_1234567890123456789012345678901234567890.dtmp"
    );
    let frame = encode(m, XML, accepted).unwrap();

    assert_eq!(hex(&frame), GOLDEN_HEX);
    assert_eq!(frame.len(), 166 + m.base.len() + XML.len());
    assert_eq!(
        decode(&frame, m.base, &name, accepted).unwrap().payload,
        XML
    );
    assert_eq!(decode(&frame, m.base, &name, accepted).unwrap().meta, m);
    assert!(decode(&frame, m.base, &name, |_| false).is_none());
    assert!(decode(&frame, "Sample.drawio", &name, accepted).is_none());
    assert!(
        decode(
            &frame,
            m.base,
            &name.replace("1234567890", "2234567890"),
            accepted
        )
        .is_none()
    );
    for cut in 0..frame.len() {
        assert!(decode(&frame[..cut], m.base, &name, accepted).is_none());
    }
    for offset in 0..frame.len() {
        let mut mutated = frame.clone();
        mutated[offset] ^= 1;
        assert!(
            decode(&mutated, m.base, &name, accepted).is_none(),
            "offset {offset}"
        );
    }
    let mut trailing = frame.clone();
    trailing.push(0);
    assert!(decode(&trailing, m.base, &name, accepted).is_none());
}
#[test]
fn frame_bounds_and_semantic_gate() {
    let mut m = meta();
    m.revision = 0;
    assert!(encode(m, XML, accepted).is_none());
    m.revision = 1u64 << 53;
    assert!(encode(m, XML, accepted).is_none());
    m.revision = (1u64 << 53) - 1;
    assert!(encode(m, XML, accepted).is_some());
    m.nonce[0] = b'0';
    assert!(encode(m, XML, accepted).is_none());
    assert!(encode(meta(), &[0xff], |_| true).is_none());
    assert!(encode(meta(), b"", |_| true).is_none());
    assert!(encode(meta(), XML, |_| false).is_none());
    let large = vec![b'x'; MAX_PAYLOAD];
    let bytes = encode(meta(), &large, |_| true).unwrap();
    assert!(bytes.len() <= MAX_FRAME);
    assert_eq!(
        decode(
            &bytes,
            meta().base,
            &derivative_name(meta().base, &NONCE).unwrap(),
            |_| true
        )
        .unwrap()
        .payload
        .len(),
        MAX_PAYLOAD
    );
    let too_large = vec![b'x'; MAX_PAYLOAD + 1];
    assert!(encode(meta(), &too_large, |_| true).is_none());
    assert!(derivative_name(&"a".repeat(208), &NONCE).is_none());
}
#[test]
fn three_event_open_immutable_bytes_and_exact_page_correlation() {
    let dir = fixture();
    let file = dir.join("sample.drawio");
    let mut bytes = b"<mxGraphModel><root/><!--".to_vec();
    bytes.resize(PAGE_BYTES + 1, b'x');
    bytes.extend_from_slice(b"--></mxGraphModel>");
    fs::write(&file, &bytes).unwrap();
    let now = Instant::now();
    let (mut m, k) = fixture_key(Purpose::Open, 1);
    let picker = start(&mut m, k, &file, now, None);
    assert_eq!(m.stage, Stage::Object);
    assert!(m.bytes.is_none()); // first event never reads file contents
    assert!(m.take_open(k, now, |_| true).is_none());
    assert!(!m.picker_drained(picker, Discovery::Hint(file.clone()), now));
    let object = show(&mut m, 2, now);
    assert!(object.body.contains("No file contents have been read yet"));
    assert!(!object.body.contains("\\x3c\\x78"));
    assert_eq!(object.labels(), ["Cancel", "Inspect this captured file"]);
    let mut bad = object.stamp;
    bad.correlation = CorrelationId(99);
    assert!(!m.review_drained(bad, Choice::Confirm, now));
    bad = object.stamp;
    bad.key.operation = [99; 16];
    assert!(!m.review_drained(bad, Choice::Confirm, now));
    bad = object.stamp;
    bad.key.owner.attachment.ordinal += 1;
    assert!(!m.review_drained(bad, Choice::Confirm, now));
    bad = object.stamp;
    bad.key.owner.window.incarnation.0 += 1;
    assert!(!m.review_drained(bad, Choice::Confirm, now));
    bad = object.stamp;
    bad.key.owner.navigation += 1;
    assert!(!m.review_drained(bad, Choice::Confirm, now));
    bad = object.stamp;
    bad.key.owner.generation[0] ^= 1;
    assert!(!m.review_drained(bad, Choice::Confirm, now));
    bad = object.stamp;
    bad.key.owner.attachment.session ^= 1;
    assert!(!m.review_drained(bad, Choice::Confirm, now));
    bad = object.stamp;
    bad.presentation[0] ^= 1;
    assert!(!m.review_drained(bad, Choice::Confirm, now));
    assert!(m.bytes.is_none());
    assert!(m.review_drained(object.stamp, Choice::Confirm, now));
    assert!(m.bytes.is_none());
    assert_eq!(m.inspection_reads, 0);
    assert!(m.inspect_open(k, now));
    assert!(!m.inspect_open(k, now));
    assert_eq!(m.inspection_reads, 1);
    assert_eq!(m.bytes.as_deref(), Some(bytes.as_slice()));
    assert!(m.take_open(k, now, |_| true).is_none());
    let p0 = show(&mut m, 3, now);
    assert_eq!(
        p0.labels(),
        ["Cancel", "Next page", "Open these captured bytes"]
    );
    assert!(p0.body.contains("\\x3c\\x6d\\x78\\x47\\x72\\x61\\x70\\x68"));
    assert!(
        p0.body
            .bytes()
            .all(|b| b == b'\n' || (0x20..=0x7e).contains(&b))
    );
    assert!(m.review(4, CorrelationId(21), now).is_none()); // one sheet at a time
    assert!(m.review_drained(p0.stamp, Choice::Next, now));
    let p1 = show(&mut m, 4, now);
    assert_eq!(
        p1.labels(),
        ["Cancel", "Previous page", "Open these captured bytes"]
    );
    assert!(!m.review_drained(p0.stamp, Choice::Confirm, now));
    assert!(p1.body.contains("Page 2/2"));
    assert!(p1.body.contains(&format!("offsets 4096..{}", bytes.len())));
    // External content change on same object cannot replace displayed buffer.
    fs::write(&file, b"changed").unwrap();
    assert!(m.review_drained(p1.stamp, Choice::Confirm, now));
    assert_eq!(
        m.take_open(k, now, |value| value.as_bytes() == bytes)
            .unwrap(),
        bytes
    );
    assert!(m.take_open(k, now, |_| true).is_none());
    assert!(
        m.begin(k, 5, CorrelationId(15), now, now + DEADLINE, None)
            .is_none()
    );
}
#[test]
fn object_cancel_timeout_and_substitution_are_pre_read() {
    let dir = fixture();
    let file = dir.join("sample.drawio");
    fs::write(&file, XML).unwrap();
    let now = Instant::now();
    let (mut m, k) = fixture_key(Purpose::Open, 1);
    start(&mut m, k, &file, now, None);
    let view = show(&mut m, 2, now);
    assert!(!m.review_drained(view.stamp, Choice::Cancel, now));
    assert!(m.capture.is_none() && m.bytes.is_none());
    assert_eq!(m.stage, Stage::Revoked);
    let (mut m, k) = fixture_key(Purpose::Open, 2);
    start(&mut m, k, &file, now, None);
    let view = show(&mut m, 2, now);
    fs::rename(&file, dir.join("previous")).unwrap();
    fs::write(&file, b"substituted").unwrap();
    assert!(!m.review_drained(view.stamp, Choice::Confirm, now));
    assert!(m.bytes.is_none() && m.capture.is_none());
    let (mut m, k) = new_session_for(k);
    start(&mut m, k, &file, now, None);
    let view = show(&mut m, 2, now);
    assert!(!m.review_drained(view.stamp, Choice::Confirm, now + DEADLINE));
    assert!(m.capture.is_none() && m.bytes.is_none());
}
#[test]
fn fresh_save_requires_actual_confirmation_and_refuses_collision() {
    let dir = fixture();
    let new = dir.join("new.drawio");
    let now = Instant::now();
    let (mut m, k) = fixture_key(Purpose::Fresh, 1);
    start(&mut m, k, &new, now, Some(XML.to_vec()));
    assert!(!new.exists());
    assert!(m.take_fresh(k, now).is_none());
    let view = show(&mut m, 2, now);
    assert!(view.body.contains("Existing files will not be overwritten"));
    assert!(m.review_drained(view.stamp, Choice::Confirm, now));
    let work = m.take_fresh(k, now).unwrap();
    assert!(!new.exists());
    assert!(m.take_fresh(k, now).is_none());
    let mut terminal = m.execute_fresh(work, now, || {}).unwrap();
    assert_eq!(terminal.effect, Effect::Observed);
    let mut forged = FreshTerminal {
        stamp: Some(Stamp {
            correlation: CorrelationId(999),
            ..terminal.stamp.expect("unconsumed receipt")
        }),
        effect: Effect::Observed,
    };
    assert!(!m.complete_fresh(&mut forged, now));
    assert!(m.complete_fresh(&mut terminal, now));
    assert!(!m.complete_fresh(&mut terminal, now));
    assert!(terminal.stamp.is_none());
    assert_eq!(fs::read(&new).unwrap(), XML);
    let path = dir.join("collision.drawio");
    let (mut m, k) = fixture_key(Purpose::Fresh, 2);
    start(&mut m, k, &path, now, Some(XML.to_vec()));
    let view = show(&mut m, 2, now);
    assert!(m.review_drained(view.stamp, Choice::Confirm, now));
    let work = m.take_fresh(k, now).unwrap();
    fs::write(&path, b"outside").unwrap();
    let mut terminal = m.execute_fresh(work, now, || {}).unwrap();
    assert_eq!(terminal.effect, Effect::RefusedBeforeMutation);
    assert!(m.complete_fresh(&mut terminal, now));
    assert_eq!(fs::read(&path).unwrap(), b"outside");
}
#[test]
fn fresh_directory_rename_and_owner_revocation_preserve_namespace() {
    let root = fixture();
    let dir = root.join("selected");
    fs::create_dir(&dir).unwrap();
    let file = dir.join("new.drawio");
    let now = Instant::now();
    let (mut m, k) = fixture_key(Purpose::Fresh, 1);
    start(&mut m, k, &file, now, Some(XML.to_vec()));
    let review = show(&mut m, 2, now);
    fs::rename(&dir, root.join("moved")).unwrap();
    fs::create_dir(&dir).unwrap();
    assert!(!m.review_drained(review.stamp, Choice::Confirm, now));
    assert!(!file.exists() && !root.join("moved/new.drawio").exists());
    let (mut m, k) = new_session_for(k);
    start(&mut m, k, &file, now, Some(XML.to_vec()));
    let review = show(&mut m, 2, now);
    assert!(m.review_drained(review.stamp, Choice::Confirm, now));
    assert!(m.retire_attachment(k.owner));
    assert!(m.take_fresh(k, now).is_none());
    assert!(!file.exists());
    let (mut m, k) = new_session_for(k);
    start(&mut m, k, &file, now, Some(XML.to_vec()));
    let review = show(&mut m, 2, now);
    assert!(m.review_drained(review.stamp, Choice::Confirm, now));
    let owned = m.take_fresh(k, now).unwrap();
    let mut terminal = FreshTerminal {
        stamp: Some(owned.stamp),
        effect: Effect::Observed,
    };
    m.timeout(now + DEADLINE);
    assert_eq!(m.stage, Stage::Fenced);
    assert!(!m.complete_fresh(&mut terminal, now + DEADLINE));
    assert!(owned.capture.close());
    assert!(
        m.begin(
            key(k.owner, Purpose::Fresh, 2),
            3,
            CorrelationId(13),
            now,
            now + DEADLINE,
            Some(XML.to_vec())
        )
        .is_none()
    );
}
#[test]
fn exact_framed_snapshot_fixture_uses_safe_close_and_preserves_collision() {
    let dir = fixture();
    let base = dir.join("sample.drawio");
    fs::write(&base, XML).unwrap();
    // Disposable fixture only: no live derivative authorization.
    let cap = Capture::from_hint(&base, true).unwrap();
    let m = meta();
    let leaf = derivative_name(m.base, &m.nonce).unwrap();
    let frame = encode(m, XML, accepted).unwrap();
    assert_eq!(
        cap.publish_frame_fixture("arbitrary", &frame, accepted),
        Effect::RefusedBeforeMutation
    );
    assert_eq!(
        cap.publish_frame_fixture(&leaf, &frame, |_| false),
        Effect::RefusedBeforeMutation
    );
    assert_eq!(
        cap.publish_frame_fixture(&leaf, &frame, accepted),
        Effect::Observed
    );
    assert_eq!(fs::read(dir.join(&leaf)).unwrap(), frame);
    assert_eq!(
        cap.publish_frame_fixture(&leaf, &frame, accepted),
        Effect::RefusedBeforeMutation
    );
    assert_eq!(fs::read(dir.join(&leaf)).unwrap(), frame);
    assert_eq!(fs::read(base).unwrap(), XML);
    assert!(cap.close());
}
#[test]
fn preview_and_owner_bounds() {
    let bytes = vec![0xff; MAX_PAYLOAD];
    assert_eq!(page_count(&bytes), 2048);
    assert!(page_text(&bytes, 2048, digest(&bytes)).is_none());
    let last = page_text(&bytes, 2047, digest(&bytes)).unwrap();
    assert!(last.len() <= MAX_PAGE_TEXT);
    assert!(
        last.bytes()
            .all(|b| b == b'\n' || (0x20..=0x7e).contains(&b))
    );
    assert_eq!(escaped("a\n\u{202e}"), "a\\n\\u{202e}");
    let controls = b"<xml>\x00\x1bX";
    assert!(
        page_text(controls, 0, digest(controls))
            .unwrap()
            .contains("\\x3c\\x78\\x6d\\x6c\\x3e\\x00\\x1b\\x58")
    );
    let now = Instant::now();
    let (mut m, k) = fixture_key(Purpose::Open, 1);
    assert!(
        m.begin(k, 0, CorrelationId(1), now, now + DEADLINE, None)
            .is_none()
    );
    assert!(
        m.begin(k, 1, CorrelationId(0), now, now + DEADLINE, None)
            .is_none()
    );
    assert!(
        m.begin(
            k,
            1,
            CorrelationId(1),
            now,
            now + DEADLINE + Duration::from_secs(1),
            None
        )
        .is_none()
    );
    assert!(m.begin(k, 1, CorrelationId(1), now, now, None).is_none());
    assert!(
        m.begin(k, 1, CorrelationId(1), now, now + DEADLINE, None)
            .is_some()
    );
    assert!(
        m.begin(k, 2, CorrelationId(2), now, now + DEADLINE, None)
            .is_none()
    );
    m.pending = None;
    m.sheets = MAX_NATIVE_SHEETS;
    assert!(m.stamp(2, CorrelationId(2), [0; 32]).is_none());
}

#[test]
fn w9_object_drift_after_confirm_and_navigation_prevent_inspection() {
    let dir = fixture();
    let file = dir.join("sample.drawio");
    fs::write(&file, XML).unwrap();
    let now = Instant::now();
    for seq in [1, 2, 3] {
        let (mut m, k) = fixture_key(Purpose::Open, seq);
        start(&mut m, k, &file, now, None);
        let view = show(&mut m, 2, now);
        assert!(m.review_drained(view.stamp, Choice::Confirm, now));
        assert_eq!(m.stage, Stage::InspectReady);
        assert!(m.bytes.is_none() && m.inspection_reads == 0);
        if seq == 1 {
            assert!(m.retire_attachment(k.owner));
        } else if seq == 2 {
            // Size/owner metadata displayed before consent must remain current.
            fs::write(&file, b"new different size").unwrap();
        } else {
            fs::rename(&file, dir.join("prior")).unwrap();
            fs::write(&file, XML).unwrap();
        }
        assert!(!m.inspect_open(k, now));
        assert_eq!(m.inspection_reads, 0);
        assert!(m.capture.is_none() && m.bytes.is_none());
        fs::write(&file, XML).unwrap();
    }
}
#[test]
fn w9_final_witness_rejects_observed_content_and_alias_changes() {
    let dir = fixture();
    let now = Instant::now();
    fs::write(dir.join("prior.drawio"), b"preserved").unwrap();
    for (seq, alias) in [(1, false), (2, true)] {
        let path = dir.join(format!("new-{seq}.drawio"));
        let (mut m, k) = fixture_key(Purpose::Fresh, seq);
        start(&mut m, k, &path, now, Some(XML.to_vec()));
        let view = show(&mut m, 2, now);
        assert!(m.review_drained(view.stamp, Choice::Confirm, now));
        let work = m.take_fresh(k, now).unwrap();
        let alias_path = dir.join("late-alias");
        let mut terminal = m
            .execute_fresh(work, now, || {
                if alias {
                    fs::hard_link(&path, &alias_path).unwrap();
                } else {
                    fs::write(&path, b"changed after first readback").unwrap();
                }
            })
            .unwrap();
        assert_eq!(terminal.effect, Effect::Unknown);
        assert!(m.complete_fresh(&mut terminal, now));
        assert_eq!(m.stage, Stage::Fenced);
        assert_eq!(fs::read(dir.join("prior.drawio")).unwrap(), b"preserved");
        if alias {
            assert_eq!(fs::read(alias_path).unwrap(), XML);
        }
    }
}

#[test]
fn revoked_transferred_work_does_not_start_fresh_effect() {
    let dir = fixture();
    let file = dir.join("new.drawio");
    let now = Instant::now();
    let (mut m, k) = fixture_key(Purpose::Fresh, 1);
    start(&mut m, k, &file, now, Some(XML.to_vec()));
    let view = show(&mut m, 2, now);
    assert!(m.review_drained(view.stamp, Choice::Confirm, now));
    let work = m.take_fresh(k, now).unwrap();
    assert!(m.retire_attachment(k.owner));
    assert!(
        m.execute_fresh(work, now, || panic!("must not execute"))
            .is_none()
    );
    assert_eq!(m.stage, Stage::Fenced);
    assert!(!file.exists());
}

#[test]
fn w9_independent_cross_language_frame_vector() {
    let m = Meta {
        base: "plan.drawio",
        nonce: *b"1000000000000000000000000000000000000000",
        generation: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
        operation: [
            16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
        ],
        revision: 0x0102_0304_0506,
    };
    let frame = encode(m, XML, accepted).unwrap();
    assert_eq!(
        hex(&frame),
        "4b454c444232443131303030303030303030303030303030303030303030303030303030303030303030303030303030000b706c616e2e64726177696f000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f0000010203040506000000244df78bc37cb85a28f49a41e3eab09d493e8c605db8e82fffd21f140dff05e27c3c6d7847726170684d6f64656c3e3c726f6f742f3e3c2f6d7847726170684d6f64656c3e4b454c44454e4431b237544c8ac679dcfb9c2823d0586cc294fda7d0b51ca1192762b83dfef4cff2"
    );
    assert_eq!(
        hex(&digest(&frame)),
        "b0d7c6f513476c8a6efae193a62157066144f0735a670c97fdc7c69fcae4ea10"
    );
    let name = derivative_name(m.base, &m.nonce).unwrap();
    assert_eq!(decode(&frame, m.base, &name, accepted).unwrap().meta, m);
}

#[test]
fn open_final_release_requires_explicit_semantic_format_predicate() {
    let dir = fixture();
    let file = dir.join("sample.drawio");
    fs::write(&file, b"not an admitted diagram").unwrap();
    let now = Instant::now();
    let (mut m, k) = fixture_key(Purpose::Open, 1);
    start(&mut m, k, &file, now, None);
    let object = show(&mut m, 2, now);
    assert!(m.review_drained(object.stamp, Choice::Confirm, now));
    assert!(m.inspect_open(k, now));
    let bytes = show(&mut m, 3, now);
    assert!(m.review_drained(bytes.stamp, Choice::Confirm, now));
    assert!(m.take_open(k, now, accepted).is_none());
    assert!(m.capture.is_none() && m.bytes.is_none());
    assert_eq!(m.stage, Stage::Revoked);
}

#[test]
fn w9_retired_native_sheet_blocks_new_owner_until_exact_physical_drain() {
    let dir = fixture();
    let file = dir.join("sample.drawio");
    fs::write(&file, XML).unwrap();
    let now = Instant::now();
    let (mut m, k) = fixture_key(Purpose::Open, 1);
    start(&mut m, k, &file, now, None);
    let view = show(&mut m, 2, now);
    let next_observed = OwnerObservation {
        navigation: 99,
        generation: [9; 16],
        ..k.owner.observation()
    };
    assert!(m.retire_attachment(k.owner));
    assert!(m.admit(next_observed).is_none());
    assert_eq!(m.stage, Stage::Draining);
    assert_eq!(m.pending, Some(view.stamp));
    assert!(m.bytes.is_none());
    assert_eq!(m.inspection_reads, 0);
    assert!(
        m.begin(
            key(k.owner, Purpose::Open, 2),
            3,
            CorrelationId(13),
            now,
            now + DEADLINE,
            None
        )
        .is_none()
    );
    let mut wrong = view.stamp;
    wrong.correlation = CorrelationId(77);
    assert!(!m.review_drained(wrong, Choice::Confirm, now));
    assert_eq!(m.pending, Some(view.stamp));
    assert!(!m.picker_drained(view.stamp, Discovery::Cancel, now));
    assert_eq!(m.pending, Some(view.stamp));
    assert!(!m.review_drained(view.stamp, Choice::Confirm, now));
    assert_eq!(m.stage, Stage::Revoked);
    assert!(m.pending.is_none());
    assert!(m.bytes.is_none());
    assert!(m.settle_attachment_retirement(k.owner));
    let next_owner = m
        .admit(next_observed)
        .expect("new modeled owner after drain");
    let next = key(next_owner, Purpose::Open, 2);
    assert!(
        m.begin(next, 3, CorrelationId(13), now, now + DEADLINE, None)
            .is_some()
    );
}
#[test]
fn w9_overall_deadline_is_sixty_seconds_and_picker_timeout_retains_drain_stamp() {
    assert_eq!(DEADLINE, Duration::from_secs(60));
    let now = Instant::now();
    let (mut m, k) = fixture_key(Purpose::Open, 1);
    assert!(
        m.begin(
            k,
            1,
            CorrelationId(1),
            now,
            now + Duration::from_secs(61),
            None
        )
        .is_none()
    );
    let picker = m
        .begin(k, 1, CorrelationId(1), now, now + DEADLINE, None)
        .unwrap();
    m.timeout(now + DEADLINE);
    assert_eq!(m.stage, Stage::Draining);
    assert_eq!(m.pending, Some(picker));
    let next = key(k.owner, Purpose::Open, 2);
    assert!(
        m.begin(
            next,
            2,
            CorrelationId(2),
            now + DEADLINE,
            now + DEADLINE + DEADLINE,
            None
        )
        .is_none()
    );
    assert!(!m.review_drained(picker, Choice::Cancel, now + DEADLINE));
    assert_eq!(m.pending, Some(picker));
    assert!(!m.picker_drained(picker, Discovery::Cancel, now + DEADLINE));
    assert_eq!(m.stage, Stage::Revoked);
    assert!(m.pending.is_none());
    assert!(
        m.begin(
            next,
            2,
            CorrelationId(2),
            now + DEADLINE,
            now + DEADLINE + DEADLINE,
            None
        )
        .is_some()
    );
}

// Actual disposable continuity tests; native stamps model the current owner,
// while filesystem effects and read-only witnesses are real.
const LINEAGE_A: &[u8] = b"<mxGraphModel><root><mxCell id='A'/></root></mxGraphModel>";
const LINEAGE_B: &[u8] = b"<mxGraphModel><root><mxCell id='B'/></root></mxGraphModel>";
fn lineage_diagram(s: &str) -> bool {
    [LINEAGE_A, LINEAGE_B, XML].contains(&s.as_bytes())
}
fn lineage_owner(n: u8) -> OwnerObservation {
    let mut o = observed_owner();
    o.generation = [n; 16];
    o.navigation = u64::from(n) + 10;
    o.window.incarnation.0 = u64::from(n) + 20;
    o
}
fn lineage_key(o: Owner, purpose: Purpose, sequence: u64) -> Key {
    key(o, purpose, sequence)
}
fn next_correlation(m: &Machine) -> (u64, CorrelationId) {
    let n = m.high_water + 1;
    (n, CorrelationId(u32::try_from(n + 100).unwrap()))
}
fn lineage_start(m: &mut Machine, k: Key, file: &Path, bytes: Option<Vec<u8>>) {
    let now = Instant::now();
    let (nonce, correlation) = next_correlation(m);
    let picker = m
        .begin(k, nonce, correlation, now, now + DEADLINE, bytes)
        .unwrap();
    assert!(m.picker_drained(picker, Discovery::Hint(file.into()), now));
    assert!(m.capture_discovery(k, now));
}
fn lineage_review(m: &mut Machine) -> Review {
    let (nonce, correlation) = next_correlation(m);
    m.review(nonce, correlation, Instant::now()).unwrap()
}
fn lineage_fresh(m: &mut Machine, k: Key, file: &Path) {
    lineage_start(m, k, file, Some(LINEAGE_A.to_vec()));
    let view = lineage_review(m);
    assert!(m.review_drained(view.stamp, Choice::Confirm, Instant::now()));
    let work = m.take_fresh(k, Instant::now()).unwrap();
    let mut terminal = m.execute_fresh(work, Instant::now(), || {}).unwrap();
    assert_eq!(terminal.effect, Effect::Observed);
    assert!(m.ordinary.is_none()); // only exact consumed actual terminal transfers
    assert!(m.complete_fresh(&mut terminal, Instant::now()));
    assert!(m.ordinary.as_ref().unwrap().witness_readonly());
}
fn lineage_open(m: &mut Machine, k: Key, file: &Path) -> Vec<u8> {
    lineage_start(m, k, file, None);
    let object = lineage_review(m);
    assert!(m.review_drained(object.stamp, Choice::Confirm, Instant::now()));
    assert!(m.inspect_open(k, Instant::now()));
    let bytes = lineage_review(m);
    assert!(m.review_drained(bytes.stamp, Choice::Confirm, Instant::now()));
    m.take_open(k, Instant::now(), lineage_diagram).unwrap()
}
fn lineage_save_review(m: &mut Machine, k: Key) -> Option<Review> {
    let now = Instant::now();
    let (n, c) = next_correlation(m);
    m.begin_existing(
        ExistingReviewRequest {
            key: k,
            nonce: n,
            correlation: c,
            now,
            deadline: now + DEADLINE,
            next: LINEAGE_B.to_vec(),
        },
        lineage_diagram,
    )
}
fn lineage_park(m: &mut Machine) {
    let (n, c) = next_correlation(m);
    assert!(m.park_after_native_close(m.current.expect("current attachment"), n, c));
}
fn actual_prior(m: &Machine, dir: &Path) -> (String, Vec<u8>) {
    let leaf = m.ordinary.as_ref().unwrap().prior_leaves().pop().unwrap();
    let bytes = fs::read(dir.join(&leaf)).unwrap();
    (leaf, bytes)
}

#[test]
fn continuous_fresh_native_reopen_save_preserves_independent_frame_and_identity() {
    let dir = fixture();
    let file = dir.join("plan.drawio");
    let first = lineage_owner(31);
    let second = lineage_owner(32);
    let third = lineage_owner(33);
    let (mut m, first) = fixture_session(first);
    lineage_fresh(&mut m, lineage_key(first, Purpose::Fresh, 1), &file);
    let identity = m.ordinary.as_ref().unwrap().identity();
    assert_eq!(m.custody_stats(), (1, 0, 0));
    lineage_park(&mut m);
    assert!(m.ordinary.is_none());
    assert_eq!(m.custody_stats().0, 1);
    assert!(lineage_save_review(&mut m, lineage_key(first, Purpose::Existing, 2)).is_none());
    let second = m
        .admit(second)
        .expect("modeled attachment after exact close");
    assert_eq!(
        lineage_open(&mut m, lineage_key(second, Purpose::Open, 2), &file),
        LINEAGE_A
    );
    assert_eq!(m.ordinary.as_ref().unwrap().identity(), identity);
    let k = lineage_key(second, Purpose::Existing, 3);
    let confirm = lineage_save_review(&mut m, k).unwrap();
    assert_eq!(fs::read(&file).unwrap(), LINEAGE_A);
    assert!(confirm.body.contains("interrupted in-place Save"));
    assert!(
        confirm
            .body
            .contains("external writer can still change or delete")
    );
    assert_eq!(
        confirm.labels(),
        ["Cancel", "Update this retained document"]
    );
    let (leaf, framed) = actual_prior(&m, &dir);
    let prior = decode(&framed, "plan.drawio", &leaf, lineage_diagram).unwrap();
    assert_eq!(prior.payload, LINEAGE_A);
    assert_eq!(prior.meta.generation, second.generation);
    assert_eq!(prior.meta.operation, k.operation);
    assert!(
        m.execute_existing(k, Instant::now(), || panic!("not consented"), false)
            .is_none()
    );
    let mut stale = confirm.stamp;
    stale.key.owner = first;
    assert!(!m.review_drained(stale, Choice::Confirm, Instant::now()));
    assert!(m.review_drained(confirm.stamp, Choice::Confirm, Instant::now()));
    assert_eq!(
        m.execute_existing(k, Instant::now(), || {}, false),
        Some(Effect::Observed)
    );
    assert_eq!(fs::read(&file).unwrap(), LINEAGE_B);
    assert_eq!(fs::read(dir.join(&leaf)).unwrap(), framed);
    assert_eq!(m.ordinary.as_ref().unwrap().identity(), identity);
    assert!(m.ordinary.as_ref().unwrap().witness_readonly());
    assert!(
        m.execute_existing(k, Instant::now(), || panic!("replay"), false)
            .is_none()
    );
    lineage_park(&mut m);
    let third = m
        .admit(third)
        .expect("modeled attachment after exact close");
    assert_eq!(
        lineage_open(&mut m, lineage_key(third, Purpose::Open, 4), &file),
        LINEAGE_B
    );
    assert_eq!(m.ordinary.as_ref().unwrap().identity(), identity);
    assert_eq!(m.custody_stats().1, 1);
    assert!(m.retire_provenance(third));
    assert_eq!(m.custody_stats(), (0, 0, 0));
    assert_eq!(fs::read(dir.join(leaf)).unwrap(), framed);
}

#[test]
fn lineage_native_open_alone_restart_and_substitution_cannot_mint_write_provenance() {
    let dir = fixture();
    let file = dir.join("plan.drawio");
    let first = lineage_owner(34);
    let second = lineage_owner(35);
    let (mut m, first) = fixture_session(first);
    fs::write(&file, LINEAGE_A).unwrap();
    assert_eq!(
        lineage_open(&mut m, lineage_key(first, Purpose::Open, 1), &file),
        LINEAGE_A
    );
    assert!(m.ordinary.is_none());
    assert!(lineage_save_review(&mut m, lineage_key(first, Purpose::Existing, 2)).is_none());
    let file = dir.join("created.drawio");
    lineage_fresh(&mut m, lineage_key(first, Purpose::Fresh, 2), &file);
    lineage_park(&mut m);
    fs::rename(&file, dir.join("original-retained")).unwrap();
    fs::write(&file, LINEAGE_A).unwrap();
    let second = m
        .admit(second)
        .expect("modeled attachment after exact close");
    assert_eq!(
        lineage_open(&mut m, lineage_key(second, Purpose::Open, 3), &file),
        LINEAGE_A
    );
    assert!(m.ordinary.is_none());
    assert_eq!(m.custody_stats().0, 1); // mismatch cannot evict old D
    assert!(lineage_save_review(&mut m, lineage_key(second, Purpose::Existing, 4)).is_none());
    assert!(m.retire_provenance(second));
    let (mut restarted, second) = fixture_session(second.observation());
    assert_eq!(
        lineage_open(&mut restarted, lineage_key(second, Purpose::Open, 1), &file),
        LINEAGE_A
    );
    assert!(
        lineage_save_review(&mut restarted, lineage_key(second, Purpose::Existing, 2)).is_none()
    );
}

#[test]
fn lineage_cancel_and_bun_generation_retirement_keep_prior_but_revoke_old_effect() {
    let dir = fixture();
    let file = dir.join("plan.drawio");
    let first = lineage_owner(36);
    let second = lineage_owner(37);
    let (mut m, first) = fixture_session(first);
    lineage_fresh(&mut m, lineage_key(first, Purpose::Fresh, 1), &file);
    let k = lineage_key(first, Purpose::Existing, 2);
    let cancel = lineage_save_review(&mut m, k).unwrap();
    let (leaf, frame) = actual_prior(&m, &dir);
    assert!(!m.review_drained(cancel.stamp, Choice::Cancel, Instant::now()));
    assert_eq!(fs::read(&file).unwrap(), LINEAGE_A);
    assert_eq!(fs::read(dir.join(&leaf)).unwrap(), frame);
    let k2 = lineage_key(first, Purpose::Existing, 3);
    let pending = lineage_save_review(&mut m, k2).unwrap();
    assert!(m.retire_attachment(first));
    assert!(m.admit(second).is_none());
    assert!(!m.settle_attachment_retirement(first));
    assert_eq!(m.stage, Stage::Draining);
    assert_eq!(m.custody_stats().0, 1);
    assert_eq!(m.custody_stats().1, 2);
    assert!(!m.review_drained(pending.stamp, Choice::Confirm, Instant::now()));
    assert_eq!(m.stage, Stage::Revoked);
    assert!(
        m.execute_existing(k2, Instant::now(), || panic!("retired"), false)
            .is_none()
    );
    assert!(m.settle_attachment_retirement(first));
    let second = m
        .admit(second)
        .expect("new modeled attachment after matching drain");
    assert_eq!(
        lineage_open(&mut m, lineage_key(second, Purpose::Open, 4), &file),
        LINEAGE_A
    );
    assert_eq!(m.custody_stats().1, 2);
    assert_eq!(fs::read(dir.join(leaf)).unwrap(), frame);
    assert!(m.retire_provenance(second));
}

#[test]
fn lineage_unknown_recovery_inventory_is_retained_and_never_evicted_for_save() {
    let dir = fixture();
    let file = dir.join("plan.drawio");
    let o = lineage_owner(38);
    let (mut m, o) = fixture_session(o);
    lineage_fresh(&mut m, lineage_key(o, Purpose::Fresh, 1), &file);
    let unknown = dir.join(".$plan.drawio_legacy.dtmp");
    fs::write(&unknown, b"unverified recovery").unwrap();
    assert!(lineage_save_review(&mut m, lineage_key(o, Purpose::Existing, 2)).is_none());
    assert_eq!(m.custody_stats().1, 1);
    assert!(!m.ordinary.as_ref().unwrap().inventory_clear());
    assert!(m.ordinary.as_ref().unwrap().witness_readonly());
    let moved = dir.join("external-moved");
    fs::rename(&unknown, &moved).unwrap();
    assert!(lineage_save_review(&mut m, lineage_key(o, Purpose::Existing, 3)).is_none());
    assert_eq!(fs::read(&file).unwrap(), LINEAGE_A);
    assert_eq!(fs::read(&moved).unwrap(), b"unverified recovery");
    assert!(m.retire_provenance(o));
}

#[test]
fn lineage_late_ordinary_alias_and_partial_write_fence_and_preserve_prior() {
    for (n, partial) in [(39, false), (40, true)] {
        let dir = fixture();
        let file = dir.join("plan.drawio");
        let o = lineage_owner(n);
        let (mut m, o) = fixture_session(o);
        lineage_fresh(&mut m, lineage_key(o, Purpose::Fresh, 1), &file);
        let k = lineage_key(o, Purpose::Existing, 2);
        let confirm = lineage_save_review(&mut m, k).unwrap();
        let (leaf, frame) = actual_prior(&m, &dir);
        assert!(m.review_drained(confirm.stamp, Choice::Confirm, Instant::now()));
        let alias = dir.join(".$plan.drawio_external.dtmp");
        let effect = m.execute_existing(
            k,
            Instant::now(),
            || {
                if !partial {
                    fs::hard_link(&file, &alias).unwrap();
                }
            },
            partial,
        );
        assert_eq!(effect, Some(Effect::Unknown));
        assert_eq!(m.stage, Stage::Fenced);
        assert_eq!(fs::read(dir.join(&leaf)).unwrap(), frame);
        if partial {
            assert_ne!(fs::read(&file).unwrap(), LINEAGE_A);
        } else {
            assert_eq!(fs::read(&alias).unwrap(), LINEAGE_B);
        }
        assert!(lineage_save_review(&mut m, lineage_key(o, Purpose::Existing, 3)).is_none());
        // Unknown effects retain custody until genuine settlement or Host
        // death. A retirement request is not an observation of either.
        let custody = m.custody_stats();
        assert!(!m.retire_provenance(o));
        assert_eq!(m.custody_stats(), custody);
        assert!(m.ordinary.as_ref().unwrap().witness_readonly());
    }
}

#[test]
fn lineage_caps_are_host_global_without_eviction() {
    let root = fixture();
    let mut m = Machine::new().expect("empty bounded session");
    for i in 0..MAX_ORDINARY {
        let n = u8::try_from(41 + i).unwrap();
        let o = m
            .admit(lineage_owner(n))
            .expect("modeled attachment after exact close");
        let dir = root.join(format!("d{i}"));
        fs::create_dir(&dir).unwrap();
        lineage_fresh(
            &mut m,
            lineage_key(o, Purpose::Fresh, u64::try_from(i + 1).unwrap()),
            &dir.join("plan.drawio"),
        );
        lineage_park(&mut m);
    }
    assert_eq!(m.custody_stats().0, MAX_ORDINARY);
    let next = m
        .admit(lineage_owner(73))
        .expect("modeled attachment after exact close");
    let k = lineage_key(next, Purpose::Fresh, 33);
    let (n, c) = next_correlation(&m);
    let now = Instant::now();
    assert!(
        m.begin(k, n, c, now, now + DEADLINE, Some(LINEAGE_A.to_vec()))
            .is_none()
    );
    assert_eq!(m.custody_stats().0, MAX_ORDINARY);
    assert!(m.retire_provenance(next));
    assert_eq!(m.custody_stats(), (0, 0, 0));
    for i in 0..MAX_ORDINARY {
        assert_eq!(
            fs::read(root.join(format!("d{i}/plan.drawio"))).unwrap(),
            LINEAGE_A
        );
    }
}

#[test]
fn lineage_protected_cap_is_global_across_parked_ordinary_objects() {
    let root = fixture();
    let first = lineage_owner(74);
    let second = lineage_owner(75);
    let mut m = Machine::new().expect("empty bounded session");
    let mut sequence = 0u64;
    for observed in [first, second] {
        let o = m
            .admit(observed)
            .expect("modeled attachment after exact close");
        let dir = root.join(format!("protected-{}", o.navigation));
        fs::create_dir(&dir).unwrap();
        let file = dir.join("plan.drawio");
        sequence += 1;
        lineage_fresh(&mut m, lineage_key(o, Purpose::Fresh, sequence), &file);
        for _ in 0..(MAX_RECOVERIES / 2) {
            sequence += 1;
            let review =
                lineage_save_review(&mut m, lineage_key(o, Purpose::Existing, sequence)).unwrap();
            assert!(!m.review_drained(review.stamp, Choice::Cancel, Instant::now()));
        }
        assert_eq!(fs::read(&file).unwrap(), LINEAGE_A);
        if observed == first {
            lineage_park(&mut m);
        }
    }
    let second = m.current.expect("second current attachment");
    assert_eq!(m.custody_stats().0, 2);
    assert_eq!(m.custody_stats().1, MAX_RECOVERIES);
    sequence += 1;
    assert!(
        lineage_save_review(&mut m, lineage_key(second, Purpose::Existing, sequence)).is_none()
    );
    assert_eq!(m.custody_stats().1, MAX_RECOVERIES);
    let frames: Vec<_> = m
        .ordinary
        .iter()
        .chain(m.parked.iter())
        .map(|d| d.prior_leaves().len())
        .collect();
    assert_eq!(frames, vec![MAX_RECOVERIES / 2, MAX_RECOVERIES / 2]);
    assert!(m.retire_provenance(second));
    assert_eq!(m.custody_stats(), (0, 0, 0));
}

#[test]
fn retired_generations_never_reactivate_even_with_a_new_sequence() {
    let first_observed = lineage_owner(76);
    let second_observed = lineage_owner(77);
    let third_observed = lineage_owner(78);
    let (mut m, first) = fixture_session(first_observed);
    assert!(m.admit(second_observed).is_none());
    assert_eq!(m.admit(first_observed), Some(first));
    assert!(m.retire_attachment(first));
    assert!(m.settle_attachment_retirement(first));
    let second = m.admit(second_observed).unwrap();
    assert!(m.retire_attachment(second));
    assert!(m.settle_attachment_retirement(second));
    let third = m.admit(third_observed).unwrap();
    assert!(m.admit(first_observed).is_none());
    assert_eq!(m.current, Some(third));
    assert!(m.current_live);
    assert_eq!(m.admit(third_observed), Some(third));
    assert_eq!(m.admission_high_water, 3);
    let now = Instant::now();
    let (nonce, correlation) = next_correlation(&m);
    assert!(
        m.begin(
            lineage_key(first, Purpose::Open, 1),
            nonce,
            correlation,
            now,
            now + DEADLINE,
            None
        )
        .is_none()
    );
    assert!(
        m.begin(
            lineage_key(third, Purpose::Open, 1),
            nonce,
            correlation,
            now,
            now + DEADLINE,
            None
        )
        .is_some()
    );
}

#[test]
fn host_retirement_retains_witnesses_until_exact_native_drain() {
    let dir = fixture();
    let file = dir.join("plan.drawio");
    let o = lineage_owner(79);
    let (mut m, o) = fixture_session(o);
    lineage_fresh(&mut m, lineage_key(o, Purpose::Fresh, 1), &file);
    let pending = lineage_save_review(&mut m, lineage_key(o, Purpose::Existing, 2)).unwrap();
    let custody = m.custody_stats();
    assert_eq!(custody.0, 1);
    assert_eq!(custody.1, 1);
    assert!(!m.retire_provenance(o));
    assert_eq!(m.custody_stats(), custody);
    assert_eq!(m.pending, Some(pending.stamp));
    let mut wrong = pending.stamp;
    wrong.correlation = CorrelationId(9999);
    assert!(!m.review_drained(wrong, Choice::Cancel, Instant::now()));
    assert!(!m.retire_provenance(o));
    assert_eq!(m.custody_stats(), custody);
    assert!(!m.review_drained(pending.stamp, Choice::Cancel, Instant::now()));
    assert_eq!(m.stage, Stage::Revoked);
    assert_eq!(m.custody_stats(), custody);
    assert!(m.retire_provenance(o));
    assert_eq!(m.custody_stats(), (0, 0, 0));
}

#[test]
fn file_effect_deadline_is_nonrenewable_and_bounded_by_reconciliation() {
    let start = Instant::now();
    assert_eq!(
        effect_deadline(start + DEADLINE, start),
        start + FILE_EFFECT_BUDGET
    );
    let short = start + Duration::from_secs(2);
    assert_eq!(effect_deadline(short, start), short);
    assert_eq!(
        effect_deadline(start + FILE_EFFECT_BUDGET, start + Duration::from_secs(4)),
        start + FILE_EFFECT_BUDGET
    );
}

#[test]
fn expired_file_dispatch_refuses_inspection_and_final_open_release() {
    let dir = fixture();
    let file = dir.join("plan.drawio");
    fs::write(&file, LINEAGE_A).unwrap();
    let (mut m, o) = fixture_session(lineage_owner(80));
    let k = lineage_key(o, Purpose::Open, 1);
    lineage_start(&mut m, k, &file, None);
    let object = lineage_review(&mut m);
    assert!(m.review_drained(object.stamp, Choice::Confirm, Instant::now()));
    let expired_start = Instant::now()
        .checked_sub(FILE_EFFECT_BUDGET + Duration::from_secs(1))
        .expect("fixture clock supports earlier instant");
    assert!(!m.inspect_open(k, expired_start));
    assert_eq!(m.inspection_reads, 0);
    assert!(m.bytes.is_none() && m.capture.is_none());

    let (mut m, k) = new_session_for(k);
    lineage_start(&mut m, k, &file, None);
    let object = lineage_review(&mut m);
    assert!(m.review_drained(object.stamp, Choice::Confirm, Instant::now()));
    assert!(m.inspect_open(k, Instant::now()));
    let bytes = lineage_review(&mut m);
    assert!(m.review_drained(bytes.stamp, Choice::Confirm, Instant::now()));
    assert!(m.take_open(k, expired_start, lineage_diagram).is_none());
    assert!(m.bytes.is_none() && m.capture.is_none());
    assert_eq!(fs::read(&file).unwrap(), LINEAGE_A);
}

#[test]
fn late_fresh_terminal_never_mints_ordinary_authority() {
    let dir = fixture();
    let file = dir.join("plan.drawio");
    let (mut m, o) = fixture_session(lineage_owner(81));
    let k = lineage_key(o, Purpose::Fresh, 1);
    lineage_start(&mut m, k, &file, Some(LINEAGE_A.to_vec()));
    let review = lineage_review(&mut m);
    assert!(m.review_drained(review.stamp, Choice::Confirm, Instant::now()));
    let work = m.take_fresh(k, Instant::now()).unwrap();
    let mut terminal = m.execute_fresh(work, Instant::now(), || {}).unwrap();
    assert_eq!(terminal.effect, Effect::Observed);
    let late = m.issued_fresh.as_ref().unwrap().3 + Duration::from_millis(1);
    assert!(!m.complete_fresh(&mut terminal, late));
    assert!(m.ordinary.is_none());
    assert_eq!(m.stage, Stage::Fenced);
    assert!(
        m.issued_fresh
            .as_ref()
            .is_some_and(|(_, _, witness, _)| witness.is_some())
    );
    assert!(!m.retire_provenance(o));
    assert!(m.issued_fresh.is_some());
    assert_eq!(fs::read(&file).unwrap(), LINEAGE_A);
}

#[test]
fn parked_recovery_receipts_are_rechecked_before_existing_save() {
    let root = fixture();
    let first_dir = root.join("first");
    let second_dir = root.join("second");
    fs::create_dir(&first_dir).unwrap();
    fs::create_dir(&second_dir).unwrap();
    let first = lineage_owner(82);
    let second = lineage_owner(83);
    let first_file = first_dir.join("plan.drawio");
    let second_file = second_dir.join("plan.drawio");
    let (mut m, first) = fixture_session(first);
    lineage_fresh(&mut m, lineage_key(first, Purpose::Fresh, 1), &first_file);
    let review = lineage_save_review(&mut m, lineage_key(first, Purpose::Existing, 2)).unwrap();
    let (prior, _) = actual_prior(&m, &first_dir);
    assert!(!m.review_drained(review.stamp, Choice::Cancel, Instant::now()));
    lineage_park(&mut m);
    let second = m
        .admit(second)
        .expect("modeled attachment after exact close");
    lineage_fresh(&mut m, lineage_key(second, Purpose::Fresh, 3), &second_file);
    let custody = m.custody_stats();
    // External mutation of a disposable, separately protected fixture.
    fs::write(first_dir.join(&prior), b"external change").unwrap();
    assert!(lineage_save_review(&mut m, lineage_key(second, Purpose::Existing, 4)).is_none());
    assert_eq!(fs::read(&second_file).unwrap(), LINEAGE_A);
    assert_eq!(m.custody_stats(), custody);
    assert_eq!(fs::read(first_dir.join(prior)).unwrap(), b"external change");
}

#[test]
fn prime_existing_save_cannot_renew_expired_admitted_budget_across_consent() {
    let dir = fixture();
    let file = dir.join("plan.drawio");
    let owner = lineage_owner(91);
    let (mut machine, owner) = fixture_session(owner);
    lineage_fresh(&mut machine, lineage_key(owner, Purpose::Fresh, 1), &file);
    let save = lineage_key(owner, Purpose::Existing, 2);
    let admitted = Instant::now();
    let (nonce, correlation) = next_correlation(&machine);
    let review = machine
        .begin_existing(
            ExistingReviewRequest {
                key: save,
                nonce,
                correlation,
                now: admitted,
                deadline: admitted + DEADLINE,
                next: LINEAGE_B.to_vec(),
            },
            lineage_diagram,
        )
        .unwrap();
    let (leaf, prior) = actual_prior(&machine, &dir);
    // Expire the actual cooperative budget, not a scheduling synchronization sleep.
    let end = admitted + FILE_EFFECT_BUDGET;
    while Instant::now() <= end {
        std::thread::sleep(
            end.saturating_duration_since(Instant::now()) + Duration::from_millis(1),
        );
    }
    let confirmed = machine.review_drained(review.stamp, Choice::Confirm, Instant::now());
    let effect = machine.execute_existing(save, Instant::now(), || {}, false);
    let ordinary_unchanged = fs::read(&file).unwrap() == LINEAGE_A;
    let prior_unchanged = fs::read(dir.join(leaf)).unwrap() == prior;
    eprintln!(
        "expired=true confirmed={confirmed} effect={effect:?} ordinary_unchanged={ordinary_unchanged} prior_unchanged={prior_unchanged}"
    );
    assert!(prior_unchanged);
    assert!(
        ordinary_unchanged,
        "same admitted Save crossed the five-second budget and mutated ordinary bytes"
    );
}

#[test]
fn prime_existing_save_cannot_renew_expired_admitted_budget_after_consent() {
    let dir = fixture();
    let file = dir.join("plan.drawio");
    let owner = lineage_owner(92);
    let (mut machine, owner) = fixture_session(owner);
    lineage_fresh(&mut machine, lineage_key(owner, Purpose::Fresh, 1), &file);
    let save = lineage_key(owner, Purpose::Existing, 2);
    let admitted = Instant::now();
    let (nonce, correlation) = next_correlation(&machine);
    let review = machine
        .begin_existing(
            ExistingReviewRequest {
                key: save,
                nonce,
                correlation,
                now: admitted,
                deadline: admitted + DEADLINE,
                next: LINEAGE_B.to_vec(),
            },
            lineage_diagram,
        )
        .unwrap();
    let (leaf, prior) = actual_prior(&machine, &dir);
    assert!(machine.review_drained(review.stamp, Choice::Confirm, Instant::now()));
    // Observe expiration of the admitted I/O budget before dispatch.
    let end = admitted + FILE_EFFECT_BUDGET;
    while Instant::now() <= end {
        std::thread::sleep(
            end.saturating_duration_since(Instant::now()) + Duration::from_millis(1),
        );
    }
    let effect = machine.execute_existing(save, Instant::now(), || {}, false);
    let ordinary_unchanged = fs::read(&file).unwrap() == LINEAGE_A;
    let prior_unchanged = fs::read(dir.join(leaf)).unwrap() == prior;
    eprintln!(
        "expired=true effect={effect:?} ordinary_unchanged={ordinary_unchanged} prior_unchanged={prior_unchanged}"
    );
    assert!(prior_unchanged);
    assert!(
        ordinary_unchanged,
        "same confirmed Save crossed the five-second budget and mutated ordinary bytes"
    );
}

// Inert fixture only: no main authentication, OS lease, file or UI is implied.
#[test]
fn owner_contract_empty_session_idempotent_attachment_and_foreign_refusal() {
    let mut m = Machine::new().expect("empty fixture session");
    assert_eq!(m.current, None);
    assert_eq!(m.admission_high_water, 0);
    assert_eq!(m.operation_high_water, 0);
    assert!(!m.current_live);
    let mut invalid = observed_owner();
    invalid.generation = [0; 16];
    assert!(m.admit(invalid).is_none());
    let observed = observed_owner();
    let owner = m.admit(observed).expect("modeled current attachment");
    assert_eq!(owner.attachment.ordinal, 1);
    assert_eq!(m.admit(observed), Some(owner));
    assert_eq!(m.admission_high_water, 1);
    let mut other = observed;
    other.navigation += 1;
    assert!(m.admit(other).is_none());
    other.generation = [9; 16];
    assert!(m.admit(other).is_none());
    assert_eq!(m.admit(observed), Some(owner));
    let (mut foreign, foreign_owner) = fixture_session(observed);
    assert_ne!(owner, foreign_owner);
    assert!(!m.retire_attachment(foreign_owner));
    assert!(!foreign.retire_attachment(owner));
    let now = Instant::now();
    assert!(
        m.begin(
            key(foreign_owner, Purpose::Open, 1),
            1,
            CorrelationId(1),
            now,
            now + DEADLINE,
            None
        )
        .is_none()
    );
    assert_eq!(m.operation_high_water, 0);
    assert!(m.current_live);
    assert!(m.retire_attachment(owner));
    assert!(m.settle_attachment_retirement(owner));
    assert!(m.admit(observed).is_none());
    let fresh = m.admit(other).expect("modeled successor");
    assert_eq!(fresh.attachment.ordinal, 2);
}

#[test]
fn owner_contract_ordinals_and_exact_modeled_drain() {
    let (mut m, first) = fixture_session(observed_owner());
    let now = Instant::now();
    let first_key = key(first, Purpose::Open, 7);
    let stamp = m
        .begin(first_key, 1, CorrelationId(1), now, now + DEADLINE, None)
        .expect("modeled reservation");
    assert_eq!(stamp.operation_ordinal, 1);
    assert_eq!(m.operation_high_water, 1);
    assert_eq!(m.current_sequence, 7);
    let second_observed = OwnerObservation {
        generation: [9; 16],
        ..first.observation()
    };
    assert!(m.retire_attachment(first));
    assert!(!m.settle_attachment_retirement(first));
    assert!(m.admit(second_observed).is_none());
    let wrong = Stamp {
        operation_ordinal: 2,
        ..stamp
    };
    assert!(!m.picker_drained(wrong, Discovery::Cancel, now));
    assert_eq!(m.pending, Some(stamp));
    assert!(m.admit(second_observed).is_none());
    assert!(!m.picker_drained(stamp, Discovery::Cancel, now));
    assert!(m.pending.is_none());
    assert!(m.settle_attachment_retirement(first));
    let second = m.admit(second_observed).unwrap();
    assert_eq!(m.current_sequence, 0);
    assert_eq!(second.attachment.ordinal, 2);
    assert!(
        m.begin(first_key, 2, CorrelationId(2), now, now + DEADLINE, None)
            .is_none()
    );
    let second_key = key(second, Purpose::Open, 1);
    let next = m
        .begin(second_key, 2, CorrelationId(2), now, now + DEADLINE, None)
        .unwrap();
    assert_eq!(next.operation_ordinal, 2);
    assert!(!m.picker_drained(stamp, Discovery::Cancel, now));
    assert_eq!(m.pending, Some(next));
    assert!(!m.picker_drained(next, Discovery::Cancel, now));
    assert!(
        m.begin(second_key, 3, CorrelationId(3), now, now + DEADLINE, None)
            .is_none()
    );
    assert_eq!(m.operation_high_water, 2);
}

#[test]
fn owner_contract_exhaustion_refuses_without_wrapping_or_minting() {
    let mut m = Machine::new().unwrap();
    m.admission_high_water = u64::MAX;
    assert!(m.admit(observed_owner()).is_none());
    assert_eq!(m.current, None);
    assert!(m.seen_generations.is_empty());
    let (mut m, owner) = fixture_session(observed_owner());
    m.operation_high_water = u64::MAX;
    let now = Instant::now();
    assert!(
        m.begin(
            key(owner, Purpose::Open, 1),
            1,
            CorrelationId(1),
            now,
            now + DEADLINE,
            None
        )
        .is_none()
    );
    assert!(m.pending.is_none());
    assert!(m.key.is_none());
    assert_eq!(m.current_sequence, 0);
    assert_eq!(m.operation_high_water, u64::MAX);
}
