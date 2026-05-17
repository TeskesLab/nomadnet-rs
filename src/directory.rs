use std::collections::VecDeque;

use rns_core::destination::destination_hash;
use rns_net::AnnouncedIdentity;
use tracing::debug;

use crate::types::{
    AnnounceKind, AnnounceStreamEntry, DirectoryEntry, ANNOUNCE_STREAM_MAXLENGTH,
    MAX_DIRECTORY_ENTRIES,
};

pub struct NomadDirectory {
    entries: Vec<DirectoryEntry>,
    node_announces: VecDeque<AnnounceStreamEntry>,
    peer_announces: VecDeque<AnnounceStreamEntry>,
    pn_announces: VecDeque<AnnounceStreamEntry>,
}

fn compact_stream(stream: &mut VecDeque<AnnounceStreamEntry>, source_hash: &[u8; 16]) {
    stream.retain(|e| &e.source_hash != source_hash);
}

fn truncate_stream(stream: &mut VecDeque<AnnounceStreamEntry>) {
    while stream.len() > ANNOUNCE_STREAM_MAXLENGTH {
        stream.pop_back();
    }
}

fn remove_from_stream_by_timestamp(
    stream: &mut VecDeque<AnnounceStreamEntry>,
    timestamp: f64,
) -> bool {
    if let Some(pos) = stream.iter().position(|e| e.timestamp == timestamp) {
        stream.remove(pos);
        true
    } else {
        false
    }
}

impl NomadDirectory {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            node_announces: VecDeque::new(),
            peer_announces: VecDeque::new(),
            pn_announces: VecDeque::new(),
        }
    }

    pub fn handle_announce(&mut self, announced: &AnnouncedIdentity) {
        let expected_dest =
            destination_hash("nomadnetwork", &["node"], Some(&announced.identity_hash.0));

        if announced.dest_hash.0 != expected_dest {
            return;
        }

        let node_name = announced
            .app_data
            .as_ref()
            .and_then(|d| std::str::from_utf8(d).ok())
            .map(|s| s.to_string());

        debug!(
            "NomadNet node announce: dest={} identity={} name={:?} hops={}",
            hex::encode(announced.dest_hash.0),
            hex::encode(announced.identity_hash.0),
            node_name,
            announced.hops
        );

        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|e| e.dest_hash == announced.dest_hash.0)
        {
            entry.node_name = node_name;
            entry.hops = announced.hops;
            entry.last_seen = announced.received_at;
        } else {
            self.entries.push(DirectoryEntry {
                dest_hash: announced.dest_hash.0,
                identity_hash: announced.identity_hash.0,
                node_name,
                hops: announced.hops,
                last_seen: announced.received_at,
            });

            if self.entries.len() > MAX_DIRECTORY_ENTRIES {
                self.entries
                    .sort_by(|a, b| b.last_seen.total_cmp(&a.last_seen));
                self.entries.truncate(MAX_DIRECTORY_ENTRIES);
            }
        }

        self.add_node_announce(
            announced.dest_hash.0,
            announced.app_data.clone(),
            announced.received_at,
            true,
        );
    }

    fn add_node_announce(
        &mut self,
        source_hash: [u8; 16],
        app_data: Option<Vec<u8>>,
        timestamp: f64,
        compact: bool,
    ) {
        Self::push_announce(
            &mut self.node_announces,
            AnnounceKind::Node,
            source_hash,
            app_data,
            timestamp,
            compact,
        );
    }

    pub fn add_peer_announce(
        &mut self,
        source_hash: [u8; 16],
        app_data: Option<Vec<u8>>,
        timestamp: f64,
        compact: bool,
    ) {
        Self::push_announce(
            &mut self.peer_announces,
            AnnounceKind::Peer,
            source_hash,
            app_data,
            timestamp,
            compact,
        );
    }

    pub fn add_pn_announce(
        &mut self,
        source_hash: [u8; 16],
        app_data: Option<Vec<u8>>,
        timestamp: f64,
        compact: bool,
    ) {
        Self::push_announce(
            &mut self.pn_announces,
            AnnounceKind::Pn,
            source_hash,
            app_data,
            timestamp,
            compact,
        );
    }

    fn push_announce(
        stream: &mut VecDeque<AnnounceStreamEntry>,
        kind: AnnounceKind,
        source_hash: [u8; 16],
        app_data: Option<Vec<u8>>,
        timestamp: f64,
        compact: bool,
    ) {
        if compact {
            compact_stream(stream, &source_hash);
        }
        stream.push_front(AnnounceStreamEntry {
            timestamp,
            source_hash,
            app_data,
            kind,
        });
        truncate_stream(stream);
    }

    pub fn announce_stream(&self) -> Vec<&AnnounceStreamEntry> {
        let total = self.node_announces.len() + self.peer_announces.len() + self.pn_announces.len();
        let mut result = Vec::with_capacity(total);
        result.extend(self.node_announces.iter());
        result.extend(self.peer_announces.iter());
        result.extend(self.pn_announces.iter());
        result
    }

    pub fn remove_announce_by_timestamp(&mut self, timestamp: f64) -> bool {
        if remove_from_stream_by_timestamp(&mut self.node_announces, timestamp) {
            return true;
        }
        if remove_from_stream_by_timestamp(&mut self.peer_announces, timestamp) {
            return true;
        }
        if remove_from_stream_by_timestamp(&mut self.pn_announces, timestamp) {
            return true;
        }
        false
    }

    pub fn node_announces(&self) -> &VecDeque<AnnounceStreamEntry> {
        &self.node_announces
    }

    pub fn peer_announces(&self) -> &VecDeque<AnnounceStreamEntry> {
        &self.peer_announces
    }

    pub fn pn_announces(&self) -> &VecDeque<AnnounceStreamEntry> {
        &self.pn_announces
    }

    pub fn known_nodes(&self) -> &[DirectoryEntry] {
        &self.entries
    }

    pub fn get_node(&self, dest_hash: &[u8; 16]) -> Option<&DirectoryEntry> {
        self.entries.iter().find(|e| &e.dest_hash == dest_hash)
    }

    pub fn get_node_by_identity(&self, identity_hash: &[u8; 16]) -> Option<&DirectoryEntry> {
        self.entries
            .iter()
            .find(|e| &e.identity_hash == identity_hash)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl Default for NomadDirectory {
    fn default() -> Self {
        Self::new()
    }
}

pub fn is_nomadnet_announce(announced: &AnnouncedIdentity) -> bool {
    let expected_dest =
        destination_hash("nomadnetwork", &["node"], Some(&announced.identity_hash.0));
    announced.dest_hash.0 == expected_dest
}

pub fn associated_lxmf_dest_hash(identity_hash: &[u8; 16]) -> [u8; 16] {
    destination_hash("lxmf", &["delivery"], Some(identity_hash))
}

#[cfg(test)]
mod tests {
    use rns_net::{DestHash, IdentityHash, InterfaceId};

    use super::*;

    fn make_announced(identity_hash: [u8; 16], app_data: Option<Vec<u8>>) -> AnnouncedIdentity {
        let dest = destination_hash("nomadnetwork", &["node"], Some(&identity_hash));
        AnnouncedIdentity {
            dest_hash: DestHash(dest),
            identity_hash: IdentityHash(identity_hash),
            public_key: [0u8; 64],
            app_data,
            hops: 3,
            received_at: 1000.0,
            receiving_interface: InterfaceId(0),
        }
    }

    #[test]
    fn test_nomadnet_announce_accepted() {
        let mut dir = NomadDirectory::new();
        let identity = [0xAA; 16];
        let announced = make_announced(identity, Some(b"TestNode".to_vec()));
        dir.handle_announce(&announced);
        assert_eq!(dir.len(), 1);
        assert_eq!(dir.known_nodes()[0].node_name.as_deref(), Some("TestNode"));
        assert_eq!(dir.known_nodes()[0].hops, 3);
    }

    #[test]
    fn test_non_nomadnet_announce_rejected() {
        let mut dir = NomadDirectory::new();
        let identity = [0xBB; 16];
        let lxmf_dest = destination_hash("lxmf", &["delivery"], Some(&identity));
        let announced = AnnouncedIdentity {
            dest_hash: DestHash(lxmf_dest),
            identity_hash: IdentityHash(identity),
            public_key: [0u8; 64],
            app_data: Some(b"NotANode".to_vec()),
            hops: 1,
            received_at: 1000.0,
            receiving_interface: InterfaceId(0),
        };
        dir.handle_announce(&announced);
        assert_eq!(dir.len(), 0);
    }

    #[test]
    fn test_announce_updates_existing() {
        let mut dir = NomadDirectory::new();
        let identity = [0xCC; 16];

        dir.handle_announce(&make_announced(identity, Some(b"NodeV1".to_vec())));
        assert_eq!(dir.known_nodes()[0].node_name.as_deref(), Some("NodeV1"));

        dir.handle_announce(&make_announced(identity, Some(b"NodeV2".to_vec())));
        assert_eq!(dir.len(), 1);
        assert_eq!(dir.known_nodes()[0].node_name.as_deref(), Some("NodeV2"));
    }

    #[test]
    fn test_max_entries_eviction() {
        let mut dir = NomadDirectory::new();
        for i in 0..=MAX_DIRECTORY_ENTRIES {
            let mut identity = [0u8; 16];
            identity[0..2].copy_from_slice(&(i as u16).to_le_bytes());
            let announced = make_announced(identity, Some(format!("Node{i}").into_bytes()));
            dir.handle_announce(&announced);
        }
        assert!(dir.len() <= MAX_DIRECTORY_ENTRIES);
    }

    #[test]
    fn test_eviction_keeps_most_recent_entries() {
        let mut dir = NomadDirectory::new();

        for i in 0..(MAX_DIRECTORY_ENTRIES + 1) {
            let mut identity = [0u8; 16];
            identity[0..2].copy_from_slice(&(i as u16).to_le_bytes());
            let mut announced = make_announced(identity, Some(format!("Node{i}").into_bytes()));
            announced.received_at = i as f64;
            dir.handle_announce(&announced);
        }

        let oldest_identity = {
            let mut id = [0u8; 16];
            id[0..2].copy_from_slice(&0u16.to_le_bytes());
            id
        };
        let newest_identity = {
            let mut id = [0u8; 16];
            id[0..2].copy_from_slice(&(MAX_DIRECTORY_ENTRIES as u16).to_le_bytes());
            id
        };

        assert!(dir.get_node_by_identity(&oldest_identity).is_none());
        assert!(dir.get_node_by_identity(&newest_identity).is_some());
    }

    #[test]
    fn test_get_node() {
        let mut dir = NomadDirectory::new();
        let identity = [0xDD; 16];
        let dest = destination_hash("nomadnetwork", &["node"], Some(&identity));
        dir.handle_announce(&make_announced(identity, Some(b"Target".to_vec())));
        assert!(dir.get_node(&dest).is_some());
        assert_eq!(
            dir.get_node(&dest).unwrap().node_name.as_deref(),
            Some("Target")
        );
    }

    #[test]
    fn test_get_node_by_identity() {
        let mut dir = NomadDirectory::new();
        let identity = [0xEE; 16];
        dir.handle_announce(&make_announced(identity, Some(b"ByIdentity".to_vec())));
        assert!(dir.get_node_by_identity(&identity).is_some());
        assert_eq!(
            dir.get_node_by_identity(&identity)
                .unwrap()
                .node_name
                .as_deref(),
            Some("ByIdentity")
        );
    }

    #[test]
    fn test_is_nomadnet_announce() {
        let identity = [0xFF; 16];
        let nn_dest = destination_hash("nomadnetwork", &["node"], Some(&identity));
        let lxmf_dest = destination_hash("lxmf", &["delivery"], Some(&identity));

        let nn_announce = AnnouncedIdentity {
            dest_hash: DestHash(nn_dest),
            identity_hash: IdentityHash(identity),
            public_key: [0u8; 64],
            app_data: None,
            hops: 1,
            received_at: 0.0,
            receiving_interface: InterfaceId(0),
        };
        assert!(is_nomadnet_announce(&nn_announce));

        let lxmf_announce = AnnouncedIdentity {
            dest_hash: DestHash(lxmf_dest),
            identity_hash: IdentityHash(identity),
            public_key: [0u8; 64],
            app_data: None,
            hops: 1,
            received_at: 0.0,
            receiving_interface: InterfaceId(0),
        };
        assert!(!is_nomadnet_announce(&lxmf_announce));
    }

    #[test]
    fn test_associated_lxmf_dest_hash() {
        let identity = [0x42; 16];
        let expected = destination_hash("lxmf", &["delivery"], Some(&identity));
        assert_eq!(associated_lxmf_dest_hash(&identity), expected);
    }

    #[test]
    fn test_handle_announce_adds_to_node_stream() {
        let mut dir = NomadDirectory::new();
        let identity = [0xA1; 16];
        let announced = make_announced(identity, Some(b"StreamNode".to_vec()));
        let expected_dest = announced.dest_hash.0;
        dir.handle_announce(&announced);

        assert_eq!(dir.node_announces().len(), 1);
        let entry = &dir.node_announces()[0];
        assert_eq!(entry.kind, AnnounceKind::Node);
        assert_eq!(entry.source_hash, expected_dest);
        assert_eq!(entry.app_data.as_deref(), Some(b"StreamNode".as_slice()));
    }

    #[test]
    fn test_add_peer_announce() {
        let mut dir = NomadDirectory::new();
        let hash = [0xB1; 16];
        dir.add_peer_announce(hash, Some(b"PeerData".to_vec()), 100.0, false);

        assert_eq!(dir.peer_announces().len(), 1);
        assert_eq!(dir.peer_announces()[0].kind, AnnounceKind::Peer);
        assert_eq!(dir.peer_announces()[0].source_hash, hash);
    }

    #[test]
    fn test_add_pn_announce() {
        let mut dir = NomadDirectory::new();
        let hash = [0xC1; 16];
        dir.add_pn_announce(hash, Some(b"PnData".to_vec()), 200.0, false);

        assert_eq!(dir.pn_announces().len(), 1);
        assert_eq!(dir.pn_announces()[0].kind, AnnounceKind::Pn);
        assert_eq!(dir.pn_announces()[0].source_hash, hash);
    }

    #[test]
    fn test_announce_stream_combines_all() {
        let mut dir = NomadDirectory::new();
        dir.add_node_announce([0xA1; 16], None, 300.0, false);
        dir.add_peer_announce([0xB1; 16], None, 200.0, false);
        dir.add_pn_announce([0xC1; 16], None, 100.0, false);

        let stream = dir.announce_stream();
        assert_eq!(stream.len(), 3);
        assert_eq!(stream[0].kind, AnnounceKind::Node);
        assert_eq!(stream[1].kind, AnnounceKind::Peer);
        assert_eq!(stream[2].kind, AnnounceKind::Pn);
    }

    #[test]
    fn test_per_type_truncation() {
        let mut dir = NomadDirectory::new();
        for i in 0..=(ANNOUNCE_STREAM_MAXLENGTH + 5) {
            let mut hash = [0u8; 16];
            hash[0..2].copy_from_slice(&(i as u16).to_le_bytes());
            dir.add_peer_announce(hash, None, i as f64, false);
        }
        assert_eq!(dir.peer_announces().len(), ANNOUNCE_STREAM_MAXLENGTH);
        assert!(dir.node_announces().is_empty());
        assert!(dir.pn_announces().is_empty());
    }

    #[test]
    fn test_compact_stream_dedup() {
        let mut dir = NomadDirectory::new();
        let hash = [0xD1; 16];
        dir.add_peer_announce(hash, Some(b"v1".to_vec()), 100.0, true);
        dir.add_peer_announce(hash, Some(b"v2".to_vec()), 200.0, true);

        assert_eq!(dir.peer_announces().len(), 1);
        assert_eq!(
            dir.peer_announces()[0].app_data.as_deref(),
            Some(b"v2".as_slice())
        );
    }

    #[test]
    fn test_compact_only_within_same_type() {
        let mut dir = NomadDirectory::new();
        let hash = [0xE1; 16];
        dir.add_node_announce(hash, None, 100.0, true);
        dir.add_peer_announce(hash, None, 200.0, true);

        assert_eq!(dir.node_announces().len(), 1);
        assert_eq!(dir.peer_announces().len(), 1);
    }

    #[test]
    fn test_remove_announce_by_timestamp_found_in_node() {
        let mut dir = NomadDirectory::new();
        dir.add_node_announce([0xA1; 16], None, 42.0, false);
        dir.add_peer_announce([0xB1; 16], None, 43.0, false);

        assert!(dir.remove_announce_by_timestamp(42.0));
        assert!(dir.node_announces().is_empty());
        assert_eq!(dir.peer_announces().len(), 1);
    }

    #[test]
    fn test_remove_announce_by_timestamp_found_in_peer() {
        let mut dir = NomadDirectory::new();
        dir.add_node_announce([0xA1; 16], None, 42.0, false);
        dir.add_peer_announce([0xB1; 16], None, 43.0, false);

        assert!(dir.remove_announce_by_timestamp(43.0));
        assert!(dir.peer_announces().is_empty());
        assert_eq!(dir.node_announces().len(), 1);
    }

    #[test]
    fn test_remove_announce_by_timestamp_found_in_pn() {
        let mut dir = NomadDirectory::new();
        dir.add_pn_announce([0xC1; 16], None, 44.0, false);

        assert!(dir.remove_announce_by_timestamp(44.0));
        assert!(dir.pn_announces().is_empty());
    }

    #[test]
    fn test_remove_announce_by_timestamp_not_found() {
        let mut dir = NomadDirectory::new();
        dir.add_node_announce([0xA1; 16], None, 42.0, false);

        assert!(!dir.remove_announce_by_timestamp(99.0));
        assert_eq!(dir.node_announces().len(), 1);
    }

    #[test]
    fn test_announce_stream_ordering_nodes_first() {
        let mut dir = NomadDirectory::new();
        dir.add_pn_announce([0xC1; 16], None, 100.0, false);
        dir.add_peer_announce([0xB1; 16], None, 200.0, false);
        dir.add_node_announce([0xA1; 16], None, 300.0, false);

        let stream = dir.announce_stream();
        assert_eq!(stream[0].kind, AnnounceKind::Node);
        assert_eq!(stream[1].kind, AnnounceKind::Peer);
        assert_eq!(stream[2].kind, AnnounceKind::Pn);
    }
}
