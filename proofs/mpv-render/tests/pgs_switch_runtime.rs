//! Opt-in local PGS track selection; null video cannot prove subtitle visibility.
use mpv_render_proof::{
    EventKind, MpvLibrary, MpvSession, PlaybackProperty, PlaybackPropertyValue,
    TrackInventoryError, TrackSelection, TrackSelectionState,
};
use std::{
    env, thread,
    time::{Duration, Instant},
};

fn wait(session: &MpvSession, mut done: impl FnMut(&mpv_render_proof::MpvEvent) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(event) = session.try_event()
            && done(&event)
        {
            return;
        }
        assert!(Instant::now() < deadline, "event timeout");
        thread::sleep(Duration::from_millis(2));
    }
}

fn inventory(session: &MpvSession) -> mpv_render_proof::TrackInventory {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let request = session.request_track_inventory().unwrap();
        wait(session, |e| {
            e.request_id == request && e.kind == EventKind::TrackInventoryReady
        });
        match session.take_track_inventory(request).unwrap() {
            Ok(value) => return value,
            Err(TrackInventoryError::StaleSnapshot) if Instant::now() < deadline => continue,
            Err(error) => panic!("inventory: {error:?}"),
        }
    }
}

#[test]
#[ignore = "requires verified libmpv and locally generated synthetic PGS fixture"]
fn select_embedded_pgs_mid_cue_while_playing() {
    let library = MpvLibrary::load_from_path(env::var_os("KATTRI_TEST_LIBMPV").unwrap()).unwrap();
    let media = env::var("KATTRI_TEST_PGS_MEDIA").unwrap();
    let session = MpvSession::new_software_null(&library).unwrap();
    let observation = session
        .observe_property(PlaybackProperty::TimePosition)
        .unwrap();
    session.command(&["set", "sid", "no"]).unwrap();
    session.command(&["loadfile", &media, "replace"]).unwrap();
    wait(&session, |e| e.kind == EventKind::FileLoaded);
    let initial = inventory(&session);
    assert_eq!(initial.subtitle_selection(), TrackSelectionState::Disabled);
    let sub = initial
        .subtitle_tracks()
        .next()
        .expect("embedded PGS track")
        .id;
    session.set_paused(false).unwrap();
    let mut position = 0.0;
    wait(&session, |e| {
        if let EventKind::PropertyChange(change) = &e.kind
            && change.observation_id == observation
            && let PlaybackPropertyValue::TimePosition(Some(value)) = change.value
            && (3.0..7.0).contains(&value)
        {
            position = value;
            return true;
        }
        false
    });
    let start = Instant::now();
    let id = session
        .select_subtitle_track(&initial, TrackSelection::Track(sub))
        .unwrap();
    wait(&session, |e| {
        if e.request_id == id.get() && e.kind == EventKind::CommandReply {
            assert_eq!(e.error, 0);
            return true;
        }
        false
    });
    let ack = start.elapsed();
    assert_eq!(
        inventory(&session).subtitle_selection(),
        TrackSelectionState::Track(sub)
    );
    println!(
        "position={position:.3}s ack={ack:?} sid_readback={:?}; visible=unmeasured (null video)",
        start.elapsed()
    );
}
