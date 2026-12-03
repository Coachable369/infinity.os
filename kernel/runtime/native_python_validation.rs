//! One compile-only interpreter with private process memory and filesystem cursors.
use super::{execution::SecurityIdentity, native_compiler_task::Task, native_cpu,
    native_memory::{KernelAccessMap, MemoryError, NativeMemory, PageTable},
    native_process::State, native_python_packages::Vfs};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Completion {
    pub result: State,
    pub execution: u32,
    pub reclaimed: bool,
    pub resident_before: u64,
    pub resident_after: u64,
    pub truncated: bool,
}

pub struct Validator {
    task: Option<Task>,
    pub filesystem: Vfs,
    output: [u8; 8192],
    errors: [u8; 8192],
    error_length: usize,
}

impl Validator {
    // ------------------------=
    // FUNC: new
    // DESC: Reserves one bounded validation slot in static storage without copying the live application or placing its filesystem on the kernel stack.
    // ------------------=
    pub const fn new() -> Self {
        Self { task: None, filesystem: Vfs::new(), output: [0; 8192], errors: [0; 8192], error_length: 0 }
    }

    // ------------------------=
    // FUNC: running
    // DESC: Reports whether the independent validator still owns a native task.
    // ------------------=
    pub fn running(&self) -> bool { self.task.is_some() }

    // ------------------------=
    // FUNC: cancel
    // DESC: Marks only this validation task for cancellation; poll still owns complete native resource reclamation.
    // ------------------=
    pub fn cancel(&mut self) { if let Some(task) = self.task.as_mut() { task.cancel(); } }

    // ------------------------=
    // FUNC: reset
    // DESC: Erases only an idle validator's prior snapshots and diagnostics; a live task must be cancelled and reclaimed first.
    // ------------------=
    pub fn reset(&mut self) -> bool {
        if self.running() { return false; }
        self.filesystem.reset(false); self.output.fill(0); self.errors.fill(0); self.error_length = 0;
        true
    }

    // ------------------------=
    // FUNC: start
    // DESC: Starts the native caller's immutable validation wrapper in a distinct private address space without attaching an application or granting service capabilities.
    // ------------------=
    pub unsafe fn start(&mut self, executable: &'static [u8], arguments: &[&[u8]],
        owner: SecurityIdentity, id: u32, memory: &mut NativeMemory, kernel: KernelAccessMap,
        controller: native_cpu::Controller, deadline: u64, secret: [u8; 32]) -> Result<(), MemoryError> {
        if self.running() { return Err(MemoryError::AllocationTableFull); }
        let mut task = Task::start(executable, arguments, owner, id, 1, memory, kernel, controller, deadline)?;
        task.set_launch_secret(secret);
        self.output.fill(0); self.errors.fill(0); self.error_length = 0;
        self.task = Some(task);
        Ok(())
    }

    // ------------------------=
    // FUNC: dispatch
    // DESC: Allows read-only private filesystem access while denying filesystem mutations and every application, network, input, data and child-process service.
    // ------------------=
    pub fn dispatch<T: PageTable>(&mut self, tables: &mut T, operation: u64, arguments: [u64; 6]) -> Option<i64> {
        readonly(&mut self.filesystem, tables, operation, arguments)
    }

    // ------------------------=
    // FUNC: poll
    // DESC: Advances one independent native slice and returns terminal evidence only after reclaiming this task's pages, never comparing the concurrently running app's allocation totals.
    // ------------------=
    pub fn poll(&mut self, now: u64, authorized: bool, memory: &mut NativeMemory) -> Option<Completion> {
        let task = self.task.as_mut()?;
        let result = task.poll_with_filesystem(now, authorized, memory, b"", &[],
            &mut self.output, &mut self.errors,
            |tables, operation, arguments| readonly(&mut self.filesystem, tables, operation, arguments));
        if result == State::Runnable { return None; }
        let execution = task.context_id();
        let lengths = task.result_lengths(b"", &mut self.output, &mut self.errors);
        self.error_length = lengths.map_or(0, |(_, count, _)| count);
        let truncated = lengths.is_none_or(|(_, _, truncated)| truncated);
        let resident_before = memory.resident_bytes(execution);
        let released = self.task.take().unwrap().release(memory).is_ok();
        let resident_after = memory.resident_bytes(execution);
        Some(Completion { result, execution, reclaimed: released && resident_after == 0,
            resident_before, resident_after, truncated })
    }

    // ------------------------=
    // FUNC: errors
    // DESC: Returns only the completed validator's bounded diagnostics, independent of the running application's terminal streams.
    // ------------------=
    pub fn errors(&self) -> &[u8] { &self.errors[..self.error_length] }
}

// ------------------------=
// FUNC: readonly
// DESC: Enforces compile-only service authority at the native dispatch boundary even if the interpreter asks for an unsupported operation.
// ------------------=
fn readonly<T: PageTable>(filesystem: &mut Vfs, tables: &mut T, operation: u64, arguments: [u64; 6]) -> Option<i64> {
    // The task's own empty stdin and noninteractive descriptor metadata never borrow the app's input.
    if matches!(operation, 0x121b | 0x121d) { return None; }
    if operation == 0x120b && arguments[1] & !129 != 0
        || !matches!(operation, 0x1206..=0x1208 | 0x120b | 0x120c | 0x120e..=0x1212 | 0x1214..=0x1216) {
        return Some(-13);
    }
    Some(filesystem.syscall(tables, operation, arguments).unwrap_or(-13))
}
