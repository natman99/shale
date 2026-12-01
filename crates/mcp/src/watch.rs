//! Telling the client that its tool list just changed (roadmap P2.3 listed this as a
//! nice-to-have; it is what the live half actually needs).
//!
//! The live tools exist only while a Shale window answers the loopback port, and that
//! flips in the middle of a session — the user opens or closes the app. `tools/list` is
//! already decided per request, so the *answer* is never stale; what a client needs is
//! to be told to ask again, because a client that lists once at connect keeps the list
//! it froze there and never sees `live_*` at all.
//!
//! The watcher shares the probe with `tools/list` ([`crate::live::available`]), so the
//! message and the list it announces cannot disagree about what is live.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;

use serde_json::{Value, json};

/// How long between probes. The probe is one tokened loopback `GET` of the window's
/// status — cheap — and a second is finer than the mouse movement that changes it.
const POLL: Duration = Duration::from_millis(1000);

/// How long each sleep slice is, so a connection that ends is noticed promptly rather
/// than up to a whole `POLL` later.
const SLICE: Duration = Duration::from_millis(50);

/// The notification: "ask `tools/list` again". No `id` — a notification answers
/// nothing, and a client that replied to this one would be replying to the void.
pub(crate) fn list_changed() -> Value {
    json!({ "jsonrpc": "2.0", "method": "notifications/tools/list_changed" })
}

/// The edge detector: one message per change, never one per poll.
pub(crate) struct Watcher {
    /// What the last probe answered, so only a change is worth a message.
    live: bool,
}

impl Watcher {
    /// Start from what the probe says right now. The client's first `tools/list` comes
    /// after the handshake, so it already sees today's answer — only a later flip is
    /// news, and announcing the starting state would be noise with a cost.
    pub(crate) fn new(live: bool) -> Self {
        Self { live }
    }

    /// Record one probe answer: `Some(notification)` exactly when the tool list changed.
    /// A client that re-lists every second pays for a list that never moved, so the
    /// state is remembered even when the message is not sent.
    pub(crate) fn saw(&mut self, live: bool) -> Option<Value> {
        if self.live == live {
            return None;
        }
        self.live = live;
        Some(list_changed())
    }
}

/// Watch the probe and send on each edge until the connection ends.
///
/// `out` is the one channel the request loop answers on, so a notification can never
/// interleave with a response. `open` is the connection's flag, cleared when stdin ends
/// or stdout dies. `initialized` gates the sending: before the handshake has named a
/// protocol there is no client to hear this — the watcher still tracks the state, so a
/// flip during the handshake does not also become a spurious message after it.
pub(crate) fn watch(
    vault_root: &Path,
    out: Sender<String>,
    open: Arc<AtomicBool>,
    initialized: Arc<AtomicBool>,
) {
    let mut watcher = Watcher::new(crate::live::available(vault_root));
    while open.load(Ordering::Relaxed) {
        for _ in 0..(POLL.as_millis() / SLICE.as_millis()) {
            if !open.load(Ordering::Relaxed) {
                return;
            }
            std::thread::sleep(SLICE);
        }
        let Some(message) = watcher.saw(crate::live::available(vault_root)) else {
            continue;
        };
        if !initialized.load(Ordering::Relaxed) {
            continue;
        }
        if out.send(message.to_string()).is_err() {
            return; // the writer is gone, so the connection is over
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One message per edge and none while nothing moves: the watcher runs every second
    /// whether or not anything changed, and a client that re-lists on a message pays
    /// for the re-list.
    #[test]
    fn a_change_earns_exactly_one_notification() {
        let mut watcher = Watcher::new(false);
        assert!(
            watcher.saw(false).is_none(),
            "still no window, so nothing to say"
        );

        let message = watcher.saw(true).expect("a window opened: the list grew");
        assert_eq!(message["jsonrpc"], "2.0");
        assert_eq!(message["method"], "notifications/tools/list_changed");
        assert!(
            message.get("id").is_none(),
            "a notification has no id, so nothing can answer it: {message}"
        );
        assert!(
            message.get("params").is_none(),
            "and it asks for nothing: {message}"
        );

        assert!(
            watcher.saw(true).is_none(),
            "the same state twice says nothing twice"
        );
        assert!(
            watcher.saw(false).is_some(),
            "a window closing is news too: those tools just went away"
        );
    }
}
