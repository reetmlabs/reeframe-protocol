# Changelog

Notable changes to the wire protocol and the public API of this crate.
Releases up to 0.5.0 are described by their git tags.

## Unreleased

### Added

- `session_list` message (`Message::SessionList { session_ids }`), backend to
  Coordinator. Sent once on every new control connection, right after
  `auth_ok` on WSS and first on QUIC, as a full snapshot of the backend's
  sessions so both sides agree after a reconnect. The Coordinator forgets
  sessions not in the list and closes listed ids it does not know with
  `session_close` reason `"unknown session"`. Older peers read it as
  `Unknown` and ignore it.
