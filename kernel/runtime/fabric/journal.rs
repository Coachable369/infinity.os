//! OS-wide Fabric lifecycle journal. Producers never perform filesystem I/O.
use crate::runtime::{
    compute::{ComputeError, ComputeNotice},
    network::types::NetworkError,
    node::transport::DiscoveryChange,
};

#[derive(Clone, Copy, Debug)]
pub enum Event {
    EndpointOpened { remote: [u8; 4], port: u16, connection: u32 },
    EndpointClosed { remote: [u8; 4], connection: u32 },
    EndpointFailed { remote: [u8; 4], port: u16, error: NetworkError, retry_seconds: u64 },
    Peer(DiscoveryChange),
    Provider {
        peer: crate::runtime::node::types::NodeId,
        task: u64,
        epoch: u32,
        requested_cpu: u16,
        requested_bytes: u64,
        used_ticks: u64,
        state: u8,
        error: Option<ComputeError>,
    },
    Compute(ComputeNotice),
    Rejected { correlation: u64, error: ComputeError },
}
#[derive(Clone, Copy)]
pub struct Record {
    pub sequence: u64,
    pub uptime: u64,
    pub event: Event,
}
pub struct Journal {
    records: [Option<Record>; 32],
    first: usize,
    count: usize,
    sequence: u64,
    retry_at: u64,
}
impl Journal {
    // ------------------------=
    // FUNC: new
    // DESC: Initializes a bounded ring without allocating or opening storage.
    // ------------------=
    pub const fn new() -> Self {
        Self { records: [None; 32], first: 0, count: 0, sequence: 0, retry_at: 0 }
    }
    // ------------------------=
    // FUNC: push
    // DESC: Retains the newest observations during storage outages with visible sequence gaps.
    // ------------------=
    pub fn push(&mut self, uptime: u64, event: Event) {
        self.sequence = self.sequence.saturating_add(1);
        let index = (self.first + self.count) % self.records.len();
        self.records[index] = Some(Record { sequence: self.sequence, uptime, event });
        if self.count == self.records.len() {
            self.first = (self.first + 1) % self.records.len();
        } else {
            self.count += 1;
        }
    }
    // ------------------------=
    // FUNC: pending
    // DESC: Offers one pending record after the storage retry deadline.
    // ------------------=
    pub fn pending(&self, now: u64) -> Option<Record> {
        if now < self.retry_at { None } else { self.records[self.first] }
    }
    // ------------------------=
    // FUNC: finish
    // DESC: Advances only the record that was written, or schedules a storage retry.
    // ------------------=
    pub fn finish(&mut self, sequence: u64, saved: bool, now: u64) {
        if !saved { self.retry_at = now.saturating_add(5); return; }
        if self.records[self.first].is_some_and(|record| record.sequence == sequence) {
            self.records[self.first] = None;
            self.first = (self.first + 1) % self.records.len();
            self.count -= 1;
        }
    }
}

// ------------------------=
// FUNC: format_record
// DESC: Encodes a single bounded Java SimpleFormatter-style entry for the filesystem.
// ------------------=
pub fn format_record(record: Record, event_utc: Option<u64>) -> crate::runtime::console_execution::Bytes<768> {
    use core::fmt::Write;
    use crate::runtime::{ai::clock, console_execution::Bytes};
    let mut line = Bytes::<768>::new();
    if let Some(t) = event_utc
        .and_then(|utc| clock::local_time(utc, 0)) {
        let _ = write!(line, "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", t.year,t.month,t.day,t.hour,t.minute,t.second);
    } else { line.write(b"UTC-unavailable"); }
    let level = match record.event {
        Event::EndpointFailed { .. } | Event::Rejected { .. } | Event::Peer(DiscoveryChange::Offline(_)) => "WARNING",
        Event::Provider { error: Some(_), .. } => "WARNING",
        Event::Compute(n) if n.error.is_some() => "WARNING",
        _ => "INFO",
    };
    let _ = write!(line, " infinity.fabric lifecycle\n{level}: sequence={} uptime_s={} ", record.sequence, record.uptime);
    match record.event {
        Event::Compute(n) => {
            let _ = writeln!(line,
                "task={} epoch={} event={:?} state={:?} error={:?} workload={:?} correlation={} node={:02x?} reserved_cpu={} reserved_bytes={} used_ticks={}",
                n.task_id, n.epoch, n.kind, n.state, n.error, n.workload, n.correlation_id,
                n.node, n.accounting.reserved_cpu_units, n.accounting.reserved_memory_bytes,
                n.accounting.used_cpu_ticks);
        }
        event => { let _ = writeln!(line, "{event:?}"); }
    }
    line
}

#[cfg(all(target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
// ------------------------=
// FUNC: flush
// DESC: Writes one JUL-style record outside the runtime lock and retries a failed append.
// ------------------=
pub fn flush() {
    use crate::runtime::{ai::clock, with_runtime};
    let Some(ns) = crate::ui::performance::monotonic_ns() else { return; };
    let now = ns / 1_000_000_000;
    let Some(record) = with_runtime(|rt| rt.fabric_journal.pending(now)).flatten() else { return; };
    let event_utc = clock::SYSTEM.utc_nanoseconds(ns)
        .and_then(|utc| (utc / 1_000_000_000).checked_sub(now.saturating_sub(record.uptime)));
    let line = format_record(record, event_utc);
    let saved = crate::storage::append_fabric_log(line.bytes()).is_ok();
    with_runtime(|rt| rt.fabric_journal.finish(record.sequence, saved, now));
}
