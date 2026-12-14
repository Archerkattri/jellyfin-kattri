//! Own the loopback relay for as long as the desktop player is running.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use jellyfin_playback_relay::RelayHandle;

#[derive(Clone, Copy)]
enum Player {
    Mpv,
    Vlc,
}

impl Player {
    fn name(self) -> &'static str {
        match self {
            Self::Mpv => "MPV",
            Self::Vlc => "VLC",
        }
    }

    fn executable(self) -> Option<PathBuf> {
        let name = match self {
            Self::Mpv => "mpv",
            Self::Vlc => "vlc",
        };
        let executable = if cfg!(windows) {
            format!("{name}.exe")
        } else {
            name.to_owned()
        };
        let from_path = std::env::var_os("PATH").and_then(|path| {
            std::env::split_paths(&path)
                .filter(|directory| directory.is_absolute())
                .map(|directory| directory.join(&executable))
                .find(|path| path.is_file())
        });
        from_path.or_else(|| match self {
            Self::Vlc if cfg!(windows) => ["ProgramFiles", "ProgramFiles(x86)"]
                .into_iter()
                .filter_map(std::env::var_os)
                .map(|root| PathBuf::from(root).join("VideoLAN/VLC/vlc.exe"))
                .find(|path| path.is_absolute() && path.is_file()),
            Self::Vlc if cfg!(target_os = "macos") => {
                let path = PathBuf::from("/Applications/VLC.app/Contents/MacOS/VLC");
                path.is_file().then_some(path)
            }
            _ => None,
        })
    }

    fn command(self, executable: PathBuf, start_ticks: Option<i64>) -> Command {
        let mut command = Command::new(executable);
        match self {
            Self::Mpv => {
                command.args(["--no-config", "--no-terminal"]);
            }
            Self::Vlc => {
                command.args([
                    "--ignore-config",
                    "--no-one-instance",
                    "--play-and-exit",
                    "--no-media-library",
                    "--no-metadata-network-access",
                ]);
                #[cfg(any(target_os = "windows", target_os = "linux"))]
                command.args(["--intf=qt", "--no-qt-privacy-ask"]);
            }
        }
        if let Some(ticks) = start_ticks.filter(|ticks| *ticks > 0) {
            let seconds = ticks as f64 / 10_000_000.0;
            let flag = match self {
                Self::Mpv => "--start",
                Self::Vlc => "--start-time",
            };
            command.arg(format!("{flag}={seconds:.3}"));
        }
        command
    }
}

pub(crate) struct ExternalPlayback {
    child: Option<Child>,
    _relay: RelayHandle,
}

impl ExternalPlayback {
    pub(crate) fn launch(
        relay_url: &str,
        start_ticks: Option<i64>,
    ) -> Option<(Child, &'static str)> {
        [Player::Mpv, Player::Vlc].into_iter().find_map(|player| {
            let executable = player.executable()?;
            let child = player
                .command(executable, start_ticks)
                .args(["--", relay_url])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .ok()?;
            Some((child, player.name()))
        })
    }

    pub(crate) fn new(child: Child, relay: RelayHandle) -> Self {
        Self {
            child: Some(child),
            _relay: relay,
        }
    }

    pub(crate) fn running(&mut self) -> bool {
        self.child
            .as_mut()
            .is_some_and(|child| child.try_wait().is_ok_and(|status| status.is_none()))
    }
}

impl Drop for ExternalPlayback {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take()
            && child.try_wait().is_ok_and(|status| status.is_none())
        {
            let _ = child.kill();
            // Reap off the UI thread so a hung external player cannot stall frame rendering.
            let _ = std::thread::Builder::new()
                .name("jetfin-external-reaper".into())
                .spawn(move || {
                    let _ = child.wait();
                });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_players_use_their_own_resume_flags() {
        for (player, flag) in [
            (Player::Mpv, "--start=42.500"),
            (Player::Vlc, "--start-time=42.500"),
        ] {
            let launch = player.command(PathBuf::from("player"), Some(425_000_000));
            assert!(launch.get_args().any(|arg| arg == flag));
        }
    }
}
