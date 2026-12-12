//! Feedback and crash reports (beta design §5.2): what a report holds, the outbox that keeps
//! feedback until it is sent, and the thread that sends reports to the site.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, SystemTime};

use eframe::egui::Context;
use parking_lot::{Mutex, const_mutex};
use serde::{Deserialize, Serialize};

use crate::{net, replace_file, update};

/// The most the site takes in one report, bytes.
pub const MAX_BYTES: usize = 32 * 1024;
/// The folder in the data folder that keeps feedback not sent yet.
const OUTBOX: &str = "Outbox";
/// How long one report may take to send.
const TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Feedback,
    Crash,
}

/// A report as the site takes it (design §12, Site).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub kind: Kind,
    /// The app's version.
    pub version: String,
    pub os: String,
    /// What the user wrote, or the panic's message.
    pub message: String,
    /// Feedback only: where to answer, if the user gave it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// Crash reports only: where in the code it happened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backtrace: Option<String>,
}

impl Report {
    /// Feedback with `message`, and `email` unless it is blank.
    pub fn feedback(message: &str, email: &str) -> Self {
        let email = email.trim();
        Self {
            kind: Kind::Feedback,
            version: env!("CARGO_PKG_VERSION").to_owned(),
            os: os(),
            message: message.trim().to_owned(),
            email: (!email.is_empty()).then(|| email.to_owned()),
            backtrace: None,
        }
    }

    /// A crash report, cut to fit what the site takes: the end of a long backtrace goes
    /// first, then the end of a long message.
    pub fn crash(message: &str, backtrace: &str) -> Self {
        let mut report = Self {
            kind: Kind::Crash,
            version: env!("CARGO_PKG_VERSION").to_owned(),
            os: os(),
            message: message.to_owned(),
            email: None,
            backtrace: Some(backtrace.to_owned()),
        };
        while let Some(over) = report
            .json()
            .len()
            .checked_sub(MAX_BYTES)
            .filter(|&n| n > 0)
        {
            match &mut report.backtrace {
                Some(backtrace) if backtrace.len() > over + CUT.len() => cut(backtrace, over),
                Some(_) => report.backtrace = None,
                None => cut(&mut report.message, over),
            }
        }
        report
    }

    pub fn json(&self) -> String {
        serde_json::to_string(self).expect("a report serializes")
    }
}

/// Says where a text was cut.
const CUT: &str = "\n… (cut to fit)";

/// Takes enough off the end of `text` that its JSON is at least `over` bytes shorter with
/// [`CUT`] added, back to a line's end where one is near, and says so.
fn cut(text: &mut String, over: usize) {
    let wanted = over + CUT.chars().map(json_len).sum::<usize>();
    let mut freed = 0;
    let mut keep = text.len();
    for (at, c) in text.char_indices().rev() {
        if freed >= wanted {
            break;
        }
        freed += json_len(c);
        keep = at;
    }
    // Back to the end of a line, if one is near.
    let line = text[..keep].rfind('\n').filter(|&end| keep - end < 200);
    text.truncate(line.unwrap_or(keep));
    text.push_str(CUT);
}

/// The bytes `c` takes in a JSON string, escaped as serde_json escapes it.
fn json_len(c: char) -> usize {
    match c {
        '"' | '\\' | '\n' | '\r' | '\t' | '\u{8}' | '\u{c}' => 2,
        c if c < ' ' => 6,
        c => c.len_utf8(),
    }
}

/// The system, as reports name it: "Linux x86_64", "macOS aarch64", "Windows x86_64".
pub fn os() -> String {
    let name = match std::env::consts::OS {
        "linux" => "Linux",
        "macos" => "macOS",
        "windows" => "Windows",
        other => other,
    };
    format!("{name} {}", std::env::consts::ARCH)
}

/// The site's address for reports.
pub fn endpoint() -> String {
    format!("{}/api/report", update::SITE)
}

/// What became of a report, or of all of a batch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The site has it.
    Sent,
    /// Not sent now (offline, or too many reports lately): it is kept for the next launch.
    Kept,
    /// The site can never take it, as it said with this status and reason; it is not kept.
    Refused { status: u16, reason: String },
    /// Not sent, and there was nowhere to keep it.
    Lost,
}

impl Outcome {
    /// What happened, in a sentence or two for the user.
    pub fn text(&self) -> String {
        match self {
            Outcome::Sent => "Sent. Thank you.".to_owned(),
            Outcome::Kept => {
                "It couldn't be sent now, so it's kept. It goes the next time the app starts."
                    .to_owned()
            }
            Outcome::Refused { reason, .. } => {
                format!("The site refused it, so it isn't kept. It said: {reason}")
            }
            Outcome::Lost => "It couldn't be sent, and there's nowhere to keep it.".to_owned(),
        }
    }
}

/// A report to send: a file that keeps it, deleted once the site has it or refuses it, or
/// the report alone.
#[derive(Clone, Debug)]
pub enum Parcel {
    File(PathBuf),
    Json(String),
}

/// Sends `report`'s JSON to `endpoint`. A status of 400, 413 or 415 says the report itself
/// can never be taken, and the site's answer says why; anything else that fails (no
/// network, a timeout, 429 for too many, a status the site may answer otherwise later) may
/// pass another time.
pub fn send(endpoint: &str, json: &str) -> Outcome {
    match net::post_json(endpoint, json, TIMEOUT) {
        Ok(answer) if (200..300).contains(&answer.status) => Outcome::Sent,
        Ok(answer) if matches!(answer.status, 400 | 413 | 415) => Outcome::Refused {
            status: answer.status,
            reason: reason(&answer.body, answer.status),
        },
        _ => Outcome::Kept,
    }
}

/// The site's reason for refusing a report, from its answer's `body`: its first line, cut
/// to 300 characters, or the status if it gave none.
fn reason(body: &str, status: u16) -> String {
    let line = body.trim().lines().next().unwrap_or_default().trim();
    if line.is_empty() {
        return format!("error {status}.");
    }
    match line.char_indices().nth(300) {
        Some((at, _)) => format!("{}…", &line[..at]),
        None => line.to_owned(),
    }
}

/// Sends `parcel` to `endpoint`, if there is one; a file is deleted once the site has it or
/// refuses it, and kept otherwise.
pub fn deliver(endpoint: Option<&str>, parcel: &Parcel) -> Outcome {
    let outcome = match (endpoint, parcel) {
        (None, Parcel::File(_)) => return Outcome::Kept,
        (None, Parcel::Json(_)) => return Outcome::Lost,
        (Some(endpoint), Parcel::Json(json)) => match send(endpoint, json) {
            Outcome::Kept => Outcome::Lost,
            outcome => outcome,
        },
        (Some(endpoint), Parcel::File(path)) => match std::fs::read_to_string(path) {
            Ok(json) => send(endpoint, &json),
            // Gone since it was listed, as another copy of the app sent it.
            Err(_) => return Outcome::Sent,
        },
    };
    if let (Outcome::Sent | Outcome::Refused { .. }, Parcel::File(path)) = (&outcome, parcel) {
        let _ = std::fs::remove_file(path);
    }
    outcome
}

/// Held by the batch being sent, so the app sends one batch at a time: the launch's, the
/// feedback sheet's and the crash sheet's wait for each other, and never send one file
/// twice at once.
static SENDING: Mutex<()> = const_mutex(());

/// Sends `parcels` one after another on a thread of its own, once no other batch is being
/// sent, stopping at one that is kept, as the rest would be too. Their outcome together
/// comes on the channel, and the thread asks `ctx` for a frame: kept if any was, else
/// refused if any was, else sent.
pub fn spawn(ctx: &Context, endpoint: Option<String>, parcels: Vec<Parcel>) -> Receiver<Outcome> {
    let (send, outcome) = mpsc::channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let _sending = SENDING.lock();
        let mut all = Outcome::Sent;
        for parcel in &parcels {
            match deliver(endpoint.as_deref(), parcel) {
                Outcome::Sent => {}
                refused @ Outcome::Refused { .. } => all = refused,
                kept => {
                    all = kept;
                    break;
                }
            }
        }
        // Fails only if the app closed meanwhile.
        let _ = send.send(all);
        ctx.request_repaint();
    });
    outcome
}

/// Where reports go, and what waited at launch.
pub struct Reports {
    /// The site's address for reports; none: nowhere, as in tests, which set a stand-in.
    pub endpoint: Option<String>,
    pub outbox: Outbox,
    /// Where crash reports wait for a yes; none without a data folder.
    pub crashes: Option<PathBuf>,
    launch: Launch,
}

/// The reports that waited at launch: sent at the first frame, then their outcome.
enum Launch {
    Due,
    Sending(Receiver<Outcome>),
    Done,
}

impl Reports {
    /// The reports kept in the data folder `data`.
    pub fn new(data: Option<&Path>) -> Self {
        Self {
            endpoint: (!cfg!(test)).then(endpoint),
            outbox: Outbox::new(data),
            crashes: data.map(crate::crash::folder),
            launch: Launch::Due,
        }
    }

    /// At the first call, sends the feedback waiting in the outbox, and the crash reports
    /// waiting if `crashes_allowed` (Settings' Send crash reports), on a thread of their own.
    /// Later calls take the outcome once it has come.
    pub fn launch(&mut self, ctx: &Context, crashes_allowed: bool) {
        match &self.launch {
            Launch::Due => {
                let mut waiting = self.outbox.waiting();
                if crashes_allowed && let Some(crashes) = &self.crashes {
                    waiting.extend(reports_in(crashes));
                }
                self.launch = if waiting.is_empty() {
                    Launch::Done
                } else {
                    let parcels = waiting.into_iter().map(Parcel::File).collect();
                    Launch::Sending(spawn(ctx, self.endpoint.clone(), parcels))
                };
            }
            Launch::Sending(outcome) => {
                if let Ok(outcome) = outcome.try_recv() {
                    eprintln!("reports kept from before: {outcome:?}");
                    self.launch = Launch::Done;
                }
            }
            Launch::Done => {}
        }
    }
}

/// The outbox: feedback kept until the site has it, a file each, in the data folder.
#[derive(Clone, Debug)]
pub struct Outbox(Option<PathBuf>);

impl Outbox {
    /// The outbox in the data folder `data`; none: nowhere to keep anything.
    pub fn new(data: Option<&Path>) -> Self {
        Self(data.map(|data| data.join(OUTBOX)))
    }

    /// Keeps `report` in a file of its own, written whole or not at all: its path, and how
    /// many of the oldest kept reports were deleted to make room.
    pub fn keep(&self, report: &Report) -> Result<(PathBuf, usize), String> {
        let folder = self.0.as_deref().ok_or("No data folder")?;
        new_file(folder, "feedback", &report.json())
    }

    /// The reports waiting, oldest first.
    pub fn waiting(&self) -> Vec<PathBuf> {
        self.0.as_deref().map(reports_in).unwrap_or_default()
    }
}

/// The most reports a folder keeps; a new one past it takes the place of the oldest, so a
/// crash at every launch, or a site that never answers, can't fill the disk.
pub const LIMIT: usize = 20;

/// Counts the files this process names, so no two of its writers, such as two threads
/// panicking at once, take one name.
static NAMED: AtomicU64 = AtomicU64::new(0);

/// Writes `json` to a new file in `folder`, made if missing, through a `.part` file
/// renamed once whole, then deletes the oldest reports there past [`LIMIT`]: its path, and
/// how many it deleted. The name is `prefix`, the time, the process's ID and a count of the
/// names the process has given, so no other writer takes it, in this process or another.
pub fn new_file(folder: &Path, prefix: &str, json: &str) -> Result<(PathBuf, usize), String> {
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let now = (SystemTime::now().duration_since(SystemTime::UNIX_EPOCH))
        .map_or(0, |since| since.as_millis());
    let n = NAMED.fetch_add(1, Ordering::Relaxed);
    // Padded, so names sort by time, then process, then count.
    let name = format!("{prefix}-{now:013}-{:010}-{n:010}.json", std::process::id());
    let path = folder.join(name);
    let dropped = write_then_prune(folder, &path, |mut file| {
        std::io::Write::write_all(&mut file, json.as_bytes()).map_err(|e| e.to_string())
    })?;
    Ok((path, dropped))
}

/// Writes `path` in `folder` with `write`, and only once it is safely there, deletes the
/// oldest other reports past [`LIMIT`]; how many it deleted. The folder is listed after
/// the write, so writers at the same moment, in this process or another, leave at most
/// [`LIMIT`] between them; a write that fails deletes nothing.
fn write_then_prune(
    folder: &Path,
    path: &Path,
    write: impl FnOnce(std::fs::File) -> Result<(), String>,
) -> Result<usize, String> {
    replace_file::write(path, write)?;
    let others: Vec<PathBuf> = (reports_in(folder).into_iter())
        .filter(|other| other != path)
        .collect();
    let over = (others.len() + 1).saturating_sub(LIMIT);
    for oldest in &others[..over] {
        let _ = std::fs::remove_file(oldest);
    }
    Ok(over)
}

/// The reports in `folder`, oldest first: its `.json` files, which leaves out a `.part`
/// file still being written.
pub fn reports_in(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = (entries.filter_map(Result::ok))
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();
    // Named by the time, in milliseconds of the same number of digits for centuries.
    paths.sort();
    paths
}

#[cfg(test)]
pub mod tests {
    use std::sync::{Arc, Barrier};

    use super::*;
    use crate::net::stand_in::{Request, StandIn, response};

    /// What the stand-in sites say when they refuse a report.
    pub const REASON: &str = "The stand-in refuses it.";

    /// A stand-in site answering every report with `status`, checking that each is a POST
    /// of JSON to /api/report; anything else gets a 405. A status other than 2xx comes
    /// with [`REASON`].
    pub fn site(status: &'static str) -> StandIn {
        site_after(status, Duration::ZERO)
    }

    /// [`site`], answering each report `delay` after it came.
    pub fn site_after(status: &'static str, delay: Duration) -> StandIn {
        StandIn::start(move |request: &Request| {
            let head = &request.head;
            let posted = head.starts_with("post /api/report http/1.1\r\n")
                && head.contains("\r\ncontent-type: application/json\r\n")
                && head.contains(&format!(
                    "\r\nuser-agent: tinkertone/{}\r\n",
                    env!("CARGO_PKG_VERSION")
                ));
            let status = if posted {
                status
            } else {
                "405 Method Not Allowed"
            };
            let body = if status.starts_with('2') {
                String::new()
            } else {
                format!("{REASON}\nA second line, not shown.\n")
            };
            (delay, response(status, &body))
        })
    }

    /// The reports `site` was sent, read back.
    pub fn received(site: &StandIn) -> Vec<Report> {
        (site.requests().iter())
            .map(|r| serde_json::from_str(&r.body).expect("a report"))
            .collect()
    }

    /// A folder of its own for one test, empty.
    pub fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("synth-app-reports-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    /// Waits for the outcome on `outcome`.
    pub fn wait(outcome: &Receiver<Outcome>) -> Outcome {
        outcome
            .recv_timeout(Duration::from_secs(60))
            .expect("an outcome")
    }

    #[test]
    fn feedback_is_sent_as_the_site_takes_it() {
        let report = Report::feedback("  It works!\n", " me@example.com ");
        let json: serde_json::Value = serde_json::from_str(&report.json()).unwrap();
        let expected = serde_json::json!({
            "kind": "feedback",
            "version": env!("CARGO_PKG_VERSION"),
            "os": os(),
            "message": "It works!",
            "email": "me@example.com",
        });
        assert_eq!(json, expected);
        // Without an email address, there is no field for it.
        assert!(!Report::feedback("Hi", "  ").json().contains("email"));
    }

    #[test]
    fn a_crash_report_is_cut_to_fit_the_site() {
        let backtrace: String = (0..4000).map(|i| format!("{i:4}: frame\n")).collect();
        let report = Report::crash("boom", &backtrace);
        let json = report.json();
        assert!(json.len() <= MAX_BYTES, "{}", json.len());
        assert!(
            json.len() > MAX_BYTES - 300,
            "only what it must: {}",
            json.len()
        );
        let kept = report.backtrace.as_deref().unwrap();
        assert!(kept.starts_with("   0: frame\n   1: frame\n"));
        assert!(
            kept.ends_with(" frame\n… (cut to fit)"),
            "cut at a line's end"
        );
        assert_eq!(report.message, "boom");

        // A message too long alone is cut once the backtrace is gone.
        let report = Report::crash(&"é".repeat(MAX_BYTES), "");
        assert!(report.json().len() <= MAX_BYTES);
        assert!(report.message.ends_with("… (cut to fit)"));
    }

    #[test]
    fn kept_feedback_is_sent_and_then_deleted() {
        let site = site("201 Created");
        let outbox = Outbox::new(Some(&folder("sent")));
        let report = Report::feedback("Hello", "");
        let (path, _) = outbox.keep(&report).unwrap();
        assert_eq!(outbox.waiting(), vec![path.clone()]);
        let outcome = spawn(
            &Context::default(),
            Some(site.site.clone() + "/api/report"),
            vec![Parcel::File(path)],
        );
        assert_eq!(wait(&outcome), Outcome::Sent);
        assert_eq!(received(&site), vec![report]);
        assert!(outbox.waiting().is_empty());
    }

    #[test]
    fn a_report_the_site_can_never_take_is_dropped() {
        for status in [
            "400 Bad Request",
            "413 Content Too Large",
            "415 Unsupported Media Type",
        ] {
            let site = site(status);
            let outbox = Outbox::new(Some(&folder("refused")));
            let (path, _) = outbox.keep(&Report::feedback("Hello", "")).unwrap();
            let endpoint = site.site.clone() + "/api/report";
            let status = status[..3].parse().unwrap();
            let reason = REASON.to_owned();
            assert_eq!(
                deliver(Some(&endpoint), &Parcel::File(path)),
                Outcome::Refused { status, reason }
            );
            assert!(outbox.waiting().is_empty(), "{status}");
            assert_eq!(site.count(), 1);
        }
    }

    #[test]
    fn a_report_not_sent_now_is_kept() {
        // Too many reports, the site failing, or nothing listening.
        let refused = free_port();
        for endpoint in [
            site("429 Too Many Requests").site.clone() + "/api/report",
            site("503 Service Unavailable").site.clone() + "/api/report",
            format!("http://127.0.0.1:{refused}/api/report"),
        ] {
            let outbox = Outbox::new(Some(&folder("kept")));
            let (path, _) = outbox.keep(&Report::feedback("Hello", "")).unwrap();
            assert_eq!(
                deliver(Some(&endpoint), &Parcel::File(path.clone())),
                Outcome::Kept
            );
            assert_eq!(outbox.waiting(), vec![path], "{endpoint}");
        }
        // Without a file to keep it in, it is lost, and says so.
        let endpoint = format!("http://127.0.0.1:{refused}/api/report");
        let json = Report::feedback("Hello", "").json();
        assert_eq!(deliver(Some(&endpoint), &Parcel::Json(json)), Outcome::Lost);
    }

    #[test]
    fn a_batch_stops_at_a_kept_report() {
        let site = site("429 Too Many Requests");
        let outbox = Outbox::new(Some(&folder("batch")));
        let parcels = (0..3)
            .map(|i| {
                Parcel::File(
                    outbox
                        .keep(&Report::feedback(&format!("{i}"), ""))
                        .unwrap()
                        .0,
                )
            })
            .collect();
        let outcome = spawn(
            &Context::default(),
            Some(site.site.clone() + "/api/report"),
            parcels,
        );
        assert_eq!(wait(&outcome), Outcome::Kept);
        assert_eq!(site.count(), 1);
        assert_eq!(outbox.waiting().len(), 3);
    }

    #[test]
    fn the_app_sends_one_batch_at_a_time() {
        let site = site_after("201 Created", Duration::from_millis(300));
        let endpoint = site.site.clone() + "/api/report";
        let batches: Vec<_> = (0..2)
            .map(|i| {
                let json = Report::feedback(&format!("{i}"), "").json();
                spawn(
                    &Context::default(),
                    Some(endpoint.clone()),
                    vec![Parcel::Json(json)],
                )
            })
            .collect();
        for batch in &batches {
            assert_eq!(wait(batch), Outcome::Sent);
        }
        assert_eq!(site.count(), 2);
        assert_eq!(site.most_at_once(), 1);
    }

    #[test]
    fn a_folder_keeps_the_newest_reports_only() {
        let outbox = Outbox::new(Some(&folder("limit")));
        let kept: Vec<_> = (0..LIMIT)
            .map(|i| outbox.keep(&Report::feedback(&format!("{i}"), "")).unwrap())
            .collect();
        assert!(kept.iter().all(|(_, dropped)| *dropped == 0));
        let (newest, dropped) = outbox.keep(&Report::feedback("newest", "")).unwrap();
        assert_eq!(dropped, 1);
        let waiting = outbox.waiting();
        assert_eq!(waiting.len(), LIMIT);
        assert_eq!(waiting.first(), Some(&kept[1].0), "the oldest went");
        assert_eq!(waiting.last(), Some(&newest));
    }

    #[test]
    fn writers_at_the_same_moment_each_keep_their_own_report() {
        let folder = folder("together");
        let writers = LIMIT - 1;
        let start = Arc::new(Barrier::new(writers));
        let threads: Vec<_> = (0..writers)
            .map(|i| {
                let (folder, start) = (folder.clone(), Arc::clone(&start));
                std::thread::spawn(move || {
                    start.wait();
                    new_file(&folder, "crash", &format!("{i}")).unwrap()
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        let mut written: Vec<_> = (reports_in(&folder).iter())
            .map(|path| std::fs::read_to_string(path).unwrap())
            .collect();
        written.sort_by_key(|n| n.parse::<usize>().unwrap());
        let expected: Vec<_> = (0..writers).map(|i| i.to_string()).collect();
        assert_eq!(written, expected);
    }

    #[test]
    fn writers_at_the_same_moment_still_leave_at_most_the_limit() {
        let folder = folder("together-full");
        for i in 0..LIMIT - 1 {
            new_file(&folder, "crash", &format!("old {i}")).unwrap();
        }
        let writers = 10;
        let start = Arc::new(Barrier::new(writers));
        let threads: Vec<_> = (0..writers)
            .map(|i| {
                let (folder, start) = (folder.clone(), Arc::clone(&start));
                std::thread::spawn(move || {
                    start.wait();
                    new_file(&folder, "crash", &format!("new {i}")).unwrap()
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        let written: Vec<_> = (reports_in(&folder).iter())
            .map(|path| std::fs::read_to_string(path).unwrap())
            .collect();
        assert_eq!(written.len(), LIMIT, "{written:?}");
        // The oldest went, and every new one stayed.
        assert_eq!(
            written.iter().filter(|w| w.starts_with("new")).count(),
            writers
        );
    }

    #[test]
    fn a_write_that_fails_deletes_no_report() {
        let folder = folder("full-disk");
        for i in 0..LIMIT {
            new_file(&folder, "crash", &format!("{i}")).unwrap();
        }
        let before = reports_in(&folder);
        let path = folder.join("crash-9999999999999-0000000000-0000000000.json");
        let failed = write_then_prune(&folder, &path, |_| Err("No space left".to_owned()));
        assert!(failed.is_err());
        assert_eq!(reports_in(&folder), before);
    }

    #[test]
    fn the_reason_shown_is_the_first_line_of_the_answer() {
        assert_eq!(
            reason("  kind must be feedback or crash.\nmore", 400),
            "kind must be feedback or crash."
        );
        assert_eq!(reason("\n", 413), "error 413.");
        let long = reason(&"a".repeat(1000), 400);
        assert_eq!(long.chars().count(), 301);
        assert!(long.ends_with('…'));
    }

    #[test]
    fn without_a_site_nothing_is_sent_and_files_are_kept() {
        let outbox = Outbox::new(Some(&folder("nowhere")));
        let (path, _) = outbox.keep(&Report::feedback("Hello", "")).unwrap();
        assert_eq!(deliver(None, &Parcel::File(path.clone())), Outcome::Kept);
        assert_eq!(outbox.waiting(), vec![path]);
    }

    /// A port nothing listens on: one just freed.
    pub fn free_port() -> u16 {
        std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.local_addr())
            .expect("a free port")
            .port()
    }
}
