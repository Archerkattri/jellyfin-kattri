//! Download manager for one profile: the set of download jobs, keyed by item ID.
//!
//! The manager starts a job from a session's authorization, and offers `list`, `pause` and
//! `resume`. Each transfer runs on its own thread with a current-thread runtime, so no public
//! method waits for network I/O.
//!
//! The job list is one JSON file in the downloads folder that the caller passes to
//! [`DownloadManager::open`] (see [`JOB_LIST_FILE`]). An entry holds the item ID, the server ID
//! and the job's [`PersistedDownload`] record. It never holds the token, the `Authorization`
//! header or the upstream URL. The URL is rebuilt from the base URL the caller passes to
//! `start` and `resume`. Both validate the base URL with the driver's default transport
//! policy: a plain-HTTP base is accepted only for loopback, private-network and link-local
//! hosts. The explicit [`crate::driver::InsecureHttpPolicy::AllowRemote`] opt-in is not
//! wired through this manager.
//!
//! A transfer owns its job while it runs, so [`JobView::running`] is true and the other fields
//! show what the transfer last returned. Live byte progress is not reported here.
//!
//! Recovery: a process crash keeps the OS page cache and the last atomic snapshot is visible;
//! a power loss can lose a Windows directory rename. The next `open` keeps the newer record and
//! ignores an older one. A terminal snapshot is never cleared before the job list proves the
//! result; a list-save error is retrievable from [`Self::take_background_error`].

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use jellyfin_api::SessionAuthorization;
use kattri_client_core::downloads::{DownloadJob, DownloadState};
#[cfg(windows)]
use kattri_platform::WindowsDiskSpace;
use serde::{Deserialize, Serialize};

use crate::driver::{
    DriverConfig, DriverError, FailureReason, OriginalFileRequest, Outcome, RequestAuth, Transfer,
    TransferProgress,
};
use crate::fs::{FsError, TempStore};
use crate::messages::Notice;
use crate::persist::{PersistError, PersistedDownload};
use crate::verify::Verification;

/// Name of the job list file inside the downloads folder.
pub const JOB_LIST_FILE: &str = "download-jobs.json";
/// The only job list format this build reads or writes.
pub const JOB_LIST_VERSION: u32 = 1;
/// A larger job list is treated as corrupt. One record is a few hundred bytes.
const MAX_LIST_BYTES: u64 = 1024 * 1024;
/// Longest accepted item or server ID. Jellyfin IDs are 32 hex digits, sometimes with dashes.
const MAX_ID_CHARS: usize = 64;
/// Temp files live in this folder under the downloads folder (the M2-13 layout).
const TEMP_SUBDIR: &str = "tmp";
/// How many numbered `.corrupt` names are tried before giving up.
const MAX_CORRUPT_NAMES: u32 = 100;

#[derive(Debug, thiserror::Error)]
pub enum ManagerError {
    #[error("download folder or job list could not be read or written: {0}")]
    Io(#[from] io::Error),
    #[error(transparent)]
    Fs(#[from] FsError),
    #[error(transparent)]
    Driver(#[from] DriverError),
    #[error(transparent)]
    Persist(#[from] PersistError),
    #[error("job list could not be encoded")]
    Encode,
    #[error("job list is too large to write")]
    ListTooLarge,
    #[error("server ID must be 1 to 64 ASCII letters, digits or '-'")]
    InvalidServerId,
    #[error("this item already has an active or completed download")]
    AlreadyTracked,
    #[error("no download exists for this item")]
    UnknownItem,
    #[error("this download is already running")]
    AlreadyRunning,
    #[error("this download is not running and cannot be paused")]
    NotPausable,
    #[error("this download cannot be resumed from its current state")]
    NotResumable,
    #[error("this download belongs to a different server")]
    ServerMismatch,
    #[error("the transfer thread could not be started")]
    ThreadStart,
}

/// What the UI shows for one job. Copied out of the manager, so it holds no handles.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JobView {
    pub item_id: String,
    /// The state the transfer last returned. While `running`, the live state is not visible.
    pub state: DownloadState,
    pub running: bool,
    pub durable_offset: u64,
    pub expected_total_length: Option<u64>,
    pub notice: Option<Notice>,
    pub verification: Option<Verification>,
    pub failure: Option<FailureReason>,
}

/// A completed download available for local handoff.
///
/// The path currently points into the manager's temporary store and retains its `.part`
/// suffix. The caller must treat it as a managed artifact, not choose its final filename.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommittedArtifact {
    pub path: PathBuf,
    pub verification: Verification,
}

/// One job as the manager keeps it in memory.
struct Entry {
    server_id: String,
    job: DownloadJob,
    temp_name: Option<String>,
    notice: Option<Notice>,
    verification: Option<Verification>,
    failure: Option<FailureReason>,
    /// Set while a transfer thread owns the job. Requesting a pause sets this flag.
    pause: Option<Arc<AtomicBool>>,
    progress: Option<TransferProgress>,
}

struct Shared {
    list_path: PathBuf,
    jobs: BTreeMap<String, Entry>,
    /// The last error a transfer thread hit that the caller could not see at the time.
    background_error: Option<ManagerError>,
}

/// Owns the download jobs of one profile. Methods take `&self`, so the UI can call them
/// from its own thread while transfers run in the background.
pub struct DownloadManager {
    shared: Arc<Mutex<Shared>>,
    driver: DriverConfig,
    recovered: Option<PathBuf>,
    dir: PathBuf,
}

impl DownloadManager {
    /// Opens the downloads folder `dir`, creating it and its `tmp` folder if needed, and loads
    /// the job list. A job list that cannot be parsed or fails validation is renamed to
    /// `download-jobs.json.corrupt` (or a numbered name), and the manager starts empty. The
    /// renamed path is available from [`Self::recovered_list`].
    pub fn open(dir: impl Into<PathBuf>) -> Result<Self, ManagerError> {
        let dir = dir.into();
        fs::create_dir_all(&dir)?;
        let store = TempStore::new(dir.join(TEMP_SUBDIR));
        store.ensure_dir()?;
        let driver = with_volume_check(DriverConfig::new(store)?);
        let list_path = dir.join(JOB_LIST_FILE);
        let (mut jobs, recovered) = load_list(&list_path)?;
        // A crash between job-list writes leaves a newer per-job snapshot on disk. Apply it
        // so a restart resumes from the last durable offset instead of re-downloading.
        restore_snapshots(&dir, &mut jobs);
        Ok(Self {
            shared: Arc::new(Mutex::new(Shared {
                list_path,
                jobs,
                background_error: None,
            })),
            driver,
            recovered,
            dir,
        })
    }

    /// The renamed copy of a job list that could not be used, if `open` found one.
    pub fn recovered_list(&self) -> Option<&Path> {
        self.recovered.as_deref()
    }

    /// Starts a new download of `item_id` from `base` (the server root URL). Returns once the
    /// job is saved as `Queued` and its thread is started, without waiting for network I/O.
    ///
    /// An item with a running, paused or completed job is refused. A failed job is replaced.
    pub fn start(
        &self,
        server_id: &str,
        base: &str,
        item_id: &str,
        auth: &SessionAuthorization,
    ) -> Result<(), ManagerError> {
        if !is_valid_id(server_id) {
            return Err(ManagerError::InvalidServerId);
        }
        let OriginalFileRequest {
            source,
            auth: request_auth,
        } = OriginalFileRequest::new(base, item_id, auth)?;
        let transfer = Transfer::from_source(&source);
        let shared = lock(&self.shared);
        if shared
            .jobs
            .get(item_id)
            .is_some_and(|entry| entry.job.snapshot().state != DownloadState::Failed)
        {
            return Err(ManagerError::AlreadyTracked);
        }
        if shared.jobs.contains_key(item_id) {
            // Only a Failed job can be replaced. Its bytes were already removed by the
            // driver, so the old terminal snapshot carries no recovery data. Clear it
            // before saving the new list: a crash between the two leaves a Failed list
            // entry with no stale snapshot to resurrect it on the next open.
            crate::persist::clear(&snapshot_path(&self.dir, item_id))?;
        }
        let entry = Entry {
            server_id: server_id.to_owned(),
            job: DownloadJob::new(),
            temp_name: None,
            notice: None,
            verification: None,
            failure: None,
            pause: Some(transfer.pause_handle()),
            progress: Some(transfer.progress_handle()),
        };
        self.launch(shared, item_id, entry, transfer, request_auth)
    }

    /// Asks a running download to pause. The transfer flushes and stops at its next check,
    /// and the state becomes `Paused` at that point; until then [`JobView::running`] stays
    /// true. Pausing a job that is already paused and idle succeeds without effect.
    pub fn pause(&self, item_id: &str) -> Result<(), ManagerError> {
        let shared = lock(&self.shared);
        let entry = shared.jobs.get(item_id).ok_or(ManagerError::UnknownItem)?;
        if let Some(flag) = &entry.pause {
            flag.store(true, Ordering::SeqCst);
            return Ok(());
        }
        if entry.job.snapshot().state == DownloadState::Paused {
            return Ok(());
        }
        Err(ManagerError::NotPausable)
    }

    /// Resumes a paused, sign-in-blocked or restored-queued download from its durable offset.
    ///
    /// `base` and `auth` come from the caller because neither is saved. `server_id` must match
    /// the one the job was started with, so a download is never resumed against another server.
    pub fn resume(
        &self,
        server_id: &str,
        base: &str,
        item_id: &str,
        auth: &SessionAuthorization,
    ) -> Result<(), ManagerError> {
        let OriginalFileRequest {
            source,
            auth: request_auth,
        } = OriginalFileRequest::new(base, item_id, auth)?;
        let shared = lock(&self.shared);
        let entry = shared.jobs.get(item_id).ok_or(ManagerError::UnknownItem)?;
        if entry.pause.is_some() {
            return Err(ManagerError::AlreadyRunning);
        }
        if entry.server_id != server_id {
            return Err(ManagerError::ServerMismatch);
        }
        if !matches!(
            entry.job.snapshot().state,
            DownloadState::Queued | DownloadState::Paused | DownloadState::NeedsAuth
        ) {
            return Err(ManagerError::NotResumable);
        }
        let transfer = Transfer::restored(
            source.url().to_owned(),
            entry.job.clone(),
            entry.temp_name.clone(),
        );
        let resumed = Entry {
            server_id: entry.server_id.clone(),
            job: entry.job.clone(),
            temp_name: entry.temp_name.clone(),
            notice: None,
            verification: None,
            failure: None,
            pause: Some(transfer.pause_handle()),
            progress: Some(transfer.progress_handle()),
        };
        self.launch(shared, item_id, resumed, transfer, request_auth)
    }

    /// Every job, sorted by item ID.
    pub fn list(&self) -> Vec<JobView> {
        let shared = lock(&self.shared);
        shared
            .jobs
            .iter()
            .map(|(item_id, entry)| {
                let snapshot = entry
                    .progress
                    .as_ref()
                    .and_then(|progress| progress.lock().ok()?.clone())
                    .unwrap_or_else(|| entry.job.snapshot().clone());
                JobView {
                    item_id: item_id.clone(),
                    state: snapshot.state,
                    running: entry.pause.is_some(),
                    durable_offset: snapshot.durable_offset,
                    expected_total_length: snapshot.expected_total_length,
                    notice: entry.notice,
                    verification: entry.verification,
                    failure: entry.failure,
                }
            })
            .collect()
    }

    /// Returns a completed artifact only after its job committed and its temp file is still a
    /// regular file. Incomplete jobs, and legacy completed jobs without a saved verification
    /// result, return `Ok(None)`.
    pub fn committed_artifact(
        &self,
        item_id: &str,
    ) -> Result<Option<CommittedArtifact>, ManagerError> {
        let shared = lock(&self.shared);
        let entry = shared.jobs.get(item_id).ok_or(ManagerError::UnknownItem)?;
        if entry.job.snapshot().state != DownloadState::Committed || entry.pause.is_some() {
            return Ok(None);
        }
        let Some(verification) = entry.verification else {
            return Ok(None);
        };
        let Some(temp_name) = entry.temp_name.as_deref() else {
            return Ok(None);
        };
        let path = TempStore::new(self.dir.join(TEMP_SUBDIR)).existing_path(temp_name)?;
        Ok(Some(CommittedArtifact { path, verification }))
    }

    /// Returns and clears the error from a transfer thread that could not be reported when it
    /// happened, such as a failed job-list save after a transfer finished. The caller must
    /// drain this after every transfer so the error reaches the UI even when list polling
    /// has stopped.
    pub fn take_background_error(&self) -> Option<ManagerError> {
        lock(&self.shared).background_error.take()
    }

    /// Saves the new entry and starts its thread. The caller holds the lock, which is released
    /// when this returns. A thread cannot reach its completion update before then.
    fn launch(
        &self,
        mut shared: MutexGuard<'_, Shared>,
        item_id: &str,
        entry: Entry,
        transfer: Transfer,
        auth: RequestAuth,
    ) -> Result<(), ManagerError> {
        let previous = shared.jobs.insert(item_id.to_owned(), entry);
        if let Err(error) = save_list(&shared) {
            restore(&mut shared, item_id, previous);
            return Err(error);
        }
        let owner = Arc::clone(&self.shared);
        let mut cfg = self.driver.clone();
        // The driver writes the durable offset here after every synced chunk, which is what
        // survives a crash between job-list saves.
        cfg.snapshot_path = Some(snapshot_path(&self.dir, item_id));
        let thread_item = item_id.to_owned();
        let spawned = thread::Builder::new()
            .name("kattri-download".to_owned())
            .spawn(move || run_transfer(owner, thread_item, transfer, cfg, auth));
        if spawned.is_err() {
            restore(&mut shared, item_id, previous);
            save_list(&shared)?;
            return Err(ManagerError::ThreadStart);
        }
        Ok(())
    }
}

/// Runs one transfer to a stop and writes what it returned back into the job map.
fn run_transfer(
    owner: Arc<Mutex<Shared>>,
    item_id: String,
    mut transfer: Transfer,
    cfg: DriverConfig,
    auth: RequestAuth,
) {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(_) => {
            // Nothing ran, so the job keeps its last state and can be resumed again.
            let mut shared = lock(&owner);
            if let Some(entry) = shared.jobs.get_mut(&item_id) {
                entry.pause = None;
                entry.progress = None;
            }
            shared.background_error = Some(ManagerError::ThreadStart);
            return;
        }
    };
    let outcome = runtime.block_on(transfer.run(&cfg, Some(&auth)));

    let mut shared = lock(&owner);
    if let Some(entry) = shared.jobs.get_mut(&item_id) {
        entry.job = transfer.job().clone();
        entry.temp_name = transfer.temp_name().map(str::to_owned);
        entry.notice = transfer.notice();
        entry.verification = transfer.verification();
        entry.failure = match outcome {
            Outcome::Failed(reason) => Some(reason),
            Outcome::Committed | Outcome::Paused | Outcome::NeedsAuth => None,
        };
        entry.pause = None;
        entry.progress = None;
    }
    if let Err(error) = save_list(&shared) {
        shared.background_error = Some(error);
    }
    // The terminal snapshot is the crash-recovery result. Never clear it: the job list
    // already carries the same terminal state, and removing the snapshot could destroy
    // the only durable proof if the list write were later found incomplete.
}

/// Refuses a fresh temp file when the volume cannot hold the file (M3-09). Only the Windows
/// volume check exists, so other platforms run without it until one is added.
#[cfg(windows)]
fn with_volume_check(mut driver: DriverConfig) -> DriverConfig {
    driver.disk_space = Some(Arc::new(WindowsDiskSpace));
    driver
}

#[cfg(not(windows))]
fn with_volume_check(driver: DriverConfig) -> DriverConfig {
    driver
}

/// Per-job crash snapshot beside the job list. The driver writes it after every synced chunk.
fn snapshot_path(dir: &Path, item_id: &str) -> PathBuf {
    dir.join(format!("{item_id}.download.json"))
}

/// Overlay a newer per-job snapshot onto the loaded job list so an interrupted transfer resumes
/// from its last durable offset instead of from zero.
fn restore_snapshots(dir: &Path, jobs: &mut BTreeMap<String, Entry>) {
    for (item_id, entry) in jobs.iter_mut() {
        let Ok(record) = crate::persist::load(&snapshot_path(dir, item_id)) else {
            continue;
        };
        let verification = record.verification;
        let Ok((job, temp_name)) = record.into_job() else {
            continue;
        };
        let restored_state = job.snapshot().state;
        let restored_offset = job.snapshot().durable_offset;
        if restored_state == DownloadState::Cancelled
            || (restored_state == DownloadState::Committed && verification.is_none())
        {
            continue;
        }
        // A terminal snapshot from a crash before the list save is authoritative. Offset
        // cannot identify attempts: a valid newer failure may legitimately have fewer
        // durable bytes than an earlier terminal entry, so a terminal snapshot wins on
        // state, not on offset. `start` clears the old snapshot before saving a new list,
        // which prevents a stale terminal snapshot from outliving its attempt.
        // A non-terminal snapshot may only advance the durable offset, never replace a
        // terminal job.
        let restoring_terminal = matches!(
            restored_state,
            DownloadState::Committed | DownloadState::Failed
        );
        let entry_terminal = matches!(
            entry.job.snapshot().state,
            DownloadState::Committed | DownloadState::Failed
        );
        if !restoring_terminal
            && (entry_terminal || restored_offset < entry.job.snapshot().durable_offset)
        {
            continue;
        }
        // A snapshot has no failure code. A crash before the list save cannot have added a
        // new reason, so keep the list's reason when the snapshot replaces the job.
        entry.job = job;
        entry.verification = verification;
        if temp_name.is_some() {
            entry.temp_name = temp_name;
        }
    }
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    // Every update leaves the map consistent, so a lock poisoned by a panic is still usable.
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

fn restore(shared: &mut Shared, item_id: &str, previous: Option<Entry>) {
    match previous {
        Some(entry) => {
            shared.jobs.insert(item_id.to_owned(), entry);
        }
        None => {
            shared.jobs.remove(item_id);
        }
    }
}

pub(crate) fn is_valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_ID_CHARS
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JobListFile {
    schema_version: u32,
    jobs: Vec<JobListEntry>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JobListEntry {
    item_id: String,
    server_id: String,
    record: PersistedDownload,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    verification: Option<Verification>,
    /// Exact failure reason, stored as a code so a restart can show it again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    failure_code: Option<String>,
}

impl JobListEntry {
    fn failure(&self) -> Option<FailureReason> {
        self.failure_code
            .as_deref()
            .and_then(crate::messages::failure_from_code)
    }
}

enum Loaded {
    Missing,
    Valid(BTreeMap<String, Entry>),
    Corrupt,
}

fn load_list(path: &Path) -> Result<(BTreeMap<String, Entry>, Option<PathBuf>), ManagerError> {
    match read_list(path)? {
        Loaded::Missing => Ok((BTreeMap::new(), None)),
        Loaded::Valid(jobs) => Ok((jobs, None)),
        Loaded::Corrupt => {
            let moved = move_aside(path)?;
            Ok((BTreeMap::new(), Some(moved)))
        }
    }
}

fn read_list(path: &Path) -> Result<Loaded, ManagerError> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Loaded::Missing),
        Err(error) => return Err(ManagerError::Io(error)),
    };
    let mut bytes = Vec::new();
    file.take(MAX_LIST_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_LIST_BYTES {
        return Ok(Loaded::Corrupt);
    }
    Ok(match parse_list(&bytes) {
        Some(jobs) => Loaded::Valid(jobs),
        None => Loaded::Corrupt,
    })
}

/// Parses and validates a job list. Any failure, including an unknown format version, a bad
/// ID, a record that fails validation, or a duplicate item, makes the whole file corrupt.
fn parse_list(bytes: &[u8]) -> Option<BTreeMap<String, Entry>> {
    let file: JobListFile = serde_json::from_slice(bytes).ok()?;
    if file.schema_version != JOB_LIST_VERSION {
        return None;
    }
    let mut jobs = BTreeMap::new();
    for entry in file.jobs {
        if !is_valid_id(&entry.item_id) || !is_valid_id(&entry.server_id) {
            return None;
        }
        let failure = entry.failure();
        let (job, temp_name) = entry.record.into_job().ok()?;
        let restored = Entry {
            server_id: entry.server_id,
            job,
            temp_name,
            notice: None,
            verification: entry.verification,
            failure,
            pause: None,
            progress: None,
        };
        if jobs.insert(entry.item_id, restored).is_some() {
            return None;
        }
    }
    Some(jobs)
}

/// Writes the whole job list. Each record is validated before encoding, so a value that
/// carries a URL or credential text is refused rather than written.
fn save_list(shared: &Shared) -> Result<(), ManagerError> {
    let file = JobListFile {
        schema_version: JOB_LIST_VERSION,
        jobs: shared
            .jobs
            .iter()
            .map(|(item_id, entry)| JobListEntry {
                item_id: item_id.clone(),
                server_id: entry.server_id.clone(),
                record: PersistedDownload::capture(
                    entry.job.snapshot(),
                    entry.temp_name.as_deref(),
                ),
                verification: entry.verification,
                failure_code: entry.failure.as_ref().map(crate::messages::failure_code),
            })
            .collect(),
    };
    for entry in &file.jobs {
        entry.record.validate()?;
    }
    let bytes = serde_json::to_vec(&file).map_err(|_| ManagerError::Encode)?;
    if bytes.len() as u64 > MAX_LIST_BYTES {
        return Err(ManagerError::ListTooLarge);
    }
    crate::fs::write_atomic(&shared.list_path, &bytes)?;
    Ok(())
}

/// Renames an unusable job list to `<name>.corrupt`, or `<name>.corrupt.<n>` when that name is
/// taken, so an earlier copy is never overwritten.
fn move_aside(path: &Path) -> Result<PathBuf, ManagerError> {
    let base = path.as_os_str().to_owned();
    for attempt in 0..MAX_CORRUPT_NAMES {
        let mut name = base.clone();
        name.push(".corrupt");
        if attempt > 0 {
            name.push(format!(".{attempt}"));
        }
        let destination = PathBuf::from(name);
        if !destination.exists() {
            fs::rename(path, &destination)?;
            return Ok(destination);
        }
    }
    Err(ManagerError::Io(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "no free name for the corrupt job list",
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::persist::{self, PersistedDownload, PersistedState};
    use kattri_client_core::downloads::DownloadJob;

    fn entry() -> Entry {
        Entry {
            server_id: "server-1".to_owned(),
            job: DownloadJob::new(),
            temp_name: None,
            notice: None,
            verification: None,
            failure: None,
            pause: None,
            progress: None,
        }
    }

    #[test]
    fn failed_snapshot_recovers_after_interruption_before_list_save() {
        use kattri_client_core::downloads::{DownloadSnapshot, Validators};

        let dir = tempfile::tempdir().expect("tempdir");
        let mut jobs = BTreeMap::new();
        jobs.insert("item-1".to_owned(), entry());
        save_list(&Shared {
            list_path: dir.path().join(JOB_LIST_FILE),
            jobs,
            background_error: None,
        })
        .expect("queued list");
        let snapshot = DownloadSnapshot {
            state: DownloadState::Failed,
            validators: Validators::default(),
            expected_total_length: Some(3),
            durable_offset: 3,
        };
        let record = PersistedDownload::capture(&snapshot, Some("0123456789abcdef.part"));
        persist::save(&snapshot_path(dir.path(), "item-1"), &record).expect("terminal checkpoint");
        let reopened = DownloadManager::open(dir.path()).expect("reopen");
        assert_eq!(reopened.list()[0].state, DownloadState::Failed);
        assert!(
            reopened
                .committed_artifact("item-1")
                .expect("lookup")
                .is_none()
        );
    }

    #[test]
    fn committed_snapshot_recovers_after_interruption_before_list_save() {
        use kattri_client_core::downloads::{DownloadSnapshot, Validators};

        let dir = tempfile::tempdir().expect("tempdir");
        let name = "0123456789abcdef.part";
        fs::create_dir_all(dir.path().join(TEMP_SUBDIR)).expect("temp dir");
        fs::write(dir.path().join(TEMP_SUBDIR).join(name), b"abc").expect("bytes");
        let mut jobs = BTreeMap::new();
        jobs.insert("item-1".to_owned(), entry());
        let shared = Shared {
            list_path: dir.path().join(JOB_LIST_FILE),
            jobs,
            background_error: None,
        };
        save_list(&shared).expect("queued list");
        let snapshot = DownloadSnapshot {
            state: DownloadState::Committed,
            validators: Validators::default(),
            expected_total_length: Some(3),
            durable_offset: 3,
        };
        let mut record = PersistedDownload::capture(&snapshot, Some(name));
        record.verification = Some(Verification::Verified);
        persist::save(&snapshot_path(dir.path(), "item-1"), &record).expect("terminal checkpoint");

        let reopened = DownloadManager::open(dir.path()).expect("reopen");
        let artifact = reopened
            .committed_artifact("item-1")
            .expect("lookup")
            .expect("artifact");
        assert_eq!(artifact.verification, Verification::Verified);
        assert_eq!(fs::read(artifact.path).expect("bytes"), b"abc");
        assert_eq!(reopened.list()[0].state, DownloadState::Committed);
    }

    #[test]
    fn stale_snapshot_cannot_downgrade_committed_list_on_reopen() {
        use kattri_client_core::downloads::{DownloadSnapshot, Validators};

        // A stale snapshot from a superseded attempt must not replace the committed list,
        // whether its offset is lower or exactly equal.
        for stale_offset in [1, 3] {
            let dir = tempfile::tempdir().expect("tempdir");
            let snapshot = DownloadSnapshot {
                state: DownloadState::Committed,
                validators: Validators::default(),
                expected_total_length: Some(3),
                durable_offset: 3,
            };
            let mut committed = entry();
            committed.job = DownloadJob::from_snapshot(snapshot).expect("job");
            committed.temp_name = Some("0123456789abcdef.part".to_owned());
            committed.verification = Some(Verification::Verified);
            let mut jobs = BTreeMap::new();
            jobs.insert("item-1".to_owned(), committed);
            save_list(&Shared {
                list_path: dir.path().join(JOB_LIST_FILE),
                jobs,
                background_error: None,
            })
            .expect("list");
            let stale = PersistedDownload {
                version: persist::FORMAT_VERSION,
                state: PersistedState::Queued,
                etag: None,
                last_modified: None,
                expected_total_length: Some(3),
                durable_offset: stale_offset,
                temp_name: Some("fedcba9876543210.part".to_owned()),
                verification: None,
            };
            persist::save(&snapshot_path(dir.path(), "item-1"), &stale).expect("stale snapshot");
            let reopened = DownloadManager::open(dir.path()).expect("reopen");
            let view = &reopened.list()[0];
            assert_eq!(view.state, DownloadState::Committed);
            assert_eq!(view.durable_offset, 3);
            assert_eq!(view.verification, Some(Verification::Verified));
        }
    }

    #[test]
    fn background_error_is_taken_once_and_not_repeated() {
        let dir = tempfile::tempdir().expect("tempdir");
        let manager = DownloadManager::open(dir.path()).expect("open");
        let error = ManagerError::Io(io::Error::new(io::ErrorKind::PermissionDenied, "seeded"));
        lock(&manager.shared).background_error = Some(error);
        let first = manager.take_background_error();
        assert!(first.is_some(), "first caller sees the late error");
        assert!(
            manager.take_background_error().is_none(),
            "error is cleared once taken"
        );
    }

    #[test]
    fn failure_reason_survives_a_restart_of_the_job_list() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut jobs = BTreeMap::new();
        let mut failed = entry();
        failed.failure = Some(FailureReason::Http(503));
        jobs.insert("item-1".to_owned(), failed);
        save_list(&Shared {
            list_path: dir.path().join(JOB_LIST_FILE),
            jobs,
            background_error: None,
        })
        .expect("list");

        let list = fs::read_to_string(dir.path().join(JOB_LIST_FILE)).expect("list bytes");
        assert!(
            list.contains("http:503"),
            "exact reason is stored as a code"
        );
        assert!(!list.contains("token"), "no credential text in the list");
        let reopened = DownloadManager::open(dir.path()).expect("reopen");
        assert_eq!(reopened.list()[0].failure, Some(FailureReason::Http(503)));
    }

    async fn start_auth_server() -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let base = format!("http://{}", listener.local_addr().expect("addr"));
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut head = Vec::new();
                let mut chunk = [0u8; 1024];
                while let Ok(n) = socket.read(&mut chunk).await {
                    if n == 0 {
                        break;
                    }
                    head.extend_from_slice(&chunk[..n]);
                    if head.windows(4).any(|w| w == b"\r\n\r\n") {
                        break;
                    }
                }
                let is_auth = head.starts_with(b"POST /Users/AuthenticateByName")
                    || head.starts_with(b"GET /Users/AuthenticateByName");
                if !is_auth {
                    // Stall the transfer so the test observes the state saved by `start`.
                    tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                    continue;
                }
                let body = r#"{"AccessToken":"test-token","User":{"Id":"u","Name":"tester"},"ServerId":"server-1"}"#;
                let reply = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(reply.as_bytes()).await;
            }
        });
        base
    }

    async fn authorization_for(base: &str) -> jellyfin_api::SessionAuthorization {
        let config = jellyfin_api::ClientConfig::new(
            base,
            "Kattri test",
            "test device",
            "device-id",
            "test-version",
        )
        .expect("valid config");
        let client = jellyfin_api::JellyfinClient::new(config).expect("loopback HTTP");
        let session = client
            .authenticate("tester", "test-password")
            .await
            .expect("sign in");
        client.session_authorization(&session)
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn retry_clears_the_old_snapshot_before_writing_the_new_list() {
        use kattri_client_core::downloads::{DownloadSnapshot, Validators};

        let dir = tempfile::tempdir().expect("tempdir");
        let snapshot = snapshot_path(dir.path(), "item-1");
        let failed_snapshot = DownloadSnapshot {
            state: DownloadState::Failed,
            validators: Validators::default(),
            expected_total_length: Some(3),
            durable_offset: 3,
        };
        let record = PersistedDownload::capture(&failed_snapshot, Some("0123456789abcdef.part"));
        persist::save(&snapshot, &record).expect("old failure snapshot");
        let mut failed = entry();
        failed.job = DownloadJob::from_snapshot(failed_snapshot).expect("failed job");
        failed.temp_name = Some("0123456789abcdef.part".to_owned());
        failed.failure = Some(FailureReason::ChecksumMismatch);
        let mut jobs = BTreeMap::new();
        jobs.insert("item-1".to_owned(), failed);
        save_list(&Shared {
            list_path: dir.path().join(JOB_LIST_FILE),
            jobs,
            background_error: None,
        })
        .expect("failed list");

        let base = start_auth_server().await;
        let auth = authorization_for(&base).await;
        let manager = DownloadManager::open(dir.path()).expect("open");
        manager
            .start("server-1", &base, "item-1", &auth)
            .expect("retry failed item");

        // The new attempt's list is saved only after the stale terminal snapshot is gone.
        // A crash at either point therefore cannot resurrect the old Failed state.
        assert!(
            !snapshot.exists(),
            "stale terminal snapshot was cleared first"
        );
        let list = fs::read_to_string(dir.path().join(JOB_LIST_FILE)).expect("list");
        assert!(list.contains("queued"), "list records the new attempt");
    }

    #[test]
    fn terminal_failure_snapshot_wins_even_with_fewer_durable_bytes() {
        use kattri_client_core::downloads::{DownloadSnapshot, Validators};

        let dir = tempfile::tempdir().expect("tempdir");
        let old = DownloadSnapshot {
            state: DownloadState::Failed,
            validators: Validators::default(),
            expected_total_length: Some(100),
            durable_offset: 80,
        };
        let mut entry_with_failure = entry();
        entry_with_failure.job = DownloadJob::from_snapshot(old).expect("old failed job");
        entry_with_failure.temp_name = Some("0123456789abcdef.part".to_owned());
        entry_with_failure.failure = Some(FailureReason::ChecksumMismatch);
        let mut jobs = BTreeMap::new();
        jobs.insert("item-1".to_owned(), entry_with_failure);
        save_list(&Shared {
            list_path: dir.path().join(JOB_LIST_FILE),
            jobs,
            background_error: None,
        })
        .expect("old list");

        let newer = DownloadSnapshot {
            state: DownloadState::Failed,
            validators: Validators::default(),
            expected_total_length: Some(20),
            durable_offset: 5,
        };
        let record = PersistedDownload::capture(&newer, Some("fedcba9876543210.part"));
        persist::save(&snapshot_path(dir.path(), "item-1"), &record).expect("newer failure");

        let reopened = DownloadManager::open(dir.path()).expect("reopen");
        let view = &reopened.list()[0];
        assert_eq!(view.state, DownloadState::Failed);
        assert_eq!(view.durable_offset, 5, "offset does not identify attempts");
    }

    #[test]
    fn a_newer_snapshot_restores_the_durable_offset_on_open() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut jobs = BTreeMap::new();
        jobs.insert("item-1".to_owned(), entry());

        let record = PersistedDownload {
            version: persist::FORMAT_VERSION,
            state: PersistedState::Queued,
            etag: Some("\"v1\"".to_owned()),
            last_modified: None,
            expected_total_length: Some(100),
            durable_offset: 40,
            temp_name: Some("0123456789abcdef.part".to_owned()),
            verification: None,
        };
        persist::save(&snapshot_path(dir.path(), "item-1"), &record).expect("snapshot");

        restore_snapshots(dir.path(), &mut jobs);

        let restored = &jobs["item-1"];
        assert_eq!(restored.job.snapshot().durable_offset, 40);
        assert_eq!(restored.temp_name.as_deref(), Some("0123456789abcdef.part"));
    }

    #[test]
    fn a_snapshot_older_than_the_job_list_is_ignored() {
        use kattri_client_core::downloads::{DownloadSnapshot, Validators};

        let dir = tempfile::tempdir().expect("tempdir");
        let job = DownloadJob::from_snapshot(DownloadSnapshot {
            state: DownloadState::Queued,
            validators: Validators {
                etag: Some("\"v1\"".to_owned()),
                last_modified: None,
            },
            expected_total_length: Some(100),
            durable_offset: 40,
        })
        .expect("restored job");
        let mut jobs = BTreeMap::new();
        jobs.insert("item-1".to_owned(), Entry { job, ..entry() });

        // The snapshot on disk is behind the job list; it must not move the offset back.
        let record = PersistedDownload {
            version: persist::FORMAT_VERSION,
            state: PersistedState::Queued,
            etag: Some("\"v1\"".to_owned()),
            last_modified: None,
            expected_total_length: Some(100),
            durable_offset: 10,
            temp_name: Some("0123456789abcdef.part".to_owned()),
            verification: None,
        };
        persist::save(&snapshot_path(dir.path(), "item-1"), &record).expect("snapshot");
        restore_snapshots(dir.path(), &mut jobs);
        assert_eq!(jobs["item-1"].job.snapshot().durable_offset, 40);
    }
}
