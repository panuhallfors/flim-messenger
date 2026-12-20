// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! The connection of Flim's servers to their PostgreSQL service. The address
//! says whether to use TLS (`sslmode=require` and the like), as it does for any
//! PostgreSQL client. A managed service on the private network normally
//! requires it, and signs with a certificate authority of its own, whose
//! certificate the operator gives as a file.

use std::{error::Error, path::Path, sync::Arc};

use deadpool_postgres::{Manager, Pool};
use rustls::{
    ClientConfig, RootCertStore,
    pki_types::{CertificateDer, pem::PemObject},
};
use tokio_postgres::{Config, NoTls, config::SslMode};
use tokio_postgres_rustls::MakeRustlsConnect;

fn tls(ca_file: Option<&Path>) -> Result<MakeRustlsConnect, Box<dyn Error>> {
    // The service's own authority is the only one trusted, so it must be given.
    let path =
        ca_file.ok_or("a database that needs TLS needs the file of its certificate authority")?;
    let mut roots = RootCertStore::empty();
    for certificate in CertificateDer::pem_file_iter(path)? {
        roots.add(certificate?)?;
    }
    let config = ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()?
    .with_root_certificates(roots)
    .with_no_client_auth();
    Ok(MakeRustlsConnect::new(config))
}

/// A pool of connections. With `sslmode=disable`, for a server on the same
/// machine, it is plain. Otherwise it uses TLS, also if the address does not
/// say so, and the connection fails if the server's certificate is not one the
/// operator trusts.
pub fn pool(url: &str, ca_file: Option<&Path>, size: usize) -> Result<Pool, Box<dyn Error>> {
    let mut config: Config = url.parse()?;
    let manager = if config.get_ssl_mode() == SslMode::Disable {
        Manager::new(config, NoTls)
    } else {
        // Without this, a server that offers no TLS would be used without it.
        config.ssl_mode(SslMode::Require);
        Manager::new(config, tls(ca_file)?)
    };
    Ok(Pool::builder(manager).max_size(size).build()?)
}
