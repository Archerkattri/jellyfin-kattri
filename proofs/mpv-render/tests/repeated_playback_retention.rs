//! Standalone, opt-in retention probe for repeated local playback.
//!
//! Not part of the default workspace suite. Run with:
//!   KATTRI_TEST_LIBMPV=<verified libmpv DLL> \
//!   KATTRI_TEST_MEDIA=<local clip> \
//!   cargo test --locked -p mpv-render-proof --test repeated_playback_retention -- --ignored --nocapture
//!
//! Optional: KATTRI_RETENTION_CYCLES (default 12), KATTRI_RETENTION_MODE=idle|media,
//! KATTRI_RETENTION_OUT=<csv path>. All process counters come from the OS for this
//! test process; the harness never guesses memory figures from Rust allocation counts.

#![cfg(windows)]

use std::{
    env,
    path::PathBuf,
    process::Command,
    thread,
    time::{Duration, Instant},
};

use mpv_render_proof::{EventKind, MpvLibrary, MpvSession, PlaybackProperty};

#[derive(Clone, Copy, Debug)]
struct Sample {
    cycle: i32,
    phase: &'static str,
    private_kb: u64,
    working_set_kb: u64,
    handles: u64,
}

/// OS process counters for this PID. PowerShell is used deliberately: the probe
/// stays independent of any private FFI struct layout and reports the same
/// counters the release-validation monitor records.
fn sample(pid: u32, cycle: i32, phase: &'static str) -> Sample {
    let script = format!(
        "$p = Get-Process -Id {pid}; \
         '{{0}},{{1}},{{2}}' -f $p.PrivateMemorySize64, $p.WorkingSet64, $p.HandleCount"
    );
    let output = Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .output()
        .expect("spawn PowerShell process sampler");
    assert!(output.status.success(), "process sampler failed");
    let text = String::from_utf8(output.stdout).expect("sampler output is UTF-8");
    let values: Vec<u64> = text
        .trim()
        .split(',')
        .map(|value| value.trim().parse::<u64>().expect("numeric counter"))
        .collect();
    assert_eq!(values.len(), 3, "expected private, working set, handles");
    Sample {
        cycle,
        phase,
        private_kb: values[0] / 1024,
        working_set_kb: values[1] / 1024,
        handles: values[2],
    }
}

fn wait_for(
    session: &MpvSession,
    timeout: Duration,
    mut done: impl FnMut(EventKind) -> bool,
) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if let Some(event) = session.try_event()
            && done(event.kind)
        {
            return true;
        }
        thread::sleep(Duration::from_millis(2));
    }
    false
}

fn drain(session: &MpvSession, duration: Duration) {
    let deadline = Instant::now() + duration;
    while Instant::now() < deadline {
        while session.try_event().is_some() {}
        thread::sleep(Duration::from_millis(2));
    }
}

fn run_cycle(library: &MpvLibrary, media: Option<&str>, idle_only: bool) {
    let session = MpvSession::new_software_null(library).expect("initialize libmpv session");

    // Mirror the host's observation set. Every observation is registered on the
    // owner thread and should be released with the session.
    for property in [
        PlaybackProperty::TimePosition,
        PlaybackProperty::Paused,
        PlaybackProperty::Duration,
        PlaybackProperty::Speed,
        PlaybackProperty::Volume,
        PlaybackProperty::Mute,
        PlaybackProperty::CachePaused,
    ] {
        session
            .observe_property(property)
            .unwrap_or_else(|error| panic!("observe {property:?}: {error}"));
    }

    if !idle_only {
        let media = media.expect("KATTRI_TEST_MEDIA");
        session
            .command(&["set", "pause", "no"])
            .expect("queue start playback");
        session
            .command(&["loadfile", media, "replace"])
            .expect("queue local file");
        assert!(
            wait_for(&session, Duration::from_secs(20), |kind| kind
                == EventKind::FileLoaded),
            "libmpv did not load the local file"
        );

        // Mirror the host's per-file asynchronous requests.
        let _ = session.request_stream_snapshot();
        let _ = session.request_track_inventory();
        let _ = session.request_chapter_list();
        for property in [
            PlaybackProperty::Paused,
            PlaybackProperty::Speed,
            PlaybackProperty::Volume,
            PlaybackProperty::Mute,
            PlaybackProperty::CachePaused,
        ] {
            let _ = session.request_property(property);
        }
        drain(&session, Duration::from_millis(300));

        let _ = session.stop_playback();
        let _ = wait_for(&session, Duration::from_secs(5), |kind| {
            matches!(kind, EventKind::EndFile { .. })
        });
        drain(&session, Duration::from_millis(200));
    }

    // Drop on the same thread that created the session, as the host does.
    drop(session);
}

#[test]
#[ignore = "opt-in retention probe: requires verified libmpv, a local clip and PowerShell"]
fn repeated_local_playback_process_counters() {
    let library_path = env::var_os("KATTRI_TEST_LIBMPV")
        .expect("set KATTRI_TEST_LIBMPV to the verified libmpv DLL path");
    let media = env::var("KATTRI_TEST_MEDIA").ok();
    let idle_only = env::var("KATTRI_RETENTION_MODE").as_deref() == Ok("idle");
    if !idle_only {
        assert!(
            media.is_some(),
            "set KATTRI_TEST_MEDIA or KATTRI_RETENTION_MODE=idle"
        );
    }
    let cycles: usize = env::var("KATTRI_RETENTION_CYCLES")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(12);
    let output_path = env::var_os("KATTRI_RETENTION_OUT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/memory-beam-retention.csv")
        });

    let pid = std::process::id();
    let mut samples = Vec::new();
    samples.push(sample(pid, -2, "baseline"));
    let library = MpvLibrary::load_from_path(library_path).expect("load selected libmpv");
    samples.push(sample(pid, -1, "library-loaded"));

    // One idle session isolates the library/session floor from media caches.
    run_cycle(&library, media.as_deref(), true);
    samples.push(sample(pid, 0, "idle-session-dropped"));

    for cycle in 1..=cycles {
        run_cycle(&library, media.as_deref(), idle_only);
        samples.push(sample(
            pid,
            cycle as i32,
            if idle_only { "idle" } else { "media" },
        ));
    }
    // A few more idle sessions after the media phase: if the floor is stable,
    // prior cycles left no per-file growth behind.
    for cycle in 1..=3 {
        run_cycle(&library, media.as_deref(), true);
        samples.push(sample(pid, (cycles + cycle) as i32, "idle-after-media"));
    }

    let mut report = String::from("cycle,phase,private_kb,working_set_kb,handles\n");
    for item in &samples {
        report.push_str(&format!(
            "{},{},{},{},{}\n",
            item.cycle, item.phase, item.private_kb, item.working_set_kb, item.handles
        ));
    }
    if let Some(parent) = output_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(&output_path, &report).expect("write retention csv");
    println!("{report}");
    println!("retention_csv={}", output_path.display());

    let media_samples: Vec<&Sample> = samples
        .iter()
        .filter(|item| item.phase == "media" || item.phase == "idle")
        .collect();
    if media_samples.len() >= 2 {
        let first = media_samples.first().expect("at least one sample");
        let last = media_samples.last().expect("at least one sample");
        let private_growth_kb = last.private_kb.saturating_sub(first.private_kb);
        let handle_growth = last.handles.saturating_sub(first.handles);
        println!(
            "repeated_phase_private_growth_kb={private_growth_kb} \
             repeated_phase_handle_growth={handle_growth} \
             cycles={}",
            media_samples.len()
        );
        // OS handles are a deterministic leak signal: a session that fails to
        // close would add handles on every cycle. Small slack allows for
        // one-time audio/decoder handles that appear after the first playback.
        assert!(
            handle_growth <= 8,
            "handle count grew by {handle_growth} across {} repeated cycles: \
             sessions are not releasing OS handles",
            media_samples.len()
        );
        // Private bytes are intentionally not asserted here. The OS allocator
        // keeps a high-water mark and libmpv keeps bounded media caches, so a
        // small plateau is expected and a tight threshold would be flaky. The
        // CSV plus the idle-after-media samples are the evidence for growth.
    }
}
