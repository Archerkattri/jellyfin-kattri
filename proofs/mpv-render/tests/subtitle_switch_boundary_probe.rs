//! Opt-in production-boundary regression: switches issued through the same
//! typed `select_subtitle_track` / `select_audio_track` / `apply_secondary_subtitle`
//! APIs the native host uses must not pause libmpv or stall its position.

use kattri_client_core::subtitles::{SecondarySelection, SubtitleTrackId};
use mpv_render_proof::{
    EventKind, MpvEvent, MpvLibrary, MpvSession, PlaybackProperty, PlaybackPropertyValue,
    TrackSelection,
};
use std::{
    env, thread,
    time::{Duration, Instant},
};

fn wait_for(session: &MpvSession, predicate: impl Fn(&MpvEvent) -> bool) -> MpvEvent {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(event) = session.try_event()
            && predicate(&event)
        {
            return event;
        }
        assert!(Instant::now() < deadline, "event timed out");
        thread::sleep(Duration::from_millis(2));
    }
}

fn command(session: &MpvSession, args: &[&str]) {
    let id = session.command(args).expect("command queued");
    let reply = wait_for(session, |event| {
        event.request_id == id.get() && event.kind == EventKind::CommandReply
    });
    assert_eq!(reply.error, 0, "command {args:?}");
}

fn inventory(session: &MpvSession) -> mpv_render_proof::TrackInventory {
    let request = session
        .request_track_inventory()
        .expect("inventory request");
    wait_for(session, |event| {
        event.kind == EventKind::TrackInventoryReady && event.request_id == request
    });
    session
        .take_track_inventory(request)
        .expect("inventory result")
        .expect("valid inventory")
}

#[test]
#[ignore = "requires a local libmpv DLL and the bundled clip"]
fn typed_track_switches_keep_playback_running() {
    let library = MpvLibrary::load_from_path(
        env::var_os("KATTRI_TEST_LIBMPV").expect("set KATTRI_TEST_LIBMPV to a local libmpv DLL"),
    )
    .expect("load libmpv");
    let session = MpvSession::new_software_null(&library).expect("initialize session");
    let pause_observation = session
        .observe_property(PlaybackProperty::Paused)
        .expect("observe pause");
    let time_observation = session
        .observe_property(PlaybackProperty::TimePosition)
        .expect("observe position");

    command(&session, &["set", "start", "3"]);
    let clip = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/clip-h264-aac.mkv"
    );
    let load = session
        .command(&["loadfile", clip, "replace"])
        .expect("load queued");
    wait_for(&session, |event| {
        event.request_id == load.get() && event.kind == EventKind::CommandReply
    });
    wait_for(&session, |event| event.kind == EventKind::FileLoaded);
    command(&session, &["set", "pause", "no"]);

    for name in ["track-identity.srt", "control-switch.srt"] {
        let srt = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        command(&session, &["sub-add", &srt, "auto"]);
    }

    let mut tracks = inventory(&session);
    let subtitle_ids: Vec<_> = tracks.subtitle_tracks().map(|track| track.id).collect();
    let audio_ids: Vec<_> = tracks.audio_tracks().map(|track| track.id).collect();
    assert!(
        subtitle_ids.len() >= 2,
        "need two subtitles: {subtitle_ids:?}"
    );
    assert!(!audio_ids.is_empty(), "need an audio track");

    let mut position = 0.0;
    let mut pauses = Vec::new();

    let baseline_request = session
        .request_time_position()
        .expect("request baseline position");
    let baseline_reply = wait_for(&session, |event| {
        event.request_id == baseline_request
            && matches!(event.kind, EventKind::PropertyReadReply { .. })
    });
    if let EventKind::PropertyReadReply {
        value: PlaybackPropertyValue::TimePosition(Some(value)),
        ..
    } = baseline_reply.kind
    {
        println!("baseline position={value:.3}s");
    }

    // These are the host's production calls: inventory-validated typed selectors.
    // Each queue bumps libmpv's track generation, so refresh inventory between calls
    // exactly as the host does after each selection reply.
    let sid = session
        .select_subtitle_track(&tracks, TrackSelection::Track(subtitle_ids[1]))
        .expect("typed subtitle selection queued");
    wait_for(&session, |event| {
        event.request_id == sid.get() && event.kind == EventKind::CommandReply
    });
    tracks = inventory(&session);
    let aid = session
        .select_audio_track(&tracks, TrackSelection::Track(audio_ids[0]))
        .expect("typed audio selection queued");
    wait_for(&session, |event| {
        event.request_id == aid.get() && event.kind == EventKind::CommandReply
    });
    let secondary = session
        .apply_secondary_subtitle(SecondarySelection::Track(SubtitleTrackId::new(
            subtitle_ids[0].get(),
        )))
        .expect("typed secondary selection queued");
    if let Some(secondary) = secondary {
        wait_for(&session, |event| {
            event.request_id == secondary.get() && event.kind == EventKind::CommandReply
        });
    }

    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        while let Some(event) = session.try_event() {
            if let EventKind::PropertyChange(change) = event.kind {
                match (change.observation_id, change.property, change.value) {
                    (
                        id,
                        PlaybackProperty::TimePosition,
                        PlaybackPropertyValue::TimePosition(Some(value)),
                    ) if id == time_observation => position = value,
                    (id, PlaybackProperty::Paused, PlaybackPropertyValue::Paused(Some(value)))
                        if id == pause_observation =>
                    {
                        pauses.push(value)
                    }
                    _ => {}
                }
            }
        }
        thread::sleep(Duration::from_millis(10));
    }

    let position_request = session
        .request_time_position()
        .expect("request final position");
    let reply = wait_for(&session, |event| {
        event.request_id == position_request
            && matches!(event.kind, EventKind::PropertyReadReply { .. })
    });
    if let PlaybackPropertyValue::TimePosition(Some(value)) = match reply.kind {
        EventKind::PropertyReadReply { value, .. } => value,
        _ => unreachable!("matched a property read reply"),
    } {
        position = value;
    }

    println!("typed switches: position={position:.3}s; pauses={pauses:?}");
    assert!(position > 3.5, "playback stalled: position={position}");
    assert!(
        !pauses.last().copied().unwrap_or(false),
        "playback was left paused: {pauses:?}"
    );
}
