// SPDX-License-Identifier: AGPL-3.0-or-later

//! Tile download with a shared on-disk cache keyed by tile and publication date.

use crate::note::{Note, note};
use std::collections::HashMap;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::NaiveDate;

use crate::space::{DiskSpace, SystemDiskSpace};

// The fetcher, its errors and the tile types live in `freemapper-adapter-api` (ADR 0082); the
// old paths stay.
use freemapper_adapter_api::auth::{AuthSpec, credentials};
use freemapper_adapter_api::error::AdapterError;
/// What a fetch error names beside the address: the product of a missing tile, and the
/// currency table that could not be read.
pub use freemapper_adapter_api::error::CurrencyCsvError;
pub use freemapper_adapter_api::error::FetchError;
pub(crate) use freemapper_adapter_api::error::tile_names;
pub use freemapper_adapter_api::error::{HostNotNamed, Remedy};
use freemapper_adapter_api::fetch::range_with_retries;
pub use freemapper_adapter_api::fetch::{
    ATTEMPTS, ByteRange, FetchMode, FetchedTile, Fetcher, TakeRange,
};
#[cfg(test)]
pub(crate) use freemapper_adapter_api::fetch::{
    download_with_retries, get_limited_with_retries, get_with_retries,
};
#[cfg(test)]
pub(crate) use freemapper_adapter_api::fetch::{
    get_range_with_retries, is_ogc_report, ogc_exception,
};
use freemapper_adapter_api::fetch::{megabytes, too_large};
pub(crate) use freemapper_adapter_api::fetch::{one_line, write_inside};
pub(crate) use freemapper_adapter_api::fetch::{status_answer_error, status_answer_error_with};
use freemapper_adapter_api::policy;
pub use freemapper_adapter_api::policy::{
    PolicyError, PolicyFetcher, REASONS as POLICY_REASONS, UrlPolicy, dns_name, redirect_target,
};
pub use freemapper_adapter_api::records::Product;
use freemapper_adapter_api::trust::TrustAnchors;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{
    ConnectionDetails, Connector, DefaultConnector, NextTimeout, Transport,
};

/// Largest download accepted; LGB DOP20 tiles are about 8 MB.
const MAX_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;

pub(crate) use freemapper_adapter_api::cache::STALE_PART_AGE;

/// The most ranges of a file asked for at once. Eight read the point cloud of the Netherlands
/// five times as fast as one; sixteen were no faster (ADR 0291).
const PARALLEL_RANGES: usize = 8;

/// The idle connections an agent keeps over all hosts.
const MAX_IDLE_CONNECTIONS: usize = 20;

/// The most bytes of the body of a redirect that are read; a longer one costs the connection.
const MAX_REDIRECT_BODY: u64 = 64 << 10;

/// A [`Fetcher`] that refuses every request once `cancelled` says so, with
/// [`FetchError::Cancelled`]. The fetch code asks it before each request, so a cancel takes
/// effect at the next request and no download is cut in the middle of the file it writes.
pub(crate) struct CancelCheck<'a> {
    pub(crate) inner: &'a dyn Fetcher,
    pub(crate) cancelled: &'a dyn Fn() -> bool,
}

impl CancelCheck<'_> {
    fn check(&self) -> Result<(), FetchError> {
        if (self.cancelled)() {
            Err(FetchError::Cancelled)
        } else {
            Ok(())
        }
    }
}

impl Fetcher for CancelCheck<'_> {
    fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
        self.check()?;
        self.inner.get(url)
    }

    fn post_form(&self, url: &str, fields: &[(&str, &str)]) -> Result<Vec<u8>, FetchError> {
        self.check()?;
        self.inner.post_form(url, fields)
    }

    fn post_json(&self, url: &str, body: &str) -> Result<Vec<u8>, FetchError> {
        self.check()?;
        self.inner.post_json(url, body)
    }

    fn bound_to(&self, policy: &UrlPolicy) -> Option<Box<dyn Fetcher + '_>> {
        Some(Box::new(BoundCancelCheck {
            inner: self.inner.bound_to(policy)?,
            cancelled: self.cancelled,
        }))
    }

    fn last_modified(&self, url: &str) -> Result<Option<NaiveDate>, FetchError> {
        self.check()?;
        self.inner.last_modified(url)
    }

    fn get_range(&self, url: &str, range: ByteRange) -> Result<Vec<u8>, FetchError> {
        self.check()?;
        self.inner.get_range(url, range)
    }

    fn get_ranges(
        &self,
        url: &str,
        ranges: &[ByteRange],
        take: &mut TakeRange<'_>,
    ) -> Result<(), FetchError> {
        self.check()?;
        self.inner.get_ranges(url, ranges, &mut |i, bytes| {
            self.check()?;
            take(i, bytes)
        })
    }

    fn download_to(
        &self,
        url: &str,
        path: &Path,
        max_bytes: u64,
        progress: &mut dyn FnMut(Note),
    ) -> Result<(), FetchError> {
        self.check()?;
        self.inner.download_to(url, path, max_bytes, progress)
    }
}

/// A [`CancelCheck`] in front of the fetcher its inner one bound to a policy.
struct BoundCancelCheck<'a> {
    inner: Box<dyn Fetcher + 'a>,
    cancelled: &'a dyn Fn() -> bool,
}

impl BoundCancelCheck<'_> {
    fn checked(&self) -> CancelCheck<'_> {
        CancelCheck {
            inner: &*self.inner,
            cancelled: self.cancelled,
        }
    }
}

impl Fetcher for BoundCancelCheck<'_> {
    fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
        self.checked().get(url)
    }

    fn post_form(&self, url: &str, fields: &[(&str, &str)]) -> Result<Vec<u8>, FetchError> {
        self.checked().post_form(url, fields)
    }

    fn post_json(&self, url: &str, body: &str) -> Result<Vec<u8>, FetchError> {
        self.checked().post_json(url, body)
    }

    fn last_modified(&self, url: &str) -> Result<Option<NaiveDate>, FetchError> {
        self.checked().last_modified(url)
    }

    fn get_range(&self, url: &str, range: ByteRange) -> Result<Vec<u8>, FetchError> {
        self.checked().get_range(url, range)
    }

    fn get_ranges(
        &self,
        url: &str,
        ranges: &[ByteRange],
        take: &mut TakeRange<'_>,
    ) -> Result<(), FetchError> {
        self.checked().get_ranges(url, ranges, take)
    }

    fn download_to(
        &self,
        url: &str,
        path: &Path,
        max_bytes: u64,
        progress: &mut dyn FnMut(Note),
    ) -> Result<(), FetchError> {
        self.checked().download_to(url, path, max_bytes, progress)
    }
}

/// Streams `reader`, the body of `url` (`total` bytes, if the server says), into the file `path`
/// that `create` opens, at most `max_bytes`, reporting the size.
fn stream_to_file(
    url: &str,
    reader: &mut dyn std::io::Read,
    total: Option<u64>,
    path: &Path,
    create: &dyn Fn(&Path) -> std::io::Result<Box<dyn std::io::Write>>,
    max_bytes: u64,
    progress: &mut dyn FnMut(Note),
) -> Result<(), FetchError> {
    let result = stream(url, reader, total, path, create, max_bytes, progress);
    // A partial file is of no use; on a full disk it also takes the space others need.
    if result.is_err() {
        let _ = std::fs::remove_file(path);
    }
    result
}

/// The work of [`stream_to_file`], which removes `path` when this fails.
fn stream(
    url: &str,
    reader: &mut dyn std::io::Read,
    total: Option<u64>,
    path: &Path,
    create: &dyn Fn(&Path) -> std::io::Result<Box<dyn std::io::Write>>,
    max_bytes: u64,
    progress: &mut dyn FnMut(Note),
) -> Result<(), FetchError> {
    let mut file = create(path).map_err(|e| FetchError::Io(path.to_path_buf(), e))?;
    let mut buffer = vec![0u8; 1 << 16];
    let (mut done, mut reported) = (0u64, 0u64);
    loop {
        let n = reader.read(&mut buffer).map_err(|e| FetchError::Http {
            url: url.to_string(),
            message: e.to_string(),
        })?;
        if n == 0 {
            break;
        }
        if done + n as u64 > max_bytes {
            return Err(too_large(url, max_bytes));
        }
        file.write_all(&buffer[..n])
            .map_err(|e| FetchError::Io(path.to_path_buf(), e))?;
        done += n as u64;
        if done - reported >= PROGRESS_STEP_BYTES {
            reported = done;
            progress(match total {
                Some(total) => note!(
                    "progress-downloaded-of",
                    megabytes = megabytes(done).to_string(),
                    total = megabytes(total).to_string()
                ),
                None => note!(
                    "progress-downloaded",
                    megabytes = megabytes(done).to_string()
                ),
            });
        }
    }
    file.flush()
        .map_err(|e| FetchError::Io(path.to_path_buf(), e))?;
    progress(note!(
        "progress-downloaded",
        megabytes = megabytes(done).to_string()
    ));
    Ok(())
}

/// `request` with the `Authorization` header `auth`, if there is one.
fn authorized<B>(request: ureq::RequestBuilder<B>, auth: Option<&str>) -> ureq::RequestBuilder<B> {
    match auth {
        Some(value) => request.header("Authorization", value),
        None => request,
    }
}

/// A redirect answer as an error. Only the agents of a pinned host return one: they follow
/// none, as a followed redirect would keep the host's pinned trust. `pinned` is that host.
fn refuse_redirect(
    url: &str,
    response: &ureq::http::Response<ureq::Body>,
    pinned: Option<&str>,
) -> Result<(), FetchError> {
    let status = response.status();
    if !status.is_redirection() {
        return Ok(());
    }
    let location: String = response
        .headers()
        .get("location")
        .map(|v| String::from_utf8_lossy(v.as_bytes()).into_owned())
        .unwrap_or_else(|| "nowhere".to_string())
        .chars()
        .filter(|c| !c.is_control())
        .take(200)
        .collect();
    Err(FetchError::Http {
        url: url.to_string(),
        message: format!(
            "{} answered with a redirect (HTTP {}) to {location}; freemapper does not \
             follow redirects of this host, because it pins the host's certificates",
            pinned.unwrap_or("the server"),
            status.as_u16()
        ),
    })
}

/// `url` without its query and fragment, for the messages about requests that are not sent:
/// a signed link carries its token there.
fn bare_url(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or(url)
}

/// The error of a request for `url` that failed before an answer came. An address the resolver
/// refused is [`FetchError::NotAllowed`]; the rest is worded as [`status_error`] does, or
/// plainly (`plain`) where a status has no meaning of its own.
fn call_error(url: &str, e: ureq::Error, plain: bool) -> FetchError {
    if let ureq::Error::Other(inner) = &e
        && let Some(refused) = inner.downcast_ref::<PolicyError>()
    {
        return FetchError::NotAllowed {
            url: bare_url(url).to_string(),
            reason: refused.to_string(),
        };
    }
    // A target that is not `https`, the address asked or one a redirect led to: the agents
    // refuse it themselves.
    if let ureq::Error::RequireHttpsOnly(target) = &e {
        let refused = target
            .parse::<ureq::http::Uri>()
            .ok()
            .and_then(|uri| check_target(&uri).err())
            .or_else(|| policy::host_of(target).err())
            .map_or_else(
                || format!("{}: not https", bare_url(target)),
                |r| r.to_string(),
            );
        let reason = if bare_url(target) == bare_url(url) {
            refused
        } else {
            format!("{refused} ({} redirects there)", bare_url(url))
        };
        return FetchError::NotAllowed {
            url: bare_url(target).to_string(),
            reason,
        };
    }
    if plain {
        FetchError::Http {
            url: url.to_string(),
            message: e.to_string(),
        }
    } else {
        status_error(url, e)
    }
}

/// A ureq error as [`FetchError`]; 404 becomes [`FetchError::NotFound`].
fn status_error(url: &str, e: ureq::Error) -> FetchError {
    match e {
        ureq::Error::StatusCode(status) => status_answer_error(url, status, b""),
        e => FetchError::Http {
            url: url.to_string(),
            message: e.to_string(),
        },
    }
}

/// Largest error answer read for its exception report.
const MAX_ERROR_BODY_BYTES: u64 = 64 * 1024;

/// Identifies freemapper to the servers (Nominatim requires it).
pub const USER_AGENT: &str = concat!(
    "freemapper/",
    env!("CARGO_PKG_VERSION"),
    " (+",
    env!("CARGO_PKG_REPOSITORY"),
    ")"
);

/// Time to open a connection and to wait for the response headers.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(60);
/// Time to receive a whole body; an 8 MB tile at 128 kbit/s takes about 9 minutes.
const BODY_TIMEOUT: Duration = Duration::from_secs(15 * 60);

/// Progress is reported after each step of a large download.
const PROGRESS_STEP_BYTES: u64 = 25 * 1024 * 1024;

/// Time to receive a large file such as the OSM extract (300 MB at 1 Mbit/s: 40 minutes).
const LARGE_BODY_TIMEOUT: Duration = Duration::from_secs(2 * 3600);

/// The pinned hosts: the trust anchors the raster backends of the registry name, each host
/// once (the first backend that names a host decides its anchors).
fn registered_anchors() -> Vec<TrustAnchors> {
    let mut anchors: Vec<TrustAnchors> = Vec::new();
    for adapter in crate::adapters::registry().adapters() {
        if let Some(trust) = adapter.rasters().and_then(|backend| backend.trust())
            && !anchors
                .iter()
                .any(|known| known.host.eq_ignore_ascii_case(trust.host))
        {
            anchors.push(*trust);
        }
    }
    anchors
}

/// Which of `anchors` verifies `url`: the anchors of a host exactly for absolute URLs on that
/// host. `None` is the default roots, for everything else, including URLs that do not parse.
/// Hosts compare without case, and a single trailing dot (the fully qualified form of the same
/// name, as a pasted URL may carry) is the same host.
fn trust_for(url: &str, anchors: &[TrustAnchors]) -> Option<usize> {
    let uri = url.parse::<ureq::http::Uri>().ok()?;
    let host = uri
        .host()
        .map(|host| host.strip_suffix('.').unwrap_or(host));
    match (uri.scheme(), host) {
        (Some(_), Some(host)) => anchors
            .iter()
            .position(|trust| host.eq_ignore_ascii_case(trust.host)),
        _ => None,
    }
}

fn certificates(trust: &TrustAnchors) -> Vec<ureq::tls::Certificate<'static>> {
    trust
        .pems
        .iter()
        .map(|pem| ureq::tls::Certificate::from_pem(pem).expect("bundled certificates are PEM"))
        .collect()
}

/// Resolves a host name as `R` does and refuses the answer when one of its addresses is none a
/// request may go to ([`policy::check_addr`]): this computer, the local network, a link-local or
/// multicast address. The connection is opened to the addresses returned here and to no other,
/// so the address checked is the address used, for the first request and for every redirect.
///
/// A proxy from the environment is the user's own setting and may be local; its address is not
/// judged. Behind a proxy that resolves the names itself this resolver is not asked for the
/// target; `TargetGuard` still refuses a target written as an address.
#[derive(Debug, Default)]
pub struct GuardedResolver<R = DefaultResolver> {
    inner: R,
}

impl<R> GuardedResolver<R> {
    /// The guard over another resolver (tests).
    #[cfg(test)]
    fn over(inner: R) -> Self {
        Self { inner }
    }
}

impl<R: Resolver> Resolver for GuardedResolver<R> {
    fn resolve(
        &self,
        uri: &ureq::http::Uri,
        config: &ureq::config::Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let addrs = self.inner.resolve(uri, config, timeout)?;
        // The HTTP client hands over the URI of the proxy itself when it resolves the proxy,
        // and a URI of the request otherwise: only the former is exempt, by identity. A target
        // on the proxy's host (resolved here when `NO_PROXY` names it) is judged.
        let is_proxy = config
            .proxy()
            .is_some_and(|proxy| std::ptr::eq(uri, proxy.uri()));
        if !is_proxy {
            for addr in addrs.iter() {
                policy::check_addr(addr.ip())
                    .map_err(|refused| ureq::Error::Other(Box::new(refused)))?;
            }
        }
        Ok(addrs)
    }
}

/// Refuses a target that needs no DNS to lead astray: a host written as an address that
/// [`policy::check_addr`] refuses, and a host that is no DNS name with a domain (`localhost`, a
/// name of the local network, a number). A name with one trailing dot is the same name.
fn check_target(uri: &ureq::http::Uri) -> Result<(), PolicyError> {
    let host = uri.host().unwrap_or_default();
    let literal = host
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or(host);
    match literal.parse::<std::net::IpAddr>() {
        Ok(addr) => policy::check_addr(addr),
        Err(_) => policy::dns_name(host.strip_suffix('.').unwrap_or(host)).map(|_| ()),
    }
}

/// What went wrong with a call of an agent, in words: a refusal of the policy as the policy
/// words it (the HTTP client would put "other: " before it), everything else as the client
/// words it.
pub fn error_text(error: &ureq::Error) -> String {
    match error {
        ureq::Error::Other(inner) => match inner.downcast_ref::<PolicyError>() {
            Some(refused) => refused.to_string(),
            None => error.to_string(),
        },
        _ => error.to_string(),
    }
}

/// The first connector of an agent: it opens nothing and refuses a target [`check_target`]
/// refuses. The HTTP client runs the connectors for every hop of a redirect, with a proxy and
/// without one, so a target written as an address is judged even where the resolver is not
/// asked. The proxy the agent was built with is connected to through the same connectors; that
/// connection alone is let through unjudged.
#[derive(Debug)]
struct TargetGuard {
    /// The proxy of the agent's configuration.
    proxy: Option<ureq::http::Uri>,
}

impl<In: Transport> Connector<In> for TargetGuard {
    type Out = In;

    fn connect(
        &self,
        details: &ConnectionDetails,
        chained: Option<In>,
    ) -> Result<Option<In>, ureq::Error> {
        // The connection to the proxy itself: the client asks for it with the proxy's URI and a
        // configuration without a proxy.
        let to_proxy = details.config.proxy().is_none() && self.proxy.as_ref() == Some(details.uri);
        if !to_proxy {
            check_target(details.uri).map_err(|refused| ureq::Error::Other(Box::new(refused)))?;
        }
        Ok(chained)
    }
}

/// An agent of `config` that connects to public addresses only: `TargetGuard` judges the
/// target as it is written, [`GuardedResolver`] the addresses its name resolves to. Every agent
/// of freemapper that talks to the internet is built here.
pub fn guarded_agent(config: ureq::config::Config) -> ureq::Agent {
    let guard = TargetGuard {
        proxy: config.proxy().map(|proxy| proxy.uri().clone()),
    };
    ureq::Agent::with_parts(
        config,
        guard.chain(DefaultConnector::new()),
        GuardedResolver::<DefaultResolver>::default(),
    )
}

/// An agent for ordinary requests and one for large bodies.
struct Agents {
    normal: ureq::Agent,
    large: ureq::Agent,
    /// The host these agents are pinned to: they verify it against its trust anchors only and
    /// follow no redirect. `None`: the default roots, for every other host.
    pinned: Option<&'static str>,
}

/// A login for one host.
#[derive(Clone)]
struct Credential {
    /// The host, in lower case.
    host: String,
    /// The value of the `Authorization` header.
    header: String,
    /// The policy of the adapter the login belongs to: it goes with the requests under that
    /// policy and with none under another, though the other names the host. `None`: it goes
    /// with every request to the host.
    of: Option<UrlPolicy>,
}

/// Downloads over HTTPS; a stalled server fails with a timeout instead of hanging.
///
/// Its agents connect to public addresses only ([`GuardedResolver`]). With a policy
/// ([`HttpFetcher::with_policy`]) every URL must be one the policy accepts, and redirects are
/// followed by hand: at most as many as the policy allows, each target judged like the first URL.
pub struct HttpFetcher {
    default: Agents,
    /// The agents of the pinned hosts, each with its trust anchors.
    pinned: Vec<(TrustAnchors, Agents)>,
    /// The hosts requests may go to. `None`: any host, and the agents follow redirects
    /// themselves; the address check holds all the same.
    policy: Option<UrlPolicy>,
    /// The largest answer [`Fetcher::get`] reads.
    max_get_bytes: u64,
    /// What the fetcher was built with, for the one [`Fetcher::bound_to`] builds.
    built: Built,
    /// The `Authorization` header values by host, for the hosts that want them. Never printed.
    credentials: Vec<Credential>,
    /// Where the ranges of an address were redirected to. A file read range by range is then
    /// asked at its target right away: the server that only redirects the point clouds of the
    /// Netherlands lets about one request in fifty wait 20 s.
    moved: Mutex<HashMap<String, String>>,
    /// The fetchers bound to a policy so far. Each is kept for the next request under the same
    /// policy, so its open connections are used again.
    bound: Mutex<Vec<(UrlPolicy, Arc<HttpFetcher>)>>,
    /// Tests: the server on this computer that answers in place of every `https://` host.
    #[cfg(test)]
    stub: Option<String>,
}

/// The timeouts of a fetcher, and whether its agents check the address they connect to
/// (always, outside tests).
#[derive(Clone, Copy)]
struct Built {
    connect: Duration,
    response: Duration,
    body: Duration,
    guard: bool,
}

/// An answer of the HTTP client.
type Response = ureq::http::Response<ureq::Body>;

/// The value of the environment variable `name` of this process. The one place that reads it.
pub fn process_env(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// A fetcher for the downloads of a project: the credentials of the built-in adapters whose
/// variables `env` has go to their hosts. The programs pass [`process_env`].
pub fn project_fetcher(env: &dyn Fn(&str) -> Option<String>) -> HttpFetcher {
    HttpFetcher::new().with_credentials_of(
        crate::adapters::registry()
            .adapters()
            .filter_map(|adapter| Some((adapter.auth()?, adapter.policy()))),
        env,
    )
}

/// An error that names the variables when one of `specs` has no credentials in `env`: the map
/// area lies in a region whose data need a login, and nothing is requested without one.
pub fn ensure_credentials<'a>(
    specs: impl Iterator<Item = &'a AuthSpec>,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<(), AdapterError> {
    for spec in specs {
        credentials(spec, env)?;
    }
    Ok(())
}

/// How [`HttpFetcher::open`] makes a request: with the agent, the address and the
/// `Authorization` header value for its host, if it has one.
type Send<'a> = dyn Fn(&ureq::Agent, &str, Option<&str>) -> Result<Response, ureq::Error> + 'a;

impl HttpFetcher {
    pub fn new() -> Self {
        Self::build(CONNECT_TIMEOUT, RESPONSE_TIMEOUT, BODY_TIMEOUT, true, None)
    }

    /// The same timeout for connecting, the response headers and the body.
    pub fn with_timeout(timeout: Duration) -> Self {
        Self::build(timeout, timeout, timeout, true, None)
    }

    /// This fetcher sending HTTP Basic authentication to `host` (exactly that host, over HTTPS).
    ///
    /// The header goes with a request to that host and with none to another, so a redirect never
    /// takes it along. The password is not part of any message.
    pub fn with_basic_auth(mut self, host: &str, user: &str, password: &str) -> Self {
        use base64::Engine as _;
        let token = base64::engine::general_purpose::STANDARD.encode(format!("{user}:{password}"));
        self.credentials.push(Credential {
            host: host.to_ascii_lowercase(),
            header: format!("Basic {token}"),
            of: None,
        });
        self
    }

    /// This fetcher with the credentials of every spec whose variables `env` has: each goes to
    /// the host its spec names, with the requests under the policy given with it (the one of
    /// its adapter) and, as long as the fetcher is bound to none, with every request to that
    /// host. A spec without them adds none; [`ensure_credentials`] says so when a map needs
    /// them.
    pub fn with_credentials_of<'a>(
        mut self,
        specs: impl Iterator<Item = (&'a AuthSpec, Option<&'a UrlPolicy>)>,
        env: &dyn Fn(&str) -> Option<String>,
    ) -> Self {
        for (spec, policy) in specs {
            if let Ok(found) = credentials(spec, env) {
                self = self.with_basic_auth(&spec.host, &found.user, found.password.expose());
                if let Some(last) = self.credentials.last_mut() {
                    last.of = policy.cloned();
                }
            }
        }
        self
    }

    /// The `Authorization` header value for a request to `url`: the credentials of its host,
    /// only over HTTPS.
    fn authorization(&self, url: &str) -> Option<&str> {
        let uri = url.parse::<ureq::http::Uri>().ok()?;
        if !uri.scheme_str()?.eq_ignore_ascii_case("https") {
            return None;
        }
        let host = uri.host()?.trim_end_matches('.');
        self.credentials
            .iter()
            .find(|known| known.host.eq_ignore_ascii_case(host))
            .map(|known| known.header.as_str())
    }

    /// A fetcher whose requests stay on the hosts of `policy`, redirects included.
    pub fn with_policy(policy: UrlPolicy) -> Self {
        Self::build(
            CONNECT_TIMEOUT,
            RESPONSE_TIMEOUT,
            BODY_TIMEOUT,
            true,
            Some(policy),
        )
    }

    /// A fetcher without the address check, for the tests that ask a server on this computer.
    /// It exists in tests only: no switch and no variable turns the check off.
    #[cfg(test)]
    pub(crate) fn local() -> Self {
        Self::build(CONNECT_TIMEOUT, RESPONSE_TIMEOUT, BODY_TIMEOUT, false, None)
    }

    /// [`HttpFetcher::local`] with the same timeout for connecting, the headers and the body.
    #[cfg(test)]
    pub(crate) fn local_with_timeout(timeout: Duration) -> Self {
        Self::build(timeout, timeout, timeout, false, None)
    }

    /// A fetcher with `policy` whose requests to any `https://` host go to the server `base`
    /// (`http://127.0.0.1:<port>`) with the same path. The policy judges every URL before it is
    /// mapped.
    #[cfg(test)]
    pub(crate) fn stubbed(policy: UrlPolicy, base: &str) -> Self {
        let mut fetcher = Self::build(
            CONNECT_TIMEOUT,
            RESPONSE_TIMEOUT,
            BODY_TIMEOUT,
            false,
            Some(policy),
        );
        fetcher.stub = Some(base.trim_end_matches('/').to_string());
        fetcher
    }

    /// `guard`: whether the agents check the address they connect to (always, outside tests).
    fn build(
        connect: Duration,
        response: Duration,
        body: Duration,
        guard: bool,
        policy: Option<UrlPolicy>,
    ) -> Self {
        // With a policy the fetcher follows the redirects itself.
        let by_hand = policy.is_some();
        let agent = |body: Duration, trust: Option<&TrustAnchors>| -> ureq::Agent {
            let config = ureq::Agent::config_builder()
                .timeout_connect(Some(connect))
                .timeout_recv_response(Some(response))
                .timeout_recv_body(Some(body))
                // So that each of the parallel range reads keeps its connection, on the host
                // and on the one it redirects to.
                .max_idle_connections_per_host(PARALLEL_RANGES)
                .max_idle_connections(MAX_IDLE_CONNECTIONS)
                // Whatever is asked without a policy cannot be sent on to `http` by a redirect
                // either. (The tests ask a server on this computer over `http`.)
                .https_only(guard);
            let config = match trust {
                None if by_hand => config.max_redirects(0),
                None => config,
                Some(trust) => config.max_redirects(0).tls_config(
                    ureq::tls::TlsConfig::builder()
                        .root_certs(ureq::tls::RootCerts::new_with_certs(&certificates(trust)))
                        .build(),
                ),
            }
            .build();
            if guard {
                guarded_agent(config)
            } else {
                config.into()
            }
        };
        let agents = |trust: Option<&TrustAnchors>| Agents {
            normal: agent(body, trust),
            large: agent(LARGE_BODY_TIMEOUT.max(body), trust),
            pinned: trust.map(|trust| trust.host),
        };
        Self {
            default: agents(None),
            pinned: registered_anchors()
                .into_iter()
                .map(|trust| (trust, agents(Some(&trust))))
                .collect(),
            policy,
            max_get_bytes: MAX_DOWNLOAD_BYTES,
            built: Built {
                connect,
                response,
                body,
                guard,
            },
            credentials: Vec::new(),
            moved: Mutex::new(HashMap::new()),
            bound: Mutex::new(Vec::new()),
            #[cfg(test)]
            stub: None,
        }
    }

    /// The address a request for `url` goes to: `url` itself, in tests the stub's.
    fn target(&self, url: &str) -> String {
        #[cfg(test)]
        if let (Some(base), Some(rest)) = (&self.stub, url.get(8..))
            && url[..8].eq_ignore_ascii_case("https://")
        {
            let path = rest.find(['/', '?', '#']).map_or("", |at| &rest[at..]);
            return format!("{base}{path}");
        }
        url.to_string()
    }

    /// The answer to the request `send` makes for `url`, with the agent for `large` bodies or
    /// the ordinary one. Without a policy the agent follows redirects itself (a pinned host
    /// follows none). With one, `url` and every redirect target must pass it, and at most
    /// `max_redirects` are followed. `plain` words a failed call without regard to its status.
    fn open(
        &self,
        url: &str,
        large: bool,
        plain: bool,
        send: &Send<'_>,
    ) -> Result<Response, FetchError> {
        self.follow(url, large, plain, send)
            .map(|(response, _)| response)
    }

    /// [`Self::open`], with the address the answer came from when the redirects that were
    /// followed by hand led away from `url`.
    fn follow(
        &self,
        url: &str,
        large: bool,
        plain: bool,
        send: &Send<'_>,
    ) -> Result<(Response, Option<String>), FetchError> {
        let ask = |current: &str| -> Result<Response, FetchError> {
            let agents = self.agents(current);
            let agent = if large { &agents.large } else { &agents.normal };
            let response = send(agent, &self.target(current), self.authorization(current))
                .map_err(|e| call_error(current, e, plain))?;
            if agents.pinned.is_some() || self.policy.is_none() {
                refuse_redirect(current, &response, agents.pinned)?;
            }
            Ok(response)
        };
        let Some(policy) = &self.policy else {
            return Ok((ask(url)?, None));
        };
        policy
            .check_url(url)
            .map_err(|refused| policy.refusal(refused, None))?;
        let not_allowed = |reason: String| FetchError::NotAllowed {
            url: bare_url(url).to_string(),
            reason,
        };
        let mut current = url.to_string();
        let mut redirects = 0;
        loop {
            let response = ask(&current)?;
            let status = response.status().as_u16();
            if !matches!(status, 301 | 302 | 303 | 307 | 308) {
                let moved = current != url;
                return Ok((response, moved.then_some(current)));
            }
            if redirects == policy.max_redirects {
                return Err(not_allowed(format!(
                    "more than {} redirects",
                    policy.max_redirects
                )));
            }
            redirects += 1;
            let location = response
                .headers()
                .get("location")
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| not_allowed(format!("a redirect (HTTP {status}) to nowhere")))?;
            let next =
                policy::same_host_over_https(&current, policy::redirect_target(&current, location));
            policy
                .check_url(&next)
                .map_err(|refused| policy.refusal(refused, Some(url)))?;
            // The body is read to its end, or the connection is closed instead of being kept
            // for the next request. A service that redirects every range (the point clouds of
            // the Netherlands) would get a new TLS connection each time.
            let mut rest = response.into_body().into_reader().take(MAX_REDIRECT_BODY);
            let _ = std::io::copy(&mut rest, &mut std::io::sink());
            current = next;
        }
    }

    /// The agents verifying `url`'s host.
    fn agents(&self, url: &str) -> &Agents {
        let anchors: Vec<TrustAnchors> = self.pinned.iter().map(|(trust, _)| *trust).collect();
        match trust_for(url, &anchors) {
            Some(index) => &self.pinned[index].1,
            None => &self.default,
        }
    }
}

impl Default for HttpFetcher {
    fn default() -> Self {
        Self::new()
    }
}

/// A fetcher bound to a policy, shared with the fetcher that made it.
struct Bound(Arc<HttpFetcher>);

impl Fetcher for Bound {
    fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
        self.0.get(url)
    }

    fn post_form(&self, url: &str, fields: &[(&str, &str)]) -> Result<Vec<u8>, FetchError> {
        self.0.post_form(url, fields)
    }

    fn post_json(&self, url: &str, body: &str) -> Result<Vec<u8>, FetchError> {
        self.0.post_json(url, body)
    }

    fn last_modified(&self, url: &str) -> Result<Option<NaiveDate>, FetchError> {
        self.0.last_modified(url)
    }

    fn get_range(&self, url: &str, range: ByteRange) -> Result<Vec<u8>, FetchError> {
        self.0.get_range(url, range)
    }

    fn get_ranges(
        &self,
        url: &str,
        ranges: &[ByteRange],
        take: &mut TakeRange<'_>,
    ) -> Result<(), FetchError> {
        self.0.get_ranges(url, ranges, take)
    }

    fn download_to(
        &self,
        url: &str,
        path: &Path,
        max_bytes: u64,
        progress: &mut dyn FnMut(Note),
    ) -> Result<(), FetchError> {
        self.0.download_to(url, path, max_bytes, progress)
    }

    fn bound_to(&self, policy: &UrlPolicy) -> Option<Box<dyn Fetcher + '_>> {
        self.0.bound_to(policy)
    }
}

impl Fetcher for HttpFetcher {
    /// This fetcher with `policy` in place of its own: the same timeouts and limits, and the
    /// redirects followed by hand within the hosts of `policy`. The fetcher made for a policy
    /// is kept and handed out again for the same policy.
    fn bound_to(&self, policy: &UrlPolicy) -> Option<Box<dyn Fetcher + '_>> {
        let mut known = self
            .bound
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some((_, bound)) = known.iter().find(|(held, _)| held == policy) {
            return Some(Box::new(Bound(Arc::clone(bound))));
        }
        let Built {
            connect,
            response,
            body,
            guard,
        } = self.built;
        let mut bound = Self::build(connect, response, body, guard, Some(policy.clone()));
        bound.max_get_bytes = self.max_get_bytes;
        // A login stays with the adapter that declares it.
        bound.credentials = self
            .credentials
            .iter()
            .filter(|login| login.of.as_ref().is_none_or(|own| own == policy))
            .cloned()
            .collect();
        #[cfg(test)]
        {
            bound.stub = self.stub.clone();
        }
        let bound = Arc::new(bound);
        known.push((policy.clone(), Arc::clone(&bound)));
        Some(Box::new(Bound(bound)))
    }

    /// Asks for `range` only; a server that answers with the whole file (not 206) is refused
    /// before its body is read, so a 1 GB archive is never downloaded by accident. The target
    /// of a redirect is kept for the further ranges of `url`; when it fails (a signed link that
    /// ran out), `url` is asked again.
    fn get_range(&self, url: &str, range: ByteRange) -> Result<Vec<u8>, FetchError> {
        let Some(header) = range.header() else {
            return Ok(Vec::new());
        };
        let (ByteRange::From { len: limit, .. } | ByteRange::Last(limit)) = range;
        let moved = || {
            self.moved
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        };
        let known = moved().get(url).cloned();
        if let Some(target) = known {
            if let Ok((bytes, _)) = self.range_at(&target, &header, limit) {
                return Ok(bytes);
            }
            moved().remove(url);
        }
        let (bytes, target) = self.range_at(url, &header, limit)?;
        if let Some(target) = target {
            moved().insert(url.to_string(), target);
        }
        Ok(bytes)
    }

    /// Up to eight requests at once, one thread each; a thread holds one answer
    /// until it is taken, so the memory stays bounded however slow `take` is. After an error
    /// the threads end with the request they have open.
    fn get_ranges(
        &self,
        url: &str,
        ranges: &[ByteRange],
        take: &mut TakeRange<'_>,
    ) -> Result<(), FetchError> {
        let lanes = PARALLEL_RANGES.min(ranges.len());
        std::thread::scope(|scope| {
            // Lane `n` reads every range whose index leaves `n` by the count of lanes.
            let answers: Vec<_> = (0..lanes)
                .map(|lane| {
                    let (send, answer) = std::sync::mpsc::sync_channel(1);
                    scope.spawn(move || {
                        // Stops after a failed range, and when the reader is gone.
                        ranges
                            .iter()
                            .skip(lane)
                            .step_by(lanes)
                            .try_for_each(|range| {
                                let got =
                                    range_with_retries(url, *range, || self.get_range(url, *range));
                                let good = got.is_ok();
                                send.send(got).ok().filter(|()| good)
                            })
                    });
                    answer
                })
                .collect();
            for i in 0..ranges.len() {
                let bytes = answers[i % lanes].recv().map_err(|e| FetchError::Http {
                    url: url.to_string(),
                    message: e.to_string(),
                })??;
                take(i, bytes)?;
            }
            Ok(())
        })
    }

    fn download_to(
        &self,
        url: &str,
        path: &Path,
        max_bytes: u64,
        progress: &mut dyn FnMut(Note),
    ) -> Result<(), FetchError> {
        match self.download_once(url, path, max_bytes, progress, false) {
            // A server that ends its gzip early (ADR 0144) is asked once more without it.
            Err(FetchError::Http { message, .. }) if message.contains("decompression failed") => {
                self.download_once(url, path, max_bytes, progress, true)
            }
            other => other,
        }
    }

    fn last_modified(&self, url: &str) -> Result<Option<NaiveDate>, FetchError> {
        let response = self.open(url, false, false, &|agent, target, auth| {
            authorized(agent.head(target).header("User-Agent", USER_AGENT), auth).call()
        })?;
        Ok(response
            .headers()
            .get("last-modified")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| chrono::DateTime::parse_from_rfc2822(v).ok())
            .map(|time| time.date_naive()))
    }

    fn post_form(&self, url: &str, fields: &[(&str, &str)]) -> Result<Vec<u8>, FetchError> {
        let response = self.open(url, false, false, &|agent, target, auth| {
            authorized(agent.post(target).header("User-Agent", USER_AGENT), auth)
                .config()
                .http_status_as_error(false)
                .build()
                .send_form(fields.iter().copied())
        })?;
        self.read_response(url, response)
    }

    fn post_json(&self, url: &str, body: &str) -> Result<Vec<u8>, FetchError> {
        let response = self.open(url, false, false, &|agent, target, auth| {
            authorized(agent.post(target).header("User-Agent", USER_AGENT), auth)
                .header("Content-Type", "application/json")
                .config()
                .http_status_as_error(false)
                .build()
                .send(body.as_bytes())
        })?;
        self.read_response(url, response)
    }

    fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
        match self.get_once(url, false) {
            // A server that ends its gzip early (ADR 0144, issue #401) is asked once more
            // without it, as a download is.
            Err(FetchError::Http { message, .. }) if message.contains("decompression failed") => {
                self.get_once(url, true)
            }
            other => other,
        }
    }
}

impl HttpFetcher {
    /// One request for the range `header` of `url`, at most `limit` bytes; with the bytes the
    /// address they came from when that is not `url`.
    fn range_at(
        &self,
        url: &str,
        header: &str,
        limit: u64,
    ) -> Result<(Vec<u8>, Option<String>), FetchError> {
        let (mut response, target) = self.follow(url, false, false, &|agent, target, auth| {
            authorized(
                agent
                    .get(target)
                    .header("User-Agent", USER_AGENT)
                    .header("Range", header),
                auth,
            )
            .call()
        })?;
        if response.status() != 206 {
            return Err(FetchError::RangeIgnored {
                url: url.to_string(),
                range: header.to_string(),
                status: response.status().as_u16(),
            });
        }
        // One byte more than asked, so an oversized answer shows.
        let mut bytes = Vec::new();
        response
            .body_mut()
            .as_reader()
            .take(limit + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| FetchError::Http {
                url: url.to_string(),
                message: e.to_string(),
            })?;
        Ok((bytes, target))
    }

    /// One try of [`Fetcher::get`]; with `identity` the answer is asked without compression.
    fn get_once(&self, url: &str, identity: bool) -> Result<Vec<u8>, FetchError> {
        let response = self.open(url, false, false, &|agent, target, auth| {
            let request = authorized(agent.get(target).header("User-Agent", USER_AGENT), auth);
            let request = if identity {
                request.header("Accept-Encoding", "identity")
            } else {
                request
            };
            // An error answer is read for its exception report.
            request.config().http_status_as_error(false).build().call()
        })?;
        self.read_response(url, response)
    }

    fn read_response(&self, url: &str, mut response: Response) -> Result<Vec<u8>, FetchError> {
        let status = response.status().as_u16();
        if status >= 400 {
            let mut body = Vec::new();
            // The report is a courtesy; a body that does not arrive leaves it out.
            let _ = response
                .body_mut()
                .as_reader()
                .take(MAX_ERROR_BODY_BYTES)
                .read_to_end(&mut body);
            // The seconds a busy service asks to wait; a date in the header is left out.
            let retry_after = response
                .headers()
                .get("retry-after")
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.trim().parse::<u64>().ok());
            return Err(status_answer_error_with(url, status, &body, retry_after));
        }
        // One byte more than allowed, so an oversized answer shows instead of being cut off.
        let mut bytes = Vec::new();
        response
            .body_mut()
            .as_reader()
            .take(self.max_get_bytes.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(|e| FetchError::Http {
                url: url.to_string(),
                message: e.to_string(),
            })?;
        if bytes.len() as u64 > self.max_get_bytes {
            return Err(too_large(url, self.max_get_bytes));
        }
        Ok(bytes)
    }
}

impl HttpFetcher {
    /// One try of [`Fetcher::download_to`]; with `identity` the answer is asked without
    /// compression.
    fn download_once(
        &self,
        url: &str,
        path: &Path,
        max_bytes: u64,
        progress: &mut dyn FnMut(Note),
        identity: bool,
    ) -> Result<(), FetchError> {
        let mut response = self.open(url, true, true, &|agent, target, auth| {
            let request = authorized(agent.get(target).header("User-Agent", USER_AGENT), auth);
            if identity {
                request.header("Accept-Encoding", "identity").call()
            } else {
                request.call()
            }
        })?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| FetchError::Io(dir.to_path_buf(), e))?;
        }
        let total = response
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok());
        if total.is_some_and(|total| total > max_bytes) {
            let _ = std::fs::remove_file(path);
            return Err(too_large(url, max_bytes));
        }
        let create = |path: &Path| -> std::io::Result<Box<dyn std::io::Write>> {
            Ok(Box::new(freemapper_fs::create_new_file(path)?))
        };
        let mut reader = response.body_mut().as_reader();
        stream_to_file(url, &mut reader, total, path, &create, max_bytes, progress)
    }
}

pub use freemapper_adapter_api::cache::CacheDir;

/// The cache shared by all projects: its folder ([`CacheDir`], which the cache derefs to) and how
/// much space the volumes freemapper writes to have left (the system's free space, unless
/// replaced).
#[derive(Debug, Clone)]
pub struct Cache {
    dir: CacheDir,
    space: Arc<dyn DiskSpace>,
}

impl Cache {
    pub fn new(root: PathBuf) -> Self {
        Self {
            dir: CacheDir::new(root),
            space: Arc::new(SystemDiskSpace),
        }
    }

    /// The cache with `space` as the source of free space (tests simulate a full disk).
    pub fn with_disk_space(self, space: Arc<dyn DiskSpace>) -> Self {
        Self { space, ..self }
    }

    pub fn disk_space(&self) -> &dyn DiskSpace {
        self.space.as_ref()
    }

    /// `<system cache dir>/freemapper`, if the system has a cache directory.
    pub fn default_location() -> Option<Self> {
        dirs::cache_dir().map(|dir| Self::new(dir.join("freemapper")))
    }
}

impl std::ops::Deref for Cache {
    type Target = CacheDir;

    fn deref(&self) -> &CacheDir {
        &self.dir
    }
}

// The tile download of LGB and GeoSN (cache paths, currency lists, nDSM point clouds) lives in
// `freemapper-adapters-de` (ADR 0082).
pub use freemapper_adapters_de::tile_fetch::{
    NdsmTile, TileOutcome, TilePaths, fetch_ndsm_tiles, fetch_tiles, fetch_tiles_each,
};

#[cfg(test)]
pub(crate) mod test_support {
    use freemapper_adapters_de::lgb::ProductTiles as _;
    use std::io::Write as _;

    use crate::sources::alkis::test_support::{building_feature, land_use_feature, page};
    use crate::sources::alkis::{BUILDINGS_ENDPOINT, LAND_USE_ENDPOINT};
    use crate::tiles::TileId;
    pub(crate) use freemapper_adapter_api::testing::MapFetcher;
    pub(crate) use freemapper_adapters_de::geobasis_nrw::test_support::{
        nrw_meta_zip, serve_synthetic_nrw as serve_nrw_services,
    };
    pub(crate) use freemapper_adapters_de::laiv_mv::test_support::serve_synthetic_mv;
    use freemapper_adapters_de::lgb::Product;
    pub(crate) use freemapper_adapters_de::lvermgeo_rp::test_support::{
        rp_tile_list, serve_synthetic_rp,
    };
    pub(crate) use freemapper_sources::testing::{
        dtm_tiff, geotiff, red_jpeg, solid_jpeg, wcs_answer,
    };

    /// A tile archive with the raster and world file members LGB uses.
    pub fn tile_zip(product: Product, tile: TileId, raster: &[u8], world_file: &str) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file(product.raster_member(tile), options)
            .unwrap();
        zip.write_all(raster).unwrap();
        zip.start_file(product.world_file_member(tile), options)
            .unwrap();
        zip.write_all(world_file.as_bytes()).unwrap();
        zip.finish().unwrap().into_inner()
    }

    /// Serves the currency CSVs and coarse synthetic orthophoto and DTM archives (100 × 100
    /// pixels of 10 m) for `tile`, published on `published`. The DTM rises 1 m per 10 m east.
    pub fn serve_synthetic_tile(fetcher: &MapFetcher, tile: TileId, published: &str) {
        let bounds = tile.bounds();
        let world = format!(
            "10\n0\n0\n-10\n{}\n{}\n",
            bounds.min_e + 5.0,
            bounds.max_n - 5.0
        );
        let heights: Vec<f32> = (0..100 * 100).map(|i| (i % 100) as f32).collect();
        for (product, raster) in [
            (Product::Orthophoto, red_jpeg(100, 100)),
            (Product::Dtm, dtm_tiff(100, 100, &heights)),
        ] {
            fetcher.insert(
                &product.currency_csv_url(),
                currency_csv(&[(tile, published)]),
            );
            fetcher.insert(
                &product.tile_url(tile),
                tile_zip(product, tile, &raster, &world),
            );
        }
        serve_synthetic_point_cloud(fetcher, tile);
        let school = building_feature(
            "DEBBAL0100000001",
            "Gebäude",
            "Allgemein bildende Schule",
            SCHOOL_BUILDING,
        );
        fetcher.insert_prefix(BUILDINGS_ENDPOINT, page(&[school], None));
        // The school's own parcel and residential land south-east of it.
        let land_use = [
            land_use_feature(
                "DEBBAL0100000010",
                "Fläche besonderer funktionaler Prägung",
                Some("Bildung und Wissenschaft"),
                [421_560.0, 5_821_660.0, 100.0],
            ),
            land_use_feature("DEBBAL0100000011", "Wohnbaufläche", None, SCHOOL_NEIGHBOUR),
        ];
        fetcher.insert_prefix(LAND_USE_ENDPOINT, page(&land_use, None));
        // The full ALKIS (NAS) has nothing there.
        fetcher.insert_prefix(
            &crate::sources::alkis_nas::LGB_NAS.url,
            crate::sources::alkis_nas::test_support::EMPTY
                .as_bytes()
                .to_vec(),
        );
        fetcher.insert(
            crate::sources::osm::STATE_URL,
            b"timestamp=2026-11-06T21\\:21\\:21Z\n".to_vec(),
        );
        fetcher.insert(
            crate::sources::osm::EXTRACT_URL,
            std::fs::read(OSM_FIXTURE).expect("OSM fixture"),
        );
    }

    /// A coarse synthetic bDOM archive for `tile` (100 × 100 pixels of 10 m) and its currency
    /// CSV: the surface lies 12 m above the synthetic DTM of [`serve_synthetic_tile`].
    pub fn serve_synthetic_bdom(fetcher: &MapFetcher, tile: TileId, published: &str) {
        let bounds = tile.bounds();
        let world = format!(
            "10\n0\n0\n-10\n{}\n{}\n",
            bounds.min_e + 5.0,
            bounds.max_n - 5.0
        );
        let heights: Vec<f32> = (0..100 * 100).map(|i| (i % 100) as f32 + 12.0).collect();
        let product = Product::ImageDsm;
        fetcher.insert(
            &product.currency_csv_url(),
            currency_csv(&[(tile, published)]),
        );
        fetcher.insert(
            &product.tile_url(tile),
            tile_zip(product, tile, &dtm_tiff(100, 100, &heights), &world),
        );
    }

    /// Serves everything a Saxony project in `bbox` fetches: the GeoSN index rows and coarse
    /// synthetic DGM1/DOM1 archives (200 × 200 pixels of 10 m; the DTM rises 1 m per 10 m east,
    /// the surface lies 12 m above it) for the 2 km tiles of `bbox`, a WMS orthophoto of the
    /// right size, the Saxon ALKIS fixtures and the Saxony OSM extract.
    pub fn serve_synthetic_saxony(fetcher: &MapFetcher, bbox: &crate::crs::BoundingBox) {
        use freemapper_adapters_de::geosn;
        use freemapper_sources::wfs as alkis_wfs;
        let tiles = crate::tiles::tiles_covering_grid(&bbox.buffered(0.0), 2);
        for (product, layer, lift) in [(Product::SaxonyDtm, 6, 0.0), (Product::SaxonyDsm, 4, 12.0)]
        {
            let rows: Vec<String> = tiles
                .iter()
                .map(|t| {
                    format!(
                        r#"{{"attributes":{{"Kachel":"{:03}{:04}","Download":"{}","Stand":"2024-11-30"}}}}"#,
                        t.east_km,
                        t.north_km,
                        product.tile_url(*t)
                    )
                })
                .collect();
            fetcher.insert_prefix(
                &format!("{}/{layer}/query?", geosn::INDEX_URL),
                format!(r#"{{"features":[{}]}}"#, rows.join(",")).into_bytes(),
            );
            for &tile in &tiles {
                let b = tile.bounds_km(2);
                let world = format!("10\n0\n0\n-10\n{}\n{}\n", b.min_e + 5.0, b.max_n - 5.0);
                let heights: Vec<f32> = (0..200 * 200).map(|i| (i % 200) as f32 + lift).collect();
                fetcher.insert(
                    &product.tile_url(tile),
                    tile_zip(product, tile, &dtm_tiff(200, 200, &heights), &world),
                );
            }
        }
        let grid = crate::raster::GridSpec::covering(bbox, geosn::ORTHOPHOTO_PIXEL_M);
        fetcher.insert_prefix(
            &format!(
                "{}?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap",
                geosn::WMS_URL
            ),
            solid_jpeg(grid.width, grid.height, [0, 200, 0]),
        );
        fetcher.insert_prefix(
            &format!(
                "{}?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetFeatureInfo",
                geosn::WMS_URL
            ),
            b"Gebiet: Dresden | Datum: 19.03. + 07.04.2024 | ROHDOP: DOP".to_vec(),
        );
        for (type_name, body) in [
            (
                alkis_wfs::GEOSN.buildings_type,
                alkis_wfs::test_support::BUILDINGS,
            ),
            (
                alkis_wfs::GEOSN.land_use_type,
                alkis_wfs::test_support::LAND_USE,
            ),
        ] {
            fetcher.insert_prefix(
                &format!(
                    "{}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES={type_name}&",
                    alkis_wfs::GEOSN.url
                ),
                body.as_bytes().to_vec(),
            );
        }
        let saxony = crate::sources::osm::extract_of("saxony", 0);
        fetcher.insert(
            &saxony.state_url(),
            b"timestamp=2026-11-06T21\\:21\\:21Z\n".to_vec(),
        );
        fetcher.insert(
            &saxony.url(),
            std::fs::read(OSM_FIXTURE).expect("OSM fixture"),
        );
    }

    /// Serves everything a Saxony-Anhalt project in `bbox` (EPSG:25832) fetches: DGM1 and DOM1
    /// from the WCS (the terrain rises 1 m per metre east from 80 m, the surface lies 12 m above
    /// it), a WMS orthophoto of the right size, the tile index dates, the Saxony-Anhalt ALKIS
    /// fixtures and the Saxony-Anhalt OSM extract.
    pub fn serve_synthetic_saxony_anhalt(fetcher: &MapFetcher, bbox: &crate::crs::BoundingBox) {
        use freemapper_adapters_de::lvermgeo;
        use freemapper_sources::wfs as alkis_wfs;
        let grid = crate::raster::GridSpec::covering(bbox, 1.0);
        for (model, lift) in [(lvermgeo::Model::Dgm1, 80.0), (lvermgeo::Model::Dom1, 92.0)] {
            let values: Vec<f32> = (0..grid.width * grid.height)
                .map(|i| (i % grid.width) as f32 * 0.01 + lift)
                .collect();
            fetcher.insert_prefix(model.wcs_endpoint(), wcs_answer(&grid, &values));
        }
        let photo =
            crate::raster::GridSpec::covering(bbox, crate::sources::wms::ORTHOPHOTO_PIXEL_M);
        fetcher.insert_prefix(
            &format!(
                "{}?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap",
                lvermgeo::WMS.url
            ),
            solid_jpeg(photo.width, photo.height, [200, 0, 200]),
        );
        for (layer, body) in [
            ("truedop_kacheln", lvermgeo::test_support::TRUEDOP_INDEX),
            (
                "bdom_aktualitaet_zyklus",
                lvermgeo::test_support::BDOM_INDEX,
            ),
        ] {
            fetcher.insert_prefix(
                &format!(
                    "{}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=atkis_geobasis_bestand:{layer}&",
                    lvermgeo::INDEX_URL
                ),
                body.as_bytes().to_vec(),
            );
        }
        let service = alkis_wfs::LVERMGEO;
        for (type_name, body) in [
            (
                service.buildings_type,
                alkis_wfs::test_support::ST_BUILDINGS,
            ),
            (service.land_use_type, alkis_wfs::test_support::ST_LAND_USE),
        ] {
            fetcher.insert_prefix(
                &format!(
                    "{}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES={type_name}&",
                    service.url
                ),
                body.as_bytes().to_vec(),
            );
        }
        let extract = crate::sources::osm::extract_of("saxonyanhalt", 0);
        fetcher.insert(
            &extract.state_url(),
            b"timestamp=2026-11-06T21\\:21\\:21Z\n".to_vec(),
        );
        fetcher.insert(
            &extract.url(),
            std::fs::read(OSM_FIXTURE).expect("OSM fixture"),
        );
    }

    /// Serves everything a Mecklenburg-Vorpommern project in `bbox` (EPSG:25833) fetches: the
    /// rasters of [`serve_synthetic_mv`], the MV ALKIS fixtures (OGC API) and the MV OSM extract.
    pub fn serve_synthetic_mecklenburg_vorpommern(
        fetcher: &MapFetcher,
        bbox: &crate::crs::BoundingBox,
    ) {
        use crate::sources::alkis;
        serve_synthetic_mv(fetcher, bbox);
        fetcher.insert_prefix(
            alkis::MV_BUILDINGS_ENDPOINT,
            include_bytes!("../../../tests/fixtures/mecklenburg-vorpommern-buildings.json")
                .to_vec(),
        );
        fetcher.insert_prefix(
            alkis::MV_LAND_USE_ENDPOINT,
            include_bytes!("../../../tests/fixtures/mecklenburg-vorpommern-land-use.json").to_vec(),
        );
        // The full ALKIS and the landscape model of the LAiV (ADR 0135).
        serve_empty_nas(
            fetcher,
            &[
                "https://www.geodaten-mv.de/dienste/alkis_wfs_nas",
                "https://www.geodaten-mv.de/dienste/atkis_bdlm_wfs_nas",
            ],
        );
        let extract = crate::sources::osm::extract_of("mecklenburgvorpommern", 0);
        fetcher.insert(
            &extract.state_url(),
            b"timestamp=2026-11-06T21\\:21\\:21Z\n".to_vec(),
        );
        fetcher.insert(
            &extract.url(),
            std::fs::read(OSM_FIXTURE).expect("OSM fixture"),
        );
    }

    /// The street trees of Hamburg (ADR 0065): the fixture page of three trees for any box, and
    /// its next page with the same trees under other numbers and no further link.
    fn serve_hamburg_trees(fetcher: &MapFetcher) {
        const PAGE: &str = include_str!("../../../tests/fixtures/hamburg-trees.geojson");
        let first: serde_json::Value = serde_json::from_str(PAGE).expect("tree fixture");
        let next = first["links"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|link| link["rel"] == "next")
            .and_then(|link| link["href"].as_str())
            .expect("a next link")
            .to_string();
        let mut last = first.clone();
        for (i, feature) in last["features"]
            .as_array_mut()
            .expect("features")
            .iter_mut()
            .enumerate()
        {
            feature["properties"]["baumid"] = serde_json::json!(900 + i);
        }
        last["links"] = serde_json::json!([]);
        fetcher.insert_prefix(
            "https://api.hamburg.de/datasets/v1/strassenbaumkataster/collections/strassenbaumkataster_hh/items?bbox=",
            PAGE.as_bytes().to_vec(),
        );
        fetcher.insert(&next, last.to_string().into_bytes());
    }

    /// Serves everything a Hamburg project in `bbox` (EPSG:25832) fetches: the statewide DGM1 and
    /// bDOM zips with the 1 km tiles of `bbox` (terrain 5 m rising 0.01 m per metre east, surface
    /// 12 m above), a WMS orthophoto of the right size, the DOP metadata, the Hamburg ALKIS
    /// fixtures, two pages of street trees and the Hamburg OSM extract.
    pub fn serve_synthetic_hamburg(fetcher: &MapFetcher, bbox: &crate::crs::BoundingBox) {
        serve_hamburg_trees(fetcher);
        // The Feinkartierung (ADR 0149): every collection empty.
        fetcher.insert_prefix(
            "https://api.hamburg.de/datasets/v1/feinkartierung_",
            br#"{"type":"FeatureCollection","features":[],"links":[]}"#.to_vec(),
        );
        use freemapper_adapters_de::lgv;
        let zip_of = |members: Vec<(String, Vec<u8>)>| {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            for (name, bytes) in members {
                zip.start_file(name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(&bytes).unwrap();
            }
            zip.finish().unwrap().into_inner()
        };
        let tiles = crate::tiles::tiles_covering(bbox);
        for (model, prefix, lift) in [
            (lgv::Model::Dgm1, "dgm1", 5.0),
            (lgv::Model::Bdom, "dom1", 17.0),
        ] {
            let members = tiles
                .iter()
                .map(|t| {
                    let grid = crate::raster::GridSpec {
                        west: f64::from(t.east_km) * 1000.0,
                        north: f64::from(t.north_km + 1) * 1000.0,
                        pixel_size: 1.0,
                        width: 1000,
                        height: 1000,
                    };
                    let values: Vec<f32> = (0..1000 * 1000)
                        .map(|i| (i % 1000) as f32 * 0.01 + lift)
                        .collect();
                    (
                        format!(
                            "s32_{}/{prefix}_32_{}_{}_1_hh_2022.tif",
                            t.east_km, t.east_km, t.north_km
                        ),
                        geotiff(&grid, &values),
                    )
                })
                .collect();
            fetcher.insert(model.archive_url(), zip_of(members));
        }
        let photo =
            crate::raster::GridSpec::covering(bbox, crate::sources::wms::ORTHOPHOTO_PIXEL_M);
        fetcher.insert_prefix(
            &format!("{}?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap", lgv::WMS.url),
            solid_jpeg(photo.width, photo.height, [0, 100, 200]),
        );
        let centre = (
            ((bbox.min_e + bbox.max_e) / 2000.0).floor(),
            ((bbox.min_n + bbox.max_n) / 2000.0).floor(),
        );
        let csv = format!(
            "Kachelname;Aktualitaet;Erfassungsmethode\ndop20rgbi_32_{:03}_{:04}_1_hh_2026.tif;19.03.2026;0\n",
            centre.0, centre.1
        );
        fetcher.insert(
            lgv::METADATA_URL,
            zip_of(vec![(
                "DOP_unbelaubt_AdV-Metadaten_Hamburg/AdV-Metadaten_DOP_2026_unbelaubt_hh.csv"
                    .to_string(),
                csv.into_bytes(),
            )]),
        );
        fetcher.insert_prefix(
            lgv::BUILDINGS_ENDPOINT,
            lgv::test_support::BUILDINGS.as_bytes().to_vec(),
        );
        fetcher.insert_prefix(
            lgv::LAND_USE_ENDPOINT,
            lgv::test_support::LAND_USE.as_bytes().to_vec(),
        );
        let extract = crate::sources::osm::extract_of("hamburg", 0);
        fetcher.insert(
            &extract.state_url(),
            b"timestamp=2026-11-06T21\\:21\\:21Z\n".to_vec(),
        );
        fetcher.insert(
            &extract.url(),
            std::fs::read(OSM_FIXTURE).expect("OSM fixture"),
        );
    }

    /// Empty answers of the NAS services at `urls`, as a service gives them for a type without
    /// objects in the box.
    pub fn serve_empty_nas(fetcher: &MapFetcher, urls: &[&str]) {
        for nas in urls {
            fetcher.insert_prefix(
                &format!("{nas}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&"),
                freemapper_sources::nas::test_support::EMPTY
                    .as_bytes()
                    .to_vec(),
            );
        }
    }

    /// The NRW services of the adapter's test support, and an empty full ALKIS (ADR 0135).
    pub fn serve_synthetic_nrw(fetcher: &MapFetcher, bbox: &crate::crs::BoundingBox) {
        serve_nrw_services(fetcher, bbox);
        // The tree cadastre of Köln (ADR 0065): one tree in the middle of `bbox`, in metres
        // without a CRS name, as its WFS answers.
        let (e, n) = (
            (bbox.min_e + bbox.max_e) / 2.0,
            (bbox.min_n + bbox.max_n) / 2.0,
        );
        fetcher.insert_prefix(
            "https://geoportal.stadt-koeln.de/wss/service/baumkataster_extern_wfs/guest?",
            format!(
                r#"{{"type":"FeatureCollection","numberMatched":1,"numberReturned":1,"features":[{{"type":"Feature","geometry":{{"type":"Point","coordinates":[{e},{n}]}},"properties":{{"Baumnummer":"66-103-S-1174","Botanischer_Name":"Platanus acerifolia","Deutscher_Name":"Platane","Kronendurchmesser_-_m":"10"}}}}]}}"#
            )
            .into_bytes(),
        );
        serve_empty_nas(
            fetcher,
            &["https://www.wfs.nrw.de/geobasis/wfs_nw_alkis_aaa-modell-basiert"],
        );
    }

    /// Serves everything a Hesse project in `bbox` (EPSG:25832) fetches: the height models (see
    /// below), a WMS orthophoto of the right size with the GetFeatureInfo flight date (19.08.2025),
    /// the Hesse ALKIS fixtures and the Hesse OSM extract.
    pub fn serve_synthetic_hessen(fetcher: &MapFetcher, bbox: &crate::crs::BoundingBox) {
        use freemapper_adapters_de::hvbg;
        use freemapper_sources::wfs as alkis_wfs;
        serve_hessen_models(fetcher, bbox);
        // The tree cadastre of Frankfurt am Main (ADR 0065): a tree in the middle of `bbox` and
        // one far outside, which the cut to the area leaves out.
        let (e, n) = (
            (bbox.min_e + bbox.max_e) / 2.0,
            (bbox.min_n + bbox.max_n) / 2.0,
        );
        let comma = |v: f64| format!("{v:.1}").replace('.', ",");
        fetcher.insert(
            "https://offenedaten.frankfurt.de/dcat/dataset/de-he-frankfurtam-baumkataster_op/content.csv",
            format!(
                "Objekt ID;Baumnummer;ETRS 89 Hochwert;ETRS 89 Rechtswert;Lateinischer Name;Kronen Durchmesser in Meter\n\
                 1_1;1;{};{};Tilia species, Linde;9\n\
                 1_2;2;{};{};Tilia species, Linde;9\n",
                comma(n),
                comma(e),
                comma(n + 20_000.0),
                comma(e),
            )
            .into_bytes(),
        );
        let photo =
            crate::raster::GridSpec::covering(bbox, crate::sources::wms::ORTHOPHOTO_PIXEL_M);
        fetcher.insert_prefix(
            &format!("{}?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap", hvbg::WMS.url),
            solid_jpeg(photo.width, photo.height, [0, 100, 200]),
        );
        fetcher.insert_prefix(
            &format!(
                "{}?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetFeatureInfo",
                hvbg::WMS.url
            ),
            b"name = 'dop_476500_5552000'  land = 'he'  aufloesung = '20'  farbe = 'rgb'  \
              bezug = 'BDOM'  flugjahr = '2025'  bildflug = '19-08-2025'  aenderung = '12-10-2026'\n"
                .to_vec(),
        );
        let service = alkis_wfs::HVBG;
        for (type_name, body) in [
            (
                service.buildings_type,
                alkis_wfs::test_support::HE_BUILDINGS,
            ),
            (service.land_use_type, alkis_wfs::test_support::HE_LAND_USE),
        ] {
            fetcher.insert_prefix(
                &format!(
                    "{}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES={type_name}&",
                    service.url
                ),
                body.as_bytes().to_vec(),
            );
        }
        // The full ALKIS and the landscape model of the HVBG (ADR 0135).
        serve_empty_nas(
            fetcher,
            &[
                "https://www.gds.hessen.de/wfs2/aaa-suite/cgi-bin/alkis/nas/wfs",
                "https://www.gds.hessen.de/wfs2/aaa-suite/cgi-bin/atkis-bdlm/nas/wfs",
            ],
        );
        let extract = crate::sources::osm::extract_of("hessen", 0);
        fetcher.insert(
            &extract.state_url(),
            b"timestamp=2026-11-06T21\\:21\\:21Z\n".to_vec(),
        );
        fetcher.insert(
            &extract.url(),
            std::fs::read(OSM_FIXTURE).expect("OSM fixture"),
        );
    }

    /// Serves the HVBG height models of a Hesse project in `bbox` (EPSG:25832): the DGM1 and
    /// DOM1 product trees, the Frankfurt listings, the metadata list (every tile of `bbox` in
    /// Frankfurt am Main, flown 2023-02-28) and the municipal zips with the 1 km tiles (terrain
    /// 100 m rising 0.01 m per metre east, surface 12 m above).
    pub fn serve_hessen_models(fetcher: &MapFetcher, bbox: &crate::crs::BoundingBox) {
        use freemapper_adapters_de::hvbg::{self, test_support as he};
        const DISTRICT: &str = "Kreisfreie Stadt Frankfurt am Main";
        let tiles = crate::tiles::tiles_covering(bbox);
        let rows: Vec<(TileId, u32, &str, &str)> = tiles
            .iter()
            .map(|&t| (t, 44985, "Frankfurt am Main", DISTRICT))
            .collect();
        fetcher.insert(he::METADATA_URL, he::metadata_xlsx(&rows));
        for (model, code, lift) in [
            (hvbg::Model::Dgm1, "DGM1", 100.0),
            (hvbg::Model::Dom1, "DOM1", 112.0),
        ] {
            // Only the DGM1 description links the metadata list (the DOM1 one does too, but
            // both models take it from DGM1).
            let link = model == hvbg::Model::Dgm1;
            fetcher.insert(
                &hvbg::tree_url(hvbg::REST_URL, model),
                he::tree_answer(&[DISTRICT], link),
            );
            let uri = format!(
                "/downloadcenter/20261108/{}/{DISTRICT}/Frankfurt_am_Main-{code}.zip",
                model.product()
            );
            fetcher.insert(
                &hvbg::listing_url(hvbg::REST_URL, model.product(), DISTRICT, 1),
                he::listing_answer(&[(&format!("Frankfurt_am_Main-{code}"), &uri)]),
            );
            let members: Vec<(String, Vec<u8>, bool)> = tiles
                .iter()
                .map(|&t| {
                    (
                        format!("{code}_32_{}_{}_1_he.tif", t.east_km, t.north_km),
                        he::tile_tiff(t, lift, 0.01),
                        true,
                    )
                })
                .collect();
            let members: Vec<(&str, Vec<u8>, bool)> = members
                .iter()
                .map(|(name, bytes, deflate)| (name.as_str(), bytes.clone(), *deflate))
                .collect();
            fetcher.insert(
                &hvbg::file_url(hvbg::REST_URL, &uri).expect("a server path"),
                freemapper_sources::zip_range::test_support::archive(&members),
            );
        }
    }

    /// Serves everything a Schleswig-Holstein project in `bbox` (EPSG:25832) fetches: a WMS
    /// orthophoto of the right size with the metadata GetFeatureInfo flight date (17.03.2025),
    /// the SH ALKIS fixtures, the SH OSM extract and the height models (see below).
    pub fn serve_synthetic_schleswig_holstein(
        fetcher: &MapFetcher,
        bbox: &crate::crs::BoundingBox,
    ) {
        // The tree cadastre of Norderstedt (ADR 0065): one oak, as its WFS answers.
        fetcher.insert_prefix(
            "https://geoservice.norderstedt.de/geoserver/gru/wfs?SERVICE=WFS&",
            br#"{"type":"FeatureCollection","numberMatched":1,"numberReturned":1,
                "crs":{"type":"name","properties":{"name":"urn:ogc:def:crs:EPSG::25832"}},
                "features":[{"type":"Feature","geometry":{"type":"Point","coordinates":[563711.25,5948235.29]},
                "properties":{"baumnr":"00005","art_de":"Stiel-Eiche, Sommer-Eiche","art_bot":"Quercus robur","kronenm":19}}]}"#
                .to_vec(),
        );
        // The landscape model of the LVermGeo SH (ADR 0135).
        serve_empty_nas(
            fetcher,
            &["https://dienste.gdi-sh.de/WFS_SH_ATKIS_BDLM_SF_OpenGBD"],
        );
        use freemapper_adapters_de::lvermgeo_sh;
        use freemapper_sources::wfs as alkis_wfs;
        serve_schleswig_holstein_models(fetcher, bbox);
        let photo =
            crate::raster::GridSpec::covering(bbox, crate::sources::wms::ORTHOPHOTO_PIXEL_M);
        fetcher.insert_prefix(
            &format!(
                "{}?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap",
                lvermgeo_sh::WMS.url
            ),
            solid_jpeg(photo.width, photo.height, [0, 100, 200]),
        );
        fetcher.insert_prefix(
            "https://service.gdi-sh.de/WMS_SH_MD_DOP?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetFeatureInfo",
            include_bytes!("../../../tests/fixtures/schleswig-holstein-dop-info.txt").to_vec(),
        );
        let service = alkis_wfs::LVERMGEO_SH;
        for (type_name, body) in [
            (
                service.buildings_type,
                alkis_wfs::test_support::SH_BUILDINGS,
            ),
            (service.land_use_type, alkis_wfs::test_support::SH_LAND_USE),
        ] {
            fetcher.insert_prefix(
                &format!(
                    "{}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES={type_name}&",
                    service.url
                ),
                body.as_bytes().to_vec(),
            );
        }
        let extract = crate::sources::osm::extract_of("schleswigholstein", 0);
        fetcher.insert(
            &extract.state_url(),
            b"timestamp=2026-11-06T21\\:21\\:21Z\n".to_vec(),
        );
        fetcher.insert(
            &extract.url(),
            std::fs::read(OSM_FIXTURE).expect("OSM fixture"),
        );
    }

    /// Serves the LVermGeo SH height models of a Schleswig-Holstein project in `bbox`
    /// (EPSG:25832): the Downloadportal overviews of every tile of `bbox` (DGM1 2022, flown
    /// 2022-03-10; bDOM 2023, flown 2023-04-07), the DGM1 GeoTIFFs of the INSPIRE ATOM directory
    /// (terrain 20 m rising 0.01 m per metre east) and the bDOM tiles at 1 m instead of 0.2 m
    /// (surface 12 m above; test builds accept that size, and the reduction passes it through).
    pub fn serve_schleswig_holstein_models(fetcher: &MapFetcher, bbox: &crate::crs::BoundingBox) {
        serve_schleswig_holstein_models_lifted(fetcher, bbox, 12.0);
    }

    /// [`serve_schleswig_holstein_models`] with the bDOM `lift` metres above the DGM1 (negative:
    /// below it).
    pub fn serve_schleswig_holstein_models_lifted(
        fetcher: &MapFetcher,
        bbox: &crate::crs::BoundingBox,
        lift: f32,
    ) {
        use freemapper_adapters_de::lvermgeo_sh::{
            ATOM_DATA, Addresses, PORTAL, Product, overview_prefix,
        };
        let addresses = Addresses {
            portal: PORTAL.to_string(),
            atom: ATOM_DATA.to_string(),
        };
        let tiles = crate::tiles::tiles_covering(bbox);
        let feature = |tile: &TileId, product: Product| {
            let (e, n) = (tile.east_km, tile.north_km);
            let block = format!("32{}_{}", e / 10 * 10, n / 10 * 10);
            let properties = match product {
                Product::Dgm1 => serde_json::json!({
                    "title": format!("32{e:03}{n:04}"), "type": "dgm1", "jahr": "2022",
                    "kaname": format!("dgm1_32_{e:03}_{n:04}_1_sh_2022"), "filepath": block,
                    "a_datum": "2022-03-10",
                }),
                Product::Bdom => serde_json::json!({
                    "title": format!("32{e:03}{n:04}"), "type": "bdom", "jahr": "2023",
                    "kachel_n": format!("bdom20rgbi_32_{e:03}_{n:04}_1_sh_2023"),
                    "kach10km": block, "filepath": format!("32{e:03}_{n:04}"),
                    "a_datum": "2023-04-07",
                }),
            };
            serde_json::json!({"type": "Feature", "properties": properties})
        };
        for product in [Product::Dgm1, Product::Bdom] {
            let features: Vec<_> = tiles.iter().map(|t| feature(t, product)).collect();
            let answer = serde_json::json!({
                "success": true,
                "result": {"type": "FeatureCollection", "features": features},
            });
            fetcher.insert_prefix(
                &overview_prefix(&addresses, product),
                answer.to_string().into_bytes(),
            );
        }
        for tile in &tiles {
            let (e, n) = (tile.east_km, tile.north_km);
            let grid = crate::raster::GridSpec {
                west: f64::from(e) * 1000.0,
                north: f64::from(n + 1) * 1000.0,
                pixel_size: 1.0,
                width: 1000,
                height: 1000,
            };
            let terrain: Vec<f32> = (0..1000 * 1000)
                .map(|i| 20.0 + (i % 1000) as f32 * 0.01)
                .collect();
            let surface: Vec<f32> = terrain.iter().map(|z| z + lift).collect();
            fetcher.insert(
                &format!("{ATOM_DATA}/dgm1_32_{e:03}_{n:04}_1_sh_2022.tif"),
                geotiff(&grid, &terrain),
            );
            fetcher.insert(
                &format!(
                    "{PORTAL}/massen.php?file=bdom20nc_32_{e:03}_{n:04}_1_sh_2023.tif&id=6\
                     &live=2023&km=32{}_{}&stack=32{e:03}_{n:04}",
                    e / 10 * 10,
                    n / 10 * 10
                ),
                geotiff(&grid, &surface),
            );
        }
    }

    /// The orthophoto flight date and the height model date the synthetic LGLN STAC answers give
    /// (the live ones at the Kaiser-Wilhelm- und Ratsgymnasium, Hannover).
    pub const LGLN_FLIGHT: &str = "2025-03-06T00:00:00Z";
    pub const LGLN_HEIGHTS: &str = "2016-04-18T00:00:00Z";

    /// Serves the LGLN rasters of a project in `bbox` (EPSG:25832): a WMS orthophoto of the right
    /// size, DGM1 and DOM1 from the WCS (one GeoTIFF of `bbox` for any subset; the terrain rises
    /// 0.01 m per metre east from 20 m, the surface lies 12 m above it) and the three STAC
    /// searches (flight [`LGLN_FLIGHT`], both height models [`LGLN_HEIGHTS`]).
    pub fn serve_synthetic_lgln(fetcher: &MapFetcher, bbox: &crate::crs::BoundingBox) {
        use freemapper_adapters_de::lgln::{self, Model, test_support::stac_page};
        // The full ALKIS of the LGLN (ADR 0135).
        serve_empty_nas(
            fetcher,
            &["https://opendata.lgln.niedersachsen.de/doorman/noauth/alkis_wfs_nas"],
        );
        let photo =
            crate::raster::GridSpec::covering(bbox, crate::sources::wms::ORTHOPHOTO_PIXEL_M);
        for (piece, url) in crate::sources::wms::pieces(&lgln::WMS, &photo) {
            fetcher.insert(&url, solid_jpeg(piece.width, piece.height, [90, 110, 70]));
        }
        let grid = crate::raster::GridSpec::covering(bbox, 1.0);
        for (model, lift) in [(Model::Dgm1, 20.0), (Model::Dom1, 32.0)] {
            let values: Vec<f32> = (0..grid.height)
                .flat_map(|_| (0..grid.width).map(move |x| lift + x as f32 * 0.01))
                .collect();
            fetcher.insert_prefix(&model.wcs().url, geotiff(&grid, &values));
        }
        fetcher.insert_prefix(
            lgln::DOP_STAC,
            stac_page(&[("dop20rgbi_32_550_5802_2_ni", LGLN_FLIGHT)], None),
        );
        for model in [Model::Dgm1, Model::Dom1] {
            fetcher.insert_prefix(
                model.stac(),
                stac_page(&[("dgm1_32_551_5803_1_ni_2016", LGLN_HEIGHTS)], None),
            );
        }
    }

    /// An nDSM tile like LGB's: LAZ, 0.01 m scale; a 2 m hedge line north–south through the school.
    pub fn serve_synthetic_ndsm(fetcher: &MapFetcher, tile: TileId) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ndsm.laz");
        let mut builder = las::Builder::from((1, 2));
        let transform = |offset| las::Transform {
            scale: 0.01,
            offset,
        };
        builder.transforms = las::Vector {
            x: transform(400_000.0),
            y: transform(5_800_000.0),
            z: transform(0.0),
        };
        let mut writer = las::Writer::from_path(&path, builder.into_header().unwrap()).unwrap();
        for i in 0..500 {
            writer
                .write_point(las::Point {
                    x: 421_610.1,
                    y: 5_821_650.1 + f64::from(i) * 0.2,
                    z: 2.0,
                    ..Default::default()
                })
                .unwrap();
        }
        writer.close().unwrap();
        let url = freemapper_adapters_de::lgb::ndsm_tile_url(tile);
        fetcher.insert(&url, std::fs::read(&path).unwrap());
        fetcher.set_modified(&url, "2025-03-03".parse().unwrap());
    }

    /// The thicket of [`serve_synthetic_point_cloud`]: west, south, side in metres.
    pub const SCHOOL_THICKET: [f64; 3] = [421_630.0, 5_821_680.0, 30.0];
    /// The lawn of [`serve_synthetic_point_cloud`], west of the school.
    pub const SCHOOL_LAWN: [f64; 3] = [421_570.0, 5_821_680.0, 30.0];

    /// A point-cloud tile like LGB's (a zip with the LAZ file) and its currency row, published
    /// 2024-06-12: dense bushes about 1.6 m above the terrain of [`serve_synthetic_tile`] on
    /// [`SCHOOL_THICKET`], ground returns on [`SCHOOL_LAWN`].
    pub fn serve_synthetic_point_cloud(fetcher: &MapFetcher, tile: TileId) {
        use freemapper_adapters_de::lgb_als::{ALS_CURRENCY_CSV, ALS_URL};
        use las::point::Classification;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("als.laz");
        let mut builder = las::Builder::from((1, 2));
        builder.point_format.is_compressed = true;
        let transform = |offset| las::Transform {
            scale: 0.01,
            offset,
        };
        builder.transforms = las::Vector {
            x: transform(400_000.0),
            y: transform(5_800_000.0),
            z: transform(0.0),
        };
        let mut writer = las::Writer::from_path(&path, builder.into_header().unwrap()).unwrap();
        // The synthetic terrain rises 1 m per 10 m east from the tile's west edge.
        let terrain = |e: f64| (e - tile.bounds().min_e) / 10.0 - 0.25;
        for ([west, south, side], above, class) in [
            (SCHOOL_THICKET, 1.6, Classification::MediumVegetation),
            (SCHOOL_LAWN, 0.0, Classification::Ground),
        ] {
            for i in 0..(side * 2.0) as u32 {
                for j in 0..(side * 2.0) as u32 {
                    let (e, n) = (
                        west + 0.25 + f64::from(i) * 0.5,
                        south + 0.25 + f64::from(j) * 0.5,
                    );
                    // Every tenth return of the thicket reaches the ground.
                    let ground = class == Classification::Ground || (i + j) % 10 == 0;
                    writer
                        .write_point(las::Point {
                            x: e,
                            y: n,
                            z: terrain(e) + if ground { 0.0 } else { above },
                            classification: if ground {
                                Classification::Ground
                            } else {
                                class
                            },
                            ..Default::default()
                        })
                        .unwrap();
                }
            }
        }
        writer.close().unwrap();
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file(format!("als_{}.laz", tile.name()), options)
            .unwrap();
        zip.write_all(&std::fs::read(&path).unwrap()).unwrap();
        fetcher.insert(
            &format!("{ALS_URL}/als_{}.zip", tile.name()),
            zip.finish().unwrap().into_inner(),
        );
        let mut csv =
            "sheetnr;sheetname;creationdate;revisiondate;publicationdate;processstepdate\n"
                .to_string();
        csv.push_str(&format!("{};;2023-04-01;;2024-06-12;\n", tile.name()));
        fetcher.insert(ALS_CURRENCY_CSV, csv.into_bytes());
    }

    /// An OSM node for [`osm_pbf`]: id, latitude, longitude, tags.
    pub type PbfNode<'a> = (i64, f64, f64, &'a [(&'a str, &'a str)]);

    /// An OSM way for [`osm_pbf_with`]: id, node ids, tags.
    pub type PbfWay<'a> = (i64, &'a [i64], &'a [(&'a str, &'a str)]);

    /// An OSM relation for [`osm_pbf_with`]: id, way members (way id, role), tags.
    pub type PbfRelation<'a> = (i64, &'a [(i64, &'a str)], &'a [(&'a str, &'a str)]);

    /// A minimal OSM PBF (uncompressed blobs, plain nodes): the header block, then one block
    /// with each node.
    pub fn osm_pbf(nodes: &[PbfNode<'_>]) -> Vec<u8> {
        osm_pbf_with(nodes, &[], &[])
    }

    /// Like [`osm_pbf`], with ways and relations (way members only): one group each of nodes,
    /// ways and relations.
    pub fn osm_pbf_with(
        nodes: &[PbfNode<'_>],
        ways: &[PbfWay<'_>],
        relations: &[PbfRelation<'_>],
    ) -> Vec<u8> {
        fn varint(out: &mut Vec<u8>, mut v: u64) {
            while v >= 0x80 {
                out.push((v as u8) | 0x80);
                v >>= 7;
            }
            out.push(v as u8);
        }
        fn zigzag(v: i64) -> u64 {
            ((v << 1) ^ (v >> 63)) as u64
        }
        fn number(out: &mut Vec<u8>, field: u64, v: u64) {
            varint(out, field << 3);
            varint(out, v);
        }
        fn bytes(out: &mut Vec<u8>, field: u64, b: &[u8]) {
            varint(out, (field << 3) | 2);
            varint(out, b.len() as u64);
            out.extend_from_slice(b);
        }
        fn blob(out: &mut Vec<u8>, kind: &str, data: &[u8]) {
            let mut blob = Vec::new();
            bytes(&mut blob, 1, data);
            number(&mut blob, 2, data.len() as u64);
            let mut header = Vec::new();
            bytes(&mut header, 1, kind.as_bytes());
            number(&mut header, 3, blob.len() as u64);
            out.extend((header.len() as u32).to_be_bytes());
            out.extend(header);
            out.extend(blob);
        }
        let mut strings: Vec<String> = vec![String::new()];
        let mut index = |s: &str| -> u64 {
            let at = strings.iter().position(|t| t == s).unwrap_or_else(|| {
                strings.push(s.to_string());
                strings.len() - 1
            });
            at as u64
        };
        let mut group = Vec::new();
        for &(id, lat, lon, tags) in nodes {
            let (mut keys, mut vals) = (Vec::new(), Vec::new());
            for (k, v) in tags {
                varint(&mut keys, index(k));
                varint(&mut vals, index(v));
            }
            let mut node = Vec::new();
            number(&mut node, 1, zigzag(id));
            bytes(&mut node, 2, &keys);
            bytes(&mut node, 3, &vals);
            number(&mut node, 8, zigzag((lat * 1e7).round() as i64));
            number(&mut node, 9, zigzag((lon * 1e7).round() as i64));
            bytes(&mut group, 1, &node);
        }
        let mut way_group = Vec::new();
        for &(id, refs, tags) in ways {
            let (mut keys, mut vals) = (Vec::new(), Vec::new());
            for (k, v) in tags {
                varint(&mut keys, index(k));
                varint(&mut vals, index(v));
            }
            let mut deltas = Vec::new();
            let mut last = 0;
            for &r in refs {
                varint(&mut deltas, zigzag(r - last));
                last = r;
            }
            let mut way = Vec::new();
            number(&mut way, 1, id as u64);
            bytes(&mut way, 2, &keys);
            bytes(&mut way, 3, &vals);
            bytes(&mut way, 8, &deltas);
            bytes(&mut way_group, 3, &way);
        }
        let mut relation_group = Vec::new();
        for &(id, members, tags) in relations {
            let (mut keys, mut vals) = (Vec::new(), Vec::new());
            for (k, v) in tags {
                varint(&mut keys, index(k));
                varint(&mut vals, index(v));
            }
            let (mut roles, mut ids, mut types) = (Vec::new(), Vec::new(), Vec::new());
            let mut last = 0;
            for &(way, role) in members {
                varint(&mut roles, index(role));
                varint(&mut ids, zigzag(way - last));
                last = way;
                varint(&mut types, 1); // MemberType::WAY
            }
            let mut relation = Vec::new();
            number(&mut relation, 1, id as u64);
            bytes(&mut relation, 2, &keys);
            bytes(&mut relation, 3, &vals);
            bytes(&mut relation, 8, &roles);
            bytes(&mut relation, 9, &ids);
            bytes(&mut relation, 10, &types);
            bytes(&mut relation_group, 4, &relation);
        }
        let mut table = Vec::new();
        for s in &strings {
            bytes(&mut table, 1, s.as_bytes());
        }
        let mut block = Vec::new();
        bytes(&mut block, 1, &table);
        bytes(&mut block, 2, &group);
        if !way_group.is_empty() {
            bytes(&mut block, 2, &way_group);
        }
        if !relation_group.is_empty() {
            bytes(&mut block, 2, &relation_group);
        }
        let mut header = Vec::new();
        bytes(&mut header, 4, b"OsmSchema-V0.6");
        let mut file = Vec::new();
        blob(&mut file, "OSMHeader", &header);
        blob(&mut file, "OSMData", &block);
        file
    }

    /// The OSM extract fixture cut around the school.
    pub const OSM_FIXTURE: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/strausberg-school.osm.pbf"
    );

    /// Residential land south-east of the fixture school area (EPSG:25833 corner + side).
    pub const SCHOOL_NEIGHBOUR: [f64; 3] = [421_690.0, 5_821_600.0, 20.0];

    /// A 10 m square near the centroid of the fixture school area (EPSG:25833 corner + side).
    pub const SCHOOL_BUILDING: [f64; 3] = [421_605.0, 5_821_730.0, 10.0];

    /// A currency CSV with one row per tile and the given publication date.
    pub fn currency_csv(rows: &[(TileId, &str)]) -> Vec<u8> {
        let mut csv = String::from(
            "\u{feff}sheetnr;sheetname;creationdate;revisiondate;publicationdate;processstepdate\n",
        );
        for (tile, published) in rows {
            csv.push_str(&format!("{};;2018-11-27;;{published};\n", tile.name()));
        }
        csv.into_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;
    use crate::tiles::TileId;
    use freemapper_adapters_de::lgb::{
        Product, ProductTiles as _, ndsm_tile_url, parse_currency_csv,
    };
    use freemapper_adapters_de::tile_fetch::cached_ndsm;
    use std::cell::Cell;

    /// `status_answer_error` lives in the api crate, which has no HTTP client, and words a
    /// server error as the client does.
    #[test]
    fn a_server_error_is_worded_as_the_http_client_words_it() {
        let ours = status_answer_error("https://example.invalid/x", 503, b"");
        let FetchError::Http { message, .. } = ours else {
            panic!("{ours:?}");
        };
        assert_eq!(message, ureq::Error::StatusCode(503).to_string());
    }

    const TILE: TileId = TileId {
        east_km: 421,
        north_km: 5821,
    };
    const PRODUCT: Product = Product::Dtm;

    fn serve(fetcher: &MapFetcher, published: &str) {
        fetcher.insert(
            &PRODUCT.currency_csv_url(),
            currency_csv(&[(TILE, published)]),
        );
        fetcher.insert(
            &PRODUCT.tile_url(TILE),
            tile_zip(
                PRODUCT,
                TILE,
                b"raster",
                "1\n0\n0\n-1\n421000.5\n5821999.5\n",
            ),
        );
    }

    fn fetch(
        fetcher: &MapFetcher,
        cache: &Cache,
        tiles: &[TileId],
        mode: FetchMode,
    ) -> Result<Vec<FetchedTile>, FetchError> {
        fetch_tiles(fetcher, cache, PRODUCT, tiles, mode, &mut |_| {})
    }

    fn cached_files(cache: &Cache) -> Vec<String> {
        let dir = cache.currency_csv_path(PRODUCT);
        let mut names: Vec<String> = std::fs::read_dir(dir.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn fetch_downloads_then_reuses_cache() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-01-26");

        let first = fetch(&fetcher, &cache, &[TILE], FetchMode::Online).unwrap();
        assert_eq!(fetcher.calls.get(), 2);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].tile, TILE);
        assert_eq!(first[0].url, PRODUCT.tile_url(TILE));
        assert_eq!(first[0].currency.published.to_string(), "2026-01-26");
        assert!(first[0].zip.exists());

        let second = fetch(&fetcher, &cache, &[TILE], FetchMode::Online).unwrap();
        assert_eq!(
            fetcher.calls.get(),
            3,
            "only the currency CSV is downloaded again"
        );
        assert_eq!(second[0].zip, first[0].zip);
    }

    #[test]
    fn new_publication_replaces_old_tile() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-01-26");
        fetch(&fetcher, &cache, &[TILE], FetchMode::Online).unwrap();
        serve(&fetcher, "2026-06-01");
        fetch(&fetcher, &cache, &[TILE], FetchMode::Online).unwrap();
        assert_eq!(
            cached_files(&cache),
            ["33421-5821_2026-06-01.zip", "currency.csv"]
        );
    }

    #[test]
    fn truncated_download_is_not_cached() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-01-26");
        let url = PRODUCT.tile_url(TILE);
        let truncated = fetcher.responses.borrow()[&url][..100].to_vec();
        fetcher.insert(&url, truncated);

        let err = fetch(&fetcher, &cache, &[TILE], FetchMode::Online).unwrap_err();
        assert!(matches!(err, FetchError::CorruptArchive { .. }), "{err:?}");
        assert_eq!(cached_files(&cache), ["currency.csv"]);
    }

    #[test]
    fn fetch_unknown_tile_names_it() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-01-26");
        let outside = TileId {
            east_km: 999,
            north_km: 5999,
        };
        let err = fetch(&fetcher, &cache, &[outside], FetchMode::Online).unwrap_err();
        assert!(err.to_string().contains("tile 33999-5999 is not"), "{err}");
    }

    #[test]
    fn offline_without_cache_lists_missing_tiles() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let north = TileId {
            east_km: 421,
            north_km: 5822,
        };
        let csv = cache.currency_csv_path(PRODUCT);
        std::fs::create_dir_all(csv.parent().unwrap()).unwrap();
        std::fs::write(
            &csv,
            currency_csv(&[(TILE, "2026-01-26"), (north, "2026-01-26")]),
        )
        .unwrap();
        let fetcher = MapFetcher::default();

        let err = fetch(&fetcher, &cache, &[TILE, north], FetchMode::Offline).unwrap_err();
        assert_eq!(fetcher.calls.get(), 0);
        assert!(
            matches!(&err, FetchError::MissingOffline(_, tiles) if tiles.len() == 2),
            "{err:?}"
        );
        let message = err.to_string();
        assert!(
            message.contains("33421-5821") && message.contains("33421-5822"),
            "{message}"
        );
        assert!(message.contains("terrain model (DGM1)"), "{message}");
    }

    const NORTH: TileId = TileId {
        east_km: 421,
        north_km: 5822,
    };
    const EAST: TileId = TileId {
        east_km: 422,
        north_km: 5821,
    };

    /// Serves the GeoSN DGM1 index fixture and archives for its first two tiles.
    fn serve_geosn(fetcher: &MapFetcher) -> [TileId; 2] {
        let tiles = [
            TileId::parse("33414-5654").unwrap(),
            TileId::parse("33416-5654").unwrap(),
        ];
        let product = Product::SaxonyDtm;
        fetcher.insert_prefix(
            &format!("{}/6/query?", freemapper_adapters_de::geosn::INDEX_URL),
            freemapper_adapters_de::geosn::test_support::DGM1_INDEX
                .as_bytes()
                .to_vec(),
        );
        for tile in tiles {
            let world = format!(
                "1\n0\n0\n-1\n{}.5\n{}.5\n",
                tile.east_km * 1000,
                tile.north_km * 1000 + 1999
            );
            fetcher.insert(
                &product.tile_url(tile),
                tile_zip(product, tile, &dtm_tiff(2, 2, &[100.0; 4]), &world),
            );
        }
        tiles
    }

    #[test]
    fn refused_requests_are_not_retried() {
        let fetcher = MapFetcher::default();
        fetcher
            .refusing
            .borrow_mut()
            .push("https://example.org/".to_string());
        let err =
            get_with_retries(&fetcher, "https://example.org/x", |b| Ok(b.to_vec())).unwrap_err();
        assert!(
            matches!(err, FetchError::Refused { status: 400, .. }),
            "{err:?}"
        );
        assert_eq!(fetcher.calls.get(), 1);
    }

    #[test]
    fn index_query_is_retried() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        let tiles = serve_geosn(&fetcher);
        fetcher.flaky.borrow_mut().insert(
            format!("{}/6/query?", freemapper_adapters_de::geosn::INDEX_URL),
            1,
        );
        let fetched = fetch_tiles(
            &fetcher,
            &cache,
            Product::SaxonyDtm,
            &tiles,
            FetchMode::Online,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(fetched.len(), 2);
    }

    #[test]
    fn index_row_without_download_uses_the_share() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        let tiles = serve_geosn(&fetcher);
        fetcher.insert_prefix(
            &format!("{}/6/query?", freemapper_adapters_de::geosn::INDEX_URL),
            br#"{"features":[{"attributes":{"Kachel":"4145654","Download":null,"Stand":"2024-11-30"}}]}"#.to_vec(),
        );
        let fetched = fetch_tiles(
            &fetcher,
            &cache,
            Product::SaxonyDtm,
            &tiles[..1],
            FetchMode::Online,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(fetched[0].url, Product::SaxonyDtm.tile_url(tiles[0]));
    }

    #[test]
    fn offline_tile_missing_from_the_cached_index_is_missing_offline() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        let tiles = serve_geosn(&fetcher);
        let product = Product::SaxonyDtm;
        fetch_tiles(
            &fetcher,
            &cache,
            product,
            &tiles,
            FetchMode::Online,
            &mut |_| {},
        )
        .unwrap();
        let elsewhere = TileId::parse("33440-5660").unwrap();
        let err = fetch_tiles(
            &MapFetcher::default(),
            &cache,
            product,
            &[elsewhere],
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap_err();
        assert!(
            matches!(&err, FetchError::MissingOffline(_, t) if t == &[elsewhere]),
            "{err:?}"
        );
    }

    #[test]
    fn geosn_tiles_fetch_and_cache() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        let tiles = serve_geosn(&fetcher);
        let fetched = fetch_tiles(
            &fetcher,
            &cache,
            Product::SaxonyDtm,
            &tiles,
            FetchMode::Online,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(fetched.len(), 2);
        assert_eq!(fetched[0].url, Product::SaxonyDtm.tile_url(tiles[0]));
        assert_eq!(fetched[0].currency.published, "2024-11-30".parse().unwrap());
        assert_eq!(fetched[1].currency.published, "2020-11-30".parse().unwrap());
        assert!(
            fetched[0]
                .zip
                .starts_with(dir.path().join("geosn").join("dgm1")),
            "{:?}",
            fetched[0].zip
        );
        assert!(fetched[0].zip.exists());
    }

    #[test]
    fn offline_uses_cached_index() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let online = MapFetcher::default();
        let tiles = serve_geosn(&online);
        let product = Product::SaxonyDtm;
        fetch_tiles(
            &online,
            &cache,
            product,
            &tiles,
            FetchMode::Online,
            &mut |_| {},
        )
        .unwrap();
        let offline = MapFetcher::default();
        let fetched = fetch_tiles(
            &offline,
            &cache,
            product,
            &tiles,
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(fetched.len(), 2);
        assert_eq!(offline.calls.get(), 0);
        assert_eq!(fetched[1].currency.published, "2020-11-30".parse().unwrap());
    }

    #[test]
    fn geosn_tile_missing_from_the_index_is_not_covered() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve_geosn(&fetcher);
        let far = TileId::parse("33500-5600").unwrap();
        let err = fetch_tiles(
            &fetcher,
            &cache,
            Product::SaxonyDtm,
            &[far],
            FetchMode::Online,
            &mut |_| {},
        )
        .unwrap_err();
        assert!(
            matches!(&err, FetchError::TilesNotCovered(t) if t == &[far]),
            "{err:?}"
        );
        assert!(!err.to_string().contains("LGB"), "{err}");
    }

    #[test]
    fn each_tile_succeeds_or_fails_alone() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-01-26");
        fetcher.insert(
            &PRODUCT.currency_csv_url(),
            currency_csv(&[(TILE, "2026-01-26"), (EAST, "2026-01-26")]),
        );
        fetcher.failing.borrow_mut().push(PRODUCT.tile_url(EAST));
        let tiles = [TILE, EAST, NORTH];
        let results = fetch_tiles_each(
            &fetcher,
            &cache,
            PRODUCT,
            &tiles,
            FetchMode::Online,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(results.len(), 3);
        assert_eq!(results[0].0, TILE);
        assert!(results[0].1.is_ok(), "{:?}", results[0].1);
        assert!(
            matches!(results[1].1, Err(FetchError::Http { .. })),
            "{:?}",
            results[1].1
        );
        assert!(
            matches!(&results[2].1, Err(FetchError::TilesNotCovered(t)) if t == &[NORTH]),
            "{:?}",
            results[2].1
        );

        let results = fetch_tiles_each(
            &fetcher,
            &cache,
            PRODUCT,
            &[TILE, EAST],
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap();
        assert!(results[0].1.is_ok());
        assert!(
            matches!(&results[1].1, Err(FetchError::MissingOffline(_, t)) if t == &[EAST]),
            "{:?}",
            results[1].1
        );
    }

    #[test]
    fn all_uncovered_tiles_reported_before_downloading() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-01-26");
        let err = fetch(&fetcher, &cache, &[TILE, NORTH, EAST], FetchMode::Online).unwrap_err();
        assert!(
            matches!(&err, FetchError::TilesNotCovered(t) if t == &[NORTH, EAST]),
            "{err:?}"
        );
        let message = err.to_string();
        assert!(
            message.contains("33421-5822") && message.contains("33422-5821"),
            "{message}"
        );
        assert!(
            message.contains("tiles 33421-5822, 33422-5821 are"),
            "{message}"
        );
        assert!(message.contains("buffer_m"), "{message}");
        assert_eq!(fetcher.calls.get(), 1, "only the currency CSV");
    }

    #[test]
    fn offline_uses_older_cached_publication() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-01-26");
        fetch(&fetcher, &cache, &[TILE], FetchMode::Online).unwrap();
        std::fs::write(
            cache.currency_csv_path(PRODUCT),
            currency_csv(&[(TILE, "2026-06-01")]),
        )
        .unwrap();

        let mut messages = Vec::new();
        let fetched = fetch_tiles(
            &fetcher,
            &cache,
            PRODUCT,
            &[TILE],
            FetchMode::Offline,
            &mut |m| messages.push(m.to_string()),
        )
        .unwrap();
        assert_eq!(fetched[0].currency.published.to_string(), "2026-01-26");
        assert_eq!(
            fetched[0].zip,
            cache.tile_path(PRODUCT, TILE, "2026-01-26".parse().unwrap())
        );
        assert!(
            messages.contains(&"warning: using cached terrain model (DGM1) tile 33421-5821 from 2026-01-26 (newer 2026-06-01 not downloaded)".to_string()),
            "{messages:?}"
        );
    }

    #[test]
    fn corrupt_member_data_is_not_cached() {
        use std::io::Write as _;
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-01-26");
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        zip.start_file(PRODUCT.raster_member(TILE), stored).unwrap();
        zip.write_all(b"RASTERDATA-RASTERDATA").unwrap();
        zip.start_file(PRODUCT.world_file_member(TILE), stored)
            .unwrap();
        zip.write_all(b"1\n0\n0\n-1\n421000.5\n5821999.5\n")
            .unwrap();
        let mut bytes = zip.finish().unwrap().into_inner();
        let at = bytes.windows(10).position(|w| w == b"RASTERDATA").unwrap();
        bytes[at] = b'X';
        fetcher.insert(&PRODUCT.tile_url(TILE), bytes);

        let err = fetch(&fetcher, &cache, &[TILE], FetchMode::Online).unwrap_err();
        assert!(matches!(err, FetchError::CorruptArchive { .. }), "{err:?}");
        assert_eq!(cached_files(&cache), ["currency.csv"]);
    }

    #[test]
    fn stale_part_files_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let product_dir = cache
            .currency_csv_path(PRODUCT)
            .parent()
            .unwrap()
            .to_path_buf();
        std::fs::create_dir_all(&product_dir).unwrap();
        let two_hours_ago = std::time::SystemTime::now() - Duration::from_secs(2 * 3600);
        for stale in [
            "33421-5821_2026-01-26.zip.part",
            "33421-5821_2025-01-01.zip.999999.part",
            "currency.csv.999999.part",
        ] {
            let path = product_dir.join(stale);
            std::fs::write(&path, b"partial").unwrap();
            let file = std::fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(two_hours_ago).unwrap();
        }
        // Another process is still writing this one.
        let running = "33421-5821_2026-01-26.zip.888888.part";
        std::fs::write(product_dir.join(running), b"partial").unwrap();
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-01-26");
        fetch(&fetcher, &cache, &[TILE], FetchMode::Online).unwrap();
        assert_eq!(
            cached_files(&cache),
            [
                "33421-5821_2026-01-26.zip",
                "33421-5821_2026-01-26.zip.888888.part",
                "currency.csv"
            ]
        );
    }

    #[test]
    fn offline_fetch_succeeds_from_cache() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-01-26");
        let online = fetch(&fetcher, &cache, &[TILE], FetchMode::Online).unwrap();
        let calls = fetcher.calls.get();
        let offline = fetch(&fetcher, &cache, &[TILE], FetchMode::Offline).unwrap();
        assert_eq!(offline, online);
        assert_eq!(fetcher.calls.get(), calls);
    }

    /// A small valid LAZ point cloud.
    fn las_bytes() -> Vec<u8> {
        let source = MapFetcher::default();
        test_support::serve_synthetic_ndsm(&source, TILE);
        source.get(&ndsm_tile_url(TILE)).unwrap()
    }

    fn ndsm(fetcher: &MapFetcher, cache: &Cache, mode: FetchMode) -> (Vec<NdsmTile>, Vec<String>) {
        let mut messages = Vec::new();
        let tiles = fetch_ndsm_tiles(fetcher, cache, &[TILE, NORTH], mode, &mut |m| {
            messages.push(m.to_string())
        })
        .unwrap();
        (tiles, messages)
    }

    #[test]
    #[ignore = "network"]
    fn live_ndsm_last_modified() {
        let date = HttpFetcher::new()
            .last_modified(&ndsm_tile_url(TILE))
            .unwrap();
        assert!(
            date.is_some_and(|d| d.to_string().as_str() >= "2025-01-01"),
            "{date:?}"
        );
        let missing = TileId {
            east_km: 999,
            north_km: 5999,
        };
        let err = HttpFetcher::new()
            .last_modified(&ndsm_tile_url(missing))
            .unwrap_err();
        assert!(matches!(err, FetchError::NotFound(_)), "{err:?}");
    }

    #[test]
    fn ndsm_server_error_falls_back_to_cache() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        let url = ndsm_tile_url(TILE);
        fetcher.insert(&url, las_bytes());
        fetcher.set_modified(&url, "2025-03-03".parse().unwrap());
        fetch_ndsm_tiles(&fetcher, &cache, &[TILE], FetchMode::Online, &mut |_| {}).unwrap();
        fetcher.failing.borrow_mut().push(url);
        let mut messages = Vec::new();
        let tiles = fetch_ndsm_tiles(
            &fetcher,
            &cache,
            &[TILE, NORTH],
            FetchMode::Online,
            &mut |m| messages.push(m.to_string()),
        )
        .unwrap();
        assert_eq!(tiles.len(), 1, "the cached tile is used");
        assert!(
            messages
                .iter()
                .any(|m| m.starts_with("warning: nDSM tile 33421-5821 unavailable")),
            "{messages:?}"
        );
    }

    #[test]
    fn truncated_laz_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        let mut bytes = std::fs::read(cache_free_laz(dir.path())).unwrap();
        bytes.truncate(bytes.len() / 2);
        fetcher.insert(&ndsm_tile_url(TILE), bytes);
        let mut messages = Vec::new();
        let tiles = fetch_ndsm_tiles(&fetcher, &cache, &[TILE], FetchMode::Online, &mut |m| {
            messages.push(m.to_string())
        })
        .unwrap();
        assert!(tiles.is_empty());
        assert!(
            messages
                .iter()
                .any(|m| m.contains("not a complete LAS point cloud")),
            "{messages:?}"
        );
    }

    /// A small valid LAZ file written outside the cache.
    fn cache_free_laz(dir: &Path) -> PathBuf {
        let source = MapFetcher::default();
        test_support::serve_synthetic_ndsm(&source, TILE);
        let path = dir.join("source.laz");
        std::fs::write(&path, source.get(&ndsm_tile_url(TILE)).unwrap()).unwrap();
        path
    }

    #[test]
    fn ndsm_downloaded_then_reused() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        for tile in [TILE, NORTH] {
            let url = ndsm_tile_url(tile);
            fetcher.insert(&url, las_bytes());
            fetcher.set_modified(&url, "2025-03-03".parse().unwrap());
        }
        let (first, _) = ndsm(&fetcher, &cache, FetchMode::Online);
        assert_eq!(first.len(), 2);
        assert_eq!(first[0].published, "2025-03-03".parse().ok());
        assert!(
            first[0].path.ends_with("33421-5821_2025-03-03.laz"),
            "{:?}",
            first[0].path
        );
        let calls = fetcher.calls.get();
        let (again, _) = ndsm(&fetcher, &cache, FetchMode::Online);
        assert_eq!(again, first);
        assert_eq!(fetcher.calls.get(), calls + 2, "only the two date checks");
    }

    #[test]
    fn ndsm_republished_replaces_old() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        let url = ndsm_tile_url(TILE);
        fetcher.insert(&url, las_bytes());
        fetcher.set_modified(&url, "2025-03-03".parse().unwrap());
        fetch_ndsm_tiles(&fetcher, &cache, &[TILE], FetchMode::Online, &mut |_| {}).unwrap();
        fetcher.set_modified(&url, "2026-09-01".parse().unwrap());
        let tiles =
            fetch_ndsm_tiles(&fetcher, &cache, &[TILE], FetchMode::Online, &mut |_| {}).unwrap();
        let names: Vec<String> = std::fs::read_dir(tiles[0].path.parent().unwrap())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["33421-5821_2026-09-01.laz"]);
    }

    #[test]
    fn missing_ndsm_tile_is_skipped_with_warning() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        fetcher.insert(&ndsm_tile_url(TILE), las_bytes());
        let (tiles, messages) = ndsm(&fetcher, &cache, FetchMode::Online);
        assert_eq!(tiles.len(), 1);
        assert_eq!(tiles[0].published, None, "no Last-Modified");
        assert!(
            messages.contains(&"no nDSM point cloud published for tile 33421-5822".to_string()),
            "{messages:?}"
        );
    }

    #[test]
    fn offline_uses_cached_ndsm() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        fetcher.insert(&ndsm_tile_url(TILE), las_bytes());
        fetcher.set_modified(&ndsm_tile_url(TILE), "2025-03-03".parse().unwrap());
        ndsm(&fetcher, &cache, FetchMode::Online);
        let calls = fetcher.calls.get();
        let (tiles, messages) = ndsm(&fetcher, &cache, FetchMode::Offline);
        assert_eq!(fetcher.calls.get(), calls);
        assert_eq!(tiles.len(), 1);
        assert!(
            messages.contains(&"warning: no cached nDSM for tile 33421-5822".to_string()),
            "{messages:?}"
        );
    }

    #[test]
    fn not_a_las_file_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        fetcher.insert(&ndsm_tile_url(TILE), b"<html>maintenance</html>".to_vec());
        let mut messages = Vec::new();
        let tiles = fetch_ndsm_tiles(&fetcher, &cache, &[TILE], FetchMode::Online, &mut |m| {
            messages.push(m.to_string())
        })
        .unwrap();
        assert!(tiles.is_empty(), "skipped, not cached");
        assert!(
            messages
                .iter()
                .any(|m| m.contains("not a complete LAS point cloud")),
            "{messages:?}"
        );
        assert!(cached_ndsm(&cache.ndsm_dir(), TILE).is_empty());
    }

    #[test]
    fn test_fetcher_prefers_exact_then_longest_prefix() {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix("https://a.example/", b"short".to_vec());
        fetcher.insert_prefix("https://a.example/items", b"long".to_vec());
        fetcher.insert("https://a.example/items?x=1", b"exact".to_vec());
        assert_eq!(
            fetcher.get("https://a.example/items?x=1").unwrap(),
            b"exact"
        );
        assert_eq!(fetcher.get("https://a.example/items?x=2").unwrap(), b"long");
        assert_eq!(fetcher.get("https://a.example/other").unwrap(), b"short");
        assert!(fetcher.get("https://b.example/").is_err());
    }

    #[test]
    fn invalid_csv_download_keeps_cached_csv() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-01-26");
        fetch(&fetcher, &cache, &[TILE], FetchMode::Online).unwrap();

        fetcher.insert(
            &PRODUCT.currency_csv_url(),
            b"<html>captive portal</html>".to_vec(),
        );
        let err = fetch(&fetcher, &cache, &[TILE], FetchMode::Online).unwrap_err();
        assert!(matches!(err, FetchError::CurrencyCsv(_)), "{err:?}");
        let offline = fetch(&fetcher, &cache, &[TILE], FetchMode::Offline).unwrap();
        assert_eq!(offline[0].currency.published.to_string(), "2026-01-26");
    }

    /// A server that sends gzip without its end (Saxony's monument service, ADR 0144) is asked
    /// once more without compression.
    #[test]
    fn a_broken_gzip_answer_is_fetched_again_uncompressed() {
        // gzip of the body below, without its last eight bytes (the CRC and the size).
        const CUT: [u8; 46] = [
            0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xb3, 0x71, 0x4b, 0x4d,
            0x2c, 0x29, 0x2d, 0x4a, 0x75, 0xce, 0xcf, 0xc9, 0x49, 0x4d, 0x2e, 0xc9, 0xcc, 0xcf,
            0xb3, 0xb3, 0xc9, 0x4d, 0xcd, 0x4d, 0x4a, 0x2d, 0xd2, 0x1f, 0x65, 0xd0, 0x98, 0xa1,
            0x8f, 0x19, 0xf6, 0x00,
        ];
        let body = format!(
            "<FeatureCollection>{}</FeatureCollection>",
            "<member/>".repeat(40)
        );
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/ogc.ashx", listener.local_addr().unwrap());
        let plain = body.clone();
        std::thread::spawn(move || {
            use std::io::{Read as _, Write as _};
            for stream in listener.incoming().take(2).flatten() {
                let mut stream = stream;
                let mut request = [0u8; 2048];
                let n = stream.read(&mut request).unwrap_or(0);
                let request = String::from_utf8_lossy(&request[..n]).to_lowercase();
                if request.contains("accept-encoding: identity") {
                    let _ = write!(
                        stream,
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{plain}",
                        plain.len()
                    );
                } else {
                    let _ = write!(
                        stream,
                        "HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        CUT.len()
                    );
                    let _ = stream.write_all(&CUT);
                }
            }
        });
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("answer.part");
        HttpFetcher::local()
            .download_to(&url, &path, 1 << 20, &mut |_| {})
            .unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), body);
    }

    /// The same for a plain request (the probe of `adapters probe` asks with `get`, issue #401):
    /// a reachable service whose gzip is cut short answers the second time without compression,
    /// and a service that sends nothing usable either way stays an error.
    #[test]
    fn a_broken_gzip_get_is_asked_again_uncompressed() {
        const CUT: [u8; 46] = [
            0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xb3, 0x71, 0x4b, 0x4d,
            0x2c, 0x29, 0x2d, 0x4a, 0x75, 0xce, 0xcf, 0xc9, 0x49, 0x4d, 0x2e, 0xc9, 0xcc, 0xcf,
            0xb3, 0xb3, 0xc9, 0x4d, 0xcd, 0x4d, 0x4a, 0x2d, 0xd2, 0x1f, 0x65, 0xd0, 0x98, 0xa1,
            0x8f, 0x19, 0xf6, 0x00,
        ];
        let body = format!(
            "<FeatureCollection>{}</FeatureCollection>",
            "<member/>".repeat(40)
        );
        let serve = |identity_answers: bool| {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/ogc.ashx", listener.local_addr().unwrap());
            let plain = body.clone();
            let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            let log = std::sync::Arc::clone(&asked);
            std::thread::spawn(move || {
                use std::io::{Read as _, Write as _};
                for stream in listener.incoming().take(2).flatten() {
                    let mut stream = stream;
                    let mut request = [0u8; 2048];
                    let n = stream.read(&mut request).unwrap_or(0);
                    let request = String::from_utf8_lossy(&request[..n]).to_lowercase();
                    let identity = request.contains("accept-encoding: identity");
                    log.lock().unwrap().push(identity);
                    if identity_answers && identity {
                        let _ = write!(
                            stream,
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{plain}",
                            plain.len()
                        );
                    } else {
                        let _ = write!(
                            stream,
                            "HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            CUT.len()
                        );
                        let _ = stream.write_all(&CUT);
                    }
                }
            });
            (url, asked)
        };
        let fetcher = HttpFetcher::local();
        // The first try asks as usual, the second without compression, and no third follows.
        let (url, asked) = serve(true);
        assert_eq!(fetcher.get(&url).unwrap(), body.clone().into_bytes());
        assert_eq!(*asked.lock().unwrap(), [false, true]);
        let (url, asked) = serve(false);
        let err = fetcher.get(&url).unwrap_err();
        assert!(err.to_string().contains("decompression failed"), "{err}");
        assert_eq!(*asked.lock().unwrap(), [false, true]);
    }

    #[test]
    fn another_get_error_is_not_asked_again_uncompressed() {
        // An answer that is no broken gzip (here a server error) is asked once, not twice.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/ogc.ashx", listener.local_addr().unwrap());
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let log = std::sync::Arc::clone(&asked);
        std::thread::spawn(move || {
            use std::io::{Read as _, Write as _};
            for stream in listener.incoming().take(2).flatten() {
                let mut stream = stream;
                let mut request = [0u8; 2048];
                let n = stream.read(&mut request).unwrap_or(0);
                let request = String::from_utf8_lossy(&request[..n]).to_lowercase();
                log.lock()
                    .unwrap()
                    .push(request.contains("accept-encoding: identity"));
                let _ = write!(
                    stream,
                    "HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
            }
        });
        let fetcher = HttpFetcher::local();
        let err = fetcher.get(&url).unwrap_err();
        assert!(!err.to_string().contains("decompression failed"), "{err}");
        // Both tries would have been logged before `get` returned.
        assert_eq!(*asked.lock().unwrap(), [false]);
    }

    #[test]
    fn ignored_range_is_an_error() {
        // A server that answers every request with the whole file (200, not 206).
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/big.zip", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            use std::io::{Read as _, Write as _};
            for stream in listener.incoming().take(2).flatten() {
                let mut stream = stream;
                let mut request = [0u8; 1024];
                let _ = stream.read(&mut request);
                let body = vec![b'x'; 10_000];
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(&body);
            }
        });
        let fetcher = HttpFetcher::local();
        let err = fetcher
            .get_range(
                &url,
                ByteRange::From {
                    start: 100,
                    len: 10,
                },
            )
            .unwrap_err();
        assert!(err.to_string().contains("byte range"), "{err}");
    }

    /// A server that answers 503 with `Retry-After: 7` to every request.
    fn busy_with_retry_after() -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/state.txt", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            use std::io::{Read as _, Write as _};
            for stream in listener.incoming().flatten() {
                let mut stream = stream;
                let mut request = [0u8; 1024];
                let _ = stream.read(&mut request);
                let _ = write!(
                    stream,
                    "HTTP/1.1 503 Service Unavailable\r\nRetry-After: 7\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
            }
        });
        url
    }

    #[test]
    fn a_retry_after_of_a_busy_service_reaches_the_error() {
        let url = busy_with_retry_after();
        let err = HttpFetcher::local().get(&url).unwrap_err();
        assert!(
            matches!(&err, FetchError::Http { message, .. } if message == "http status: 503 (retry after 7 s)"),
            "{err}"
        );
        assert!(err.is_temporary());
    }

    /// A server answering every request with `status` and `body`; counts the connections.
    fn answering(
        status: &'static str,
        body: Vec<u8>,
    ) -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/big.zip", listener.local_addr().unwrap());
        let connections = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = connections.clone();
        std::thread::spawn(move || {
            use std::io::{Read as _, Write as _};
            for stream in listener.incoming().flatten() {
                counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let mut stream = stream;
                let mut request = [0u8; 1024];
                let _ = stream.read(&mut request);
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(&body);
            }
        });
        (url, connections)
    }

    #[test]
    fn only_a_report_root_is_an_exception_report() {
        for report in [
            &b"<ExceptionReport><Exception exceptionCode=\"A\"/></ExceptionReport>"[..],
            b"\xef\xbb\xbf  <?xml version=\"1.0\"?>\n<!-- c -->\n<!-- d --><ows:ExceptionReport xmlns:ows=\"x\">",
            b"<?xml version=\"1.0\"?>\n<!DOCTYPE ServiceExceptionReport SYSTEM \"http://x/y.dtd\" [ <!ELEMENT a ANY> ]>\n<ServiceExceptionReport version=\"1.1.1\">",
            b"<?xml version=\"1.0\"?><ServiceExceptionReport version=\"1.3.0\"><ServiceException>no</ServiceException></ServiceExceptionReport>",
        ] {
            assert!(is_ogc_report(report), "{}", String::from_utf8_lossy(report));
        }
        for other in [
            &b"<html><body>ExceptionReport</body></html>"[..],
            b"<!DOCTYPE html><html><pre><ows:ExceptionReport exceptionCode=\"X\"></pre></html>",
            b"<?xml version=\"1.0\"?><wfs:FeatureCollection><ExceptionReport/></wfs:FeatureCollection>",
            b"<ExceptionReports/>",
            b"",
            b"<!-- unclosed <ExceptionReport>",
        ] {
            assert!(!is_ogc_report(other), "{}", String::from_utf8_lossy(other));
            assert_eq!(ogc_exception(other), None);
        }
    }

    #[test]
    fn one_line_drops_controls_and_format_characters() {
        assert_eq!(
            one_line(
                "a\u{1b}[31m\u{202E}b\u{200B}c\u{2066}\n   d\u{FEFF}\u{200F}\u{2069}\u{202A}",
                200
            ),
            "a [31mbc d"
        );
        assert_eq!(one_line("x\u{061C}y\u{2060}z", 10), "xyz");
        assert_eq!(one_line("abc def", 5), "abc d…");
        assert_eq!(one_line("abcde", 5), "abcde");
    }

    #[test]
    fn http_refusal_carries_the_exception_report() {
        let report = br#"<?xml version="1.0" encoding="UTF-8"?>
<ows:ExceptionReport xmlns:ows="http://www.opengis.net/ows/2.0" version="2.0.1">
  <ows:Exception exceptionCode="ExtentError" locator="mapserv">
    <ows:ExceptionText>msWCSGetCoverage20(): WCS server error. Image extent
      does not intersect with desired region.</ows:ExceptionText>
  </ows:Exception>
</ows:ExceptionReport>"#;
        let fetcher = HttpFetcher::local();
        let (url, _) = answering("400 Bad Request", report.to_vec());
        let err = fetcher.get(&url).unwrap_err();
        let FetchError::Refused { status, detail, .. } = &err else {
            panic!("{err:?}")
        };
        assert_eq!(*status, 400);
        assert_eq!(
            detail.as_deref(),
            Some(
                "ExtentError: msWCSGetCoverage20(): WCS server error. Image extent does not \
                 intersect with desired region."
            )
        );
        assert!(err.to_string().ends_with("(HTTP 400): ExtentError: msWCSGetCoverage20(): WCS server error. Image extent does not intersect with desired region."), "{err}");
        // Any other body adds nothing; 404 and 5xx stay what they were.
        let (url, _) = answering("403 Forbidden", b"<html>\x1b[31mno</html>".to_vec());
        let err = fetcher.get(&url).unwrap_err();
        assert_eq!(
            err.to_string(),
            format!("{url}: the server refused the request (HTTP 403)")
        );
        let (url, _) = answering("404 Not Found", b"missing".to_vec());
        assert!(matches!(fetcher.get(&url), Err(FetchError::NotFound(_))));
        let (url, _) = answering("503 Service Unavailable", report.to_vec());
        let err = fetcher.get(&url).unwrap_err();
        assert!(
            matches!(&err, FetchError::Http { message, .. } if message == "http status: 503"),
            "{err:?}"
        );
        // A WMS report.
        assert_eq!(
            ogc_exception(
                br#"<ServiceExceptionReport version="1.3.0"><ServiceException code="InvalidDimensionValue">
                  Image size out of range</ServiceException></ServiceExceptionReport>"#
            )
            .as_deref(),
            Some("InvalidDimensionValue: Image size out of range")
        );
    }

    #[test]
    fn download_over_the_limit_is_an_error_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("downloads/tile.part");
        // In-memory (the trait's default), then streamed over HTTP.
        let fetcher = MapFetcher::default();
        fetcher.insert("https://example.test/tile", vec![b'x'; 10_000]);
        fetcher
            .download_to("https://example.test/tile", &path, 10_000, &mut |_| {})
            .unwrap();
        assert_eq!(std::fs::read(&path).unwrap().len(), 10_000);
        let err = fetcher
            .download_to("https://example.test/tile", &path, 9_999, &mut |_| {})
            .unwrap_err();
        assert!(matches!(err, FetchError::TooLarge { .. }), "{err}");
        assert!(!path.exists());
        for length in [true, false] {
            let (url, connections) = if length {
                answering("200 OK", vec![b'x'; 300_000])
            } else {
                streaming_without_length(vec![b'x'; 300_000])
            };
            let mut messages = Vec::new();
            let err =
                download_with_retries(&HttpFetcher::local(), &url, &path, 200_000, &mut |m| {
                    messages.push(m.to_string())
                })
                .unwrap_err();
            assert!(matches!(err, FetchError::TooLarge { .. }), "{err}");
            assert!(err.to_string().contains("larger than"), "{err}");
            assert!(!path.exists(), "length {length}");
            // Asking again does not make it smaller.
            assert_eq!(connections.load(std::sync::atomic::Ordering::SeqCst), 1);
        }
    }

    /// A file with room for `room` bytes; then it fails like a full disk.
    struct FullDisk {
        file: std::fs::File,
        room: usize,
    }

    impl std::io::Write for FullDisk {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            if self.room == 0 {
                return Err(std::io::Error::from(std::io::ErrorKind::StorageFull));
            }
            let n = buf.len().min(self.room);
            self.file.write_all(&buf[..n])?;
            self.room -= n;
            Ok(n)
        }

        fn flush(&mut self) -> std::io::Result<()> {
            self.file.flush()
        }
    }

    #[test]
    fn storage_full_during_download_removes_the_part_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("osm/extract.osm.pbf.part");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let body = vec![b'x'; 200_000];
        let full_disk = |p: &Path| -> std::io::Result<Box<dyn std::io::Write>> {
            Ok(Box::new(FullDisk {
                file: std::fs::File::create(p)?,
                room: 100_000,
            }))
        };
        let err = stream_to_file(
            "https://example.test/extract",
            &mut body.as_slice(),
            Some(200_000),
            &path,
            &full_disk,
            MAX_DOWNLOAD_BYTES,
            &mut |_| {},
        )
        .unwrap_err();
        assert!(err.is_disk_full(), "{err:?}");
        assert_eq!(
            err.to_string(),
            format!(
                "the disk is full, so freemapper could not write {}. Free some space and try again",
                path.display()
            )
        );
        assert!(!path.exists());
    }

    /// Fails every download like a full disk and counts the attempts.
    #[derive(Default)]
    struct FullDiskFetcher {
        attempts: std::cell::Cell<u32>,
    }

    impl Fetcher for FullDiskFetcher {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            Err(FetchError::NotFound(url.to_string()))
        }

        fn download_to(
            &self,
            _url: &str,
            path: &Path,
            _max_bytes: u64,
            _progress: &mut dyn FnMut(Note),
        ) -> Result<(), FetchError> {
            self.attempts.set(self.attempts.get() + 1);
            Err(FetchError::Io(
                path.to_path_buf(),
                std::io::Error::from(std::io::ErrorKind::StorageFull),
            ))
        }
    }

    #[test]
    fn storage_full_is_not_retried() {
        let dir = tempfile::tempdir().unwrap();
        let part = dir.path().join("tile.part");
        let fetcher = FullDiskFetcher::default();
        let err = download_with_retries(&fetcher, "https://example.test/t", &part, 10, &mut |_| {})
            .unwrap_err();
        assert!(err.is_disk_full(), "{err:?}");
        assert_eq!(fetcher.attempts.get(), 1);
        let fetcher = FullDiskFetcher::default();
        let err = get_limited_with_retries(&fetcher, "https://example.test/t", &part, 10, |b| {
            Ok(b.to_vec())
        })
        .unwrap_err();
        assert!(err.is_disk_full(), "{err:?}");
        assert_eq!(fetcher.attempts.get(), 1);
    }

    /// A server answering every request with `body` without a Content-Length.
    fn streaming_without_length(
        body: Vec<u8>,
    ) -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/big.tif", listener.local_addr().unwrap());
        let connections = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = connections.clone();
        std::thread::spawn(move || {
            use std::io::{Read as _, Write as _};
            for stream in listener.incoming().flatten() {
                counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let mut stream = stream;
                let mut request = [0u8; 1024];
                let _ = stream.read(&mut request);
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n");
                let _ = stream.write_all(&body);
            }
        });
        (url, connections)
    }

    #[test]
    fn ignored_range_is_not_retried() {
        let (url, connections) = answering("200 OK", vec![b'x'; 10_000]);
        let err = get_range_with_retries(
            &HttpFetcher::local(),
            &url,
            ByteRange::From {
                start: 100,
                len: 10,
            },
        )
        .unwrap_err();
        assert!(matches!(err, FetchError::RangeIgnored { .. }), "{err}");
        assert_eq!(connections.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[test]
    fn partial_answer_of_the_wrong_length_is_an_error() {
        let (url, _) = answering("206 Partial Content", vec![b'x'; 20]);
        let err = get_range_with_retries(
            &HttpFetcher::local(),
            &url,
            ByteRange::From {
                start: 100,
                len: 10,
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("got 11 bytes"), "{err}");
    }

    /// A server of the bytes 0..=255 that answers each connection on its own thread, the lower
    /// ranges later, and keeps the most requests it had open at once. A range from 200 on is 404.
    fn ranged() -> (String, Arc<std::sync::atomic::AtomicUsize>) {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/octree.bin", listener.local_addr().unwrap());
        let (open, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let seen = Arc::clone(&most);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (open, seen) = (Arc::clone(&open), Arc::clone(&seen));
                std::thread::spawn(move || {
                    let mut stream = stream;
                    let mut request = [0u8; 2048];
                    let n = stream.read(&mut request).unwrap_or(0);
                    let request = String::from_utf8_lossy(&request[..n]).to_lowercase();
                    let range = request.split("range: bytes=").nth(1).unwrap_or_default();
                    let range = range.split("\r\n").next().unwrap_or_default();
                    let (from, to) = range.split_once('-').unwrap_or(("0", "0"));
                    let (from, to): (usize, usize) =
                        (from.parse().unwrap_or(0), to.parse().unwrap_or(0));
                    seen.fetch_max(open.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(100u64.saturating_sub(from as u64)));
                    open.fetch_sub(1, Ordering::SeqCst);
                    let body: Vec<u8> = (from..=to).map(|b| b as u8).collect();
                    let status = if from < 200 {
                        "206 Partial Content"
                    } else {
                        "404 Not Found"
                    };
                    let _ = write!(
                        stream,
                        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(&body);
                });
            }
        });
        (url, most)
    }

    fn ten_bytes_from(start: u64) -> ByteRange {
        ByteRange::From { start, len: 10 }
    }

    #[test]
    fn ranges_are_read_at_once_and_handed_over_in_order() {
        let (url, most) = ranged();
        let ranges: Vec<_> = (0..19).map(|i| ten_bytes_from(i * 10)).collect();
        let mut got = Vec::new();
        HttpFetcher::local()
            .get_ranges(&url, &ranges, &mut |i, bytes| {
                got.push((i, bytes[0], bytes.len()));
                Ok(())
            })
            .unwrap();
        let expected: Vec<_> = (0..19).map(|i| (i, (i * 10) as u8, 10)).collect();
        assert_eq!(got, expected);
        let most = most.load(std::sync::atomic::Ordering::SeqCst);
        assert!((2..=PARALLEL_RANGES).contains(&most), "{most} at once");
    }

    #[test]
    fn a_failed_range_ends_the_read() {
        let (url, _) = ranged();
        // The third range is not there; the many after it must not keep the read waiting.
        let ranges: Vec<_> = [0, 10, 200]
            .into_iter()
            .chain((2..19).map(|i| i * 10))
            .map(ten_bytes_from)
            .collect();
        let mut taken = Vec::new();
        let err = HttpFetcher::local()
            .get_ranges(&url, &ranges, &mut |i, _| {
                taken.push(i);
                Ok(())
            })
            .unwrap_err();
        assert!(matches!(err, FetchError::NotFound(_)), "{err}");
        assert_eq!(taken, [0, 1]);
    }

    #[test]
    fn a_cancel_ends_the_read_of_many_ranges() {
        let (url, _) = ranged();
        let ranges: Vec<_> = (0..19).map(|i| ten_bytes_from(i * 10)).collect();
        let taken = std::cell::Cell::new(0);
        let http = HttpFetcher::local();
        let cancel = CancelCheck {
            inner: &http,
            cancelled: &|| taken.get() == 2,
        };
        let err = cancel
            .get_ranges(&url, &ranges, &mut |_, _| {
                taken.set(taken.get() + 1);
                Ok(())
            })
            .unwrap_err();
        assert!(matches!(err, FetchError::Cancelled), "{err}");
        assert_eq!(taken.get(), 2);
    }

    #[test]
    fn the_wrappers_of_a_bound_fetcher_pass_a_read_of_ranges_on() {
        let (url, most) = ranged();
        let ranges: Vec<_> = (0..4).map(|i| ten_bytes_from(i * 10)).collect();
        let base = url.trim_end_matches("/octree.bin");
        let policy = UrlPolicy::new(["geo.example.org"]).unwrap();
        let http = HttpFetcher::stubbed(policy.clone(), base);
        let cancel = CancelCheck {
            inner: &http,
            cancelled: &|| false,
        };
        let adapter = freemapper_adapter_api::policy::PolicyFetcher::new(&cancel, &policy);
        let mut got = Vec::new();
        adapter
            .get_ranges(
                "https://geo.example.org/octree.bin",
                &ranges,
                &mut |_, bytes| {
                    got.push(bytes[0]);
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(got, [0, 10, 20, 30]);
        // Read at once, so the call reached the fetcher that does that.
        assert!(most.load(std::sync::atomic::Ordering::SeqCst) > 1);
    }

    #[test]
    fn a_followed_redirect_keeps_its_connection() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let connections = Arc::new(AtomicUsize::new(0));
        let accepted = Arc::clone(&connections);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                accepted.fetch_add(1, Ordering::SeqCst);
                std::thread::spawn(move || {
                    let mut stream = stream;
                    let mut request = [0u8; 2048];
                    while let Ok(n @ 1..) = stream.read(&mut request) {
                        let answer = if request[..n].starts_with(b"GET /here") {
                            "HTTP/1.1 206 Partial Content\r\nContent-Length: 2\r\n\r\nok"
                        } else {
                            "HTTP/1.1 307 Temporary Redirect\r\nLocation: /here\r\n\
                             Content-Length: 5\r\n\r\nmoved"
                        };
                        if stream.write_all(answer.as_bytes()).is_err() {
                            break;
                        }
                    }
                });
            }
        });
        let fetcher = HttpFetcher::stubbed(UrlPolicy::new(["geo.example.org"]).unwrap(), &base);
        for _ in 0..3 {
            let range = ByteRange::From { start: 0, len: 2 };
            let got = fetcher.get_range("https://geo.example.org/there", range);
            assert_eq!(got.unwrap(), b"ok");
        }
        assert_eq!(connections.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_redirect_of_ranges_is_asked_once_until_its_target_fails() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&asked);
        std::thread::spawn(move || {
            // The first target answers two ranges and is gone then; the redirect names a new one.
            let (mut moves, mut served) = (0, 0);
            for stream in listener.incoming().flatten() {
                let mut stream = stream;
                let mut request = [0u8; 2048];
                let n = stream.read(&mut request).unwrap_or(0);
                let request = String::from_utf8_lossy(&request[..n]).into_owned();
                let path = request.split(' ').nth(1).unwrap_or_default().to_string();
                log.lock().unwrap().push(path.clone());
                let head = if path == "/file" {
                    moves += 1;
                    format!("307 Temporary Redirect\r\nLocation: /at{moves}\r\nContent-Length: 0")
                } else if path == "/at1" && served == 2 {
                    "403 Forbidden\r\nContent-Length: 0".to_string()
                } else {
                    served += 1;
                    "206 Partial Content\r\nContent-Length: 2".to_string()
                };
                let body = if head.starts_with("206") { "ok" } else { "" };
                let _ = write!(stream, "HTTP/1.1 {head}\r\nConnection: close\r\n\r\n{body}");
            }
        });
        let fetcher = HttpFetcher::stubbed(UrlPolicy::new(["geo.example.org"]).unwrap(), &base);
        for _ in 0..4 {
            let range = ByteRange::From { start: 0, len: 2 };
            let got = fetcher.get_range("https://geo.example.org/file", range);
            assert_eq!(got.unwrap(), b"ok");
        }
        assert_eq!(
            *asked.lock().unwrap(),
            ["/file", "/at1", "/at1", "/at1", "/file", "/at2", "/at2"]
        );
    }

    #[test]
    fn range_reads_are_retried() {
        let fetcher = MapFetcher::default();
        fetcher.insert("https://example.org/f", b"0123456789".to_vec());
        fetcher
            .flaky
            .borrow_mut()
            .insert("https://example.org/f".to_string(), 2);
        let bytes = get_range_with_retries(
            &fetcher,
            "https://example.org/f",
            ByteRange::From { start: 2, len: 3 },
        )
        .unwrap();
        assert_eq!(bytes, b"234");
    }

    /// Answers the tail range empty this many times, then with the real bytes.
    struct EmptyTail {
        empty_left: Cell<u32>,
        calls: Cell<u32>,
    }

    impl Fetcher for EmptyTail {
        fn get(&self, _url: &str) -> Result<Vec<u8>, FetchError> {
            unreachable!()
        }

        fn get_range(&self, _url: &str, _range: ByteRange) -> Result<Vec<u8>, FetchError> {
            self.calls.set(self.calls.get() + 1);
            if self.empty_left.get() > 0 {
                self.empty_left.set(self.empty_left.get() - 1);
                return Ok(Vec::new());
            }
            Ok(b"tail".to_vec())
        }
    }

    #[test]
    fn empty_tail_answer_is_retried() {
        let fetcher = EmptyTail {
            empty_left: Cell::new(1),
            calls: Cell::new(0),
        };
        let bytes = get_range_with_retries(&fetcher, "https://example.org/f", ByteRange::Last(100))
            .unwrap();
        assert_eq!(bytes, b"tail");
        assert_eq!(fetcher.calls.get(), 2);
    }

    #[test]
    fn tail_answer_that_stays_empty_is_a_clear_error() {
        let fetcher = EmptyTail {
            empty_left: Cell::new(99),
            calls: Cell::new(0),
        };
        let err = get_range_with_retries(&fetcher, "https://example.org/f", ByteRange::Last(100))
            .unwrap_err();
        assert!(err.to_string().contains("got 0 bytes"), "{err}");
        assert_eq!(fetcher.calls.get(), 3);
    }

    #[test]
    fn short_range_is_an_error() {
        let fetcher = MapFetcher::default();
        fetcher.insert("https://example.org/f", b"0123456789".to_vec());
        let err = get_range_with_retries(
            &fetcher,
            "https://example.org/f",
            ByteRange::From { start: 8, len: 5 },
        )
        .unwrap_err();
        assert!(err.to_string().contains("got 2 bytes"), "{err}");
    }

    #[test]
    fn empty_range_needs_no_request() {
        // Nothing listens on port 9 (discard): a request would fail.
        let bytes = HttpFetcher::new()
            .get_range("http://127.0.0.1:9/f", ByteRange::From { start: 5, len: 0 })
            .unwrap();
        assert!(bytes.is_empty());
    }

    #[test]
    fn default_range_slices_the_answer() {
        let fetcher = MapFetcher::default();
        fetcher.insert("https://example.org/f", b"0123456789".to_vec());
        let url = "https://example.org/f";
        assert_eq!(
            fetcher
                .get_range(url, ByteRange::From { start: 2, len: 3 })
                .unwrap(),
            b"234"
        );
        assert_eq!(fetcher.get_range(url, ByteRange::Last(4)).unwrap(), b"6789");
    }

    #[test]
    fn stalled_server_times_out() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/tile.zip", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            // Accept and hold connections without ever answering.
            let _held: Vec<_> = listener.incoming().take(4).collect();
            std::thread::sleep(std::time::Duration::from_secs(30));
        });
        let fetcher = HttpFetcher::local_with_timeout(std::time::Duration::from_millis(300));
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || sender.send(fetcher.get(&url)));
        let result = receiver
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("fetch did not time out");
        assert!(matches!(result, Err(FetchError::Http { .. })), "{result:?}");
    }

    #[test]
    #[ignore = "network"]
    fn live_school_tile_currency() {
        let text = HttpFetcher::new()
            .get(&Product::Orthophoto.currency_csv_url())
            .unwrap();
        let table = parse_currency_csv(&String::from_utf8(text).unwrap()).unwrap();
        assert!(table.contains_key(&TILE));
    }

    /// SHA-256 fingerprints (as `openssl x509 -fingerprint -sha256` prints them) of the bundled
    /// intermediate and root.
    const INTERMEDIATE_SHA256: &str = "19:9A:B2:AA:AF:FF:40:40:1E:0A:3B:7B:87:EE:99:64:65:9E:FF:A9:\
                                       4A:1F:EC:BE:91:8A:E1:36:E4:B4:E0:A8";
    const ROOT_SHA256: &str = "E5:9A:AA:81:60:09:C2:2B:FF:5B:25:BA:D3:7D:F3:06:F0:49:79:7C:1F:81:\
                               D8:5A:B0:89:E6:57:BD:8F:00:44";

    const PORTAL_OVERVIEW: &str = "https://geodaten.schleswig-holstein.de/gaialight-sh/_apps/\
        dladownload/_ajax/overview.php?bbox=565100,5949100,565300,5949300&crs=EPSG:25832\
        &type[]=dgm1";

    fn fingerprint(der: &[u8]) -> String {
        use sha2::Digest as _;
        sha2::Sha256::digest(der)
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(":")
    }

    fn root_certs(agent: &ureq::Agent) -> &ureq::tls::RootCerts {
        agent.config().tls_config().root_certs()
    }

    fn same_timeouts(a: &ureq::Agent, b: &ureq::Agent) -> bool {
        let (a, b) = (a.config().timeouts(), b.config().timeouts());
        (a.connect, a.recv_response, a.recv_body) == (b.connect, b.recv_response, b.recv_body)
    }

    use freemapper_adapters_de::lvermgeo_sh::{PORTAL_HOST, PORTAL_TRUST};

    /// The agents of the portal in `fetcher`.
    fn portal(fetcher: &HttpFetcher) -> &Agents {
        let (trust, agents) = &fetcher.pinned[0];
        assert_eq!(*trust, PORTAL_TRUST);
        agents
    }

    /// The portal of Schleswig-Holstein and the services of Wallonia are the pinned hosts of the
    /// built-in adapters: both send their certificate without the intermediate.
    #[test]
    fn the_registry_pins_the_portal_and_the_walloon_services() {
        use freemapper_adapters_be::SPW_TRUST;
        assert_eq!(registered_anchors(), [PORTAL_TRUST, SPW_TRUST]);
        let fetcher = HttpFetcher::new();
        assert_eq!(fetcher.pinned.len(), 2);
        assert_eq!(portal(&fetcher).pinned, Some(PORTAL_HOST));
        assert_eq!(fetcher.default.pinned, None);
        assert_eq!(SPW_TRUST.host, "geoservices.wallonie.be");
        let anchors: Vec<_> = certificates(&SPW_TRUST)
            .iter()
            .map(|cert| fingerprint(cert.der()))
            .collect();
        assert_eq!(
            anchors,
            [
                "D1:60:E2:DE:4E:56:CB:10:B6:6C:1C:B0:AD:CB:79:CF:93:C7:8D:CD:9D:B3:0C:20:18:22:02:62:C0:40:63:F9",
                "4F:A3:12:6D:8D:3A:11:D1:C4:85:5A:4F:80:7C:BA:D6:CF:91:9D:3A:5A:88:B0:3B:EA:2C:63:72:D9:3C:40:C9",
            ]
        );
    }

    #[test]
    fn portal_host_uses_the_bundled_anchors() {
        let anchors: Vec<_> = certificates(&PORTAL_TRUST)
            .iter()
            .map(|cert| fingerprint(cert.der()))
            .collect();
        assert_eq!(
            anchors,
            [
                INTERMEDIATE_SHA256.replace(' ', ""),
                ROOT_SHA256.replace(' ', "")
            ]
        );
        let fetcher = HttpFetcher::new();
        for url in [
            PORTAL_OVERVIEW,
            "https://geodaten.schleswig-holstein.de/gaialight-sh/_apps/dladownload/massen.php?\
             file=bdom20nc_32_565_5949_1_sh_2023.tif&id=6&live=2023&km=32560_5940&stack=32565_5949",
            "https://GEODATEN.Schleswig-Holstein.de/",
            "https://geodaten.schleswig-holstein.de:443/x",
            "http://geodaten.schleswig-holstein.de/x",
            // A fully qualified name is the same host.
            "https://geodaten.schleswig-holstein.de./x",
        ] {
            assert_eq!(trust_for(url, &[PORTAL_TRUST]), Some(0), "{url}");
            let agents = fetcher.agents(url);
            for (agent, default) in [
                (&agents.normal, &fetcher.default.normal),
                (&agents.large, &fetcher.default.large),
            ] {
                let ureq::tls::RootCerts::Specific(certs) = root_certs(agent) else {
                    panic!("{url}: {:?}", root_certs(agent));
                };
                let pinned: Vec<_> = certs.iter().map(|c| fingerprint(c.der())).collect();
                assert_eq!(pinned, anchors, "{url}");
                assert!(!agent.config().tls_config().disable_verification());
                assert!(same_timeouts(agent, default), "{url}");
            }
        }
    }

    #[test]
    fn other_hosts_keep_the_default_roots() {
        let fetcher = HttpFetcher::new();
        for url in [
            "https://geodaten.schleswig-holstein.de.evil.example/x",
            "https://xgeodaten.schleswig-holstein.de/x",
            "https://evil.geodaten.schleswig-holstein.de/x",
            "https://geodaten.schleswig-holstein.de@evil.example/x",
            "https://evil.example/geodaten.schleswig-holstein.de/x",
            "https://evil.example/?next=https://geodaten.schleswig-holstein.de/",
            "https://service.gdi-sh.de/INSPIRE_Atom/EL/data/dgm1_32_565_5949_1_sh_2022.tif",
            "https://dienste.gdi-sh.de/WMS_SH_DOP20col_OpenGBD",
            "https://opendata.schleswig-holstein.de/api/3/action/package_show",
            "geodaten.schleswig-holstein.de",
            "https://geodaten.schleswig-holstein.de../x",
            "https://geodaten.schleswig-holstein.de.evil./x",
            "not a url",
        ] {
            assert_eq!(trust_for(url, &[PORTAL_TRUST]), None, "{url}");
            let agents = fetcher.agents(url);
            for agent in [&agents.normal, &agents.large] {
                assert!(
                    matches!(root_certs(agent), ureq::tls::RootCerts::WebPki),
                    "{url}: {:?}",
                    root_certs(agent)
                );
                assert!(!agent.config().tls_config().disable_verification());
            }
        }
        // The default agents are configured as before the portal agents existed.
        let plain: ureq::Agent = ureq::Agent::config_builder().build().into();
        for agent in [&fetcher.default.normal, &fetcher.default.large] {
            assert_eq!(
                format!("{:?}", agent.config().tls_config()),
                format!("{:?}", plain.config().tls_config())
            );
        }
    }

    #[test]
    fn portal_agents_follow_no_redirects() {
        let fetcher = HttpFetcher::new();
        for agent in [&portal(&fetcher).normal, &portal(&fetcher).large] {
            assert_eq!(agent.config().max_redirects(), 0);
        }
        // The other hosts follow redirects as before.
        let plain: ureq::Agent = ureq::Agent::config_builder().build().into();
        for agent in [&fetcher.default.normal, &fetcher.default.large] {
            assert_eq!(
                agent.config().max_redirects(),
                plain.config().max_redirects()
            );
        }
        // A redirect the portal agents return is an error naming the host, for every kind of
        // request (here a local server stands in for the portal).
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/massen.php", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            use std::io::{Read as _, Write as _};
            for stream in listener.incoming().flatten() {
                let mut stream = stream;
                let mut request = [0u8; 1024];
                let _ = stream.read(&mut request);
                let _ = write!(
                    stream,
                    "HTTP/1.1 302 Found\r\nLocation: https://evil.example/x\r\n\
                     Content-Length: 0\r\nConnection: close\r\n\r\n"
                );
            }
        });
        // The portal agents of the test fetcher: the same, without the address check.
        let local = HttpFetcher::local();
        let pinned = HttpFetcher {
            default: Agents {
                normal: portal(&local).normal.clone(),
                large: portal(&local).large.clone(),
                pinned: Some(PORTAL_HOST),
            },
            pinned: Vec::new(),
            ..HttpFetcher::local()
        };
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tile.part");
        let errors = [
            pinned.get(&url).unwrap_err(),
            pinned
                .get_range(&url, ByteRange::From { start: 0, len: 4 })
                .unwrap_err(),
            pinned.last_modified(&url).unwrap_err(),
            pinned
                .download_to(&url, &path, 1000, &mut |_| {})
                .unwrap_err(),
        ];
        for err in errors {
            let text = err.to_string();
            assert!(matches!(err, FetchError::Http { .. }), "{text}");
            assert!(text.contains(PORTAL_HOST), "{text}");
            assert!(
                text.contains("redirect (HTTP 302) to https://evil.example/x"),
                "{text}"
            );
        }
        assert!(!path.exists());
    }

    /// The portal's leaf-only chain verifies with the bundled anchors.
    #[test]
    #[ignore = "network"]
    fn live_portal_overview_verifies() {
        let bytes = HttpFetcher::new().get(PORTAL_OVERVIEW).unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["success"], true, "{json}");
        assert!(
            json["result"]["features"]
                .as_array()
                .is_some_and(|f| !f.is_empty()),
            "{json}"
        );
    }

    /// The bundled anchors do not verify a chain to another CA (Let's Encrypt here).
    #[test]
    #[ignore = "network"]
    fn live_portal_anchors_refuse_other_chains() {
        let fetcher = HttpFetcher::new();
        let result = portal(&fetcher)
            .normal
            .get("https://opendata.schleswig-holstein.de/api/3/action/status_show")
            .call();
        let err = result.expect_err("a Let's Encrypt chain must not verify");
        assert!(
            err.to_string().to_lowercase().contains("certificate"),
            "{err}"
        );
    }

    /// An address on the internet (nothing is asked of it).
    const PUBLIC: &str = "193.99.144.80:443";

    /// Answers every name with the same addresses.
    #[derive(Debug)]
    struct Fixed(Vec<std::net::SocketAddr>);

    impl ureq::unversioned::resolver::Resolver for Fixed {
        fn resolve(
            &self,
            _: &ureq::http::Uri,
            _: &ureq::config::Config,
            _: ureq::unversioned::transport::NextTimeout,
        ) -> Result<ureq::unversioned::resolver::ResolvedSocketAddrs, ureq::Error> {
            let mut addrs = self.empty();
            for addr in &self.0 {
                addrs.push(*addr);
            }
            Ok(addrs)
        }
    }

    fn no_timeout() -> ureq::unversioned::transport::NextTimeout {
        ureq::unversioned::transport::NextTimeout {
            reason: ureq::Timeout::Resolve,
            ..Default::default()
        }
    }

    /// The address of the server behind `http://127.0.0.1:<port>/…`.
    fn addr_of(url: &str) -> std::net::SocketAddr {
        url.strip_prefix("http://")
            .and_then(|rest| rest.split('/').next())
            .unwrap()
            .parse()
            .unwrap()
    }

    /// The code of the policy that refused a call of the HTTP client.
    fn policy_code<T: std::fmt::Debug>(result: Result<T, ureq::Error>) -> &'static str {
        match result {
            Err(ureq::Error::Other(refused)) => {
                refused
                    .downcast_ref::<PolicyError>()
                    .expect("a refusal of the policy")
                    .code
            }
            other => panic!("not refused by the policy: {other:?}"),
        }
    }

    /// What the stub server of the policy tests answers for a path.
    enum Stubbed {
        Body(&'static [u8]),
        Redirect(&'static str),
        /// A redirect to this path of the server itself, at its `http://` address.
        RedirectToHttpHere(&'static str),
    }

    /// A server on this computer that answers by path and notes the paths asked for. The
    /// fetcher of [`HttpFetcher::stubbed`] sends every `https://` request to it.
    fn stub_server(
        routes: Vec<(&'static str, Stubbed)>,
    ) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
        let (base, asked, _) = stub_server_seeing(routes);
        (base, asked)
    }

    /// The `Authorization` header (if any) of every request the stub server of
    /// [`stub_server_seeing`] got, in the order of the paths asked.
    type Authorizations = std::sync::Arc<std::sync::Mutex<Vec<Option<String>>>>;

    /// [`stub_server`] that also notes the `Authorization` header of every request.
    fn stub_server_seeing(
        routes: Vec<(&'static str, Stubbed)>,
    ) -> (
        String,
        std::sync::Arc<std::sync::Mutex<Vec<String>>>,
        Authorizations,
    ) {
        use std::io::{BufRead as _, BufReader, Read as _, Write as _};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let log = asked.clone();
        let authorizations = Authorizations::default();
        let auth_log = authorizations.clone();
        let here = base.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream);
                let mut request = String::new();
                let _ = reader.read_line(&mut request);
                let mut line = String::new();
                let mut authorization = None;
                let mut content_length = 0;
                while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
                    if let Some((name, value)) = line.split_once(':')
                        && name.eq_ignore_ascii_case("authorization")
                    {
                        authorization = Some(value.trim().to_string());
                    }
                    if let Some((name, value)) = line.split_once(':')
                        && name.eq_ignore_ascii_case("content-length")
                    {
                        content_length = value.trim().parse().unwrap_or(0);
                    }
                    line.clear();
                }
                let mut body = vec![0; content_length];
                let _ = reader.read_exact(&mut body);
                let path = request.split(' ').nth(1).unwrap_or("").to_string();
                log.lock().unwrap().push(path.clone());
                auth_log.lock().unwrap().push(authorization);
                let answer = routes.iter().find(|(route, _)| *route == path);
                let mut stream = reader.into_inner();
                let _ = match answer {
                    Some((_, Stubbed::Body(body))) => write!(
                        stream,
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\
                         Last-Modified: Wed, 11 Nov 2026 10:00:00 GMT\r\nConnection: close\r\n\r\n",
                        body.len()
                    )
                    .and_then(|()| stream.write_all(body)),
                    Some((_, Stubbed::Redirect(location))) => write!(
                        stream,
                        "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\n\
                         Connection: close\r\n\r\n"
                    ),
                    Some((_, Stubbed::RedirectToHttpHere(path))) => write!(
                        stream,
                        "HTTP/1.1 302 Found\r\nLocation: {here}{path}\r\nContent-Length: 0\r\n\
                         Connection: close\r\n\r\n"
                    ),
                    None => write!(
                        stream,
                        "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    ),
                };
            }
        });
        (base, asked, authorizations)
    }

    fn declared() -> UrlPolicy {
        UrlPolicy::new(["geo.example.org", "cdn.example.org"]).unwrap()
    }

    /// The reason of a request freemapper did not send.
    fn not_allowed(result: Result<impl std::fmt::Debug, FetchError>) -> String {
        match result {
            Err(FetchError::NotAllowed { url, reason }) => format!("{url}: {reason}"),
            other => panic!("not refused: {other:?}"),
        }
    }

    /// Review focus 3: a request to this computer is not sent, by any of the four ways to ask,
    /// and it is not asked again.
    #[test]
    fn a_request_to_this_computer_is_refused() {
        let (url, connections) = answering("200 OK", b"local".to_vec());
        let fetcher = HttpFetcher::new();
        let dir = tempfile::tempdir().unwrap();
        let reason = not_allowed(get_with_retries(&fetcher, &url, |b| Ok(b.to_vec())));
        assert!(reason.contains("127.0.0.1"), "{reason}");
        assert!(reason.contains("this computer"), "{reason}");
        not_allowed(fetcher.last_modified(&url));
        not_allowed(fetcher.get_range(&url, ByteRange::Last(4)));
        not_allowed(download_with_retries(
            &fetcher,
            &url,
            &dir.path().join("f"),
            1000,
            &mut |_| {},
        ));
        assert_eq!(connections.load(std::sync::atomic::Ordering::SeqCst), 0);
        // The fetcher of the tests has no such check and reaches the server.
        assert_eq!(HttpFetcher::local().get(&url).unwrap(), b"local");
    }

    /// A name that an adapter declared can resolve to this computer (DNS rebinding, a hosts
    /// file): the address is judged when the connection is opened, whatever the name.
    #[test]
    fn declared_host_resolving_to_loopback_is_refused() {
        let (url, connections) = answering("200 OK", b"local".to_vec());
        let addr = addr_of(&url);
        let named = format!("http://geo.example.org:{}/big.zip", addr.port());
        let config = || ureq::Agent::config_builder().build();
        let guarded = ureq::Agent::with_parts(
            config(),
            DefaultConnector::new(),
            GuardedResolver::over(Fixed(vec![addr])),
        );
        let error = guarded.get(&named).call().unwrap_err();
        let ureq::Error::Other(refused) = &error else {
            panic!("{error:?}");
        };
        let refused = refused.downcast_ref::<PolicyError>().unwrap();
        assert_eq!(refused.code, "policy.address");
        assert_eq!(connections.load(std::sync::atomic::Ordering::SeqCst), 0);
        // The same name without the guard reaches the server.
        let plain = ureq::Agent::with_parts(config(), DefaultConnector::new(), Fixed(vec![addr]));
        assert_eq!(plain.get(&named).call().unwrap().status(), 200);
        // A public address passes the guard; nothing listens there in this test.
        let public = GuardedResolver::over(Fixed(vec![PUBLIC.parse().unwrap()]));
        let uri: ureq::http::Uri = "https://geo.example.org/".parse().unwrap();
        assert_eq!(
            public.resolve(&uri, &config(), no_timeout()).unwrap().len(),
            1
        );
        // An answer with a public and a local address is refused as a whole.
        let mixed = GuardedResolver::over(Fixed(vec![PUBLIC.parse().unwrap(), addr]));
        assert_eq!(
            policy_code(mixed.resolve(&uri, &config(), no_timeout())),
            "policy.address"
        );
    }

    /// The proxy of the environment may be on this computer. Its own address is not judged,
    /// and nothing else is exempt: a target on the proxy's host is judged like any other (the
    /// HTTP client resolves a `NO_PROXY` target here).
    #[test]
    fn only_the_proxy_itself_is_exempt_from_the_address_check() {
        let local: std::net::SocketAddr = "127.0.0.1:3128".parse().unwrap();
        let resolver = GuardedResolver::over(Fixed(vec![local]));
        let proxy = ureq::Proxy::new("http://127.0.0.1:3128").unwrap();
        let config = ureq::Agent::config_builder().proxy(Some(proxy)).build();
        // The URI of the proxy, as the HTTP client hands it to the resolver.
        let own = config.proxy().unwrap().uri();
        assert_eq!(
            resolver.resolve(own, &config, no_timeout()).unwrap().len(),
            1
        );
        for target in [
            "http://127.0.0.1/admin",
            "https://127.0.0.1/",
            "http://127.0.0.1:3128/x",
            // Written exactly like the proxy, but a target of its own.
            "http://127.0.0.1:3128",
        ] {
            let uri: ureq::http::Uri = target.parse().unwrap();
            assert_eq!(
                policy_code(resolver.resolve(&uri, &config, no_timeout())),
                "policy.address",
                "{target}"
            );
        }
        // Without a proxy nothing is exempt.
        let plain = ureq::Agent::config_builder().proxy(None).build();
        let uri: ureq::http::Uri = "http://127.0.0.1:3128".parse().unwrap();
        assert_eq!(
            policy_code(resolver.resolve(&uri, &plain, no_timeout())),
            "policy.address"
        );
    }

    /// Without a policy the HTTP client follows redirects itself. Each hop is resolved through
    /// the guard, so a redirect to a name that leads to this computer ends the request.
    #[test]
    fn a_redirect_the_client_follows_itself_is_judged() {
        use ureq::unversioned::resolver::{ResolvedSocketAddrs, Resolver};
        use ureq::unversioned::transport::{DefaultConnector, NextTimeout};

        /// `a.example.org` reaches the stub unchecked; every other name leads there through the
        /// guard.
        #[derive(Debug)]
        struct FirstHopOnly(std::net::SocketAddr);
        impl Resolver for FirstHopOnly {
            fn resolve(
                &self,
                uri: &ureq::http::Uri,
                config: &ureq::config::Config,
                timeout: NextTimeout,
            ) -> Result<ResolvedSocketAddrs, ureq::Error> {
                let fixed = Fixed(vec![self.0]);
                if uri.host() == Some("a.example.org") {
                    fixed.resolve(uri, config, timeout)
                } else {
                    GuardedResolver::over(fixed).resolve(uri, config, timeout)
                }
            }
        }

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let connections = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = connections.clone();
        std::thread::spawn(move || {
            use std::io::{Read as _, Write as _};
            for stream in listener.incoming().flatten() {
                counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let mut stream = stream;
                let mut request = [0u8; 1024];
                let _ = stream.read(&mut request);
                let _ = write!(
                    stream,
                    "HTTP/1.1 302 Found\r\nLocation: http://b.example.org:{}/x\r\n\
                     Content-Length: 0\r\nConnection: close\r\n\r\n",
                    addr.port()
                );
            }
        });
        let agent = ureq::Agent::with_parts(
            ureq::Agent::config_builder().build(),
            DefaultConnector::new(),
            FirstHopOnly(addr),
        );
        let result = agent
            .get(format!("http://a.example.org:{}/start", addr.port()))
            .call()
            .map(|response| response.status().as_u16());
        assert_eq!(policy_code(result), "policy.address");
        assert_eq!(connections.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    /// A target that is written as an address or as a name of this computer needs no DNS, so
    /// the resolver never sees it behind a proxy. It is judged before the connection all the
    /// same, for every hop, with a proxy and without one.
    #[test]
    fn a_target_written_as_an_address_is_refused_behind_a_proxy() {
        use std::io::{BufRead as _, BufReader, Write as _};
        // A proxy on this computer: it answers every request itself and notes the request line.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let proxy_url = format!("http://{}", listener.local_addr().unwrap());
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let log = asked.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream);
                loop {
                    let mut request = String::new();
                    if !reader.read_line(&mut request).is_ok_and(|n| n > 0) {
                        break;
                    }
                    let mut line = String::new();
                    while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
                        line.clear();
                    }
                    log.lock().unwrap().push(request.trim().to_string());
                    let answer = if request.starts_with("CONNECT") {
                        "HTTP/1.1 200 Connection established\r\n\r\n"
                    } else {
                        "HTTP/1.1 200 OK\r\nContent-Length: 7\r\nConnection: close\r\n\r\nproxied"
                    };
                    if reader.get_mut().write_all(answer.as_bytes()).is_err() {
                        break;
                    }
                    if !request.starts_with("CONNECT") {
                        break;
                    }
                }
            }
        });
        let config = ureq::Agent::config_builder()
            .proxy(Some(ureq::Proxy::new(&proxy_url).unwrap()))
            .max_redirects(0)
            .build();
        let agent = guarded_agent(config);
        // A name goes to the proxy, which is on this computer and exempt.
        let mut response = agent.get("http://geo.example.org/x").call().unwrap();
        assert_eq!(response.body_mut().read_to_string().unwrap(), "proxied");
        let through_proxy = asked.lock().unwrap().len();
        assert!(through_proxy >= 1);
        for target in [
            "http://127.0.0.1:631/",
            "http://169.254.169.254/latest/meta-data/",
            "http://[::1]/",
            "http://localhost/admin",
            "http://printer.localhost/",
            "http://LOCALHOST./",
            "http://fileserver/share",
            "http://fritz.box/",
            "http://nas.local/",
            "http://2130706433/",
            "http://0x7f.1/",
        ] {
            let result = agent.get(target).call().map(|r| r.status().as_u16());
            let ureq::Error::Other(refused) = result.expect_err(target) else {
                panic!("{target}: not refused by the policy");
            };
            assert!(refused.downcast_ref::<PolicyError>().is_some(), "{target}");
        }
        assert_eq!(asked.lock().unwrap().len(), through_proxy);
        // With `NO_PROXY` for this computer the client would connect directly: the proxy's own
        // address as a target and the same host without a port are refused all the same.
        let port = proxy_url
            .rsplit(':')
            .next()
            .unwrap()
            .parse::<u16>()
            .unwrap();
        let direct = ureq::Proxy::builder(ureq::ProxyProtocol::Http)
            .host("127.0.0.1")
            .port(port)
            .no_proxy("127.0.0.1")
            .build()
            .unwrap();
        let agent = guarded_agent(
            ureq::Agent::config_builder()
                .proxy(Some(direct))
                .max_redirects(0)
                .build(),
        );
        for target in [
            proxy_url.clone(),
            format!("{proxy_url}/x"),
            "http://127.0.0.1/".to_string(),
        ] {
            let result = agent.get(&target).call().map(|r| r.status().as_u16());
            assert_eq!(policy_code(result), "policy.address", "{target}");
        }
        assert_eq!(asked.lock().unwrap().len(), through_proxy);
        // A public address written out is a target like any other.
        assert!(check_target(&"https://193.99.144.80/".parse().unwrap()).is_ok());
        assert!(check_target(&"https://geo.example.org./x".parse().unwrap()).is_ok());
    }

    /// A request freemapper does not send, and an answer over its limit, are final for a byte
    /// range as for the other ways to ask: the fetcher is asked once.
    #[test]
    fn a_refused_range_is_not_asked_again() {
        struct Refusing(Cell<usize>, fn() -> FetchError);
        impl Fetcher for Refusing {
            fn get(&self, _: &str) -> Result<Vec<u8>, FetchError> {
                unreachable!("only ranges are asked")
            }
            fn get_range(&self, _: &str, _: ByteRange) -> Result<Vec<u8>, FetchError> {
                self.0.set(self.0.get() + 1);
                Err((self.1)())
            }
        }
        let cases: [fn() -> FetchError; 2] = [
            || FetchError::NotAllowed {
                url: "https://geo.example.org/x".to_string(),
                reason: "more than 3 redirects".to_string(),
            },
            || too_large("https://geo.example.org/x", 1000),
        ];
        for error in cases {
            let fetcher = Refusing(Cell::new(0), error);
            let result =
                get_range_with_retries(&fetcher, "https://geo.example.org/x", ByteRange::Last(4));
            assert!(result.is_err());
            assert_eq!(fetcher.0.get(), 1, "{:?}", result.unwrap_err());
        }
    }

    /// A fetcher without a policy hands out one bound to a policy: that one refuses what the
    /// policy refuses, redirects included, with a check for a stop in front of it as well. The
    /// fetcher itself goes on asking as before.
    #[test]
    fn a_fetcher_bound_to_a_policy_keeps_redirects_on_its_hosts() {
        let (base, asked) = stub_server(vec![
            ("/a", Stubbed::Redirect("/b")),
            ("/b", Stubbed::Body(b"done")),
            ("/away", Stubbed::Redirect("https://evil.example.net/x")),
            ("/catalogue", Stubbed::Body(b"form result")),
        ]);
        let mut plain = HttpFetcher::local();
        plain.stub = Some(base.trim_end_matches('/').to_string());
        plain.max_get_bytes = 4000;
        assert_eq!(plain.get("https://geo.example.org/a").unwrap(), b"done");
        let policy = UrlPolicy::new(["geo.example.org"]).unwrap();
        let away = "https://evil.example.net/x: the host is not one of the declared hosts \
                    (https://geo.example.org/away redirects there)";
        {
            let bound = plain
                .bound_to(&policy)
                .expect("the HTTP fetcher binds itself");
            assert_eq!(bound.get("https://geo.example.org/a").unwrap(), b"done");
            assert_eq!(not_allowed(bound.get("https://geo.example.org/away")), away);
            assert_eq!(
                not_allowed(bound.get("https://cdn.example.org/a")),
                "https://cdn.example.org/a: the host is not one of the declared hosts"
            );
        }
        assert_eq!(*asked.lock().unwrap(), ["/a", "/b", "/a", "/b", "/away"]);
        let stop = std::cell::Cell::new(false);
        let cancelled = || stop.get();
        let check = CancelCheck {
            inner: &plain,
            cancelled: &cancelled,
        };
        let bound = check
            .bound_to(&policy)
            .expect("the check hands the policy on");
        assert_eq!(not_allowed(bound.get("https://geo.example.org/away")), away);
        assert_eq!(
            bound
                .post_form("https://geo.example.org/catalogue", &[("page", "1")])
                .unwrap(),
            b"form result"
        );
        stop.set(true);
        assert!(matches!(
            bound.get("https://geo.example.org/a"),
            Err(FetchError::Cancelled)
        ));
        assert_eq!(asked.lock().unwrap().len(), 7);
    }

    #[test]
    fn a_json_post_goes_through_the_check_for_a_stop_and_its_bound_copy() {
        let (base, _asked) = stub_server(vec![("/jobs", Stubbed::Body(b"job made"))]);
        let mut plain = HttpFetcher::local();
        plain.stub = Some(base.trim_end_matches('/').to_string());
        let url = "https://geo.example.org/jobs";
        let stop = std::cell::Cell::new(false);
        let cancelled = || stop.get();
        let check = CancelCheck {
            inner: &plain,
            cancelled: &cancelled,
        };
        assert_eq!(check.post_json(url, "{}").unwrap(), b"job made");
        let policy = UrlPolicy::new(["geo.example.org"]).unwrap();
        let bound = check.bound_to(&policy).expect("the check binds itself");
        assert_eq!(bound.post_json(url, "{}").unwrap(), b"job made");
        stop.set(true);
        assert!(matches!(
            check.post_json(url, "{}"),
            Err(FetchError::Cancelled)
        ));
        assert!(matches!(
            bound.post_json(url, "{}"),
            Err(FetchError::Cancelled)
        ));
    }

    #[test]
    fn a_json_post_works_through_the_http_fetcher_and_its_policy_bound_copy() {
        let (base, asked) = stub_server(vec![("/jobs", Stubbed::Body(b"job made"))]);
        let mut plain = HttpFetcher::local();
        plain.stub = Some(base.trim_end_matches('/').to_string());
        let url = "https://geo.example.org/jobs";
        assert_eq!(plain.post_json(url, "{\"id\":\"x\"}").unwrap(), b"job made");

        let policy = UrlPolicy::new(["geo.example.org"]).unwrap();
        let bound = plain
            .bound_to(&policy)
            .expect("HTTP fetcher is policy-bound");
        assert_eq!(bound.post_json(url, "{}").unwrap(), b"job made");
        assert_eq!(*asked.lock().unwrap(), ["/jobs", "/jobs"]);
    }

    #[test]
    fn a_form_post_works_through_the_http_fetcher_and_its_policy_bound_copy() {
        let (base, asked) = stub_server(vec![("/catalogue", Stubbed::Body(b"catalogue"))]);
        let mut plain = HttpFetcher::local();
        plain.stub = Some(base.trim_end_matches('/').to_string());
        let url = "https://geo.example.org/catalogue";
        let fields = [("codSerie", "MDT02"), ("numPagina", "1")];
        assert_eq!(plain.post_form(url, &fields).unwrap(), b"catalogue");

        let policy = UrlPolicy::new(["geo.example.org"]).unwrap();
        let bound = plain
            .bound_to(&policy)
            .expect("HTTP fetcher is policy-bound");
        assert_eq!(bound.post_form(url, &fields).unwrap(), b"catalogue");
        assert_eq!(*asked.lock().unwrap(), ["/catalogue", "/catalogue"]);
    }

    /// Geofabrik redirects its `-latest` files to `http` on its own host: the file is asked for
    /// over `https`, and a redirect to `http` on another host stays refused (ADR 0234).
    #[test]
    fn a_redirect_to_http_on_the_same_host_is_followed_over_https() {
        let (base, asked) = stub_server(vec![
            ("/a", Stubbed::Redirect("http://geo.example.org/b")),
            ("/b", Stubbed::Body(b"done")),
            ("/away", Stubbed::Redirect("http://other.example.org/b")),
        ]);
        let policy = UrlPolicy::new(["geo.example.org", "other.example.org"]).unwrap();
        let fetcher = HttpFetcher::stubbed(policy, base.trim_end_matches('/'));
        assert_eq!(fetcher.get("https://geo.example.org/a").unwrap(), b"done");
        assert!(not_allowed(fetcher.get("https://geo.example.org/away")).contains("not https"));
        assert_eq!(*asked.lock().unwrap(), ["/a", "/b", "/away"]);
    }

    /// The path and query of `url`, as the stub server sees it, for a route.
    fn route_of(url: &str) -> &'static str {
        let rest = &url["https://".len()..];
        Box::leak(rest[rest.find('/').unwrap()..].to_string().into_boxed_str())
    }

    /// A fetcher without a policy, as the commands build it, whose `https` requests go to the
    /// stub server at `base`.
    fn unbound(base: &str) -> HttpFetcher {
        let mut plain = HttpFetcher::local();
        plain.stub = Some(base.trim_end_matches('/').to_string());
        plain
    }

    /// The place search belongs to no adapter and stays on the core hosts over `https`
    /// (ADR 0106), whatever fetcher it is handed: a redirect to `http` is not followed.
    #[test]
    fn the_place_search_follows_no_redirect_to_http() {
        use crate::places::{PlaceError, find_places, place_area};
        let search = route_of(&crate::places::search_url("Schule"));
        let lookup = route_of(&crate::places::lookup_url("way/1").unwrap());
        let (base, asked) = stub_server(vec![
            (search, Stubbed::RedirectToHttpHere("/found")),
            (lookup, Stubbed::RedirectToHttpHere("/found")),
            ("/found", Stubbed::Body(b"[]")),
        ]);
        let plain = unbound(&base);
        let refused = |result: Result<(), PlaceError>| match result {
            Err(PlaceError::Fetch(e)) => not_allowed(Err::<(), _>(e)),
            other => panic!("not refused: {other:?}"),
        };
        assert!(refused(find_places(&plain, "Schule").map(|_| ())).contains("not https"));
        assert!(refused(place_area(&plain, "way/1", None).map(|_| ())).contains("not https"));
        assert_eq!(*asked.lock().unwrap(), [search, lookup]);
    }

    /// So for the OSM extract: neither its state file nor the extract is read from where a
    /// redirect to `http` leads.
    #[test]
    fn the_osm_extract_follows_no_redirect_to_http() {
        use crate::sources::osm::{extract_of, fetch_extract};
        let source = extract_of("brandenburg", 0);
        let state = route_of(&source.state_url());
        let (base, asked) = stub_server(vec![
            (state, Stubbed::RedirectToHttpHere("/state")),
            (
                "/state",
                Stubbed::Body(b"timestamp=2026-12-01T21\\:21\\:05Z\n"),
            ),
        ]);
        let plain = unbound(&base);
        let root = tempfile::tempdir().unwrap();
        let cache = Cache::new(root.path().to_path_buf());
        let result = fetch_extract(&plain, &cache, &source, FetchMode::Online, &mut |_| {});
        assert!(not_allowed(result.map(|_| ())).contains("not https"));
        assert_eq!(*asked.lock().unwrap(), [state]);
    }

    /// A fetcher without a policy asks over `https` only, redirects included: what is left
    /// without a policy cannot be sent to `http` either.
    #[test]
    fn a_fetcher_without_a_policy_asks_over_https_only() {
        let fetcher = HttpFetcher::new();
        for agents in std::iter::once(&fetcher.default).chain(fetcher.pinned.iter().map(|(_, a)| a))
        {
            assert!(agents.normal.config().https_only());
            assert!(agents.large.config().https_only());
        }
        let bound = HttpFetcher::with_policy(declared());
        assert!(bound.default.normal.config().https_only());
    }

    /// What the HTTP client refuses because it is not `https` is a request freemapper did not
    /// send, like every other the rules refuse: it is not asked again, and the message names
    /// the target without its query and the address that led there.
    #[test]
    fn a_target_that_is_not_https_is_a_request_not_sent() {
        let refused = |url: &str, target: &str| {
            let error = ureq::Error::RequireHttpsOnly(target.to_string());
            not_allowed(Err::<(), _>(call_error(url, error, false)))
        };
        assert_eq!(
            refused(
                "http://geo.example.org/a?key=1",
                "http://geo.example.org/a?key=1"
            ),
            "http://geo.example.org/a: http://geo.example.org/a: not https"
        );
        assert_eq!(
            refused(
                "https://geo.example.org/a?key=1",
                "http://cdn.example.org/b?token=2"
            ),
            "http://cdn.example.org/b: http://cdn.example.org/b: not https \
             (https://geo.example.org/a redirects there)"
        );
        // A target written as an address is named as what it is.
        let local = refused("http://127.0.0.1:8080/x", "http://127.0.0.1:8080/x");
        assert!(local.contains("this computer"), "{local}");
    }

    /// A redirect off the hosts of an adapter's policy is refused with what the person can
    /// do: the target first, the address that sent freemapper there, and the command.
    #[test]
    fn a_redirect_off_the_hosts_of_an_adapter_says_what_to_do() {
        use freemapper_adapter_api::error::Remedy;
        use freemapper_adapter_api::policy::Owner;
        let (base, asked) = stub_server(vec![(
            "/away?x=1",
            Stubbed::Redirect("https://cdn.example.net/x?token=abc"),
        )]);
        let mut plain = HttpFetcher::local();
        plain.stub = Some(base.trim_end_matches('/').to_string());
        let policy = UrlPolicy::new(["geo.example.org"])
            .unwrap()
            .owned_by(Owner {
                adapter: "hessen".to_string(),
                name: "Hesse".to_string(),
                remedy: Remedy::AllowHost,
            });
        let bound = plain.bound_to(&policy).unwrap();
        let refused = bound.get("https://geo.example.org/away?x=1").unwrap_err();
        assert_eq!(
            refused.to_string(),
            "https://cdn.example.net/x: freemapper does not send requests to this address: \
             the adapter of Hesse does not name the host cdn.example.net \
             (https://geo.example.org/away redirects there). If the service has moved there, \
             allow the host with `freemapper adapters allow-host hessen cdn.example.net` and \
             report it at https://github.com/HenryJobst/freemapper/issues"
        );
        assert!(matches!(refused, FetchError::HostNotNamed(_)));
        // Not asked again, and the target never.
        let again = get_with_retries(&*bound, "https://geo.example.org/away?x=1", |b| {
            Ok(b.to_vec())
        });
        assert!(matches!(again, Err(FetchError::HostNotNamed(_))));
        assert_eq!(*asked.lock().unwrap(), ["/away?x=1", "/away?x=1"]);
    }

    /// A fetcher keeps the one it bound to a policy: the next binding to the same policy asks
    /// through the same client and its open connections. Another policy gets another one.
    #[test]
    fn a_policy_is_bound_once() {
        let plain = HttpFetcher::local();
        let geo = UrlPolicy::new(["geo.example.org"]).unwrap();
        let cdn = UrlPolicy::new(["cdn.example.org"]).unwrap();
        for policy in [&geo, &geo, &cdn, &geo] {
            let bound = plain.bound_to(policy).unwrap();
            let refused = match policy == &geo {
                true => "https://cdn.example.org/a",
                false => "https://geo.example.org/a",
            };
            assert!(matches!(
                bound.get(refused),
                Err(FetchError::NotAllowed { .. })
            ));
        }
        assert_eq!(plain.bound.lock().unwrap().len(), 2);
    }

    /// What the HTTP client reports for a refused address is worded without its "other: ".
    #[test]
    fn a_refusal_is_worded_as_the_policy_words_it() {
        let refused = policy::check_addr("127.0.0.1".parse().unwrap()).unwrap_err();
        let text = refused.to_string();
        assert_eq!(error_text(&ureq::Error::Other(Box::new(refused))), text);
        assert_eq!(error_text(&ureq::Error::HostNotFound), "host not found");
    }

    /// With a policy, redirects are followed by hand: within the declared hosts, relative or
    /// absolute, by each way to ask.
    #[test]
    fn a_redirect_within_the_declared_hosts_is_followed() {
        let (base, asked) = stub_server(vec![
            ("/a", Stubbed::Redirect("/b?x=1")),
            (
                "/b?x=1",
                Stubbed::Redirect("https://cdn.example.org/files/c"),
            ),
            ("/files/c", Stubbed::Redirect("d")),
            ("/files/d", Stubbed::Body(b"done")),
        ]);
        let fetcher = HttpFetcher::stubbed(declared(), &base);
        assert_eq!(fetcher.get("https://geo.example.org/a").unwrap(), b"done");
        assert_eq!(
            *asked.lock().unwrap(),
            ["/a", "/b?x=1", "/files/c", "/files/d"]
        );
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("f");
        fetcher
            .download_to("https://geo.example.org/a", &file, 1000, &mut |_| {})
            .unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"done");
        assert_eq!(
            fetcher
                .last_modified("https://geo.example.org/a")
                .unwrap()
                .unwrap()
                .to_string(),
            "2026-11-11"
        );
    }

    /// The credentials of the adapters that declare a login come from the environment, one host
    /// each; an adapter whose variables are not set adds none, and a message never holds them.
    #[test]
    fn credentials_of_the_specs_reach_their_hosts_and_are_not_printed() {
        use freemapper_adapter_api::auth::AuthSpec;
        let spec = |host: &str, user: &str, password: &str| AuthSpec {
            name: "Sweden".to_string(),
            host: host.to_string(),
            user_env: user.to_string(),
            password_env: password.to_string(),
            products: vec!["Product A".to_string()],
        };
        let specs = [
            spec(
                "dl.example.org",
                "FREEMAPPER_A_USER",
                "FREEMAPPER_A_PASSWORD",
            ),
            spec(
                "other.example.org",
                "FREEMAPPER_B_USER",
                "FREEMAPPER_B_PASSWORD",
            ),
        ];
        let env = |name: &str| match name {
            "FREEMAPPER_A_USER" => Some("user".to_string()),
            "FREEMAPPER_A_PASSWORD" => Some("secret".to_string()),
            _ => None,
        };
        let fetcher =
            HttpFetcher::new().with_credentials_of(specs.iter().map(|spec| (spec, None)), &env);
        // base64("user:secret")
        assert_eq!(
            fetcher.authorization("https://dl.example.org/x"),
            Some("Basic dXNlcjpzZWNyZXQ=")
        );
        assert_eq!(fetcher.authorization("https://other.example.org/x"), None);
        assert_eq!(
            fetcher.authorization("https://elsewhere.example.org/x"),
            None
        );
        let missing = ensure_credentials(specs[1..].iter(), &env).unwrap_err();
        assert!(missing.to_string().contains("FREEMAPPER_B_PASSWORD"));
        assert!(!missing.to_string().contains("secret"));
        assert!(ensure_credentials(specs[..1].iter(), &env).is_ok());
    }

    /// The fetcher of a project sends the login of the built-in adapter that declares one, read
    /// from the variables `env` has, to its host and to no other.
    #[test]
    fn the_fetcher_of_a_project_carries_the_login_of_the_adapters() {
        let env = |name: &str| match name {
            "FREEMAPPER_LM_USER" => Some("user".to_string()),
            "FREEMAPPER_LM_PASSWORD" => Some("secret".to_string()),
            _ => None,
        };
        let fetcher = project_fetcher(&env);
        assert_eq!(
            fetcher.authorization("https://dl1.lantmateriet.se/x"),
            Some("Basic dXNlcjpzZWNyZXQ=")
        );
        assert_eq!(fetcher.authorization("https://example.org/x"), None);
        assert_eq!(
            project_fetcher(&|_: &str| None).authorization("https://dl1.lantmateriet.se/x"),
            None
        );
    }

    /// A login goes with the requests of the adapter that declares it. An adapter from a folder
    /// that names the same host in its manifest asks it without the login of the person.
    #[test]
    fn a_login_goes_with_the_requests_of_its_adapter_only() {
        let (base, _, seen) = stub_server_seeing(vec![("/file", Stubbed::Body(b"x"))]);
        let own = UrlPolicy::new(["dl.example.org"]).unwrap();
        let folder = UrlPolicy::new(["dl.example.org", "folder.example.org"]).unwrap();
        let login = AuthSpec {
            name: "Sweden".to_string(),
            host: "dl.example.org".to_string(),
            user_env: "FREEMAPPER_A_USER".to_string(),
            password_env: "FREEMAPPER_A_PASSWORD".to_string(),
            products: vec!["Product A".to_string()],
        };
        let env = |name: &str| match name {
            "FREEMAPPER_A_USER" => Some("user".to_string()),
            "FREEMAPPER_A_PASSWORD" => Some("secret".to_string()),
            _ => None,
        };
        let mut fetcher =
            HttpFetcher::local().with_credentials_of([(&login, Some(&own))].into_iter(), &env);
        fetcher.stub = Some(base.trim_end_matches('/').to_string());
        let ask = |policy: &UrlPolicy| {
            let bound = fetcher.bound_to(policy).expect("the HTTP fetcher binds");
            bound.get("https://dl.example.org/file").unwrap();
        };
        ask(&own);
        ask(&folder);
        ask(&UrlPolicy::core().with_hosts(["dl.example.org"]).unwrap());
        // base64("user:secret")
        let header = Some("Basic dXNlcjpzZWNyZXQ=".to_string());
        assert_eq!(*seen.lock().unwrap(), [header, None, None]);
    }

    /// Lantmäteriet's download host wants Basic authentication (private accounts): every way to
    /// ask sends it to that host and to no other, and a fetcher without credentials sends none.
    #[test]
    fn basic_credentials_go_to_their_host_only() {
        // base64("user:secret")
        const HEADER: &str = "Basic dXNlcjpzZWNyZXQ=";
        let routes = || {
            vec![
                ("/own", Stubbed::Body(b"own")),
                ("/away", Stubbed::Redirect("https://cdn.example.org/files")),
                ("/files", Stubbed::Body(b"cdn")),
            ]
        };
        let (base, _, seen) = stub_server_seeing(routes());
        let fetcher = HttpFetcher::stubbed(declared(), &base).with_basic_auth(
            "geo.example.org",
            "user",
            "secret",
        );
        let dir = tempfile::tempdir().unwrap();
        fetcher.get("https://geo.example.org/own").unwrap();
        fetcher
            .get_range("https://geo.example.org/own", ByteRange::Last(2))
            .unwrap_err(); // the stub ignores ranges; the header is what counts
        fetcher
            .last_modified("https://geo.example.org/own")
            .unwrap();
        fetcher
            .download_to(
                "https://geo.example.org/own",
                &dir.path().join("f"),
                1000,
                &mut |_| {},
            )
            .unwrap();
        assert_eq!(*seen.lock().unwrap(), vec![Some(HEADER.to_string()); 4]);
        // A redirect to another host does not take the credentials along.
        seen.lock().unwrap().clear();
        assert_eq!(fetcher.get("https://geo.example.org/away").unwrap(), b"cdn");
        assert_eq!(*seen.lock().unwrap(), [Some(HEADER.to_string()), None]);
        // A host without credentials gets none.
        seen.lock().unwrap().clear();
        fetcher.get("https://cdn.example.org/files").unwrap();
        assert_eq!(*seen.lock().unwrap(), [None]);
        // A fetcher without credentials sends none, and one bound to a policy keeps them.
        let (base, _, seen) = stub_server_seeing(routes());
        HttpFetcher::stubbed(declared(), &base)
            .get("https://geo.example.org/own")
            .unwrap();
        assert_eq!(*seen.lock().unwrap(), [None]);
        let (base, _, seen) = stub_server_seeing(routes());
        let mut plain = HttpFetcher::local().with_basic_auth("geo.example.org", "user", "secret");
        plain.stub = Some(base.trim_end_matches('/').to_string());
        plain
            .bound_to(&declared())
            .unwrap()
            .get("https://geo.example.org/own")
            .unwrap();
        assert_eq!(*seen.lock().unwrap(), [Some(HEADER.to_string())]);
    }

    #[test]
    fn public_form_search_posts_to_the_declared_host() {
        let (base, asked) = stub_server(vec![("/listing", Stubbed::Body(b"file listing"))]);
        let fetcher = HttpFetcher::stubbed(declared(), &base);
        let answer = fetcher
            .post_form("https://geo.example.org/listing", &[("codSerie", "MDT02")])
            .unwrap_or_else(|error| panic!("{error}; requests were {:?}", asked.lock().unwrap()));
        assert_eq!(answer, b"file listing");
        assert_eq!(*asked.lock().unwrap(), ["/listing"]);
    }

    #[test]
    fn a_cancel_checked_policy_binding_forwards_form_posts_and_stops_before_the_next_one() {
        let (base, asked) = stub_server(vec![("/listing", Stubbed::Body(b"file listing"))]);
        let fetcher = HttpFetcher::stubbed(declared(), &base);
        let stopped = Cell::new(false);
        let cancelled = || stopped.get();
        let cancel_check = CancelCheck {
            inner: &fetcher,
            cancelled: &cancelled,
        };
        let bound = cancel_check.bound_to(&declared()).unwrap();

        assert_eq!(
            bound
                .post_form("https://geo.example.org/listing", &[("codSerie", "MDT02")])
                .unwrap(),
            b"file listing"
        );
        stopped.set(true);
        assert!(matches!(
            bound.post_form("https://geo.example.org/listing", &[("codSerie", "MDS02")]),
            Err(FetchError::Cancelled)
        ));
        assert_eq!(*asked.lock().unwrap(), ["/listing"]);
    }

    #[test]
    fn redirect_to_undeclared_host_is_refused() {
        let (base, asked) = stub_server(vec![
            (
                "/a",
                Stubbed::Redirect("https://evil.example.net/x?token=abc#frag"),
            ),
            ("/x?token=abc", Stubbed::Body(b"stolen")),
            ("/plain", Stubbed::Redirect("http://cdn.example.org/x")),
            ("/x", Stubbed::Body(b"plain")),
        ]);
        let fetcher = HttpFetcher::stubbed(declared(), &base);
        let reason = not_allowed(get_with_retries(
            &fetcher,
            "https://geo.example.org/a",
            |b| Ok(b.to_vec()),
        ));
        assert_eq!(
            reason,
            "https://evil.example.net/x: the host is not one of the declared hosts \
             (https://geo.example.org/a redirects there)"
        );
        // The target was not asked, and the first URL only once.
        assert_eq!(*asked.lock().unwrap(), ["/a"]);
        // A redirect from https to http on another host is refused, a declared one too.
        let reason = not_allowed(fetcher.get("https://geo.example.org/plain"));
        assert_eq!(
            reason,
            "http://cdn.example.org/x: not https (https://geo.example.org/plain redirects there)"
        );
        assert_eq!(*asked.lock().unwrap(), ["/a", "/plain"]);
    }

    #[test]
    fn redirect_to_ip_literal_is_refused() {
        let (base, asked) = stub_server(vec![
            ("/v4", Stubbed::Redirect("https://127.0.0.1/x")),
            ("/v6", Stubbed::Redirect("https://[::1]/x")),
            (
                "/meta",
                Stubbed::Redirect("//169.254.169.254/latest/meta-data/"),
            ),
        ]);
        let fetcher = HttpFetcher::stubbed(declared(), &base);
        for path in ["/v4", "/v6", "/meta"] {
            let reason = not_allowed(fetcher.get(&format!("https://geo.example.org{path}")));
            assert!(
                reason.contains(": an IP address, not a DNS name (https://geo.example.org/"),
                "{reason}"
            );
        }
        assert_eq!(*asked.lock().unwrap(), ["/v4", "/v6", "/meta"]);
    }

    #[test]
    fn more_than_three_redirects_is_refused() {
        let (base, asked) = stub_server(vec![
            ("/r0", Stubbed::Redirect("/r1")),
            ("/r1", Stubbed::Redirect("/r2")),
            ("/r2", Stubbed::Redirect("/r3")),
            ("/r3", Stubbed::Redirect("/r4")),
            ("/r4", Stubbed::Body(b"too far")),
        ]);
        let fetcher = HttpFetcher::stubbed(declared(), &base);
        let reason = not_allowed(fetcher.get("https://geo.example.org/r0"));
        assert_eq!(reason, "https://geo.example.org/r0: more than 3 redirects");
        assert_eq!(*asked.lock().unwrap(), ["/r0", "/r1", "/r2", "/r3"]);
        // Three are followed.
        assert_eq!(
            fetcher.get("https://geo.example.org/r1").unwrap(),
            b"too far"
        );
    }

    #[test]
    fn a_url_outside_the_policy_is_not_requested() {
        let (base, asked) = stub_server(vec![("/x", Stubbed::Body(b"x"))]);
        let fetcher = HttpFetcher::stubbed(declared(), &base);
        for (url, reason) in [
            (
                "https://other.example.org/x?key=1",
                "https://other.example.org/x: the host is not one of the declared hosts",
            ),
            (
                "http://geo.example.org/x",
                "http://geo.example.org/x: not https",
            ),
            (
                "https://geo.example.org:8443/x",
                "https://geo.example.org:8443/x: a port other than 443",
            ),
        ] {
            assert_eq!(not_allowed(fetcher.get(url)), reason);
        }
        assert!(asked.lock().unwrap().is_empty());
        assert_eq!(fetcher.get("https://GEO.example.org/x").unwrap(), b"x");
    }

    /// An answer larger than the cap of a plain request is an error, not a cut-off answer.
    #[test]
    fn answer_over_the_cap_is_too_large() {
        let (url, _) = answering("200 OK", vec![b'x'; 5000]);
        let mut fetcher = HttpFetcher::local();
        fetcher.max_get_bytes = 5000;
        assert_eq!(fetcher.get(&url).unwrap().len(), 5000);
        fetcher.max_get_bytes = 4999;
        let error = get_with_retries(&fetcher, &url, |b| Ok(b.len())).unwrap_err();
        assert!(matches!(error, FetchError::TooLarge { .. }), "{error:?}");
    }
}
