//! Paired chat uses live session authority; discovery freshness is only a hint.
use super::{NodeRuntime, types::*};

impl NodeRuntime {
    // ------------------------=
    // FUNC: paired_chat_session
    // DESC: Resolves an exact trusted mesh peer's unexpired session independently of its discovery display status; callers still require a native link and SSH authentication.
    // ------------------=
    pub fn paired_chat_session(&self, peer: NodeId, now: u64) -> Option<u64> {
        self.discovered.iter().flatten().find(|node| node.id == peer && node.trust == TrustState::Trusted)?;
        self.members.iter().flatten().find(|member| member.node == peer && member.enabled)?;
        self.sessions.iter().flatten().find(|session| session.peer == peer
            && session.state == SessionState::Established && now < session.expires_at).map(|session| session.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ------------------------=
    // FUNC: fixture
    // DESC: Creates a bounded trusted peer, enabled membership and established session for admission state-transition checks.
    // ------------------=
    fn fixture() -> (NodeRuntime, NodeId) {
        let mut nodes = NodeRuntime::new();
        let peer = NodeId([7; 32]);
        nodes.discovered[0] = Some(NodeDescriptor { id: peer, public_key: [8; 32],
            protocol_min: 1, protocol_max: 1, service_bits: 0, last_seen: 0,
            reachability: Reachability::Online, trust: TrustState::Trusted, policy: NodeTrustPolicy::deny_all() });
        nodes.members[0] = Some(MeshMember { node: peer, role: MeshRole::Member,
            joined_at: 0, last_heartbeat: 0, enabled: true });
        nodes.sessions[0] = Some(SecureSession { id: 42, peer, state: SessionState::Established,
            protocol_reference: [9; 16], tx_key: [0; 32], rx_key: [0; 32],
            send_sequence: 0, receive_sequence: 0, expires_at: 100 });
        (nodes, peer)
    }

    // ------------------------=
    // FUNC: discovery_expiry_preserves_authenticated_chat_admission
    // DESC: Expires the real discovery lease while retaining a live session, then proves session expiry still removes authority.
    // ------------------=
    #[test]
    fn discovery_expiry_preserves_authenticated_chat_admission() {
        let (mut nodes, peer) = fixture();
        assert_eq!(nodes.paired_chat_session(peer, 0), Some(42));
        nodes.sweep(super::super::DISCOVERY_LEASE_TICKS + 1);
        assert_eq!(nodes.discovered[0].unwrap().reachability, Reachability::Offline);
        assert_eq!(nodes.paired_chat_session(peer, 31), Some(42));
        assert_eq!(nodes.paired_chat_session(peer, 100), None);
        nodes.sweep(100);
        assert_eq!(nodes.sessions[0].unwrap().state, SessionState::Closed);
        assert_eq!(nodes.paired_chat_session(peer, 101), None);
    }

    // ------------------------=
    // FUNC: chat_admission_retains_exact_peer_trust_membership_and_session_checks
    // DESC: Exercises revocation, restricted trust, disabled membership, closed or missing sessions, and mismatched peer identity.
    // ------------------=
    #[test]
    fn chat_admission_retains_exact_peer_trust_membership_and_session_checks() {
        for trust in [TrustState::Untrusted, TrustState::Restricted, TrustState::Revoked, TrustState::Blocked] {
            let (mut nodes, peer) = fixture();
            nodes.discovered[0].as_mut().unwrap().trust = trust;
            assert_eq!(nodes.paired_chat_session(peer, 1), None);
        }
        let (mut nodes, peer) = fixture();
        assert_eq!(nodes.paired_chat_session(NodeId([6; 32]), 1), None);
        nodes.members[0].as_mut().unwrap().enabled = false;
        assert_eq!(nodes.paired_chat_session(peer, 1), None);
        nodes.members[0].as_mut().unwrap().enabled = true;
        nodes.sessions[0].as_mut().unwrap().state = SessionState::Closed;
        assert_eq!(nodes.paired_chat_session(peer, 1), None);
        nodes.sessions[0] = None;
        assert_eq!(nodes.paired_chat_session(peer, 1), None);
    }
}
