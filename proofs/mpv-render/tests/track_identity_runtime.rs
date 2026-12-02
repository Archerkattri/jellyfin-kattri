//! Local null-output regression for libmpv track identity and stale inventories.
use std::{
    env, thread,
    time::{Duration, Instant},
};

use mpv_render_proof::{
    EventKind, MpvLibrary, MpvSession, TrackInventoryError, TrackKind, TrackSelection,
    TrackSelectionError, TrackSelectionState,
};

fn inventory(session: &MpvSession) -> mpv_render_proof::TrackInventory {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let request = session.request_track_inventory().unwrap();
        loop {
            if let Some(event) = session.try_event()
                && event.kind == EventKind::TrackInventoryReady
                && event.request_id == request
            {
                match session.take_track_inventory(request).unwrap() {
                    Ok(inventory) => return inventory,
                    Err(TrackInventoryError::StaleSnapshot) => break,
                    Err(error) => panic!("inventory failed: {error:?}"),
                }
            }
            assert!(Instant::now() < deadline, "inventory timed out");
            thread::sleep(Duration::from_millis(5));
        }
        assert!(Instant::now() < deadline, "inventory stayed stale");
    }
}

fn wait(session: &MpvSession, done: impl Fn(&mpv_render_proof::MpvEvent) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(event) = session.try_event()
            && done(&event)
        {
            return;
        }
        assert!(Instant::now() < deadline, "event timed out");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
#[ignore = "requires checksum-verified local libmpv"]
fn external_subtitle_invalidates_snapshot_and_preserves_kind_scoped_ids() {
    let library = MpvLibrary::load_from_path(env::var_os("KATTRI_TEST_LIBMPV").unwrap()).unwrap();
    let session = MpvSession::new_software_null(&library).unwrap();
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/clip-h264-aac.mkv"
    );
    let subtitle = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/track-identity.srt"
    );
    session.command(&["loadfile", fixture, "replace"]).unwrap();
    wait(&session, |e| e.kind == EventKind::FileLoaded);
    let before = inventory(&session);
    let add = session.command(&["sub-add", subtitle, "select"]).unwrap();
    wait(&session, |e| {
        if e.request_id == add.get() {
            assert_eq!(e.error, 0);
            return true;
        }
        false
    });
    let after = inventory(&session);
    let sub = after
        .subtitle_tracks()
        .find(|t| t.external == Some(true))
        .unwrap();
    assert!(
        after
            .tracks()
            .iter()
            .any(|t| t.kind == TrackKind::Video && t.id == sub.id),
        "fixture should exercise duplicate ids across kinds"
    );
    assert!(matches!(
        session.select_subtitle_track(&before, TrackSelection::Disabled),
        Err(TrackSelectionError::StaleInventory)
    ));
    let disable = session
        .select_subtitle_track(&after, TrackSelection::Disabled)
        .unwrap();
    wait(&session, |e| {
        if e.request_id == disable.get() {
            assert_eq!(e.error, 0);
            return true;
        }
        false
    });
    assert_eq!(
        inventory(&session).subtitle_selection(),
        TrackSelectionState::Disabled
    );
    println!(
        "null outputs: external subtitle id={}, stale inventory rejected, sid=no read back",
        sub.id.get()
    );
}
