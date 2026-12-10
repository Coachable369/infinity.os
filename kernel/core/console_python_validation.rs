//! Source-update validation beside a live Python process, without taking its worker or application state.
use super::{active, generated_current, generated_event, publish_validated_source, validation_failed,
    workflow, ConsoleRuntime, Generated, Snapshot, MAX_ARCHIVE};
use crate::runtime::{execution::SecurityIdentity, native_memory::memory_mut,
    native_process::State, native_python_validation::Validator};
use crate::ui::app_assistant as assistant;
use crate::runtime::ai::intelligence::software::Event;

#[derive(Clone, Copy)]
struct Binding {
    generated: Generated,
    session: [u8; 16],
    version: u32,
    path: [u8; 95],
    path_length: usize,
    request: [u8; 1024],
    request_length: usize,
    parent: u32,
    instance: u64,
    restarting: bool,
    released: Option<bool>,
    deadline: u64,
}

struct Slot {
    backend: Validator,
    binding: Option<Binding>,
    archive: [u8; MAX_ARCHIVE],
    scratch: Snapshot,
    receipt: [u64; 20],
}

static mut SLOT: Slot = Slot { backend: Validator::new(), binding: None,
    archive: [0; MAX_ARCHIVE], scratch: Snapshot::EMPTY, receipt: [0; 20] };

#[no_mangle]
pub static mut INFINITY_PYTHON_VALIDATION_SNAPSHOT: [u64; 20] = [0; 20];

// ------------------------=
// FUNC: publish
// DESC: Publishes separate seqlocked validation identity, source version and native reclamation evidence without modifying the live application's diagnostics.
// ------------------=
unsafe fn publish(receipt: &[u64; 20]) {
    let target = core::ptr::addr_of_mut!(INFINITY_PYTHON_VALIDATION_SNAPSHOT).cast::<u64>();
    let sequence = target.add(2).read_volatile().wrapping_add(2) & !1;
    target.add(2).write_volatile(sequence | 1); target.add(19).write_volatile(sequence | 1);
    for (index, value) in receipt.iter().enumerate() {
        if index != 2 && index != 19 { target.add(index).write_volatile(*value); }
    }
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
    target.add(19).write_volatile(sequence); target.add(2).write_volatile(sequence);
}

// ------------------------=
// FUNC: prepare
// DESC: Snapshots the current user's committed packages and authorized source siblings into a separate read-only filesystem, retaining normal Python import bounds.
// ------------------=
fn prepare(slot: &mut Slot, console: &ConsoleRuntime, path: &[u8], generated: Generated,
    version: u32, candidate: &[u8]) -> Result<(), &'static [u8]> {
    if !slot.backend.reset() { return Err(b"Python source validation is already running."); }
    let (_, length) = crate::storage::python_packages_load(console.current_user.0,
        console.current_session.0, &mut slot.archive)
        .map_err(|_| b"Python validation could not read this user's packages.".as_slice())?;
    if length > 0 {
        slot.backend.filesystem.load_archive(&slot.archive[..length])
            .map_err(|_| b"Python validation found an invalid package snapshot.".as_slice())?;
    }
    super::snapshot(&mut slot.scratch, path, console.current_user.0)?;
    if slot.scratch.object != generated.source || slot.scratch.version != version
        || slot.scratch.bytes[..slot.scratch.len] != *console.editor_document.bytes() {
        return Err(b"The saved Python source changed before validation.");
    }
    slot.backend.filesystem.mount_readonly(path, candidate)
        .map_err(|_| b"Python validation could not mount the proposed source.".as_slice())?;
    let slash = path.iter().rposition(|byte| *byte == b'/').unwrap_or(0);
    let directory = if slash == 0 { b"/".as_slice() } else { &path[..slash] };
    let mut count = 1;
    for index in 0..256 {
        let Some(entry) = crate::storage::namespace_child_nth(directory, index)
            .map_err(|_| b"Python validation could not inspect source imports.".as_slice())? else { break; };
        let sibling = &entry.path[..entry.path_len as usize];
        if sibling == path || !(sibling.ends_with(b".py") || sibling.ends_with(b".so")) { continue; }
        let (metadata, _) = crate::storage::object_inspect_path(sibling)
            .map_err(|_| b"Python import changed during validation admission.".as_slice())?;
        if !crate::runtime::native_python_scope::readable(metadata.owner.0, console.current_user.0,
            metadata.space == crate::storage::object::Space::Personal, sibling) { continue; }
        if count == 8 { return Err(b"Python source directory exceeds eight Python/native input objects."); }
        super::snapshot(&mut slot.scratch, sibling, console.current_user.0)?;
        slot.backend.filesystem.mount_readonly(sibling, &slot.scratch.bytes[..slot.scratch.len])
            .map_err(|_| b"Python validation could not snapshot an import.".as_slice())?;
        count += 1;
    }
    if !super::extensions::Snapshots::validate(&slot.backend.filesystem,
        crate::runtime::native_python_package::PYTHON, crate::runtime::native_cpu::MACHINE) {
        return Err(b"Python package extensions are incompatible with this runtime or exceed its bounded module budget.");
    }
    Ok(())
}

// ------------------------=
// FUNC: start
// DESC: Admits one compile-only source update while preserving every field of the existing Python application and its original runtime-recovery binding.
// ------------------=
pub(super) unsafe fn start(console: &mut ConsoleRuntime, path: &[u8], generated: Generated,
    version: u32, panel: &assistant::Panel) -> Result<(), &'static [u8]> {
    let slot = &mut *(&raw mut SLOT);
    if slot.binding.is_some() || slot.backend.running() { return Err(b"Python source validation is already running."); }
    if !generated.staged || !panel.is_source_update() || !active(console)
        || generated.goal.is_none_or(|goal| goal == 0)
        || path.is_empty() || path.len() > 95 || panel.argument_len == 0 || panel.request_len == 0
        || panel.generation != assistant::GenerationStatus::Complete {
        return Err(b"This Python update no longer owns validation authority.");
    }
    let parent = &*(&raw const super::JOB);
    if parent.owner != SecurityIdentity(console.current_session.0) || parent.package_owner != generated.user
        || parent.count == 0 || parent.files[0].object != generated.source
        || parent.files[0].path[..parent.files[0].path_len] != *path
        || parent.task.is_none() || parent.application.is_none() {
        return Err(b"The running Python application is not the app being updated.");
    }
    let parent_id = parent.task.as_ref().unwrap().context_id();
    let instance = parent.application.unwrap().instance;
    let prepared = prepare(slot, console, path, generated, version, &panel.argument[..panel.argument_len]);
    slot.archive.fill(0); slot.scratch.bytes.fill(0); slot.scratch.path.fill(0);
    slot.scratch.len = 0; slot.scratch.path_len = 0; slot.scratch.object = [0; 16]; slot.scratch.version = 0;
    if let Err(error) = prepared { slot.backend.reset(); return Err(error); }
    let result = (|| {
        let Some((kernel, controller)) = crate::runtime::native_compile_job::platform() else {
            return Err(b"Python validation process runtime is unavailable.".as_slice());
        };
        let now = crate::runtime::ai::qwen::workers::clock_ns();
        if now == 0 { return Err(b"Python validation clock is unavailable.".as_slice()); }
        let secret = crate::runtime::native_python_entropy::next(&console.current_session.0)
            .ok_or(b"Python validation entropy is unavailable.".as_slice())?;
        let id = super::NEXT_TASK_ID;
        super::NEXT_TASK_ID = id.checked_add(1).ok_or(b"Python process identifiers exhausted.".as_slice())?;
        slot.backend.start(crate::runtime::native_python_package::PYTHON,
            &[b"/system/python", b"-c", workflow::VALIDATE_GENERATED_APPLICATION, path],
            SecurityIdentity(console.current_session.0), id, memory_mut(), kernel, controller,
            now.saturating_add(120_000_000_000), secret)
            .map_err(|_| b"Python validation could not allocate its private process.".as_slice())?;
        let mut saved_path = [0; 95]; saved_path[..path.len()].copy_from_slice(path);
        slot.binding = Some(Binding { generated, session: console.current_session.0, version,
            path: saved_path, path_length: path.len(), request: panel.request, request_length: panel.request_len,
            parent: parent_id, instance, restarting: false, released: None, deadline: 0 });
        let parent = &*(&raw const super::JOB);
        slot.receipt = [0; 20]; slot.receipt[0] = 0x494e465056414c31; slot.receipt[1] = 1;
        slot.receipt[3] = 1; slot.receipt[4] = id as u64; slot.receipt[9] = generated.goal.unwrap_or(0);
        slot.receipt[10] = u64::from_le_bytes(generated.source[..8].try_into().unwrap());
        slot.receipt[11] = u64::from_le_bytes(generated.source[8..].try_into().unwrap());
        slot.receipt[12] = version as u64;
        slot.receipt[14] = parent.task.as_ref().map_or(0, |task| task.context_id() as u64);
        slot.receipt[15] = parent.application.map_or(0, |context| context.instance as u64);
        slot.receipt[16] = assistant::fingerprint(&panel.argument[..panel.argument_len], 0, None);
        slot.receipt[17] = generated.revision;
        publish(&slot.receipt);
        Ok(())
    })();
    if result.is_err() { slot.backend.reset(); }
    result
}

// ------------------------=
// FUNC: current
// DESC: Rechecks the exact initiating session, editor, request, candidate and saved object version before each slice and before publishing validation.
// ------------------=
fn current(slot: &Slot, binding: Binding, console: &ConsoleRuntime) -> bool {
    let panel = assistant::read(2);
    let path = &binding.path[..binding.path_length];
    if binding.session != console.current_session.0 || !active(console)
        || !generated_current(console, binding.generated) || !panel.is_source_update()
        || panel.generation != assistant::GenerationStatus::Complete
        || panel.document_revision != binding.generated.revision || !console.editor_document.is_saved()
        || panel.source_binding != Some((binding.generated.source, binding.version))
        || panel.request[..panel.request_len] != binding.request[..binding.request_length]
        || console.editor_document_path[..console.editor_document_path_length] != *path
        || !slot.backend.filesystem.read(path).is_ok_and(|source| source == &panel.argument[..panel.argument_len]) {
        return false;
    }
    crate::storage::object_inspect_path(path).is_ok_and(|(metadata, _)|
        metadata.owner.0 == binding.generated.user && metadata.object.id.0 == binding.generated.source
            && metadata.current_version == binding.version)
}

// ------------------------=
// FUNC: poll
// DESC: Services validation before the live app's input or GUI waits and commits only current, successful, reclaimed results through the shared source transaction.
// ------------------=
pub(super) unsafe fn poll(console: &mut ConsoleRuntime) {
    let slot = &mut *(&raw mut SLOT);
    let Some(binding) = slot.binding else { return; };
    if super::super::remote_commands::foreign_owner(binding.session, console) { return; }
    if binding.restarting { restart(slot, binding, console); return; }
    let authorized = current(slot, binding, console) && parent_current(binding);
    slot.receipt[18] = slot.receipt[18].saturating_add(1);
    let Some(completion) = slot.backend.poll(crate::runtime::ai::qwen::workers::clock_ns(), authorized,
        memory_mut()) else { return; };
    let still_current = authorized && current(slot, binding, console) && parent_current(binding);
    slot.receipt[3] = if still_current { 3 } else { 4 };
    slot.receipt[5] = match completion.result { State::Exited(code) => code as u64, _ => (-1i64) as u64 };
    slot.receipt[6] = completion.reclaimed as u64;
    slot.receipt[7] = completion.resident_before; slot.receipt[8] = completion.resident_after;
    if still_current {
        let mut panel = assistant::read(2);
        let mut generated = binding.generated;
        let reclaimed = completion.reclaimed && !completion.truncated;
        if completion.result == State::Exited(0) && reclaimed {
            let path = &binding.path[..binding.path_length];
            if let Ok(source) = slot.backend.filesystem.read(path) {
                let parent = &mut *(&raw mut super::JOB);
                let checkpointed = !generated.launch
                    || parent.data.checkpoint(&mut parent.filesystem, &mut parent.archive).is_ok();
                if !checkpointed {
                    generated_event(generated, Event::Failed { code: 3 });
                    panel.generation = assistant::GenerationStatus::Failed;
                    panel.reply(b"App data could not be checkpointed. The current app and source were left unchanged.");
                } else if publish_validated_source(console, &mut panel, &mut generated, path, source) {
                    generated_event(generated, Event::Compiled { artifact: generated.source });
                    slot.receipt[3] = 2;
                    slot.receipt[13] = panel.source_binding.map_or(0, |(_, version)| version as u64);
                    if generated.launch {
                        let parent = &mut *(&raw mut super::JOB);
                        // The normal process poll owns cancellation, GUI detach and resource reclamation.
                        parent.generated = None; parent.recovery = None; parent.input.close();
                        parent.task.as_mut().unwrap().cancel(); parent.child.cancel();
                        slot.binding = Some(Binding { generated, version: slot.receipt[13] as u32,
                            restarting: true, deadline: crate::runtime::ai::qwen::workers::clock_ns()
                                .saturating_add(30_000_000_000), ..binding });
                        panel.reply(b"Update validated and saved. Restarting the app with the new source.");
                        assistant::write(2, panel); publish(&slot.receipt); console.redraw();
                        return;
                    } else {
                        panel.reply(b"Python source saved and validated. No application was launched.");
                    }
                }
            }
        } else {
            validation_failed(console, &mut panel, generated, completion.result, reclaimed, slot.backend.errors());
            if completion.result == State::Cancelled { slot.receipt[3] = 4; }
        }
        assistant::write(2, panel);
        console.redraw();
    } else {
        generated_event(binding.generated, Event::Failed { code: 4 });
    }
    publish(&slot.receipt);
    slot.binding = None;
    slot.backend.reset();
}

// ------------------------=
// FUNC: parent_current
// DESC: Restricts replacement to the same session, task, source object and application instance captured at validation admission.
// ------------------=
unsafe fn parent_current(binding: Binding) -> bool {
    let parent = &*(&raw const super::JOB);
    parent.owner == SecurityIdentity(binding.session) && parent.package_owner == binding.generated.user
        && parent.task.as_ref().is_some_and(|task| task.context_id() == binding.parent)
        && parent.application.is_some_and(|app| app.instance == binding.instance)
        && parent.count > 0 && parent.files[0].object == binding.generated.source
        && parent.files[0].path[..parent.files[0].path_len] == binding.path[..binding.path_length]
}

// ------------------------=
// FUNC: retired
// DESC: Accepts reclamation evidence only for the exact process scheduled for validated replacement.
// ------------------=
pub(super) unsafe fn retired(context: u32, reclaimed: bool) {
    if let Some(binding) = (&mut *(&raw mut SLOT)).binding.as_mut() {
        if binding.restarting && binding.parent == context { binding.released = Some(reclaimed); }
    }
}

// ------------------------=
// FUNC: restart
// DESC: Launches the committed validated source once after exact-parent reclamation, with fresh native authority and unchanged request fences.
// ------------------=
unsafe fn restart(slot: &mut Slot, binding: Binding, console: &mut ConsoleRuntime) {
    let authorized = current(slot, binding, console);
    let waiting = (&*(&raw const super::JOB)).task.is_some();
    if authorized && waiting && parent_current(binding)
        && crate::runtime::ai::qwen::workers::clock_ns() < binding.deadline { return; }
    let mut panel = assistant::read(2);
    let result = if !authorized || waiting || binding.released != Some(true) {
        Err(b"The app update could not restart: its session, source or process changed, or cleanup did not finish.".as_slice())
    } else {
        let path = &binding.path[..binding.path_length];
        super::start_snapshot(console, path, &[b"/system/python", b"-m", b"_infinity_generated_run", path],
            Some(&panel.argument[..panel.argument_len]), None)
    };
    match result {
        Ok(()) => {
            let job = &mut *(&raw mut super::JOB);
            let context = job.application.map_or(0, |app| app.instance);
            job.generated = Some(Generated { phase: workflow::Phase::Run, context, ..binding.generated });
            job.recovery = super::recovery::Snapshot::new(super::recovery::Binding {
                user: binding.generated.user, session: binding.session,
                editor_revision: binding.generated.revision, goal: binding.generated.goal,
                source_object: binding.generated.source, source_version: binding.version,
                workflow_source_revision: binding.generated.workflow_revision, context,
            }, &panel.argument[..panel.argument_len], &binding.request[..binding.request_length],
                &binding.path[..binding.path_length]);
            console.open_execution_console();
            panel.reply(b"Starting the updated app. Waiting for native execution confirmation.");
        }
        Err(error) => {
            generated_event(binding.generated, Event::Failed { code: 3 });
            if panel.workflow_goal == binding.generated.goal {
                panel.generation = assistant::GenerationStatus::Failed; panel.reply(error);
            }
        }
    }
    if panel.workflow_goal == binding.generated.goal { assistant::write(2, panel); }
    slot.binding = None; slot.backend.reset(); console.redraw();
}
