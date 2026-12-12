//! The update check (beta design §5.3): at launch, at most once a day, the app reads the
//! site's `latest.json` on a thread of its own, and the status bar names a newer version,
//! with a link to the download page. Nothing updates by itself. A build from a store
//! never checks: its store updates it (v0.3 design D25).

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, SystemTime};

use eframe::egui::Context;
use semver::Version;
use serde::Deserialize;

use crate::net;
use crate::settings::Settings;

/// The site: its `latest.json` names the newest release, and `download/` lists its packages.
pub const SITE: &str = "https://tinkertone.moonlitmedow.com";
/// How long a check may take, connecting and reading together, before it gives up.
const TIMEOUT: Duration = Duration::from_secs(10);
/// How long after a check the next launch checks again, s.
const DAY: u64 = 24 * 60 * 60;

/// The store this build is made for, named at build time by `TINKERTONE_STORE`:
/// `microsoft-store` or `flathub`. Unset, it is an ordinary build, which checks for updates.
pub const STORE: Option<Store> = Store::named(option_env!("TINKERTONE_STORE"));

/// A store the app is published in, which keeps its builds up to date.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Store {
    MicrosoftStore,
    Flathub,
}

impl Store {
    /// The store `name` names; any other name fails the build.
    const fn named(name: Option<&str>) -> Option<Self> {
        match name {
            None => None,
            Some(name) => match name.as_bytes() {
                b"microsoft-store" => Some(Self::MicrosoftStore),
                b"flathub" => Some(Self::Flathub),
                _ => panic!("TINKERTONE_STORE is microsoft-store or flathub"),
            },
        }
    }

    /// The store's name, as a sentence names it.
    pub fn name(self) -> &'static str {
        match self {
            Self::MicrosoftStore => "the Microsoft Store",
            Self::Flathub => "Flathub",
        }
    }
}

/// What `latest.json` holds; fields added later are passed over.
#[derive(Deserialize)]
struct Latest {
    /// The newest release's version, as semver.
    version: String,
}

/// The update check, from launch until its answer.
pub enum UpdateCheck {
    /// Checks this site at the first frame, if a check is due. None: never, as in tests,
    /// unless one sets a stand-in.
    Due(Option<String>),
    /// Waiting for the thread's answer.
    Waiting(Receiver<Option<String>>),
    /// The newer version found, if any.
    Done(Option<String>),
}

impl Default for UpdateCheck {
    fn default() -> Self {
        Self::new((!cfg!(test)).then(|| SITE.to_owned()), STORE)
    }
}

impl UpdateCheck {
    /// A check of `site` for a build from `store`: none for a store's build, which its
    /// store updates.
    fn new(site: Option<String>, store: Option<Store>) -> Self {
        match store {
            Some(_) => Self::Done(None),
            None => Self::Due(site),
        }
    }

    /// Starts the check at the first call, if `settings` allow it and none started in the
    /// last day, keeping its time in `settings`: a check that fails counts too, so the site
    /// is asked at most once a day. Later calls take the answer once it has come; the
    /// thread asks `ctx` for a frame when it has.
    pub fn poll(&mut self, ctx: &Context, settings: &mut Settings) {
        match self {
            Self::Due(site) => {
                let now = (SystemTime::now().duration_since(SystemTime::UNIX_EPOCH))
                    .map_or(0, |since| since.as_secs());
                // A clock set back since the last check makes one due.
                let due = settings.check_updates
                    && (settings.last_update_check)
                        .is_none_or(|last| now.checked_sub(last).is_none_or(|gap| gap >= DAY));
                *self = match site.take().filter(|_| due) {
                    Some(site) => {
                        settings.last_update_check = Some(now);
                        Self::Waiting(spawn(ctx, site))
                    }
                    None => Self::Done(None),
                };
            }
            Self::Waiting(answer) => match answer.try_recv() {
                Ok(newer) => *self = Self::Done(newer),
                Err(TryRecvError::Empty) => {}
                // The thread panicked; it has been reported.
                Err(TryRecvError::Disconnected) => *self = Self::Done(None),
            },
            Self::Done(_) => {}
        }
    }

    /// The newer version the check found, once it has.
    pub fn newer(&self) -> Option<&str> {
        match self {
            Self::Done(newer) => newer.as_deref(),
            _ => None,
        }
    }
}

/// Reads `site`'s `latest.json` on a thread of its own; the answer comes on the channel.
fn spawn(ctx: &Context, site: String) -> Receiver<Option<String>> {
    let (send, answer) = mpsc::channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        // Fails only if the app closed meanwhile.
        let _ = send.send(newer(&site, TIMEOUT));
        ctx.request_repaint();
    });
    answer
}

/// The version `site`'s `latest.json` names, if it is newer than this app's. None if it
/// isn't, or the file can't be had within `timeout` or read.
fn newer(site: &str, timeout: Duration) -> Option<String> {
    let body = net::get(&format!("{site}/latest.json"), timeout).ok()?;
    let latest: Latest = serde_json::from_str(&body).ok()?;
    is_newer(&latest.version, env!("CARGO_PKG_VERSION")).then_some(latest.version)
}

/// Whether `theirs` is a semver version that takes precedence over `ours`: pre-releases come
/// before their release, and build metadata doesn't count.
fn is_newer(theirs: &str, ours: &str) -> bool {
    let ours = Version::parse(ours).expect("Cargo versions are semver");
    Version::parse(theirs).is_ok_and(|theirs| theirs.cmp_precedence(&ours).is_gt())
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;
    use std::time::Instant;

    use super::*;
    use crate::net::stand_in::StandIn;

    const OURS: &str = env!("CARGO_PKG_VERSION");

    /// A stand-in site: its address, and the site, which counts its requests. Each request
    /// gets `response`, `delay` after it has come. A request other than the update check's
    /// plain GET gets a 400 at once.
    fn stand_in(response: String, delay: Duration) -> (String, StandIn) {
        let site = StandIn::start(move |request| {
            let head = &request.head;
            let expected = head.starts_with("get /latest.json http/1.1\r\n")
                && head.contains(&format!("\r\nuser-agent: tinkertone/{OURS}\r\n"))
                && !head.contains("cookie");
            if expected {
                (delay, response.clone())
            } else {
                (
                    Duration::ZERO,
                    "HTTP/1.1 400 Bad Request\r\n\r\n".to_owned(),
                )
            }
        });
        (site.site.clone(), site)
    }

    /// A stand-in site whose `latest.json` names `version`.
    fn serving(version: &str) -> (String, StandIn) {
        stand_in(ok(&latest(version)), Duration::ZERO)
    }

    /// A `latest.json` naming `version`, with a field the app doesn't know.
    fn latest(version: &str) -> String {
        format!(r#"{{"version":"{version}","notes":"a field for later"}}"#)
    }

    fn ok(body: &str) -> String {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
             Connection: close\r\n\r\n{body}",
            body.len()
        )
    }

    /// Polls a check started at `site` until it has its answer, as frames would.
    fn check(site: &str, settings: &mut Settings) -> Option<String> {
        check_from(site, None, settings)
    }

    /// As [`check`], in a build from `store`.
    fn check_from(site: &str, store: Option<Store>, settings: &mut Settings) -> Option<String> {
        let ctx = Context::default();
        let mut check = UpdateCheck::new(Some(site.to_owned()), store);
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            check.poll(&ctx, settings);
            if !matches!(check, UpdateCheck::Waiting(_)) {
                return check.newer().map(str::to_owned);
            }
            assert!(Instant::now() < deadline, "no answer");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn next_major() -> String {
        let ours = Version::parse(OURS).expect("semver");
        format!("{}.0.0", ours.major + 1)
    }

    #[test]
    fn a_newer_version_is_found() {
        let newer = next_major();
        let (site, connections) = serving(&newer);
        let mut settings = Settings::default();
        assert_eq!(check(&site, &mut settings), Some(newer));
        assert_eq!(connections.count(), 1);
        assert!(settings.last_update_check.is_some());
    }

    #[test]
    fn the_same_or_an_older_version_is_not() {
        for version in [OURS, "0.0.0", "0.0.0-beta.1"] {
            let (site, connections) = serving(version);
            assert_eq!(check(&site, &mut Settings::default()), None, "{version}");
            assert_eq!(connections.count(), 1);
        }
    }

    #[test]
    fn switched_off_nothing_is_fetched() {
        let (site, connections) = serving(&next_major());
        let mut settings = Settings {
            check_updates: false,
            ..Settings::default()
        };
        assert_eq!(check(&site, &mut settings), None);
        // Time for a stray request to arrive.
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(connections.count(), 0);
        assert_eq!(settings.last_update_check, None);
    }

    #[test]
    fn a_store_build_never_checks() {
        for store in [Store::MicrosoftStore, Store::Flathub] {
            let (site, connections) = serving(&next_major());
            let mut settings = Settings::default();
            assert_eq!(check_from(&site, Some(store), &mut settings), None);
            // Time for a stray request to arrive.
            std::thread::sleep(Duration::from_millis(300));
            assert_eq!(connections.count(), 0, "{store:?}");
            assert_eq!(settings.last_update_check, None);
        }
    }

    #[test]
    fn the_build_names_its_store() {
        assert_eq!(Store::named(None), None);
        assert_eq!(
            Store::named(Some("microsoft-store")),
            Some(Store::MicrosoftStore)
        );
        assert_eq!(Store::named(Some("flathub")), Some(Store::Flathub));
    }

    #[test]
    fn a_second_launch_the_same_day_asks_nothing() {
        let (site, connections) = serving(&next_major());
        let mut settings = Settings::default();
        assert!(check(&site, &mut settings).is_some());
        let checked = settings.last_update_check;
        assert_eq!(check(&site, &mut settings), None);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(connections.count(), 1);
        assert_eq!(settings.last_update_check, checked);

        // A day later, it asks again.
        settings.last_update_check = checked.map(|time| time - DAY);
        assert!(check(&site, &mut settings).is_some());
        assert_eq!(connections.count(), 2);
    }

    #[test]
    fn a_failed_check_finds_nothing_and_counts_for_the_day() {
        let not_found =
            "HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nNot found";
        let newer = next_major();
        for response in [
            not_found.to_owned(),
            ok(&format!(r#"{{"version":"{newer}""#)),
            ok(r#"{"version":"two"}"#),
            ok(&format!(r#"{{"latest":"{newer}"}}"#)),
        ] {
            let (site, connections) = stand_in(response.clone(), Duration::ZERO);
            let mut settings = Settings::default();
            assert_eq!(check(&site, &mut settings), None, "{response}");
            assert_eq!(connections.count(), 1);
            assert!(settings.last_update_check.is_some());
        }
    }

    #[test]
    fn an_answer_later_than_the_timeout_is_not_waited_for() {
        let (site, _) = stand_in(ok(&latest(&next_major())), Duration::from_secs(2));
        assert_eq!(newer(&site, Duration::from_millis(100)), None);
    }

    #[test]
    fn an_answer_over_64_kib_is_a_failed_check() {
        // A version that, but for its length, would be newer.
        let long = format!("{}-{}", next_major(), "a".repeat(70_000));
        let (site, connections) = stand_in(ok(&latest(&long)), Duration::ZERO);
        assert_eq!(check(&site, &mut Settings::default()), None);
        assert_eq!(connections.count(), 1);
    }

    #[test]
    fn a_redirect_is_a_failed_check_and_not_followed() {
        let (elsewhere, followed) = serving(&next_major());
        // The redirect's own body would name a newer version too.
        let body = latest(&next_major());
        let redirect = format!(
            "HTTP/1.1 302 Found\r\nLocation: {elsewhere}/latest.json\r\n\
             Content-Type: application/json\r\nContent-Length: {}\r\n\
             Connection: close\r\n\r\n{body}",
            body.len()
        );
        let (site, connections) = stand_in(redirect, Duration::ZERO);
        assert_eq!(check(&site, &mut Settings::default()), None);
        assert_eq!(connections.count(), 1);
        assert_eq!(followed.count(), 0);
    }

    #[test]
    fn no_site_finds_nothing() {
        // Nothing listens on a port just freed.
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.local_addr())
            .expect("a free port")
            .port();
        let site = format!("http://127.0.0.1:{port}");
        assert_eq!(check(&site, &mut Settings::default()), None);
    }

    #[test]
    fn versions_compare_by_semver_precedence() {
        assert!(is_newer("0.2.0", "0.1.0"));
        assert!(is_newer("0.10.0", "0.9.0"));
        assert!(is_newer("0.2.0", "0.2.0-beta.1"));
        assert!(!is_newer("0.2.0-beta.1", "0.2.0"));
        assert!(is_newer("0.2.0-beta.11", "0.2.0-beta.2"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("0.2.0+build.5", "0.2.0"));
        assert!(!is_newer("v0.3.0", "0.2.0"));
        assert!(!is_newer("", "0.2.0"));
    }
}
