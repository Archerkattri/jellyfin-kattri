//! Opt-in local regression for typed secondary subtitle reads.
use mpv_render_proof::{
    EventKind, MpvEvent, MpvLibrary, MpvSession, PlaybackProperty, PlaybackPropertyValue,
};
use std::{
    env, thread,
    time::{Duration, Instant},
};

fn wait(session: &MpvSession, predicate: impl Fn(&MpvEvent) -> bool) -> MpvEvent {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(event) = session.try_event()
            && predicate(&event)
        {
            return event;
        }
        assert!(Instant::now() < deadline, "event timed out");
        thread::sleep(Duration::from_millis(5));
    }
}

fn command(session: &MpvSession, args: &[&str]) {
    let id = session.command(args).unwrap();
    let event = wait(session, |e| e.request_id == id.get());
    assert_eq!(event.kind, EventKind::CommandReply);
    assert_eq!(event.error, 0, "command {args:?}");
}

fn read_secondary(session: &MpvSession) -> (i32, PlaybackPropertyValue) {
    let id = session
        .request_property(PlaybackProperty::SecondarySubtitleTrackId)
        .unwrap();
    let event = wait(session, |e| e.request_id == id);
    match event.kind {
        EventKind::PropertyReadReply {
            property: PlaybackProperty::SecondarySubtitleTrackId,
            value,
        } => (event.error, value),
        other => panic!("unexpected reply: {other:?}"),
    }
}

#[test]
#[ignore = "requires checksum-verified packaged local libmpv"]
fn secondary_subtitle_on_off_typed_readback() {
    let library = MpvLibrary::load_from_path(env::var_os("KATTRI_TEST_LIBMPV").unwrap()).unwrap();
    let session = MpvSession::new_software_null(&library).unwrap();
    command(&session, &["set", "pause", "yes"]);
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/clip-h264-aac.mkv"
    );
    session.command(&["loadfile", fixture, "replace"]).unwrap();
    wait(&session, |e| e.kind == EventKind::FileLoaded);
    command(
        &session,
        &[
            "sub-add",
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/fixtures/track-identity.srt"
            ),
            "select",
        ],
    );
    command(
        &session,
        &[
            "sub-add",
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/fixtures/control-switch.srt"
            ),
            "auto",
        ],
    );
    let request = session.request_track_inventory().unwrap();
    wait(&session, |e| {
        e.kind == EventKind::TrackInventoryReady && e.request_id == request
    });
    let inventory = session.take_track_inventory(request).unwrap().unwrap();
    let ids: Vec<_> = inventory
        .subtitle_tracks()
        .map(|track| track.id.get())
        .collect();
    assert_eq!(ids.len(), 2, "expected two subtitles: {ids:?}");
    let primary = match inventory.subtitle_selection() {
        mpv_render_proof::TrackSelectionState::Track(id) => id.get(),
        other => panic!("expected primary subtitle: {other:?}"),
    };
    let secondary = *ids.iter().find(|&&id| id != primary).unwrap();
    let observation = session
        .observe_property(PlaybackProperty::SecondarySubtitleTrackId)
        .unwrap();
    command(&session, &["set", "secondary-sid", &secondary.to_string()]);
    let on = read_secondary(&session);
    println!("primary={primary}; secondary={secondary}; on={on:?}; observation={observation:?}");
    assert_eq!(
        on,
        (
            0,
            PlaybackPropertyValue::SecondarySubtitleTrackId(Some(secondary))
        )
    );
    command(&session, &["set", "secondary-sid", "no"]);
    let off = read_secondary(&session);
    println!("off={off:?}");
    assert_eq!(
        off,
        (0, PlaybackPropertyValue::SecondarySubtitleTrackId(None))
    );
}
