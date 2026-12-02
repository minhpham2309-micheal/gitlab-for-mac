use std::collections::HashSet;
use std::time::{Duration, Instant};

use super::topics::CapabilityKind;
use super::version::ServerVersion;

pub const HANDSHAKE_500_THRESHOLD: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerFingerprint {
    pub version: String,
    pub revision: String,
    pub major: Option<u64>,
    pub minor: Option<u64>,
}

impl From<&ServerVersion> for ServerFingerprint {
    fn from(v: &ServerVersion) -> Self {
        Self {
            version: v.version.clone(),
            revision: v.revision.clone(),
            major: v.major,
            minor: v.minor,
        }
    }
}

impl ServerFingerprint {
    fn version_tuple(&self) -> Option<(u64, u64)> {
        Some((self.major?, self.minor?))
    }

    pub fn supports_websocket(&self) -> Option<bool> {
        self.version_tuple().map(|t| t >= (16, 7))
    }

    pub fn supports_capability(&self, cap: CapabilityKind) -> Option<bool> {
        self.version_tuple().map(|t| t >= cap.min_version())
    }
}

#[derive(Debug, Clone)]
pub struct CapabilityMatrix {
    fingerprint: Option<ServerFingerprint>,
    disabled_caps: HashSet<CapabilityKind>,
    proxy_blocked: bool,
    consecutive_500: u32,
    last_downgrade_at: Option<Instant>,
    anti_flap_cooldown: Duration,
}

impl CapabilityMatrix {
    pub fn new(anti_flap_cooldown: Duration) -> Self {
        Self {
            fingerprint: None,
            disabled_caps: HashSet::new(),
            proxy_blocked: false,
            consecutive_500: 0,
            last_downgrade_at: None,
            anti_flap_cooldown,
        }
    }

    pub fn fingerprint(&self) -> Option<&ServerFingerprint> {
        self.fingerprint.as_ref()
    }

    pub fn is_proxy_blocked(&self) -> bool {
        self.proxy_blocked
    }

    pub fn version_allows_websocket(&self) -> bool {
        self.fingerprint
            .as_ref()
            .and_then(ServerFingerprint::supports_websocket)
            .unwrap_or(true)
    }

    pub fn can_connect(&self) -> bool {
        !self.proxy_blocked && self.version_allows_websocket()
    }

    pub fn is_supported(&self, cap: CapabilityKind) -> bool {
        if !self.can_connect() || self.disabled_caps.contains(&cap) {
            return false;
        }
        self.fingerprint
            .as_ref()
            .and_then(|fp| fp.supports_capability(cap))
            .unwrap_or(true)
    }

    pub fn on_connected(&mut self) {
        self.consecutive_500 = 0;
        self.proxy_blocked = false;
    }

    pub fn on_schema_unknown(&mut self, cap: CapabilityKind, now: Instant) -> bool {
        let changed = self.disabled_caps.insert(cap);
        if changed {
            self.last_downgrade_at = Some(now);
        }
        changed
    }

    pub fn on_handshake_status(&mut self, status: u16, now: Instant) -> bool {
        match status {
            401 | 403 | 404 | 426 => {
                let changed = !self.proxy_blocked;
                self.proxy_blocked = true;
                self.last_downgrade_at = Some(now);
                changed
            }
            500..=599 => {
                self.consecutive_500 = self.consecutive_500.saturating_add(1);
                if self.consecutive_500 >= HANDSHAKE_500_THRESHOLD && !self.proxy_blocked {
                    self.proxy_blocked = true;
                    self.last_downgrade_at = Some(now);
                    return true;
                }
                false
            }
            _ => false,
        }
    }

    pub fn apply_server_version(
        &mut self,
        version: Option<ServerVersion>,
        now: Instant,
        bypass_hysteresis: bool,
    ) -> bool {
        let Some(ver) = version else {
            return false;
        };
        let next_fp = ServerFingerprint::from(&ver);
        if self.fingerprint.as_ref() == Some(&next_fp) {
            return false;
        }
        let is_upward = match (&self.fingerprint, next_fp.version_tuple()) {
            (Some(prev), Some(next_t)) => prev.version_tuple().is_some_and(|p| next_t > p),
            _ => false,
        };
        if is_upward && !bypass_hysteresis && self.in_anti_flap_window(now) {
            return false;
        }
        let is_downward = match (&self.fingerprint, next_fp.version_tuple()) {
            (Some(prev), Some(next_t)) => prev.version_tuple().is_some_and(|p| next_t < p),
            _ => false,
        };
        self.fingerprint = Some(next_fp);
        self.disabled_caps.clear();
        self.consecutive_500 = 0;
        self.proxy_blocked = false;
        if is_downward {
            self.last_downgrade_at = Some(now);
        }
        true
    }

    pub fn clear_proxy_block_for_probe(&mut self, now: Instant, bypass_hysteresis: bool) -> bool {
        if !self.proxy_blocked || !self.version_allows_websocket() {
            return false;
        }
        if !bypass_hysteresis && self.in_anti_flap_window(now) {
            return false;
        }
        self.proxy_blocked = false;
        self.consecutive_500 = 0;
        true
    }

    fn in_anti_flap_window(&self, now: Instant) -> bool {
        self.last_downgrade_at
            .is_some_and(|t| now.saturating_duration_since(t) < self.anti_flap_cooldown)
    }
}
