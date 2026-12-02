//! Opt-in real-libmpv measurement of audio/subtitle switching and pause preservation.
//! Run with KATTRI_TEST_LIBMPV set; the host sets pause before `loadfile replace` and
//! restores it immediately after queueing, then switches tracks while playing.

use mpv_render_proof::{
    EventKind, MpvEvent, MpvLibrary, MpvSession, PlaybackProperty, PlaybackPropertyValue,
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

fn wait_for_file_loaded(session: &MpvSession) {
    wait_for(session, |event| event.kind == EventKind::FileLoaded);
}

fn command(session: &MpvSession, args: &[&str]) {
    let id = session.command(args).expect("command queued");
    let reply = wait_for(session, |event| {
        event.request_id == id.get() && event.kind == EventKind::CommandReply
    });
    assert_eq!(reply.kind, EventKind::CommandReply);
    assert_eq!(reply.error, 0, "command {args:?}");
}

fn observed_pause(
    session: &MpvSession,
    observation: mpv_render_proof::ObservationId,
) -> Option<bool> {
    let mut value = None;
    while let Some(event) = session.try_event()
        && let EventKind::PropertyChange(change) = event.kind
        && change.observation_id == observation
        && change.property == PlaybackProperty::Paused
    {
        if let PlaybackPropertyValue::Paused(paused) = change.value {
            value = paused;
        }
    }
    value
}

fn drain(session: &MpvSession) {
    while session.try_event().is_some() {}
}

fn track_inventory(session: &MpvSession) -> mpv_render_proof::TrackInventory {
    let request = session
        .request_track_inventory()
        .expect("inventory request");
    let event = wait_for(session, |event| {
        event.kind == EventKind::TrackInventoryReady && event.request_id == request
    });
    assert!(event.error >= 0, "inventory error {}", event.error);
    session
        .take_track_inventory(request)
        .expect("inventory result")
        .expect("valid inventory")
}

#[test]
#[ignore = "requires a local libmpv DLL and the bundled test media"]
fn audio_and_subtitle_switches_keep_libmpv_playing() {
    let library = MpvLibrary::load_from_path(
        env::var_os("KATTRI_TEST_LIBMPV").expect("set KATTRI_TEST_LIBMPV to a local libmpv DLL"),
    )
    .expect("load libmpv");
    let session = MpvSession::new_software_null(&library).expect("initialize libmpv session");

    let pause_observation = session
        .observe_property(PlaybackProperty::Paused)
        .expect("observe pause");
    let time_observation = session
        .observe_property(PlaybackProperty::TimePosition)
        .expect("observe time position");
    let cache_observation = session
        .observe_property(PlaybackProperty::CachePaused)
        .expect("observe cache-paused");

    // This mirrors the production burn-in replacement: pause, replace the file, then restore
    // play immediately after queueing. No pause is expected after the load.
    command(&session, &["set", "pause", "yes"]);
    command(&session, &["set", "start", "3"]);
    let clip = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/clip-h264-aac.mkv"
    );
    let load = session
        .command(&["loadfile", clip, "replace"])
        .expect("queue load");
    wait_for(&session, |event| {
        event.request_id == load.get() && event.kind == EventKind::CommandReply
    });
    wait_for_file_loaded(&session);
    command(&session, &["set", "pause", "no"]);
    drain(&session);

    // The bundled clip has no embedded subtitles; attach two local SRT tracks just as the
    // product's downloaded-subtitle path does.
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
    drain(&session);

    let inventory = track_inventory(&session);
    let subtitle_ids: Vec<i64> = inventory
        .subtitle_tracks()
        .map(|track| track.id.get())
        .collect();
    assert!(
        subtitle_ids.len() >= 2,
        "fixture must expose two subtitles: {subtitle_ids:?}"
    );

    let mut time_position = 0.0;
    let mut pauses = Vec::new();
    let mut cache_pauses = Vec::new();

    // Two local subtitle switches.
    for id in [subtitle_ids[0], subtitle_ids[1]] {
        let started = Instant::now();
        command(&session, &["set", "sid", &id.to_string()]);
        let elapsed = started.elapsed();
        assert_eq!(observed_pause(&session, pause_observation), None);
        println!("sid {id}: command round-trip {elapsed:?}");
        thread::sleep(Duration::from_millis(120));
        drain(&session);
    }

    // Audio track switch: the clip has one audio track, so `aid=no` then `aid=auto`.
    command(&session, &["set", "aid", "no"]);
    thread::sleep(Duration::from_millis(60));
    command(&session, &["set", "aid", "auto"]);
    thread::sleep(Duration::from_millis(120));

    // Secondary subtitle switch.
    command(
        &session,
        &["set", "secondary-sid", &subtitle_ids[1].to_string()],
    );
    thread::sleep(Duration::from_millis(120));

    // Let playback advance, then collect observed pause/cache-paused/position changes.
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        while let Some(event) = session.try_event() {
            if let EventKind::PropertyChange(change) = event.kind {
                match (change.observation_id, change.value) {
                    (id, PlaybackPropertyValue::Paused(Some(value))) if id == pause_observation => {
                        pauses.push(value);
                    }
                    (id, PlaybackPropertyValue::CachePaused(Some(value)))
                        if id == cache_observation =>
                    {
                        cache_pauses.push(value);
                    }
                    (id, PlaybackPropertyValue::TimePosition(Some(value)))
                        if id == time_observation =>
                    {
                        time_position = value;
                    }
                    _ => {}
                }
            }
        }
        thread::sleep(Duration::from_millis(10));
    }

    println!("position={time_position:.3}s; pauses={pauses:?}; cache_pauses={cache_pauses:?}");
    assert!(
        time_position > 3.5,
        "playback did not advance after switches: {time_position}"
    );
    assert!(
        !pauses.last().copied().unwrap_or(false),
        "playback did not end playing: {pauses:?}"
    );
    assert!(
        !cache_pauses.iter().any(|value| *value),
        "libmpv reported an unexpected cache stall: {cache_pauses:?}"
    );
}
