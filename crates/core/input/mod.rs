// Input capture/inject (Windows only for now)
// NOTE: This is a stub; capture loop will be wired later.

use crate::net::protocol::InputPayload;

pub fn apply_input(_payload: InputPayload) {
    // TODO: Use enigo to inject events.
}

pub fn start_capture() {
    // TODO: Use rdev to capture events and send via net.
}
