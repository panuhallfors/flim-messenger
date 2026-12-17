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
    #[error("network: {0}")]
    Network(Box<reqwest::Error>),
    /// The link helper answered with this HTTP status (decision 008).
    #[error("the link helper answered {0}")]
    Helper(u16),
    #[error("sending: {0}")]
    Send(Box<MessageSenderError>),
    #[error("stored data: {0}")]
    Json(#[from] serde_json::Error),
    /// Signal refused the linking reply because it waited too long (decision 008).
    #[error("the link took too long")]
    LinkExpired,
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
    Network(reqwest::Error),
    Send(MessageSenderError)
);

impl From<ProvisioningError> for Error {
    fn from(error: ProvisioningError) -> Self {
        // Signal answers 403 to a reply it no longer accepts, and the codes are
        // made by Flim, so a late reply is the only way to get it.
        if matches!(
            error,
            ProvisioningError::ServiceError(ServiceError::InvalidDeviceVerificationCode)
        ) {
            Self::LinkExpired
        } else {
            Self::Provisioning(Box::new(error))
        }
    }
}
