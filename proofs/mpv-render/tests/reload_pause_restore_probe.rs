//! Opt-in real-libmpv probe of the reload pause/restore ordering used by the
//! burn-in subtitle replacement path in `mpv_host::load_relay`.
//!
//! The production host does: set pause=yes, queue loadfile replace, then
//! immediately set pause=no. This probe measures where playback resumes when
//! the unpause is applied before vs. after libmpv emits FileLoaded.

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

fn command(session: &MpvSession, args: &[&str]) {
    let id = session.command(args).expect("command queued");
    let reply = wait_for(session, |event| {
        event.request_id == id.get() && event.kind == EventKind::CommandReply
    });
    assert_eq!(reply.error, 0, "command {args:?}");
}

fn run_case(session: &MpvSession, unpause_after_load: bool) -> (f64, Vec<bool>) {
    command(session, &["set", "pause", "yes"]);
    command(session, &["set", "start", "3"]);
    let clip = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/clip-h264-aac.mkv"
    );
    let load = session
        .command(&["loadfile", clip, "replace"])
        .expect("load queued");
    wait_for(session, |event| {
        event.request_id == load.get() && event.kind == EventKind::CommandReply
    });
    if unpause_after_load {
        wait_for(session, |event| event.kind == EventKind::FileLoaded);
    }
    command(session, &["set", "pause", "no"]);
    if !unpause_after_load {
        wait_for(session, |event| event.kind == EventKind::FileLoaded);
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut position = 0.0;
    let mut pauses = Vec::new();
    while Instant::now() < deadline {
        while let Some(event) = session.try_event() {
            if let EventKind::PropertyChange(change) = event.kind {
                match (change.property, change.value) {
                    (
                        PlaybackProperty::TimePosition,
                        PlaybackPropertyValue::TimePosition(Some(value)),
                    ) => position = value,
                    (PlaybackProperty::Paused, PlaybackPropertyValue::Paused(Some(value))) => {
                        pauses.push(value)
                    }
                    _ => {}
                }
            }
        }
        thread::sleep(Duration::from_millis(10));
    }
    (position, pauses)
}

#[test]
#[ignore = "requires a local libmpv DLL and the bundled clip"]
fn immediate_unpause_after_reload_advances_playback() {
    let library = MpvLibrary::load_from_path(
        env::var_os("KATTRI_TEST_LIBMPV").expect("set KATTRI_TEST_LIBMPV to a local libmpv DLL"),
    )
    .expect("load libmpv");
    let session = MpvSession::new_software_null(&library).expect("initialize session");
    session
        .observe_property(PlaybackProperty::TimePosition)
        .expect("observe position");
    session
        .observe_property(PlaybackProperty::Paused)
        .expect("observe pause");

    let immediate = run_case(&session, false);
    println!(
        "unpause before FileLoaded: position={:.3}s; pauses={:?}",
        immediate.0, immediate.1
    );

    let after = run_case(&session, true);
    println!(
        "unpause after FileLoaded: position={:.3}s; pauses={:?}",
        after.0, after.1
    );

    assert!(
        immediate.0 > 3.5,
        "immediate restore stalled: {immediate:?}"
    );
    assert!(after.0 > 3.5, "post-load restore stalled: {after:?}");
}
