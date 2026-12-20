//! HTTP, for the update check (beta design §5.3) and reports (§5.2). Calls block, so callers
//! make them on a thread of their own, never the UI's or the audio's.

use std::sync::Arc;
use std::time::Duration;

use ureq::http::Response;
use ureq::tls::TlsConfig;
use ureq::{Agent, Body};

/// What every request says it comes from. Nothing in a request names the user or the
/// machine.
pub const USER_AGENT: &str = concat!("tinkertone/", env!("CARGO_PKG_VERSION"));
/// The longest answer read, bytes; a longer one is an error.
const MAX_BODY: u64 = 64 * 1024;

/// What a site answered: its status, and its body (at most 64 KiB, invalid UTF-8 replaced).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub body: String,
}

impl Answer {
    /// The body, if the status is 2xx; any other, a redirect included, is
    /// `ureq::Error::StatusCode`.
    pub fn success(self) -> Result<String, ureq::Error> {
        if (200..300).contains(&self.status) {
            Ok(self.body)
        } else {
            Err(ureq::Error::StatusCode(self.status))
        }
    }
}

/// GETs `url`, giving up after `timeout` in all. The body, or why not: a status other than
/// 2xx, a redirect or a body over 64 KiB is an error.
pub fn get(url: &str, timeout: Duration) -> Result<String, ureq::Error> {
    read(agent(timeout).get(url).call()?)?.success()
}

/// POSTs `json` to `url` as `application/json`, giving up after `timeout` in all. What the
/// site answered, whatever its status, so a refusal's reason can be read; no answer, or a
/// body over 64 KiB, is an error.
pub fn post_json(url: &str, json: &str, timeout: Duration) -> Result<Answer, ureq::Error> {
    let request = agent(timeout).post(url).content_type("application/json");
    read(request.send(json)?)
}

/// An agent for one request: it gives up after `timeout` in all, says only
/// [`USER_AGENT`], keeps no cookies and follows no redirects, so nothing goes to a host
/// the caller didn't name. Every status comes back as an answer, for the caller to judge.
fn agent(timeout: Duration) -> Agent {
    // rustls 0.23.48 deprecates ring's provider for lacking post-quantum key exchange. The
    // default, aws-lc-rs, has it, but is a much larger C library to build.
    #[allow(deprecated)]
    let crypto = Arc::new(rustls::crypto::ring::default_provider());
    let tls = TlsConfig::builder()
        .unversioned_rustls_crypto_provider(crypto)
        .build();
    Agent::config_builder()
        .timeout_global(Some(timeout))
        .user_agent(USER_AGENT)
        .max_redirects(0)
        .http_status_as_error(false)
        .tls_config(tls)
        .build()
        .into()
}

/// `response`'s status and body, the body at most [`MAX_BODY`].
fn read(mut response: Response<Body>) -> Result<Answer, ureq::Error> {
    let status = response.status().as_u16();
    let body = (response.body_mut().with_config())
        .limit(MAX_BODY)
        .read_to_vec()?;
    Ok(Answer {
        status,
        body: String::from_utf8_lossy(&body).into_owned(),
    })
}

/// A stand-in site for tests, on 127.0.0.1.
#[cfg(test)]
pub mod stand_in {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::time::Duration;

    use parking_lot::Mutex;

    /// A site nothing listens at: port 1, which no stand-in can be given, as a system hands
    /// out a free port only from its ephemeral range (#45). A port just freed could be
    /// given to another test's stand-in meanwhile, which then took the request.
    pub const NOWHERE: &str = "http://127.0.0.1:1";

    /// A request the stand-in had: its head, lower-cased, and its body.
    #[derive(Clone, Debug)]
    pub struct Request {
        pub head: String,
        pub body: String,
    }

    /// A stand-in site: its address, the requests it has had, one per connection, and how
    /// many it answered at once at most.
    pub struct StandIn {
        pub site: String,
        requests: Arc<Mutex<Vec<Request>>>,
        /// Requests being answered now, and the most there have been.
        at_once: Arc<Mutex<(usize, usize)>>,
    }

    impl StandIn {
        /// Starts a site that gives each request what `answer` makes of it: a delay, then
        /// the whole response. Each connection is answered on a thread of its own.
        pub fn start(
            answer: impl Fn(&Request) -> (Duration, String) + Send + Sync + 'static,
        ) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
            let site = format!("http://{}", listener.local_addr().expect("bound"));
            let requests = Arc::new(Mutex::new(Vec::new()));
            let at_once = Arc::new(Mutex::new((0, 0)));
            let (kept, counted) = (Arc::clone(&requests), Arc::clone(&at_once));
            let answer = Arc::new(answer);
            std::thread::spawn(move || {
                for mut stream in listener.incoming().map_while(Result::ok) {
                    let (kept, counted, answer) =
                        (Arc::clone(&kept), Arc::clone(&counted), Arc::clone(&answer));
                    std::thread::spawn(move || {
                        let request = read(&mut stream);
                        kept.lock().push(request.clone());
                        {
                            let mut at_once = counted.lock();
                            at_once.0 += 1;
                            at_once.1 = at_once.1.max(at_once.0);
                        }
                        let (delay, response) = answer(&request);
                        std::thread::sleep(delay);
                        // Down before the answer: once the client has it, it may send its
                        // next request, which mustn't count as overlapping this one.
                        counted.lock().0 -= 1;
                        let _ = stream.write_all(response.as_bytes());
                    });
                }
            });
            Self {
                site,
                requests,
                at_once,
            }
        }

        /// The requests so far.
        pub fn requests(&self) -> Vec<Request> {
            self.requests.lock().clone()
        }

        /// How many requests so far.
        pub fn count(&self) -> usize {
            self.requests.lock().len()
        }

        /// The most requests it was answering at once.
        pub fn most_at_once(&self) -> usize {
            self.at_once.lock().1
        }
    }

    /// A request's head, then as much body as its Content-Length says.
    fn read(stream: &mut impl Read) -> Request {
        let mut bytes = Vec::new();
        let mut buffer = [0; 4096];
        let mut wanted = None;
        loop {
            if wanted.is_none()
                && let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n")
            {
                let head = String::from_utf8_lossy(&bytes[..end]).to_lowercase();
                let length = (head.lines())
                    .find_map(|line| line.strip_prefix("content-length:"))
                    .map_or(0, |n| n.trim().parse().unwrap_or(0));
                wanted = Some((end + 4, length));
            }
            if let Some((start, length)) = wanted
                && bytes.len() >= start + length
            {
                return Request {
                    head: String::from_utf8_lossy(&bytes[..start]).to_lowercase(),
                    body: String::from_utf8_lossy(&bytes[start..start + length]).into_owned(),
                };
            }
            match stream.read(&mut buffer) {
                Ok(0) | Err(_) => {
                    return Request {
                        head: String::from_utf8_lossy(&bytes).to_lowercase(),
                        body: String::new(),
                    };
                }
                Ok(n) => bytes.extend_from_slice(&buffer[..n]),
            }
        }
    }

    /// A response with `status` (such as "201 Created") and `body`.
    pub fn response(status: &str, body: &str) -> String {
        format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }
}
