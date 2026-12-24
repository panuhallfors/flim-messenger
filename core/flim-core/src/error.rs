// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

use libsignal_service::{
    provisioning::ProvisioningError,
    push_service::ServiceError,
    sender::{AttachmentUploadError, MessageSenderError},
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
    /// The account already has the most linked devices Signal allows (decision 008).
    #[error("the account has the most linked devices Signal allows")]
    TooManyDevices,
    #[error("this device is not linked")]
    NotLinked,
    #[error("this device is already linked")]
    AlreadyLinked,
    /// Signal removed this device from the account (decision 009).
    #[error("this device was unlinked from Signal")]
    Unlinked,
    /// The user did not agree to replacing the chats of another account.
    #[error("the user declined")]
    Declined,
    /// A verified person's safety number changed and the user has not said
    /// that sending is fine (decision 015).
    #[error("the safety number changed")]
    SafetyNumberChanged,
    /// The group's rules do not let the user do this (decision 014).
    #[error("not allowed in this group")]
    NotAllowed,
    /// Signal did not answer a lookup, or answered that it will not.
    #[error("Signal did not answer")]
    NoAnswer,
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

impl From<libsignal_service::StorageServiceError> for Error {
    fn from(error: libsignal_service::StorageServiceError) -> Self {
        match error {
            libsignal_service::StorageServiceError::Invalid => Self::Invalid("account storage"),
            libsignal_service::StorageServiceError::Service(error) => error.into(),
        }
    }
}

impl From<ProvisioningError> for Error {
    fn from(error: ProvisioningError) -> Self {
        // Signal answers 403 to a reply it no longer accepts, and the codes are
        // made by Flim, so a late reply is the only way to get it.
        if matches!(
            error,
            ProvisioningError::ServiceError(ServiceError::InvalidDeviceVerificationCode)
        ) {
            Self::LinkExpired
        } else if matches!(
            error,
            ProvisioningError::ServiceError(ServiceError::DeviceLimitReached { .. })
        ) {
            Self::TooManyDevices
        } else {
            Self::Provisioning(Box::new(error))
        }
    }
}

/// Why Signal cannot be used right now, as far as the core can tell
/// (decisions 003 and 009). The apps turn it into the banner or the quiet line.
/// Whether the phone has a network at all is the app's to know: `Unreachable`
/// covers both "waiting for network" and "can't reach Signal".
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Problem {
    /// Signal no longer accepts this version of Flim.
    UpdateRequired,
    /// Signal no longer accepts this device: it was unlinked from elsewhere.
    Unlinked,
    /// No answer, or one that a retry may fix.
    Unreachable,
}

impl Error {
    /// `None` for failures that are not about reaching Signal.
    pub fn problem(&self) -> Option<Problem> {
        use reqwest_websocket::{Error as WsError, HandshakeError};
        match self {
            Self::Service(error) => Some(match error.as_ref() {
                ServiceError::Unauthorized => Problem::Unlinked,
                ServiceError::UnhandledResponseCode { status, .. } => from_status(status.as_u16()),
                ServiceError::WsError(error) => match error.as_ref() {
                    WsError::Handshake(HandshakeError::UnexpectedStatusCode(status)) => {
                        from_status(status.as_u16())
                    }
                    _ => Problem::Unreachable,
                },
                _ => Problem::Unreachable,
            }),
            // Only what is about the connection: a refusal of one message must
            // not hold up the others.
            Self::Send(error) => match error.as_ref() {
                MessageSenderError::ServiceError(error)
                | MessageSenderError::AttachmentUploadError(AttachmentUploadError::ServiceError(
                    error,
                )) => while_sending(error),
                MessageSenderError::AttachmentUploadError(AttachmentUploadError::IoError(_)) => {
                    Some(Problem::Unreachable)
                }
                _ => None,
            },
            Self::Network(_) | Self::Io(_) | Self::NoAnswer => Some(Problem::Unreachable),
            _ => None,
        }
    }
}

fn while_sending(error: &ServiceError) -> Option<Problem> {
    match error {
        ServiceError::Unauthorized => Some(Problem::Unlinked),
        ServiceError::UnhandledResponseCode { status, .. } => match status.as_u16() {
            401 | 499 | 500.. => Some(from_status(status.as_u16())),
            _ => None,
        },
        ServiceError::Timeout { .. }
        | ServiceError::SendError { .. }
        | ServiceError::IO(_)
        | ServiceError::Http(_)
        | ServiceError::WsError(_)
        | ServiceError::WsClosing { .. }
        | ServiceError::RateLimitExceeded { .. } => Some(Problem::Unreachable),
        _ => None,
    }
}

/// Signal answers 401 to a device it has removed, and 499 to a version it no
/// longer accepts. Other refusals are treated as passing, so that a fault on
/// Signal's side never shows the user a banner that cannot be dismissed.
fn from_status(status: u16) -> Problem {
    match status {
        401 => Problem::Unlinked,
        499 => Problem::UpdateRequired,
        _ => Problem::Unreachable,
    }
}
