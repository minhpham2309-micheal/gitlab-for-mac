use std::sync::OnceLock;

mod actor;
mod actor_conn;
mod actor_frames;
mod actor_state;
pub mod capabilities;
pub mod events;
pub mod hub;
pub mod protocol;
mod protocol_parse;
pub mod queries;
pub mod topics;
pub mod transport;
pub mod url;
pub mod version;

#[cfg(test)]
mod realtime_tests;

pub(super) fn debug_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        std::env::var("GITLAB_REALTIME_DEBUG").is_ok_and(|v| {
            let trimmed = v.trim();
            trimmed == "1" || trimmed.eq_ignore_ascii_case("true")
        })
    })
}

macro_rules! rt_debug {
    ($($arg:tt)*) => {
        if crate::gitlab::realtime::debug_enabled() {
            eprintln!("[realtime] {}", format_args!($($arg)*));
        }
    };
}
pub(super) use rt_debug;

pub use capabilities::{CapabilityMatrix, ServerFingerprint};
pub use events::{
    IssuableFieldKind, RealtimeConfig, RealtimeEvent, RealtimeStateSnapshot, TransportState,
};
pub use hub::{RealtimeHub, SubscriptionLease};
pub use protocol::{decode_frame, normalize_gql_status, ActionCableFrame, ParsedTopicMessage};
pub use topics::{CapabilityKind, RealtimeTopic};
pub use transport::{connect_cable, RealtimeError};
pub use url::{build_cable_endpoint, build_cable_endpoint_from_auth, CableEndpoint};
pub use version::ServerVersion;
