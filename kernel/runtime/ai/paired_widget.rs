//! Text-only Hermes over authenticated Fabric DATA. No terminal, host credentials,
//! provider desktop, memory, tool execution or audio access is delegated.
use super::{
    chat::{GenerationState, CHAT_INPUT_CAPACITY, CHAT_TEXT_CAPACITY, HERMES_MODEL_ID},
    AiRuntime,
};
use crate::runtime::{
    identity::{AiProviderPolicy, SessionOrigin, StableId, MAX_SESSIONS, SESSION_AI_USE},
    node::{
        types::{NodeDescriptor, NodeId, PolicyDecision, TrustState},
        wire_trust::WireState,
    },
    node_client::clock,
    with_runtime, InfinityRuntime,
};
use core::sync::atomic::{AtomicBool, Ordering};

#[used]
#[no_mangle]
pub static mut INFINITY_PAIRED_WIDGET_SNAPSHOT: [u64; 16] = [0; 16];
pub static MODEL_FREE: AtomicBool = AtomicBool::new(false);
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Local,
    LocalOnly,
    Offline,
    Ready,
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Link {
    peer: NodeId,
    reference: [u8; 16],
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Lease {
    link: Link,
    epoch: u64,
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Turn {
    lease: Lease,
    id: u64,
}
const MAGIC: &[u8; 4] = b"IWA1";
const PROBE: u8 = 1;
const READY: u8 = 2;
const WRITE: u8 = 3;
const ACK: u8 = 4;
const READ: u8 = 5;
const WAIT: u8 = 6;
const DATA: u8 = 7;
const ERROR: u8 = 8;
const CANCEL: u8 = 9;
const HEADER: usize = 25;
const CHUNK: usize = 192 - HEADER;

// ------------------------=
// FUNC: allowed
// DESC: Limits mesh use to trusted peers explicitly approved for AI under an unscoped policy.
// ------------------=
fn allowed(node: &NodeDescriptor, now: u64) -> bool {
    node.trust == TrustState::Trusted
        && node.policy.scope == 0
        && match node.policy.categories[3] {
            PolicyDecision::Allow | PolicyDecision::SessionOnly => true,
            PolicyDecision::Leased => now < node.policy.expires_at,
            _ => false,
        }
}
// ------------------------=
// FUNC: link
// DESC: Resolves both the native transport and the exact live authenticated session reference.
// ------------------=
fn link(r: &InfinityRuntime, peer: NodeId, now: u64) -> Option<Link> {
    r.nodes
        .discovered_nodes()
        .iter()
        .flatten()
        .find(|n| n.id == peer && allowed(n, now))?;
    r.node_transport.peer_link(peer)?;
    let id = r.nodes.paired_chat_session(peer, now)?;
    if r.node_transport.trust.session(peer) != Some(id) {
        return None;
    }
    let session = r
        .nodes
        .sessions()
        .iter()
        .flatten()
        .find(|s| s.id == id && s.peer == peer)?;
    Some(Link {
        peer,
        reference: session.protocol_reference,
    })
}
impl Lease {
    // ------------------------=
    // FUNC: authorized
    // DESC: Revalidates remote sharing and the exact peer before each provider inference slice.
    // ------------------=
    pub(super) fn authorized(self) -> bool {
        clock().is_some_and(|now| {
            with_runtime(|r| {
                r.remote_compute.limits().0.enabled
                    && link(r, self.link.peer, now) == Some(self.link)
            }) == Some(true)
        })
    }
}
// ------------------------=
// FUNC: local
// DESC: Requires an interactive local AI user with a policy allowing fallback to a paired peer.
// ------------------=
fn local(user: StableId, session: StableId) -> bool {
    with_runtime(|r| {
        r.identity.console_session_authorized(session, user)
            && r.identity.ai_profile(user).is_some_and(|p| {
                p.chat_enabled
                    && matches!(
                        p.provider_policy,
                        AiProviderPolicy::PreferLocal | AiProviderPolicy::RemoteAllowed
                    )
            })
            && (0..MAX_SESSIONS)
                .filter_map(|i| r.identity.session_nth(i))
                .any(|s| {
                    s.id == session
                        && s.user == user
                        && s.origin == SessionOrigin::Local
                        && s.capabilities & SESSION_AI_USE != 0
                })
    }) == Some(true)
}
impl Turn {
    // ------------------------=
    // FUNC: send
    // DESC: Binds one bounded control or fragment to the original authenticated session even on retries.
    // ------------------=
    fn send(self, kind: u8, offset: usize, total: usize, body: &[u8], now: u64) {
        let mut frame = [0u8; 192];
        frame[..4].copy_from_slice(MAGIC);
        frame[4] = kind;
        frame[5..13].copy_from_slice(&self.lease.epoch.to_le_bytes());
        frame[13..21].copy_from_slice(&self.id.to_le_bytes());
        frame[21..23].copy_from_slice(&(offset as u16).to_le_bytes());
        frame[23..25].copy_from_slice(&(total as u16).to_le_bytes());
        let n = body.len().min(CHUNK);
        frame[HEADER..HEADER + n].copy_from_slice(&body[..n]);
        let peer = self.lease.link.peer;
        with_runtime(|r| {
            if link(r, peer, now) == Some(self.lease.link) {
                let _ = r.node_transport.trust.send_data(
                    &mut r.nodes,
                    peer,
                    &frame[..HEADER + n],
                    false,
                    now,
                );
            }
        });
    }
}
// ------------------------=
// FUNC: append
// DESC: Accepts only contiguous full-sized fragments, including a possibly shorter final fragment.
// ------------------=
fn append(buf: &mut [u8], used: &mut usize, offset: usize, total: usize, body: &[u8]) -> bool {
    if total > buf.len()
        || offset != *used
        || offset >= total
        || body.len() != (total - offset).min(CHUNK)
    {
        return false;
    }
    buf[offset..offset + body.len()].copy_from_slice(body);
    *used += body.len();
    true
}
pub(super) struct State {
    owner: Option<(StableId, StableId)>,
    epoch: u64,
    serial: u64,
    probe_at: u64,
    expires: u64,
    provider: Option<Link>,
    client: Option<Turn>,
    retry: u64,
    deadline: u64,
    request: [u8; CHAT_INPUT_CAPACITY],
    size: usize,
    sent: usize,
    reply: [u8; CHAT_TEXT_CAPACITY],
    received: usize,
    total: usize,
    host: Option<Turn>,
    host_deadline: u64,
    host_turn: u64,
}
impl State {
    // ------------------------=
    // FUNC: new
    // DESC: Allocates one bounded turn per model-free desktop or full provider.
    // ------------------=
    pub(super) const fn new() -> Self {
        Self {
            owner: None,
            epoch: 1,
            serial: 0,
            probe_at: 0,
            expires: 0,
            provider: None,
            client: None,
            retry: 0,
            deadline: 0,
            request: [0; CHAT_INPUT_CAPACITY],
            size: 0,
            sent: 0,
            reply: [0; CHAT_TEXT_CAPACITY],
            received: 0,
            total: 0,
            host: None,
            host_deadline: 0,
            host_turn: 0,
        }
    }
    // ------------------------=
    // FUNC: client_active
    // DESC: Protects the active remote turn from local model polling.
    // ------------------=
    pub(super) fn client_active(&self) -> bool {
        self.client.is_some()
    }
    // ------------------------=
    // FUNC: clear
    // DESC: Wipes private buffers on completion, cancellation or identity loss.
    // ------------------=
    fn clear(&mut self) {
        self.request.fill(0);
        self.reply.fill(0);
        self.size = 0;
        self.sent = 0;
        self.total = 0;
        self.received = 0;
        self.client = None;
    }
    // ------------------------=
    // FUNC: discover
    // DESC: Probes authorized members without personal data and never changes providers mid-conversation.
    // ------------------=
    fn discover(&mut self, now: u64) {
        if now < self.probe_at || self.client.is_some() {
            return;
        }
        self.probe_at = now + 5;
        let peers = with_runtime(|r| *r.nodes.mesh_members()).unwrap();
        for member in peers.iter().flatten().filter(|m| m.enabled) {
            let peer = member.node;
            if self.provider.is_some_and(|p| p.peer != peer) {
                continue;
            }
            let connected = with_runtime(|r| {
                let node = r
                    .nodes
                    .discovered_nodes()
                    .iter()
                    .flatten()
                    .find(|n| n.id == peer && allowed(n, now))?;
                if let Some(current) = link(r, peer, now) {
                    return Some(current);
                }
                let transport = &mut r.node_transport;
                if node.policy.categories[3] != PolicyDecision::SessionOnly
                    && r.nodes.paired_digest(peer).is_some()
                    && transport.trust.session(peer).is_none()
                    && !transport
                        .trust
                        .lifecycle(peer)
                        .is_some_and(|v| matches!(v.1, WireState::Closed | WireState::Cancelled))
                {
                    let path = transport.peer_link(peer)?;
                    let _ = transport.trust.begin(&mut r.nodes, path, 0, true, now);
                }
                None
            })
            .flatten();
            if let Some(link) = connected {
                Turn {
                    lease: Lease {
                        link,
                        epoch: self.epoch,
                    },
                    id: 0,
                }
                .send(PROBE, 0, 0, &[], now);
            }
        }
    }
    // ------------------------=
    // FUNC: transmit
    // DESC: Retries only the unacknowledged offset and requests the next immutable reply fragment.
    // ------------------=
    fn transmit(&mut self, now: u64) {
        let Some(turn) = self.client else {
            return;
        };
        if now < self.retry {
            return;
        }
        self.retry = now + 1;
        if self.sent < self.size {
            turn.send(
                WRITE,
                self.sent,
                self.size,
                &self.request[self.sent..self.size],
                now,
            );
        } else {
            turn.send(READ, self.received, 0, &[], now);
        }
    }
}
impl AiRuntime {
    // ------------------------=
    // FUNC: publish_widget_route
    // DESC: Exposes delivery state and a reply equality check without publishing prompts or credentials.
    // ------------------=
    pub fn publish_widget_route(&self, generation: u64) {
        let s = &self.paired;
        let mut out = [0u64; 16];
        out[0] = 0x494e465749444731;
        out[1] = 1;
        out[2] = generation;
        out[15] = generation;
        out[3] = self.chat.widget_route as u64;
        out[4] = with_runtime(|r| {
            r.nodes
                .discovered_nodes()
                .iter()
                .flatten()
                .find(|n| n.trust == TrustState::Trusted)
                .map_or(0, |n| 1 + n.policy.categories[3] as u64)
        })
        .unwrap_or(0);
        out[5] = s.serial;
        out[6] = s.client.is_some() as u64;
        out[7] = s.host_turn;
        out[8] = self.chat.message_count() as u64;
        out[9] = self.native_ready(HERMES_MODEL_ID) as u64;
        let completed = if let Some(t) = s.host {
            self.fabric_result(t.lease, s.host_turn)
                .filter(|v| v.0 == GenerationState::Complete)
                .map(|v| v.1)
        } else if self.chat.generation_state == GenerationState::Complete && s.serial != 0 {
            self.chat
                .message(self.chat.message_count().saturating_sub(1))
                .filter(|m| m.role == super::chat::ChatRole::Assistant)
                .map(|m| m.text())
        } else {
            None
        };
        if let Some(bytes) = completed {
            out[10] = bytes.len() as u64;
            out[11] = bytes.iter().fold(0xcbf29ce484222325u64, |v, b| {
                (v ^ *b as u64).wrapping_mul(0x100000001b3)
            });
        }
        out[12] = s.sent as u64;
        out[13] = s.received as u64;
        out[14] = s.host.map_or(0, |t| t.id);
        unsafe {
            let p = core::ptr::addr_of_mut!(INFINITY_PAIRED_WIDGET_SNAPSHOT).cast::<u64>();
            p.add(2).write_volatile(generation | 1);
            for (i, v) in out.iter().enumerate() {
                if i != 2 {
                    p.add(i).write_volatile(*v);
                }
            }
            core::sync::atomic::fence(Ordering::Release);
            p.add(2).write_volatile(generation);
        }
    }
    // ------------------------=
    // FUNC: submit_paired_widget
    // DESC: Handles normal desktop Send and Enter before any local classifier or shell action.
    // ------------------=
    pub fn submit_paired_widget(&mut self, user: StableId, session: StableId) -> bool {
        if self.chat.selected_model() != HERMES_MODEL_ID
            || self.native_ready(HERMES_MODEL_ID)
            || !MODEL_FREE.load(Ordering::Acquire)
        {
            return false;
        }
        let s = &mut self.paired;
        let (Some(link), Some(now)) = (s.provider, clock()) else {
            return true;
        };
        if s.owner != Some((user, session))
            || !local(user, session)
            || now >= s.expires
            || s.client.is_some()
            || self.chat.input().is_empty()
            || self.chat.generation_state == GenerationState::Running
            || with_runtime(|r| self::link(r, link.peer, now)) != Some(Some(link))
        {
            return true;
        }
        s.serial = s.serial.wrapping_add(1).max(1);
        s.client = Some(Turn {
            lease: Lease {
                link,
                epoch: s.epoch,
            },
            id: s.serial,
        });
        s.size = self.chat.input().len();
        s.request[..s.size].copy_from_slice(self.chat.input());
        self.chat.begin_native_turn();
        self.chat.generation_state = GenerationState::Running;
        s.deadline = now + 150;
        s.retry = 0;
        s.transmit(now);
        true
    }
    // ------------------------=
    // FUNC: cancel_paired_widget
    // DESC: Cancels only this desktop's pending turn and refuses late packets.
    // ------------------=
    pub(super) fn cancel_paired_widget(&mut self) -> bool {
        let Some(turn) = self.paired.client else {
            return false;
        };
        if let Some(now) = clock() {
            turn.send(CANCEL, 0, 0, &[], now);
        }
        self.paired.clear();
        if self.chat.generation_state == GenerationState::Running {
            self.chat.generation_state = GenerationState::Cancelled;
        }
        true
    }
    // ------------------------=
    // FUNC: serve_widget
    // DESC: Acknowledges retransmits without duplicate inference and exposes completed text only to its requester.
    // ------------------=
    fn serve_widget(
        &mut self,
        t: Turn,
        kind: u8,
        offset: usize,
        total: usize,
        body: &[u8],
        now: u64,
    ) {
        if !t.lease.authorized() {
            return;
        }
        if kind == PROBE && t.id == 0 {
            t.send(READY, 0, 0, &[], now);
            return;
        }
        if t.id == 0 {
            return;
        }
        if kind == CANCEL && self.paired.host == Some(t) {
            self.release_fabric();
            self.paired.host_turn = 0;
            self.paired.clear();
            return;
        }
        if kind == WRITE {
            if self.paired.host != Some(t) {
                if offset != 0
                    || total > CHAT_INPUT_CAPACITY
                    || total == 0
                    || body.len() != total.min(CHUNK)
                    || self
                        .paired
                        .host
                        .is_some_and(|old| old.lease == t.lease && old.id >= t.id)
                    || self.remote_advice_active()
                    || self.paired.sent < self.paired.size
                {
                    t.send(ERROR, 0, 0, &[], now);
                    return;
                }
                self.paired.clear();
                self.paired.host = Some(t);
                self.paired.host_turn = 0;
                self.paired.size = total;
                self.paired.host_deadline = now + 180;
            }
            let s = &mut self.paired;
            if total != s.size {
                t.send(ERROR, 0, 0, &[], now);
                return;
            }
            if append(&mut s.request, &mut s.sent, offset, total, body) && s.sent == total {
                let input = s.request;
                s.request.fill(0);
                if core::str::from_utf8(&input[..total]).is_ok() {
                    self.paired.host_turn =
                        self.submit_fabric(t.lease, &input[..total]).unwrap_or(0);
                }
            }
            if self.paired.sent == total && self.paired.host_turn == 0 {
                t.send(ERROR, 0, 0, &[], now);
            } else {
                t.send(ACK, self.paired.sent, total, &[], now);
            }
        } else if kind == READ {
            if self.paired.host != Some(t) {
                t.send(ERROR, 0, 0, &[], now);
                return;
            }
            match self.fabric_result(t.lease, self.paired.host_turn) {
                Some((GenerationState::Running, _)) => t.send(WAIT, 0, 0, &[], now),
                Some((GenerationState::Complete, bytes)) if offset < bytes.len() => {
                    t.send(DATA, offset, bytes.len(), &bytes[offset..], now)
                }
                _ => t.send(ERROR, 0, 0, &[], now),
            }
        }
    }
    // ------------------------=
    // FUNC: receive_widget
    // DESC: Reassembles the exact pending reply, rejecting late, cross-session, truncated and mixed turns.
    // ------------------=
    fn receive_widget(
        &mut self,
        t: Turn,
        kind: u8,
        offset: usize,
        total: usize,
        body: &[u8],
        now: u64,
    ) {
        let s = &mut self.paired;
        if t.lease.epoch != s.epoch {
            return;
        }
        if kind == READY && t.id == 0 && s.provider.is_none_or(|p| p == t.lease.link) {
            s.provider = Some(t.lease.link);
            s.expires = now + 16;
            return;
        }
        if s.client != Some(t) {
            return;
        }
        s.expires = now + 16;
        match kind {
            ACK if total == s.size && offset == (s.sent + CHUNK).min(total) && s.sent < total => {
                s.sent = offset;
                s.retry = 0;
            }
            DATA if s.sent == s.size
                && (s.total == 0 || s.total == total)
                && append(&mut s.reply, &mut s.received, offset, total, body) =>
            {
                s.total = total;
                s.retry = 0;
                if s.received == total {
                    if core::str::from_utf8(&s.reply[..total]).is_ok() {
                        self.chat.publish_native_completion(&s.reply[..total], true);
                    } else {
                        self.chat.generation_state = GenerationState::Failed;
                    }
                    s.clear();
                }
            }
            ERROR => {
                self.chat.generation_state = GenerationState::Failed;
                self.chat
                    .agent_notice(b"Paired node could not answer. Please retry.");
                s.clear();
            }
            _ => {}
        }
    }
    // ------------------------=
    // FUNC: poll_paired_widget
    // DESC: Services authenticated peers without opening a terminal and invalidates stale local or remote authority.
    // ------------------=
    pub fn poll_paired_widget(&mut self, user: StableId, session: StableId, desktop: bool) -> bool {
        let Some(now) = clock() else {
            return false;
        };
        let full = self.native_ready(HERMES_MODEL_ID);
        let before = (self.chat.widget_route, self.chat.generation_state);
        let client = !full
            && MODEL_FREE.load(Ordering::Acquire)
            && desktop
            && self.chat.selected_model() == HERMES_MODEL_ID;
        let owner = (client && local(user, session)).then_some((user, session));
        if self.paired.owner != owner {
            self.cancel_paired_widget();
            self.paired.epoch = self.paired.epoch.wrapping_add(1).max(1);
            self.paired.owner = owner;
            self.paired.provider = None;
            self.paired.probe_at = 0;
        }
        if self
            .paired
            .host
            .is_some_and(|t| !full || now >= self.paired.host_deadline || !t.lease.authorized())
        {
            self.release_fabric();
            self.paired.host = None;
            self.paired.clear();
        }
        if owner.is_some() {
            if self.paired.provider.is_some_and(|p| {
                now >= self.paired.expires
                    || with_runtime(|r| link(r, p.peer, now)) != Some(Some(p))
            }) {
                self.cancel_paired_widget();
                self.paired.provider = None;
                self.paired.probe_at = 0;
            }
            if self.paired.client_active() && now >= self.paired.deadline {
                self.cancel_paired_widget();
                self.chat
                    .agent_notice(b"Paired request timed out. Please retry.");
            }
            self.paired.discover(now);
        }
        for _ in 0..4 {
            let Some(data) =
                with_runtime(|r| r.node_transport.trust.receive_protocol(MAGIC)).flatten()
            else {
                break;
            };
            let source = Link {
                peer: data.peer,
                reference: data.reference,
            };
            if data.length < HEADER
                || with_runtime(|r| link(r, data.peer, now)) != Some(Some(source))
            {
                continue;
            }
            let bytes = &data.bytes[..data.length];
            let epoch = u64::from_le_bytes(bytes[5..13].try_into().unwrap());
            let t = Turn {
                lease: Lease {
                    link: source,
                    epoch,
                },
                id: u64::from_le_bytes(bytes[13..21].try_into().unwrap()),
            };
            let offset = u16::from_le_bytes([bytes[21], bytes[22]]) as usize;
            let total = u16::from_le_bytes([bytes[23], bytes[24]]) as usize;
            if full {
                self.serve_widget(t, bytes[4], offset, total, &bytes[HEADER..], now);
            } else if owner.is_some() {
                self.receive_widget(t, bytes[4], offset, total, &bytes[HEADER..], now);
            }
        }
        self.paired.transmit(now);
        self.chat.widget_route = if !client {
            Route::Local
        } else if owner.is_none() {
            Route::LocalOnly
        } else if self.paired.provider.is_some() {
            Route::Ready
        } else {
            Route::Offline
        };
        before != (self.chat.widget_route, self.chat.generation_state)
    }
}
