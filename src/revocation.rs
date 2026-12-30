use std::time::Duration;

/// How long an `access_revoked` entry lives after its `revoked_at`. The
/// backend keeps each entry this long, and the Coordinator replays it to a
/// backend that reconnects within this time.
pub const ACCESS_REVOCATION_TTL: Duration = Duration::from_secs(10 * 60);
