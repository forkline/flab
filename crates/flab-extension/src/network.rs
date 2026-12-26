//! Connections to servers: which addresses a name has, and TLS.

use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpStream, lookup_host};
use tokio::sync::OnceCell;
use tokio_rustls::TlsConnector;
use tokio_rustls::rustls::crypto::ring;
use tokio_rustls::rustls::pki_types::{CertificateDer, ServerName};
use tokio_rustls::rustls::{ClientConfig, RootCertStore, version};
use url::{Host, Url};

use crate::contract::{Failed, Reason};
use crate::reach::{Reach, port, server_of};

/// For each address of a server. The next one gets a chance if the first doesn't answer.
const LONGEST_CONNECT: Duration = Duration::from_secs(10);
/// Of the addresses that a name has.
const MOST_ADDRESSES: usize = 16;

/// How Flab reaches servers. It uses no proxy: one would see what is for this computer, and look up
/// names itself.
#[derive(Clone, Debug, Default)]
pub struct Network {
    tls: Arc<OnceCell<Arc<ClientConfig>>>,
    made_up: Option<Arc<MadeUp>>,
    longest_connect: Option<Duration>,
}

#[derive(Debug)]
struct MadeUp {
    names: Vec<(String, IpAddr)>,
    certificate: Vec<u8>,
}

/// An open connection, with or without TLS.
pub trait Stream: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Stream for T {}

impl Network {
    /// For tests: names that nobody has to look up, and the certificate that signs for servers. No
    /// other name has an address. What a server may be is checked as always.
    #[doc(hidden)]
    pub fn made_up(
        names: impl IntoIterator<Item = (String, IpAddr)>,
        certificate: Vec<u8>,
    ) -> Self {
        let names = names.into_iter().collect();
        Self {
            tls: Arc::default(),
            made_up: Some(Arc::new(MadeUp { names, certificate })),
            longest_connect: None,
        }
    }

    /// For tests that can't wait so long.
    #[doc(hidden)]
    pub fn with_longest_connect(self, longest: Duration) -> Self {
        Self {
            longest_connect: Some(longest),
            ..self
        }
    }

    fn longest_connect(&self) -> Duration {
        self.longest_connect.unwrap_or(LONGEST_CONNECT)
    }

    /// Connects to the server of an address. The name is looked up once, each of its addresses is
    /// checked, and the connection goes to exactly one of those.
    pub(crate) async fn connect(
        &self,
        url: &Url,
        reach: &Reach,
    ) -> Result<Box<dyn Stream>, Failed> {
        let server = server_of(url);
        let network = |why: String| {
            Failed::new(
                Reason::Network,
                format!("“{server}” can’t be reached: {why}."),
            )
        };
        let found = self.addresses(url).await;
        let found = found.map_err(|error| network(error.to_string()))?;
        let (mut allowed, mut refused) = (Vec::new(), None);
        for address in found {
            match reach.allows(url, address.ip()) {
                Ok(()) => allowed.push(address),
                Err(why) => refused = Some(why),
            }
        }
        let mut last = match refused {
            Some(why) if allowed.is_empty() => {
                return Err(Failed::new(Reason::Refused, format!("“{server}” {why}.")));
            }
            _ => "it has no address".to_owned(),
        };
        for address in allowed {
            let connect = TcpStream::connect(address);
            match tokio::time::timeout(self.longest_connect(), connect).await {
                Ok(Ok(stream)) => {
                    // Requests are small, and nothing comes after them.
                    let _ = stream.set_nodelay(true);
                    if url.scheme() != "https" {
                        return Ok(Box::new(stream));
                    }
                    return self.secure(url, stream).await.map_err(network);
                }
                Ok(Err(error)) => last = error.to_string(),
                Err(_) => last = "it doesn’t answer".to_owned(),
            }
        }
        Err(network(last))
    }

    async fn addresses(&self, url: &Url) -> io::Result<Vec<SocketAddr>> {
        let port = port(url);
        let name = match url.host() {
            Some(Host::Ipv4(address)) => return Ok(vec![(address, port).into()]),
            Some(Host::Ipv6(address)) => return Ok(vec![(address, port).into()]),
            Some(Host::Domain(name)) => name,
            None => return Err(io::Error::other("it has no name")),
        };
        if let Some(made_up) = &self.made_up {
            let its = made_up.names.iter().filter(|(it, _)| it == name);
            return Ok(its.map(|(_, address)| (*address, port).into()).collect());
        }
        let found = lookup_host((name, port)).await?;
        Ok(found.take(MOST_ADDRESSES).collect())
    }

    async fn secure(&self, url: &Url, stream: TcpStream) -> Result<Box<dyn Stream>, String> {
        let config = self.tls.get_or_try_init(|| async {
            let made_up = self.made_up.clone();
            let made = tokio::task::spawn_blocking(move || tls(made_up.as_deref())).await;
            made.map_err(|error| error.to_string())?.map(Arc::new)
        });
        let config = config.await?.clone();
        // As it was looked up, so without the brackets of an IPv6 address.
        let name = match url.host() {
            Some(Host::Domain(name)) => ServerName::try_from(name.to_owned())
                .map_err(|_| "a certificate can’t have this name".to_owned())?,
            Some(Host::Ipv4(address)) => ServerName::from(IpAddr::V4(address)),
            Some(Host::Ipv6(address)) => ServerName::from(IpAddr::V6(address)),
            None => return Err("it has no name".to_owned()),
        };
        let connect = TlsConnector::from(config).connect(name, stream);
        match tokio::time::timeout(self.longest_connect(), connect).await {
            Ok(Ok(stream)) => Ok(Box::new(stream)),
            Ok(Err(error)) => Err(format!("its certificate or its TLS is wrong ({error})")),
            Err(_) => Err("it doesn’t answer".to_owned()),
        }
    }
}

/// Trusts whom this computer trusts, so a server in a company works like in a browser.
fn tls(made_up: Option<&MadeUp>) -> Result<ClientConfig, String> {
    let mut roots = RootCertStore::empty();
    match made_up {
        Some(made_up) => {
            let certificate = CertificateDer::from(made_up.certificate.clone());
            roots.add(certificate).map_err(|error| error.to_string())?;
        }
        None => {
            roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
        }
    }
    if roots.is_empty() {
        return Err(
            "Flab found no certificates on this computer to check servers with. Install the \
             package `ca-certificates`"
                .to_owned(),
        );
    }
    #[expect(
        deprecated,
        reason = "as in experiment 50, it is the one that builds without other tools"
    )]
    let provider = ring::default_provider();
    let config = ClientConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(&[&version::TLS13, &version::TLS12])
        .map_err(|error| error.to_string())?;
    Ok(config.with_root_certificates(roots).with_no_client_auth())
}
