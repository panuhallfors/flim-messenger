// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

use libsignal_service::{
    provisioning::ProvisioningError, push_service::ServiceError, sender::MessageSenderError,
};

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Reasons, never sentences for the user (decision 002). The text is for logs
/// and developers; it can carry identifiers, so apps do not show or keep it.
#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum Error {
    #[error("database: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("file: {0}")]
    Io(#[from] std::io::Error),
    #[error("protocol: {0}")]
    Protocol(Box<libsignal_protocol::SignalProtocolError>),
    #[error("Signal service: {0}")]
    Service(Box<ServiceError>),
    #[error("linking: {0}")]
    Provisioning(Box<ProvisioningError>),
    #[error("sending: {0}")]
    Send(Box<MessageSenderError>),
    #[error("stored data: {0}")]
    Json(#[from] serde_json::Error),
    #[error("this device is not linked")]
    NotLinked,
    #[error("this device is already linked")]
    AlreadyLinked,
    #[error("another process is fetching")]
    Busy,
    #[error("unknown chat")]
    UnknownChat,
    #[error("the blocked list has not been received from the main device yet")]
    BlockedListUnknown,
    #[error("invalid {0}")]
    Invalid(&'static str),
}

/// The library errors are large, so they are boxed to keep every result small.
macro_rules! boxed {
    ($($variant:ident($error:ty)),*) => {$(
        impl From<$error> for Error {
            fn from(error: $error) -> Self {
                Self::$variant(Box::new(error))
            }
        }
    )*};
}

boxed!(
    Protocol(libsignal_protocol::SignalProtocolError),
    Service(ServiceError),
    Provisioning(ProvisioningError),
    Send(MessageSenderError)
);
