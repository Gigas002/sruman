use std::{error::Error as _, fmt, io, time::Duration};

use reqwest::{
    StatusCode, Url,
    blocking::{Client, Response},
    header::{self, HeaderMap},
    redirect,
};

use super::{Body, Fetch, FetchError, Head, USER_AGENT, parse_content_range};

/// Redirects followed before giving up.
const MAX_REDIRECTS: usize = 5;

/// [`Fetch`] on a blocking `reqwest` client: rustls with the system's
/// certificates, the proxy from the environment, up to 5 redirects (never from
/// HTTPS to plain HTTP), and a stall timeout instead of an overall one
/// (archives are hundreds of MiB): it bounds the wait for the response and for
/// each read of the body.
#[derive(Debug, Clone)]
pub struct ReqwestFetch {
    client: Client,
}

impl Default for ReqwestFetch {
    fn default() -> Self {
        Self::new()
    }
}

impl ReqwestFetch {
    /// A client with sruman's user agent and timeouts.
    pub fn new() -> Self {
        Self::with_stall_timeout(Duration::from_secs(60))
    }

    /// [`ReqwestFetch::new`] giving up after `stall` without data (60 s there).
    ///
    /// # Panics
    ///
    /// If the TLS backend can't be set up (no usable system certificates).
    pub fn with_stall_timeout(stall: Duration) -> Self {
        #[allow(clippy::expect_used)]
        let client = Client::builder()
            .user_agent(USER_AGENT)
            .redirect(redirect::Policy::custom(redirect_policy))
            .connect_timeout(Duration::from_secs(20))
            .timeout(stall)
            .build()
            .expect("the HTTP client's TLS backend could not be set up");
        Self { client }
    }
}

/// A redirect refused: from HTTPS to plain HTTP.
#[derive(Debug)]
struct Downgrade(Url);

impl fmt::Display for Downgrade {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "redirected from HTTPS to plain HTTP ({}); refusing it",
            self.0
        )
    }
}

impl std::error::Error for Downgrade {}

fn redirect_policy(attempt: redirect::Attempt<'_>) -> redirect::Action {
    let previous = attempt.previous();
    if previous.len() > MAX_REDIRECTS {
        return attempt.error(format!("more than {MAX_REDIRECTS} redirects"));
    }
    let start = previous.first().map(Url::as_str).unwrap_or_default();
    let mut history = previous.to_vec();
    history.push(attempt.url().clone());
    if downgraded(start, &history) {
        let to = attempt.url().clone();
        return attempt.error(Downgrade(to));
    }
    attempt.follow()
}

fn transport(url: &str) -> impl FnOnce(reqwest::Error) -> FetchError {
    move |e| {
        let mut source = e.source();
        while let Some(s) = source {
            if let Some(downgrade) = s.downcast_ref::<Downgrade>() {
                return FetchError::BadResponse {
                    url: url.to_owned(),
                    message: downgrade.to_string(),
                };
            }
            source = s.source();
        }
        FetchError::Transport {
            url: url.to_owned(),
            message: e.to_string(),
        }
    }
}

/// Whether a request for `url` went through plain HTTP although it started
/// on HTTPS: a redirect that would let anyone on the path change the files
/// (the archive and the `SHA256SUMS` it's checked against alike).
pub(super) fn downgraded(url: &str, history: &[Url]) -> bool {
    url.starts_with("https://")
        && history
            .iter()
            .any(|uri| !uri.scheme().eq_ignore_ascii_case("https"))
}

fn header_str(headers: &HeaderMap, name: header::HeaderName) -> Option<&str> {
    headers.get(name)?.to_str().ok()
}

fn content_length(headers: &HeaderMap) -> Option<u64> {
    header_str(headers, header::CONTENT_LENGTH)?
        .trim()
        .parse()
        .ok()
}

fn send(request: reqwest::blocking::RequestBuilder, url: &str) -> Result<Response, FetchError> {
    request.send().map_err(transport(url))
}

impl Fetch for ReqwestFetch {
    fn head(&self, url: &str) -> Result<Head, FetchError> {
        let response = send(self.client.head(url), url)?;
        let status = response.status();
        if !status.is_success() {
            return Err(FetchError::Status {
                url: url.to_owned(),
                status: status.as_u16(),
            });
        }
        let headers = response.headers();
        Ok(Head {
            len: content_length(headers),
            last_modified: header_str(headers, header::LAST_MODIFIED).map(str::to_owned),
        })
    }

    fn get_from(&self, url: &str, offset: u64) -> Result<Body, FetchError> {
        let mut request = self.client.get(url);
        if offset > 0 {
            request = request.header(header::RANGE, format!("bytes={offset}-"));
        }
        let response = send(request, url)?;
        let status = response.status();
        let headers = response.headers().clone();
        let bad = |message: String| FetchError::BadResponse {
            url: url.to_owned(),
            message,
        };
        let content_range = header_str(&headers, header::CONTENT_RANGE).map(parse_content_range);
        let (start, total) = match status {
            StatusCode::OK => (0, content_length(&headers)),
            StatusCode::PARTIAL_CONTENT if offset > 0 => match content_range {
                Some(Some((Some(start), total))) if start == offset => (start, total),
                other => return Err(bad(format!("unexpected Content-Range {other:?}"))),
            },
            // The cached part is already the whole file.
            StatusCode::RANGE_NOT_SATISFIABLE if offset > 0 => match content_range {
                Some(Some((None, Some(total)))) if total == offset => {
                    return Ok(Body {
                        start: offset,
                        total: Some(total),
                        reader: Box::new(io::empty()),
                    });
                }
                _ => {
                    return Err(FetchError::Status {
                        url: url.to_owned(),
                        status: status.as_u16(),
                    });
                }
            },
            status if status.is_success() => {
                return Err(bad(format!("unexpected status {}", status.as_u16())));
            }
            status => {
                return Err(FetchError::Status {
                    url: url.to_owned(),
                    status: status.as_u16(),
                });
            }
        };
        Ok(Body {
            start,
            total,
            reader: Box::new(response),
        })
    }
}
