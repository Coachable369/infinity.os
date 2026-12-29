//! Read-only privileged-debugger snapshot of actual installed UI/service state.
//! There is no command channel, authority grant, or test-only state mutation.
use super::ConsoleRuntime;

// ------------------------=
// FUNC: publish_pointer
// DESC: Keeps cursor-only input observable without repainting or rebuilding service snapshots.
// ------------------=
pub(super) fn publish_pointer(console: &ConsoleRuntime) {
    unsafe {
        let pointer = (&raw mut INFINITY_DIAGNOSTIC_SNAPSHOT).cast::<u64>();
        let generation = core::ptr::read_volatile(pointer.add(2)).wrapping_add(2) & !1;
        core::ptr::write_volatile(pointer.add(2), generation | 1);
        core::ptr::write_volatile(pointer.add(13), console.pointer_x as u64);
        core::ptr::write_volatile(pointer.add(14), console.pointer_y as u64);
        core::ptr::write_volatile(pointer.add(15), console.pointer_buttons as u64);
        core::ptr::write_volatile(pointer.add(511), generation);
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
        core::ptr::write_volatile(pointer.add(2), generation);
    }
}

#[used]
#[no_mangle]
static mut INFINITY_DIAGNOSTIC_SNAPSHOT: [u64; 512] = [0; 512];
#[used]
#[no_mangle]
static mut INFINITY_POOL_DIAGNOSTIC_SNAPSHOT: [u64; 256] = [0; 256];
#[used]
#[no_mangle]
static mut INFINITY_SETTINGS_DIAGNOSTIC_SNAPSHOT: [u64; 128] = [0; 128];
#[used]
#[no_mangle]
static mut INFINITY_ACCOUNTS_DIAGNOSTIC_SNAPSHOT: [u64; 768] = [0; 768];
#[used]
#[no_mangle]
static mut INFINITY_NAVIGATOR_DIAGNOSTIC_SNAPSHOT: [u64; 64] = [0; 64];
#[used]
#[no_mangle]
static mut INFINITY_COMPUTE_DIAGNOSTIC_SNAPSHOT: [u64; 256] = [0; 256];
#[used]
#[no_mangle]
static mut INFINITY_WORKPLACE_DIAGNOSTIC_SNAPSHOT: [u64;32]=[0;32];
#[used]
#[no_mangle]
static mut INFINITY_AI_WIDGET_DIAGNOSTIC_SNAPSHOT: [u64; 48] = [0; 48];
#[used]
#[no_mangle]
static mut INFINITY_AI_MODEL_MENU_SNAPSHOT: [u64; 24] = [0; 24];

// ------------------------=
// FUNC: publish_model_menu
// DESC: Publishes content-free picker geometry and selection for native input acceptance without granting input authority.
// ------------------=
fn publish_model_menu(data: &[u64;24], generation: u64) {
    unsafe {
        let pointer=(&raw mut INFINITY_AI_MODEL_MENU_SNAPSHOT).cast::<u64>();
        core::ptr::write_volatile(pointer.add(2),generation|1);
        for i in 0..24 {if i!=2{core::ptr::write_volatile(pointer.add(i),data[i]);}}
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
        core::ptr::write_volatile(pointer.add(2),generation);
    }
}

// ------------------------=
// FUNC: publish_ai_widget
// DESC: Publishes authenticated composer geometry, counts and control state without copying prompts or granting input authority.
// ------------------=
fn publish_ai_widget(console: &ConsoleRuntime, generation: u64) {
    crate::runtime::ai::with_ai_runtime(|ai|ai.publish_widget_route(generation));
    let mut model_data=[0u64;24];
    model_data[0]=0x494e464d4f444c31;model_data[1]=1;model_data[2]=generation;model_data[23]=generation;
    let mut data = [0u64; 48];
    data[0] = 0x494e464149574431;
    data[1] = 1;
    data[2] = generation;
    data[47] = generation;
    if console.ai_chat_allowed() {
        let chat = crate::runtime::ai::with_ai_runtime(|ai| {
            data[45] = ai.children.visible().iter().flatten().count() as u64;
            data[46] = ai.children.menu.map_or(0,|slot|slot as u64+1);
            data[15] = ai.app_turn_owner().map(|id| id as u64 + 1).unwrap_or(0);
            ai.chat
        });
        let layout = crate::ui::system_layout::SystemLayout::new(
            console.system.framebuffer_width, console.system.framebuffer_height);
        let geometry = layout.ai_chat_geometry(chat.minimized());
        data[3] = chat.enabled() as u64;
        data[4] = console.ai_chat_focus as u64;
        data[5] = chat.input().len() as u64;
        data[6] = chat.input_cursor() as u64;
        if let Some((visible, _)) = crate::ui::text_input::caret(3) {
            data[7] = 1;
            data[8] = visible as u64;
        }
        data[9] = chat.generation_state as u64;
        data[10] = chat.widget_ready() as u64;
        data[11] = crate::runtime::with_runtime(|runtime| {
            runtime.identity.voice_profile(console.current_user).is_some_and(|profile|
                profile.enabled && profile.activation != crate::runtime::identity::VoiceActivation::Disabled)
        }).unwrap_or(false) as u64;
        #[cfg(target_os = "none")]
        {
            data[12] = crate::runtime::ai::voice_conversation::state().0 as u64;
            data[13] = crate::runtime::ai::voice_conversation::waiting_for_pause() as u64;
        }
        data[14] = chat.turn_id();
        for (index, rect) in [geometry.panel, geometry.composer, geometry.send, geometry.header]
            .iter().enumerate()
        {
            let at = 16 + index * 4;
            data[at..at + 4].copy_from_slice(&[
                rect.x as u64, rect.y as u64, rect.width as u64, rect.height as u64]);
        }
        let menu = crate::ui::ai_widget::current_menu();
        let menu_rect = crate::ui::ai_widget::MenuGeometry::new(geometry.status,
            console.system.framebuffer_width, console.system.framebuffer_height, layout.scale()).panel;
        data[32..36].copy_from_slice(&[menu_rect.x as u64, menu_rect.y as u64,
            menu_rect.width as u64, menu_rect.height as u64]);
        data[36] = menu.open as u64;
        data[37] = menu.selected as u64;
        data[38..42].copy_from_slice(&[geometry.status.x as u64, geometry.status.y as u64,
            geometry.status.width as u64, geometry.status.height as u64]);
        data[42] = chat.selected_model_index() as u64;
        data[43] = chat.minimized() as u64;
        data[44] = console.ai_chat_can_stop() as u64;
        // Reuse the already sampled chat and layout; diagnostics must not repeat
        // template traversal on every inference service publication.
        let anchor=geometry.model;
        let popup=crate::ui::ai_widget::ModelMenuGeometry::new(anchor,console.system.framebuffer_width,console.system.framebuffer_height,layout.scale());
        let model_menu=crate::ui::ai_widget::model_menu();
        model_data[3]=model_menu.open as u64;model_data[4]=model_menu.selected as u64;
        model_data[5]=data[42];model_data[6]=data[5];model_data[7]=data[4];
        model_data[19]=data[3];model_data[20]=data[9];
        for (i,r) in [anchor,popup.panel].iter().enumerate(){model_data[8+i*4..12+i*4].copy_from_slice(&[r.x as u64,r.y as u64,r.width as u64,r.height as u64]);}
        model_data[16]=popup.rows[0].height as u64;model_data[17]=(popup.rows[0].y-popup.panel.y)as u64;
        model_data[18]=crate::ui::ai_widget::MODEL_CHOICES as u64;
    }
    publish_model_menu(&model_data,generation);
    unsafe {
        let pointer = (&raw mut INFINITY_AI_WIDGET_DIAGNOSTIC_SNAPSHOT).cast::<u64>();
        core::ptr::write_volatile(pointer.add(2), generation | 1);
        for index in 0..48 {
            if index != 2 { core::ptr::write_volatile(pointer.add(index), data[index]); }
        }
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
        core::ptr::write_volatile(pointer.add(2), generation);
    }
}

// ------------------------=
// FUNC: publish_workplace
// DESC: Exposes policy, counts and explicit integrity-command outcomes, never clipboard or command contents.
// ------------------=
fn publish_workplace(console:&ConsoleRuntime,generation:u64) {
    let mut data=[0;32];data[0]=0x494e46574f524b31;data[1]=1;data[2]=generation;data[31]=generation;
    data[3]=console.command_history.private() as u64;data[4]=console.command_history.count() as u64;
    let (ttl,read,write)=crate::ui::clipboard::with_shared(|c|c.policy());
    data[5]=ttl as u64;data[6]=read as u64;data[7]=write as u64;
    if console.workplace_authorized(false) {data[12..20].copy_from_slice(&console.workplace_result);}
    let menu=super::clipboard_menu::current();
    data[20]=menu.open as u64;data[21]=menu.viewer as u64;data[22]=match menu.target {super::clipboard_menu::Target::Editor=>0,super::clipboard_menu::Target::Browser=>1,super::clipboard_menu::Target::Address=>2,super::clipboard_menu::Target::Navigator=>3,super::clipboard_menu::Target::Trash=>4,super::clipboard_menu::Target::Dock(_)=>5};data[23]=menu.row as u64;
    data[24..28].copy_from_slice(&[menu.rect.x as u64,menu.rect.y as u64,menu.rect.width as u64,menu.rect.height as u64]);
    data[28]=menu.length as u64;data[29]=menu.page as u64;data[30]=crate::ui::cursor::busy() as u64;
    unsafe {
        let pointer=(&raw mut INFINITY_WORKPLACE_DIAGNOSTIC_SNAPSHOT).cast::<u64>();
        core::ptr::write_volatile(pointer.add(2),generation|1);
        for index in 0..32 {if index!=2 {core::ptr::write_volatile(pointer.add(index),data[index]);}}
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
        core::ptr::write_volatile(pointer.add(2),generation);
    }
}

// ------------------------=
// FUNC: publish_navigator
// DESC: Publishes read-only file identity hashes, picker state, and exact live menu bounds for end-to-end interaction verification.
// ------------------=
fn publish_navigator(console: &ConsoleRuntime, generation: u64) {
    publish_workplace(console,generation);
    let mut data = [0u64;64];
    data[0] = 0x494e464e41563131; data[1] = 1; data[2] = generation; data[63] = generation;
    let layout = crate::ui::system_layout::SystemLayout::new(console.system.framebuffer_width, console.system.framebuffer_height);
    let (x,y,w,h) = layout.home_window_geometry_sized(console.home_window_x, console.home_window_y,
        console.home_window_width, console.home_window_height, console.home_window_maximized);
    data[3] = console.home_window_visible as u64;
    data[4..8].copy_from_slice(&[x as u64,y as u64,w as u64,h as u64]);
    data[8] = layout.scale() as u64;
    data[9] = console.editor_dialog as u64;
    data[10] = console.editor_picker.field as u64;
    data[11] = console.editor_picker.error as u64;
    data[12] = crate::storage::object::crc32(console.editor_picker.location.bytes()) as u64;
    data[13] = crate::storage::object::crc32(&console.editor_document_path[..console.editor_document_path_length]) as u64;
    if let Some(state) = crate::runtime::with_runtime(|r| r.file_navigator).flatten() {
        data[14] = crate::storage::object::crc32(state.active_namespace_ref.as_bytes()) as u64;
        data[15] = crate::storage::namespace_child_count(state.active_namespace_ref.as_bytes()).unwrap_or(0) as u64;
        data[16] = state.selected_index as u64;
        data[17] = state.context_menu_open as u64;
        data[18] = state.context_open_with as u64;
        data[19] = state.context_target as u64;
        data[20] = state.menu_selection as u64;
        data[21] = state.view_mode as u64;
        data[22] = state.scroll_offset as u64;
        data[30] = state.workplace_notice as u64;
        data[31]=state.paste_to_editing as u64;data[32]=state.editor_selected as u64;
        data[33]=state.context_set_default as u64;
        data[34]=state.context_handler_count as u64;
        data[35]=state.context_default_handler as u64;
        let menu = layout.file_navigator_context_geometry(state.context_x,state.context_y,state.context_actions().len());
        data[23..27].copy_from_slice(&[menu.x as u64,menu.y as u64,menu.width as u64,menu.height as u64]);
        if let Some(entry) = (state.selected_index != crate::runtime::object_navigation::FILE_NAVIGATOR_NO_SELECTION)
            .then(|| super::navigator_child_nth(state.active_namespace_ref.as_bytes(),state.selected_index as usize)).flatten() {
            data[27] = crate::storage::object::crc32(&entry.path[..entry.path_len as usize]) as u64;
            data[28] = u64::from_le_bytes(entry.object.id.0[..8].try_into().unwrap());
            data[29] = u64::from_le_bytes(entry.object.id.0[8..].try_into().unwrap());
        }
    }
    unsafe {
        let pointer = (&raw mut INFINITY_NAVIGATOR_DIAGNOSTIC_SNAPSHOT).cast::<u64>();
        core::ptr::write_volatile(pointer.add(2), generation | 1);
        for index in 0..64 { if index != 2 { core::ptr::write_volatile(pointer.add(index),data[index]); } }
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
        core::ptr::write_volatile(pointer.add(2), generation);
    }
}

// ------------------------=
// FUNC: publish_settings
// DESC: Exposes non-secret live Settings geometry and disclosure state to read-only behavioral verification.
// ------------------=
fn publish_settings(console: &ConsoleRuntime, generation: u64) {
    let mut data = [0u64; 128];
    data[0] = 0x494e465345545331;
    data[1] = 1;
    data[2] = generation;
    data[127] = generation;
    if console.mode == super::ConsoleMode::Settings {
        let layout = crate::ui::system_layout::SystemLayout::new(
            console.system.framebuffer_width, console.system.framebuffer_height);
        let state = console.settings_window;
        let section = console.system_focus;
        let window = layout.settings_window_geometry_for_section(state, section);
        data[3] = 1;
        data[4] = section as u64;
        data[5] = state.expanded_row.map(|i| i as u64 + 1).unwrap_or(0);
        data[6] = state.scroll_offset as u64;
        data[7] = window.maximum_scroll as u64;
        data[8] = state.row_count as u64;
        for (at, rect) in [(9, window.window), (13, window.viewport), (17, window.scrollbar_track), (21, window.scrollbar_thumb)] {
            data[at..at+4].copy_from_slice(&[rect.x as u64, rect.y as u64, rect.width as u64, rect.height as u64]);
        }
        for index in 0..state.row_count.min(8) {
            let row = layout.settings_row_geometry_for_section(state, index, section);
            let arrow = layout.settings_row_element_geometry(state, section, index,
                crate::ui::installer_template::InstallerTemplateRole::SettingsDisclosure).unwrap_or(row.summary);
            let at = 25 + index * 8;
            data[at..at+8].copy_from_slice(&[row.summary.x as u64, row.summary.y as u64,
                row.summary.width as u64, row.summary.height as u64, arrow.x as u64,
                arrow.y as u64, arrow.width as u64, arrow.height as u64]);
            if state.expanded_row == Some(index) {
                data[111..115].copy_from_slice(&[row.detail.x as u64, row.detail.y as u64,
                    row.detail.width as u64, row.detail.height as u64]);
            }
        }
        for index in 0..11 {
            let nav = layout.settings_section_geometry_for_section(state, index, section);
            data[89 + index * 2] = (nav.x + nav.width as i32 / 2) as u64;
            data[90 + index * 2] = (nav.y + nav.height as i32 / 2) as u64;
        }
        data[118]=state.control_focus as u64;
        let _=crate::runtime::with_runtime(|r|{
            if let Some(voice)=r.identity.voice_profile(console.current_user) {
                data[115]=u64::from(voice.output_voice);
                data[116]=u64::from(voice.enabled);
            }
            if let Some(ai)=r.identity.ai_profile(console.current_user) {
                data[117]=u64::from(ai.provider_policy==crate::runtime::identity::AiProviderPolicy::LocalOnly);
                data[119]=u64::from(ai.speech_output_enabled);
            }
        });
    }
    unsafe {
        let pointer = (&raw mut INFINITY_SETTINGS_DIAGNOSTIC_SNAPSHOT).cast::<u64>();
        core::ptr::write_volatile(pointer.add(2), generation | 1);
        for index in 0..128 { if index != 2 { core::ptr::write_volatile(pointer.add(index), data[index]); } }
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
        core::ptr::write_volatile(pointer.add(2), generation);
    }
}

// ------------------------=
// FUNC: words
// DESC: Packs public binary identifiers into fixed little-endian diagnostic slots.
// ------------------=
fn words(target: &mut [u64], bytes: &[u8]) {
    for (slot, chunk) in target.iter_mut().zip(bytes.chunks_exact(8)) {
        *slot = u64::from_le_bytes(chunk.try_into().unwrap());
    }
}

// ------------------------=
// FUNC: account_target
// DESC: Exposes stable non-secret control identifiers for read-only installed interaction verification.
// ------------------=
fn account_target(target: crate::ui::accounts::Target) -> (u64, u64) {
    use crate::ui::accounts::Target;
    match target {
        Target::None => (0, 0), Target::Users => (1, 0), Target::Groups => (2, 0),
        Target::New => (3, 0), Target::Back => (4, 0), Target::Row(index) => (5, index as u64),
        Target::Rename => (6, 0), Target::Enabled => (7, 0), Target::Password => (8, 0),
        Target::Delete => (9, 0), Target::Member(index) => (10, index as u64),
        Target::Field(index) => (11, index as u64), Target::Save => (12, 0),
        Target::Cancel => (13, 0), Target::Confirm => (14, 0), Target::ListUp => (15, 0),
        Target::ListDown => (16, 0), Target::DetailUp => (17, 0), Target::DetailDown => (18, 0),
        Target::Role => (19, 0), Target::RoleOption(administrator) => (20, administrator as u64),
    }
}

// ------------------------=
// FUNC: publish_accounts
// DESC: Publishes actual account control bounds and public identity state, never form values or credentials.
// ------------------=
fn publish_accounts(console: &ConsoleRuntime, generation: u64) {
    let mut data = [0u64; 768];
    data[0] = 0x494e464143435431;
    data[1] = 1;
    data[2] = generation;
    data[767] = generation;
    if console.mode == super::ConsoleMode::Settings && console.system_focus == 2 {
        let view = crate::ui::accounts::current();
        let layout = crate::ui::system_layout::SystemLayout::new(
            console.system.framebuffer_width, console.system.framebuffer_height);
        let geometry = layout.settings_window_geometry_for_section(console.settings_window, 2);
        let controls = crate::ui::accounts::layout(geometry.viewport, &view.state, &view.data, layout.scale());
        data[3] = 1;
        data[4] = view.state.tab as u64;
        data[5] = view.state.mode as u64;
        data[6] = view.state.feedback as u64;
        data[7] = view.data.administrator as u64;
        data[8] = view.data.users_len as u64;
        data[9] = view.data.groups_len as u64;
        if let Some(id) = view.state.selected { words(&mut data[10..12], &id); }
        data[12] = controls.count as u64;
        let (focus, index) = account_target(view.state.focus);
        data[13] = focus;
        data[14] = index;
        data[15] = view.data.available as u64;
        for (base, entries) in [(32, &view.data.users), (96, &view.data.groups)] {
            for (index, entry) in entries.iter().enumerate() {
                let at = base + index * 4;
                words(&mut data[at..at+2], &entry.id);
                data[at+2] = entry.enabled as u64 | ((entry.admin as u64) << 1) | ((entry.builtin as u64) << 2);
                data[at+3] = entry.members as u64;
            }
        }
        for (index, control) in controls.controls[..controls.count].iter().enumerate() {
            let at = 160 + index * 8;
            let (code, argument) = account_target(control.target);
            let rect = control.bounds.intersection(control.clip);
            data[at..at+8].copy_from_slice(&[code, argument, rect.x as u64, rect.y as u64,
                rect.width as u64, rect.height as u64, control.enabled as u64,
                (rect == control.bounds) as u64]);
        }
    }
    unsafe {
        let pointer = (&raw mut INFINITY_ACCOUNTS_DIAGNOSTIC_SNAPSHOT).cast::<u64>();
        core::ptr::write_volatile(pointer.add(2), generation | 1);
        for index in 0..768 {
            if index != 2 { core::ptr::write_volatile(pointer.add(index), data[index]); }
        }
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
        core::ptr::write_volatile(pointer.add(2), generation);
    }
}

// ------------------------=
// FUNC: publish
// DESC: Publishes bounded clock/input-completion state for an authorized debugger; no credentials or traffic keys are copied.
// ------------------=
pub(super) fn publish(console: &ConsoleRuntime) {
    let mut data = [0u64; 512];
    let mut pool = [0u64;256]; pool[0]=0x494e46504f4f4c31;pool[1]=1;
    let mut compute = [0u64; 256]; compute[0] = 0x494e46434f4d3131; compute[1] = 1;
    data[0] = 0x494e464449414731; data[1] = 1;
    data[3] = (!console.system.live_profile) as u64;
    data[4] = console.mode as u64; data[5] = console.installer_step as u64;
    data[6] = console.installer_focus as u64; data[7] = console.system_step as u64;
    data[8] = console.system_focus as u64;
    data[9] = (!console.current_user.is_zero()) as u64 | ((!console.current_session.is_zero()) as u64) << 1 | (console.settings_editing as u64) << 2 | (console.onboarding_validation_error as u64) << 3;
    data[11] = console.system.framebuffer_width as u64; data[12] = console.system.framebuffer_height as u64;
    data[13] = console.pointer_x as u64; data[14] = console.pointer_y as u64;
    data[15] = console.pointer_buttons as u64;
    if console.mode == super::ConsoleMode::Settings {
        let rect=crate::ui::system_layout::SystemLayout::new(console.system.framebuffer_width as usize,console.system.framebuffer_height as usize)
            .settings_window_geometry_for_section(console.settings_window,console.system_focus).window;
        pool[246]=rect.x as u64;pool[247]=rect.y as u64;
        pool[248]=rect.width as u64;pool[249]=rect.height as u64;
        pool[250]=console.settings_window_dragging as u64;
    }
    data[10] = crate::runtime::node_client::clock().unwrap_or(u64::MAX);
    // Non-secret editor acceptance only. Zero means unavailable; otherwise this
    // is length plus one, never buffer contents. Authentication is excluded.
    if matches!(console.mode, super::ConsoleMode::Console | super::ConsoleMode::Repair | super::ConsoleMode::AppLauncher)
        || (console.mode == super::ConsoleMode::Desktop && console.command_window.visible)
        || (console.mode == super::ConsoleMode::Settings && console.system_focus == 6 && console.settings_editing)
    {
        data[71] = console.command_length as u64 + 1;
    }
    if console.mode == super::ConsoleMode::Settings && console.system_focus == 7 && console.settings_editing {
        data[54] = console.command_length as u64;
        data[55] = console.node_input_lease.map(|lease| lease.expires_at).unwrap_or(0);
    }
    crate::runtime::with_runtime(|runtime| {
        let fixture=runtime.storage_fixture.observation;
        pool[3]=fixture.phase as u64;pool[4]=fixture.offset as u64;pool[5]=fixture.length as u64;
        words(&mut pool[6..8],&fixture.object);words(&mut pool[8..12],&fixture.hash);
        pool[12]=fixture.version;pool[13]=fixture.generation;
        pool[14]=runtime.storage_coordinator.completed;
        pool[15]=runtime.storage_coordinator.last_error.map(|e|e as u64+1).unwrap_or(0);
        pool[16]=runtime.storage_coordinator.last_read;
        pool[17]=runtime.storage_view.revision;
        let view=runtime.storage_view.snapshot;pool[18]=view.count as u64;pool[19]=view.selected as u64;
        pool[20]=view.capacity;pool[21]=view.eligible;pool[22]=view.reserved;pool[23]=view.nodes as u64;
        pool[24]=view.ready as u64;pool[25]=view.failed as u64;
        let transfer=runtime.storage_coordinator.active_transfer();
        pool[26]=transfer.0 as u64;pool[27]=transfer.1;pool[28]=transfer.2;
        pool[29]=transfer.5;pool[31]=fixture.error.map(|e|e as u64+1).unwrap_or(0);
        pool[30]=runtime.storage_coordinator.completed_read;
        pool[251]=runtime.storage_coordinator.read_error.map(|e|e as u64+1).unwrap_or(0);
        pool[252]=runtime.storage_metadata.last_request;
        pool[253]=runtime.storage_metadata.completed_request;
        pool[254]=runtime.storage_metadata.last_error.map(|e|e as u64+1).unwrap_or(0);
        let pool_events=runtime.storage_view.event_diagnostics();
        data[507]=pool_events.0 as u64;data[508]=pool_events.1;data[509]=pool_events.2;data[510]=pool_events.3;
        words(&mut pool[240..242],&transfer.3);words(&mut pool[242..246],&transfer.4);
        for (index,object) in view.objects.iter().enumerate().filter_map(|(i,o)|o.map(|o|(i,o))) {
            let at=32+index*16;words(&mut pool[at..at+2],&object.id);
            pool[at+2]=object.version;pool[at+3]=object.generation;pool[at+4]=object.bytes;
            pool[at+5]=object.desired as u64;pool[at+6]=object.verified as u64;pool[at+7]=object.offline as u64;
            pool[at+8]=object.stale as u64;pool[at+9]=object.corrupt as u64;pool[at+10]=object.healing as u64;
        }
        // Selected-object placement projection: read-only identities, no payloads.
        for (index, placement) in view.placements.iter().enumerate().filter_map(|(i,p)|p.map(|p|(i,p))) {
            let at=160+index*10;
            words(&mut pool[at..at+4],&placement.node);
            words(&mut pool[at+4..at+6],&placement.resource);
            words(&mut pool[at+6..at+8],&placement.device);
            pool[at+8]=placement.version;pool[at+9]=placement.state as u64;
        }
        if let Some(local) = runtime.nodes.local_id() { words(&mut data[16..20], &local.0); }
        data[20] = runtime.nodes.control_version(); data[21] = runtime.node_projection.version;
        data[22] = runtime.node_projection.stale as u64; data[23] = runtime.node_projection.gaps;
        data[24] = runtime.nodes.discovered_nodes().iter().flatten().count() as u64;
        data[25] = runtime.nodes.discovered_nodes().iter().flatten().filter(|node| matches!(node.trust, crate::runtime::node::types::TrustState::Trusted | crate::runtime::node::types::TrustState::Restricted)).count() as u64;
        data[26] = runtime.nodes.sessions().iter().flatten().filter(|session| session.state == crate::runtime::node::types::SessionState::Established).count() as u64;
        data[29] = runtime.nodes.configured_links().iter().flatten().count() as u64;
        data[30] = runtime.nodes.audit_records().iter().flatten().count() as u64;
        data[68] = runtime.node_transport.poll_calls;
        data[69] = runtime.node_transport.serviced_links;
        data[70] = runtime.node_transport.received_packets;
        data[72] = runtime.node_operator.last_submitted;
        data[91] = runtime.node_operator.last_detail_length as u64;
        words(&mut data[92..108], &runtime.node_operator.last_detail);
        data[108] = runtime.services.inspect(crate::runtime::service::SERVICE_REPLICA_STORAGE)
            .map(|service| service.state as u64 + 1).unwrap_or(0);
        data[109] = runtime.fabric_resources.entries().iter().flatten().count() as u64;
        data[489] = runtime.storage_operator.last_submitted;
        data[494] = runtime.storage_advertiser.completed.saturating_add(runtime.storage_coordinator.publication_completed());
        data[495] = runtime.storage_coordinator.publication_last_error().or(runtime.storage_advertiser.last_error).map(|e| e as u64).unwrap_or(0);
        data[496] = runtime.fabric_resources.entries().iter().flatten().filter(|r| r.online).count() as u64;
        if let Some(resource) = runtime.fabric_resources.entries().iter().flatten().next() {
            words(&mut data[497..499], &resource.id.0);
            words(&mut data[499..501], &resource.device);
            data[501] = resource.capacity; data[502] = resource.available;
            data[503] = resource.reserved; data[504] = resource.generation;
            data[505] = resource.sequence; data[506] = resource.expires;
        }
        if let Some(result) = runtime.storage_operator.last_completion {
            data[490] = result.request_id; data[491] = result.correlation_id; data[492] = result.causation_id;
            data[493] = result.result.err().map(|e| e as u64 + 2).unwrap_or(1);
        }
        if let Some(observation) = runtime.storage_last_observation {
            if let Ok(bytes) = observation.encode() { data[110] = 1; words(&mut data[111..128], &bytes); }
        }
        if let Some(completion) = runtime.node_operator.last_completion {
            data[73] = completion.request_id;
            data[74] = completion.correlation_id;
            data[75] = completion.causation_id;
            match completion.result {
                Ok(response) => { data[76] = 1; words(&mut data[77..87], &response.encode()); }
                Err(error) => data[76] = error as u64 + 1,
            }
        }
        if let Some(grant) = runtime.nodes.remote_grants().iter().flatten().max_by_key(|grant| grant.id) {
            data[87] = grant.id;
            data[88] = grant.revoked as u64;
            data[89] = grant.expires_at;
            data[90] = grant.operation as u64;
        }
        if let Some(peer) = console.selected_node_id {
            words(&mut data[32..36], &peer.0);
            if let Some((transaction, stage, expires, approvals, ended, site)) = runtime.node_transport.trust.lifecycle(peer) {
                data[56] = stage as u64 + 1; data[57] = approvals as u64; data[58] = expires;
                data[62] = ended; data[63] = site as u64; words(&mut data[64..68], &transaction);
            }
            data[59] = runtime.nodes.discovered_nodes().iter().flatten().find(|node| node.id == peer).map(|node| node.last_seen).unwrap_or(0);
            data[60] = runtime.node_transport.trust.last_error.map(|error| error as u64 + 1).unwrap_or(0);
            data[61] = runtime.node_transport.last_error.map(|error| error as u64 + 1).unwrap_or(0);
            if let Some(verification) = runtime.nodes.local_id().and_then(|local| runtime.node_transport.trust.verification(local, peer)) {
                data[36] = verification.pairing; data[37] = verification.code as u64;
                data[38] = verification.expires; data[39] = verification.state as u64;
                words(&mut data[40..44], &verification.fingerprint); words(&mut data[44..48], &verification.transaction);
            }
        }
        data[48] = runtime.network.connections.count() as u64;
        data[49] = runtime.capabilities.count() as u64;
        compute[3] = runtime.compute.task_count() as u64;
        compute[4] = runtime.compute_coordinator.task_count() as u64;
        compute[5] = runtime.remote_compute.active_count() as u64;
        compute[6] = runtime.execution.count() as u64;
        compute[7] = runtime.compute.notice_count() as u64;
        let caller = crate::runtime::execution::SecurityIdentity(console.current_session.0);
        let mut capability_slot = 0usize;
        for index in 0..runtime.capabilities.count() {
            let Some(capability) = runtime.capabilities.nth(index) else { continue; };
            if capability.holder != caller || !matches!(capability.kind,
                crate::runtime::capability::CapabilityType::ComputeUse |
                crate::runtime::capability::CapabilityType::ComputeCancel) { continue; }
            if capability.kind == crate::runtime::capability::CapabilityType::ComputeUse { compute[8] += 1; }
            if capability.kind == crate::runtime::capability::CapabilityType::ComputeCancel { compute[9] += 1; }
            if capability_slot < 4 {
                let at = 226 + capability_slot * 7;
                compute[at] = capability.id;
                compute[at + 1] = capability.kind as u64;
                compute[at + 2] = capability.target;
                compute[at + 3] = capability.rights as u64;
                compute[at + 4] = capability.expires_at.unwrap_or(0);
                compute[at + 5] = capability.revoked as u64;
                compute[at + 6] = capability.constraints;
                capability_slot += 1;
            }
        }
        for resource in runtime.fabric_resources.entries().iter().flatten() {
            let reserved = runtime.fabric_resources.reserved_for(resource.id, resource.generation).unwrap_or(0);
            match resource.kind {
                crate::runtime::fabric::resources::ResourceKind::Compute => { compute[10] += 1; compute[12] = compute[12].saturating_add(reserved); }
                crate::runtime::fabric::resources::ResourceKind::Memory => { compute[11] += 1; compute[13] = compute[13].saturating_add(reserved); }
                crate::runtime::fabric::resources::ResourceKind::Accelerator => compute[14] += 1,
                _ => (),
            }
        }
        for index in 0..runtime.compute.task_count().min(6) {
            let Some(task) = runtime.compute.task_nth(index) else { continue; };
            let at = 16 + index * 26;
            compute[at] = task.task_id; compute[at + 1] = task.epoch as u64;
            compute[at + 2] = task.state as u64; compute[at + 3] = task.error.map(|error| error as u64 + 1).unwrap_or(0);
            words(&mut compute[at + 4..at + 8], &task.node.0);
            words(&mut compute[at + 8..at + 10], &task.resource.0);
            compute[at + 10] = task.correlation_id; compute[at + 11] = task.workload_kind as u64;
            compute[at + 12] = task.locality as u64; compute[at + 13] = task.durability as u64;
            compute[at + 14] = task.privacy_local_only as u64; compute[at + 15] = task.deadline;
            compute[at + 16] = task.context.is_some() as u64; compute[at + 17] = task.accounting.reserved_cpu_units as u64;
            compute[at + 18] = task.accounting.reserved_memory_bytes; compute[at + 19] = task.accounting.used_cpu_ticks;
            compute[at + 20] = task.accounting.started_at; compute[at + 21] = task.accounting.finished_at;
            compute[at + 22] = task.accounting.restart_count as u64;
            words(&mut compute[at + 23..at + 25], &task.output_digest);
        }
        for index in 0..runtime.compute.notice_count().min(6) {
            let Some(notice) = runtime.compute.notice_nth(index) else { continue; };
            let at = 172 + index * 9;
            compute[at] = notice.sequence; compute[at + 1] = notice.task_id;
            compute[at + 2] = notice.epoch as u64; compute[at + 3] = notice.kind as u64;
            compute[at + 4] = notice.state as u64; words(&mut compute[at + 5..at + 9], &notice.node.0);
        }
        for (index, error) in runtime.node_links.errors.iter().enumerate() {
            data[50 + index] = error.map(|value| value as u64 + 1).unwrap_or(0);
        }
        data[488] = crate::runtime::INFINITY_NETWORK_SETTINGS_COMMIT
            .load(core::sync::atomic::Ordering::Acquire) as u64;
        for (index, node) in runtime.node_projection.nodes.iter().take(runtime.node_projection.node_count).enumerate() { words(&mut data[128 + index * 16..144 + index * 16], node); }
        for (index, domain) in runtime.node_projection.domains.iter().take(runtime.node_projection.domain_count).enumerate() { words(&mut data[384 + index * 13..397 + index * 13], domain); data[27] += domain[80] as u64; data[28] += (u64::from_le_bytes(domain[72..80].try_into().unwrap()) != 0) as u64; }
    });
    unsafe {
        let pointer = (&raw mut INFINITY_DIAGNOSTIC_SNAPSHOT).cast::<u64>();
        let generation = core::ptr::read_volatile(pointer.add(2)).wrapping_add(2) & !1;
        publish_settings(console, generation);
        publish_accounts(console, generation);
        publish_navigator(console, generation);
        publish_ai_widget(console, generation);
        core::ptr::write_volatile(pointer.add(2), generation | 1);
        data[2] = generation; data[511] = generation;
        for index in 0..512 { if index != 2 { core::ptr::write_volatile(pointer.add(index), data[index]); } }
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
        core::ptr::write_volatile(pointer.add(2), generation);
        let pool_pointer=(&raw mut INFINITY_POOL_DIAGNOSTIC_SNAPSHOT).cast::<u64>();
        core::ptr::write_volatile(pool_pointer.add(2),generation|1);pool[2]=generation;pool[255]=generation;
        for index in 0..256 {if index!=2 {core::ptr::write_volatile(pool_pointer.add(index),pool[index]);}}
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
        core::ptr::write_volatile(pool_pointer.add(2),generation);
        let compute_pointer=(&raw mut INFINITY_COMPUTE_DIAGNOSTIC_SNAPSHOT).cast::<u64>();
        core::ptr::write_volatile(compute_pointer.add(2),generation|1);compute[2]=generation;compute[255]=generation;
        for index in 0..256 {if index!=2 {core::ptr::write_volatile(compute_pointer.add(index),compute[index]);}}
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
        core::ptr::write_volatile(compute_pointer.add(2),generation);
    }
}
