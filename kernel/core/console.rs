#[path="console_command_terminal.rs"]
mod command_terminal_controller;
#[path="console_disk.rs"] mod console_disk;
#[path="console_shell_tools.rs"] mod shell_tools;
#[path="console_session_actions.rs"] mod session_actions;
#[path="console_scroll_capture.rs"] mod scroll_capture;
#[path="console_utilities.rs"]
mod console_utilities;
#[path="console_terminal_edit.rs"]
mod console_terminal_edit;
#[path="console_log_follow.rs"]
mod console_log_follow;
#[path = "window_workflows.rs"]
mod window_workflows;
#[path = "file_preview_controller.rs"]
mod file_preview_controller;
#[path = "spatial_controller.rs"]
mod spatial_controller;
#[path = "minimized_shelf_controller.rs"]
mod minimized_shelf_controller;
#[path = "window_controls_controller.rs"]
mod window_controls_controller;
#[path = "desktop_widgets_controller.rs"]
mod desktop_widgets_controller;
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[path = "app_shortcuts_controller.rs"]
mod app_shortcuts_controller;
#[path = "console_clock.rs"]
mod console_clock;
#[path = "console_accounts.rs"]
mod console_accounts;
#[path = "console_accounts_cli.rs"]
mod console_accounts_cli;
#[cfg(all(target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
#[path = "console_ssh.rs"]
mod console_ssh;
#[path="console_ssh_client.rs"]
mod console_ssh_client;
#[path = "console_memory_editor.rs"]
mod console_memory_editor;
#[path = "installer_work.rs"]
mod installer_work;
#[path = "console_installation.rs"]
mod console_installation;
pub use console_installation::poll as poll_installer_work;
use crate::intent::{
    ConsoleMode, IntentContext, IntentRuntime, KnownOperationPolicy, OperationPolicy,
    ResolutionSource, SystemOperation,
};
use crate::storage::{
    DateTimeConfiguration, StorageDevice, StorageError, StorageManager, StorageProfile,
    StorageProvisioningPlan,
};
use crate::system::SystemSnapshot;
use crate::ui::app_launcher::{
    launcher_visible_count, launcher_visible_entry, DockAction, LauncherAction,
    DESKTOP_DOCK_ENTRIES,
};
use crate::ui::session_state::{
    DesktopResumeSurface, DesktopSessionLayout, LockedDesktopState, SessionIdleState,
    WindowPlacement,
};
use crate::ui::system_layout::{
    AiChatTarget, AppLauncherTarget, DesktopAppWindowState, DesktopAppWindowTarget, DesktopTarget,
    EditorDialogTarget, EditorScrollTarget, NetworkSettingsTarget, OnboardingTarget,
    SettingsAccentTarget, SettingsTarget, SettingsWindowState, SystemLayout, SystemMenuTarget,
};
use crate::ui::text_editor::{
    PendingDocumentAction, TextDocument, UnsavedDecision, UnsavedTransition,
};

const OUTPUT_ROWS: usize = 6;
const LINE_CAPACITY: usize = 96;
// Full ObjectId plus full peer NodeId and generation fences must fit without truncation.
const COMMAND_CAPACITY: usize = 512;

#[path = "console_diagnostics.rs"]
mod diagnostics;
#[path = "console_pool.rs"]
mod pool_commands;
#[path = "console_editor_tabs.rs"]
mod editor_tabs;
#[path = "console_editor.rs"]
mod editor_commands;
#[path = "console_editor_terminal.rs"]
mod editor_terminal_commands;
#[path = "console_menu_editor.rs"]
mod menu_editor_commands;
#[path = "console_generated_apps.rs"]
mod generated_app_commands;
#[path = "console_assistant.rs"]
mod assistant_commands;
#[path = "console_llm.rs"]
mod llm_commands;
#[path = "console_image.rs"]
mod console_image;
#[path = "console_automation.rs"]
mod automation_commands;
#[path = "console_task_automation.rs"]
mod console_task_automation;
#[path = "console_remote.rs"]
mod remote_commands;
pub use remote_commands::poll_ssh_commands;
#[path = "console_source.rs"]
mod source_commands;
#[path = "console_python_libraries.rs"]
mod python_libraries;
#[cfg(all(any(feature="native-compiler",feature="native-python"),target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
#[path="console_python_network.rs"]
mod native_network;
#[cfg(all(feature="native-compiler",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
#[path="console_compile.rs"]
mod compiler_commands;
#[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
#[path="console_python.rs"]
mod python_commands;
#[path = "console_enterprise.rs"]
mod enterprise_commands;
#[path="../ui/clipboard_menu.rs"]
pub(crate) mod clipboard_menu;
#[cfg(feature="native-browser")]
#[path="browser_controller.rs"]
mod browser_controller;

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditorDialog {
    None,
    SaveAs,
    Open,
    Unsaved,
    TaskScript,
    TerminalOpen,
    BrowserSave,
    TerminalSave,
}

impl EditorDialog {
    // ------------------------=
    // FUNC: saves_file
    // DESC: Identifies requests for a destination filename.
    // ------------------=
    fn saves_file(self) -> bool { matches!(self, Self::SaveAs | Self::BrowserSave | Self::TerminalSave) }
    // ------------------------=
    // FUNC: opens_file
    // DESC: Identifies requests to open an existing file.
    // ------------------=
    fn opens_file(self) -> bool { matches!(self, Self::Open | Self::TaskScript | Self::TerminalOpen) }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DesktopAppKind {
    None,
    TextEditor,
    CommandWindow,
    TaskManager,
    Browser,
}

#[derive(Clone, Copy)]
struct TimeZoneChoice {
    id: u16,
    offset_minutes: i16,
    longitude_degrees: i16,
    label: &'static [u8],
}

const TIME_ZONES: [TimeZoneChoice; 11] = [
    TimeZoneChoice {
        id: 1,
        offset_minutes: -480,
        longitude_degrees: -122,
        label: b"UTC-08:00  Pacific",
    },
    TimeZoneChoice {
        id: 2,
        offset_minutes: -420,
        longitude_degrees: -111,
        label: b"UTC-07:00  Mountain",
    },
    TimeZoneChoice {
        id: 3,
        offset_minutes: -360,
        longitude_degrees: -95,
        label: b"UTC-06:00  Central",
    },
    TimeZoneChoice {
        id: 4,
        offset_minutes: -300,
        longitude_degrees: -74,
        label: b"UTC-05:00  Eastern",
    },
    TimeZoneChoice {
        id: 5,
        offset_minutes: -240,
        longitude_degrees: -63,
        label: b"UTC-04:00  Atlantic",
    },
    TimeZoneChoice {
        id: 6,
        offset_minutes: 0,
        longitude_degrees: 0,
        label: b"UTC+00:00  Universal",
    },
    TimeZoneChoice {
        id: 7,
        offset_minutes: 60,
        longitude_degrees: 10,
        label: b"UTC+01:00  Central Europe",
    },
    TimeZoneChoice {
        id: 8,
        offset_minutes: 330,
        longitude_degrees: 78,
        label: b"UTC+05:30  India",
    },
    TimeZoneChoice {
        id: 9,
        offset_minutes: 480,
        longitude_degrees: 104,
        label: b"UTC+08:00  Singapore",
    },
    TimeZoneChoice {
        id: 10,
        offset_minutes: 540,
        longitude_degrees: 139,
        label: b"UTC+09:00  Japan",
    },
    TimeZoneChoice {
        id: 11,
        offset_minutes: 600,
        longitude_degrees: 151,
        label: b"UTC+10:00  Eastern Australia",
    },
];

// ------------------------=
// FUNC: time_zone_index
// DESC: Selects the closest supported typed time-zone projection for a firmware UTC offset.
// ------------------=
fn time_zone_index(offset_minutes: i16) -> usize {
    let mut selected = 0usize;
    let mut distance = i32::MAX;
    for (index, zone) in TIME_ZONES.iter().enumerate() {
        let candidate = (zone.offset_minutes as i32 - offset_minutes as i32).abs();
        if candidate < distance {
            selected = index;
            distance = candidate;
        }
    }
    selected
}

// ------------------------=
// FUNC: wrap_installer_value
// DESC: Moves a bounded installer value by one step with deterministic wraparound.
// ------------------=
fn wrap_installer_value(value: i32, minimum: i32, maximum: i32, reverse: bool) -> i32 {
    if reverse {
        if value <= minimum {
            maximum
        } else {
            value - 1
        }
    } else if value >= maximum {
        minimum
    } else {
        value + 1
    }
}

// ------------------------=
// FUNC: parse_ipv4
// DESC: Parses one canonical dotted IPv4 value into its typed address representation.
// ------------------=
fn parse_ipv4(input: &[u8]) -> Option<[u8; 4]> {
    let mut result = [0u8; 4];
    let mut part = 0usize;
    let mut value = 0u16;
    let mut digits = 0usize;
    for byte in input.iter().copied().chain(core::iter::once(b'.')) {
        if byte == b'.' {
            if digits == 0 || part >= result.len() || value > 255 {
                return None;
            }
            result[part] = value as u8;
            part += 1;
            value = 0;
            digits = 0;
        } else if byte.is_ascii_digit() {
            value = value
                .saturating_mul(10)
                .saturating_add((byte - b'0') as u16);
            digits += 1;
            if digits > 3 || value > 255 {
                return None;
            }
        } else {
            return None;
        }
    }
    (part == 4).then_some(result)
}

// ------------------------=
// FUNC: parse_bounded_number
// DESC: Parses an unsigned decimal settings value while enforcing its semantic upper bound.
// ------------------=
fn parse_bounded_number(input: &[u8], maximum: u32) -> Option<u32> {
    if input.is_empty() {
        return None;
    }
    let mut value = 0u32;
    for byte in input.iter().copied() {
        if !byte.is_ascii_digit() {
            return None;
        }
        value = value.checked_mul(10)?.checked_add((byte - b'0') as u32)?;
    }
    (value <= maximum).then_some(value)
}

#[derive(Clone, Copy)]
pub enum ConsoleKey {
    Shortcut(u8),
    SelectMove(i8),
    Character(u8),
    Backspace,
    Enter,
    Escape,
    Tab(bool),
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    Delete,
    Help,
}

// ------------------------=
// FUNC: text_edit_key
// DESC: Converts kernel input events into the UI-owned text editing contract.
// ------------------=
fn text_edit_key(key: ConsoleKey) -> Option<crate::ui::text_input::TextEditKey> {
    use crate::ui::text_input::TextEditKey;
    match key {
        ConsoleKey::Character(value) => Some(TextEditKey::Character(value)),
        ConsoleKey::Backspace => Some(TextEditKey::Backspace),
        ConsoleKey::Delete => Some(TextEditKey::Delete),
        ConsoleKey::Left => Some(TextEditKey::Left),
        ConsoleKey::Right => Some(TextEditKey::Right),
        ConsoleKey::Home => Some(TextEditKey::Home),
        ConsoleKey::End => Some(TextEditKey::End),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum InstallerStep {
    Welcome,
    Hierarchy,
    Discovery,
    Details,
    DateTime,
    Preview,
    Confirm,
    Provisioning,
    Complete,
    Failed,
    Help,
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[path = "geturl.rs"]
mod geturl;
#[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
#[path="weather.rs"]
pub(crate) mod weather;

struct ConsoleOutput {
    remote: Option<crate::runtime::console_execution::Outcome>,
    lines: [[u8; LINE_CAPACITY]; OUTPUT_ROWS],
    lengths: [usize; OUTPUT_ROWS],
    count: usize,
}

impl ConsoleOutput {
    // ------------------------=
    // FUNC: fail
    // DESC: Preserves a typed nonzero command status for remote callers without interpreting output text.
    // ------------------=
    fn fail(&mut self, diagnostic: crate::runtime::console_execution::Diagnostic) {
        if let Some(output) = self.remote.as_mut() {
            let failure = crate::runtime::console_execution::Outcome::failure(diagnostic);
            output.status = failure.status;
            output.diagnostic = diagnostic;
        }
    }
    // ------------------------=
    // FUNC: write_hex
    // DESC: Formats a bounded public identifier for human inspection without using prose as a machine interface.
    // ------------------=
    fn write_hex(&mut self, label: &[u8], bytes: &[u8]) {
        let mut encoded = [0; 64];
        let length = bytes.len().min(32);
        for index in 0..length { encoded[index * 2] = b"0123456789abcdef"[(bytes[index] >> 4) as usize]; encoded[index * 2 + 1] = b"0123456789abcdef"[(bytes[index] & 15) as usize]; }
        self.write_segments(&[label, &encoded[..length * 2]]);
    }
    // ------------------------=
    // FUNC: new
    // DESC: Creates and initializes a new instance.
    // ------------------=
    const fn new() -> Self {
        Self {
            remote: None,
            lines: [[0; LINE_CAPACITY]; OUTPUT_ROWS],
            lengths: [0; OUTPUT_ROWS],
            count: 0,
        }
    }

    // ------------------------=
    // FUNC: clear
    // DESC: Implements the clear operation.
    // ------------------=
    fn clear(&mut self) {
        if let Some(output)=self.remote.as_mut(){output.stdout.write(b"\x1b[2J\x1b[H");}
        self.lines = [[0; LINE_CAPACITY]; OUTPUT_ROWS];
        self.lengths = [0; OUTPUT_ROWS];
        self.count = 0;
    }

    // ------------------------=
    // FUNC: write_line
    // DESC: Writes or updates write line data.
    // ------------------=
    fn write_line(&mut self, line: &[u8]) {
        if let Some(output) = self.remote.as_mut() {
            output.stdout.write_line(line);
            return;
        }
        crate::ui::command_terminal::output(line);
        if !line.is_empty(){crate::ui::editor_chrome::terminal::mutate(|state|{if state.line_open{state.append(b"\n");}state.append(line);state.append(b"\n");});}
        if self.count == OUTPUT_ROWS {
            for row in 1..OUTPUT_ROWS {
                self.lines[row - 1] = self.lines[row];
                self.lengths[row - 1] = self.lengths[row];
            }
            self.count -= 1;
        }
        let length = line.len().min(LINE_CAPACITY);
        self.lines[self.count][..length].copy_from_slice(&line[..length]);
        self.lengths[self.count] = length;
        self.count += 1;
        crate::output_text(line);
        crate::output_text(b"\n");
    }

    // ------------------------=
    // FUNC: finish_command
    // DESC: Separates a completed command on its actual output stream, preserving native stderr diagnostics.
    // ------------------=
    fn finish_command(&mut self) {
        if let Some(output)=self.remote.as_mut(){output.finish_command();}
        else{self.write_line(b"");}
    }

    // ------------------------=
    // FUNC: write_segments
    // DESC: Writes or updates write segments data.
    // ------------------=
    fn write_segments(&mut self, segments: &[&[u8]]) {
        let mut line = [0u8; 1024];
        let mut length = 0;
        for segment in segments {
            let copied = segment.len().min(line.len() - length);
            line[length..length + copied].copy_from_slice(&segment[..copied]);
            length += copied;
            if length == line.len() {
                break;
            }
        }
        self.write_line(&line[..length]);
    }

    // ------------------------=
    // FUNC: write_number
    // DESC: Writes or updates write number data.
    // ------------------=
    fn write_number(&mut self, label: &[u8], value: u64) {
        let mut digits = [0u8; 20];
        let mut cursor = digits.len();
        let mut remaining = value;
        loop {
            cursor -= 1;
            digits[cursor] = b'0' + (remaining % 10) as u8;
            remaining /= 10;
            if remaining == 0 {
                break;
            }
        }
        self.write_segments(&[label, &digits[cursor..]]);
    }

    // ------------------------=
    // FUNC: write_number_suffix
    // DESC: Writes a labeled integer followed by a short unit or qualifier.
    // ------------------=
    fn write_number_suffix(&mut self, label: &[u8], value: u64, suffix: &[u8]) {
        let mut digits = [0u8; 20];
        let mut cursor = digits.len();
        let mut remaining = value;
        loop {
            cursor -= 1;
            digits[cursor] = b'0' + (remaining % 10) as u8;
            remaining /= 10;
            if remaining == 0 {
                break;
            }
        }
        self.write_segments(&[label, &digits[cursor..], suffix]);
    }

    // ------------------------=
    // FUNC: write_date_time
    // DESC: Renders one validated local installer date and time without allocating memory.
    // ------------------=
    fn write_date_time(&mut self, label: &[u8], value: DateTimeConfiguration) {
        let mut text = *b"0000-00-00 00:00";
        text[0] = b'0' + ((value.year / 1000) % 10) as u8;
        text[1] = b'0' + ((value.year / 100) % 10) as u8;
        text[2] = b'0' + ((value.year / 10) % 10) as u8;
        text[3] = b'0' + (value.year % 10) as u8;
        text[5] = b'0' + value.month / 10;
        text[6] = b'0' + value.month % 10;
        text[8] = b'0' + value.day / 10;
        text[9] = b'0' + value.day % 10;
        text[11] = b'0' + value.hour / 10;
        text[12] = b'0' + value.hour % 10;
        text[14] = b'0' + value.minute / 10;
        text[15] = b'0' + value.minute % 10;
        self.write_segments(&[label, &text]);
    }
}

struct ConsoleRuntime {
    bluetooth: crate::drivers::bluetooth::Host,
    spatial: spatial_controller::Controller,
    mode: ConsoleMode,
    output: ConsoleOutput,
    command: [u8; COMMAND_CAPACITY],
    command_length: usize,
    command_cursor: usize,
    command_history: infinity_enterprise_core::History,
    shell_path: crate::runtime::object_navigation::ByteText<240>,
    llm_reply: Option<crate::runtime::ai::text_request::PendingReply>,
    llm_delivered_turn: Option<u64>,
    source_context_key: Option<([u8;16],[u8;16],u64,bool)>,
    source_context_cache: Option<crate::runtime::ai::source_intent::Context>,
    remote_llm_delivered: Option<u64>,
    remote_history_clear: bool,
    remote_exit: bool,
    remote_dimensions:Option<(usize,usize)>,
    remote_model:Option<crate::runtime::ai::types::ModelId>,
    workplace_session: [u8;16],
    workplace_result: [u64;8],
    caret_visible: bool,
    intent: IntentRuntime,
    language_session: crate::runtime::console_language::ConsoleSession,
    navigation_context: crate::runtime::object_navigation::ConsoleNavigationContext,
    system: SystemSnapshot,
    pointer_x: i32,
    pointer_y: i32,
    pointer_x_remainder: i32,
    preference_pointer_remainder: [i32; 2],
    pointer_y_remainder: i32,
    pointer_pressed: bool,
    pointer_buttons: u8,
    continuous_motion_frames: crate::ui::platform::MotionFrameCoalescer,
    presenting_fast_motion_frame: bool,
    installer_step: InstallerStep,
    installer_work: installer_work::Work,
    installer_return_step: InstallerStep,
    storage_device: Option<StorageDevice>,
    storage_plan: Option<StorageProvisioningPlan>,
    installer_error: Option<StorageError>,
    installer_focus: usize,
    installer_choice: usize,
    installer_date_time: DateTimeConfiguration,
    installer_date_time_part: usize,
    system_step: usize,
    system_focus: usize,
    ai_chat_focus: usize,
    shell_menu: usize,
    onboarding_machine: [u8; 48],
    onboarding_machine_length: usize,
    onboarding_handle: [u8; 48],
    onboarding_handle_length: usize,
    onboarding_name: [u8; 48],
    onboarding_name_length: usize,
    confirmation: [u8; 72],
    confirmation_length: usize,
    confirmation_cursor: usize,
    onboarding_secret: [u8; 72],
    onboarding_secret_length: usize,
    current_user: crate::runtime::identity::StableId,
    current_session: crate::runtime::identity::StableId,
    voice_autostart_after_ns: u64,
    login_welcome: u8,
    login_welcome_deadline: u64,
    login_welcome_retry_ns: u64,
    login_welcome_request: u64,
    ai_chat_scroll_grab: Option<i32>,
    authentication_success: crate::ui::authentication_motion::Timeline,
    authentication_tick_ns: Option<u64>,
    authentication_restore_locked_layout: bool,
    settings_editing: bool,
    accounts: crate::ui::accounts::State,
    accounts_secrets: console_accounts::Secrets,
    account_password: console_accounts_cli::PasswordEntry,
    ssh_terminal: console_ssh_client::Terminal,
    log_reader: console_log_follow::LogReader,
    selected_node_id: Option<crate::runtime::node::types::NodeId>,
    node_input_lease: Option<crate::ui::trusted::SecureInputLease>,
    node_policy_offset: usize,
    settings_window: SettingsWindowState,
    display_modes:crate::install_boot::DisplayModes,
    settings_open: bool,
    title_clicks: window_workflows::TitleClicks,
    shell_return_mode: ConsoleMode,
    shell_return_focus: usize,
    pool_view_revision: u64,
    settings_window_dragging: bool,
    settings_window_resizing: Option<usize>,
    settings_window_drag_offset_x: i32,
    settings_window_drag_offset_y: i32,
    settings_accent_dirty: bool,
    settings_primary_dirty: bool,
    settings_effects_dirty: bool,
    settings_effect_dragging: Option<usize>,
    personalization_drag: Option<(bool, usize, [u8;8], [u8;4])>,
    settings_timeout_dragging: bool,
    settings_scroll_dragging: bool,
    settings_scroll_grab_offset: i32,
    settings_scroll_target: usize,
    launcher_scroll_dragging: bool,
    launcher_tick_ns: Option<u64>,
    launcher_scroll_grab_offset: i32,
    onboarding_validation_error: bool,
    home_window_x: i32,
    home_window_y: i32,
    home_window_width: i32,
    home_window_height: i32,
    home_window_visible: bool,
    home_window_maximized: bool,
    home_window_restore_x: i32,
    home_window_restore_y: i32,
    home_window_restore_width: i32,
    home_window_restore_height: i32,
    home_window_dragging: bool,
    navigator_rail_drag:Option<(crate::ui::scroll_capture::FileRail,i32)>,
    home_window_resizing: Option<usize>,
    home_window_drag_offset_x: i32,
    home_window_drag_offset_y: i32,
    home_location: usize,
    home_previous_location: usize,
    home_selected_item: Option<usize>,
    home_dragging_item: Option<usize>,
    home_drag_from_desktop: bool,
    trash_grab: Option<(i32,i32,i32,i32,bool)>,
    desktop_file_drag: bool,
    trash_drag_source: Option<crate::ui::file_preview::DesktopFile>,
    home_drag_origin_x: i32,
    home_drag_origin_y: i32,
    home_drag_moved: bool,
    desktop_items: u8,
    desktop_item_positions: [[i32; 2]; 7],
    home_note_location: usize,
    home_note_previous_location: usize,
    home_clipboard_note: bool,
    desktop_clock: DateTimeConfiguration,
    clock_receipt: Option<crate::runtime::ai::clock::Receipt>,
    desktop_app: DesktopAppKind,
    command_window_suspended: bool,
    app_window_x: i32,
    app_window_y: i32,
    app_window_width: i32,
    app_window_height: i32,
    app_window_maximized: bool,
    app_window_restore_x: i32,
    app_window_restore_y: i32,
    app_window_restore_width: i32,
    app_window_restore_height: i32,
    app_window_dragging: bool,
    app_window_resizing: Option<usize>,
    app_window_drag_offset_x: i32,
    app_window_drag_offset_y: i32,
    editor_tab: usize,
    editor_tab_mask: u8,
    editor_document: TextDocument,
    editor_tools: crate::ui::editor_tools::Presentation,
    assistant_session: crate::runtime::identity::StableId,
    editor_document_path: [u8; crate::ui::text_editor::DOCUMENT_PATH_CAPACITY],
    editor_document_path_length: usize,
    editor_memory_revision: crate::storage::editor_objects::MemoryRevision,
    editor_document_name: [u8; crate::ui::text_editor::DOCUMENT_NAME_CAPACITY],
    editor_document_name_length: usize,
    editor_dialog: EditorDialog,
    editor_pending_action: PendingDocumentAction,
    editor_picker: crate::ui::object_picker::Picker,
    editor_scroll_row: usize,
    editor_scroll_dragging: bool,
    editor_selection_dragging: bool,
    editor_selection_anchor: usize,
    editor_scroll_grab_offset: i32,
    editor_window: DesktopAppWindowState,
    command_window: DesktopAppWindowState,
    authored_host: Option<(DesktopAppWindowState, bool)>,
    task_manager_window: DesktopAppWindowState,
    browser_window: DesktopAppWindowState,
    task_manager_selected: usize,
    task_manager_scroll: usize,
    session_idle: SessionIdleState,
    locked_desktop_layout: LockedDesktopState,
}

#[path="settings_choice_input.rs"]
mod settings_choice_input;

impl ConsoleRuntime {
    // ------------------------=
    // FUNC: new
    // DESC: Creates and initializes a new instance.
    // ------------------=
    fn new(system: SystemSnapshot) -> Self {
        crate::runtime::with_runtime(|runtime| runtime.console_environment = crate::runtime::console_execution::Environment {
            architecture: system.architecture, ready_devices: system.ready_device_count() as u8 });
        console_clock::load_settings();
        let installer_date_time = firmware_date_time(system.firmware_runtime_services);
        let installer_choice = time_zone_index(installer_date_time.utc_offset_minutes);
        Self {
            mode: ConsoleMode::Startup,
            bluetooth: crate::drivers::bluetooth::Host::new(),
            spatial: spatial_controller::Controller::new(),
            output: ConsoleOutput::new(),
            command: [0; COMMAND_CAPACITY],
            command_length: 0,
            command_cursor: 0,
            command_history: infinity_enterprise_core::History::new(),
            shell_path: shell_tools::default_path(),
            llm_reply: None,
            llm_delivered_turn: None,
            source_context_key: None,
            source_context_cache: None,
            remote_llm_delivered: None,
            remote_history_clear: false,
            remote_exit: false,
            remote_dimensions:None,
            remote_model:None,
            workplace_session: [0;16],
            workplace_result: [0;8],
            caret_visible: true,
            intent: IntentRuntime::new(),
            language_session: crate::runtime::console_language::ConsoleSession::new(),
            navigation_context: crate::runtime::object_navigation::ConsoleNavigationContext::new(
                1,
                0,
                b"/home/default",
            )
            .unwrap(),
            system,
            pointer_x: 500,
            pointer_y: 500,
            pointer_x_remainder: 0,
            preference_pointer_remainder: [0; 2],
            pointer_y_remainder: 0,
            pointer_pressed: false,
            pointer_buttons: 0,
            continuous_motion_frames: crate::ui::platform::MotionFrameCoalescer::new(),
            presenting_fast_motion_frame: false,
            installer_step: InstallerStep::Welcome,
            installer_work: installer_work::Work::Idle,
            installer_return_step: InstallerStep::Welcome,
            storage_device: None,
            storage_plan: None,
            installer_error: None,
            installer_focus: 1,
            installer_choice,
            installer_date_time,
            installer_date_time_part: 0,
            system_step: 0,
            system_focus: 1,
            ai_chat_focus: 0,
            shell_menu: 0,
            onboarding_machine: [0; 48],
            onboarding_machine_length: 0,
            onboarding_handle: [0; 48],
            onboarding_handle_length: 0,
            onboarding_name: [0; 48],
            onboarding_name_length: 0,
            confirmation: [0; 72],
            confirmation_length: 0,
            confirmation_cursor: 0,
            onboarding_secret: [0; 72],
            onboarding_secret_length: 0,
            current_user: crate::runtime::identity::StableId::zero(),
            current_session: crate::runtime::identity::StableId::zero(),
            voice_autostart_after_ns: 0,
            login_welcome: 0,
            login_welcome_deadline: 0,
            login_welcome_retry_ns: 0,
            login_welcome_request: 0,
            ai_chat_scroll_grab: None,
            authentication_success: crate::ui::authentication_motion::Timeline::new(),
            authentication_tick_ns: None,
            authentication_restore_locked_layout: false,
            settings_editing: false,
            accounts: crate::ui::accounts::State::new(),
            accounts_secrets: console_accounts::Secrets::new(),
            account_password: console_accounts_cli::PasswordEntry::new(),
            ssh_terminal: console_ssh_client::Terminal::new(),
            log_reader: console_log_follow::LogReader::new(),
            selected_node_id: None,
            node_input_lease: None,
            node_policy_offset: 0,
            pool_view_revision: 0,
            display_modes:crate::install_boot::DisplayModes::empty(),
            settings_open: false,
            title_clicks: window_workflows::TitleClicks::new(),
            shell_return_mode: ConsoleMode::Desktop,
            shell_return_focus: 0,
            settings_window: SettingsWindowState {
                x: 160,
                y: 210,
                width: 680,
                height: 620,
                maximized: false,
                expanded_row: None,
                scroll_offset: 0,
                control_focus: 0,
                row_count: 8,
            },
            settings_window_dragging: false,
            settings_window_resizing: None,
            settings_window_drag_offset_x: 0,
            settings_window_drag_offset_y: 0,
            settings_accent_dirty: false,
            settings_primary_dirty: false,
            settings_effects_dirty: false,
            settings_effect_dragging: None,
            personalization_drag: None,
            settings_timeout_dragging: false,
            settings_scroll_dragging: false,
            settings_scroll_grab_offset: 0,
            settings_scroll_target: 0,
            launcher_scroll_dragging: false,
            launcher_tick_ns: None,
            launcher_scroll_grab_offset: 0,
            onboarding_validation_error: false,
            home_window_x: 110,
            home_window_y: 150,
            home_window_width: 780,
            home_window_height: 660,
            home_window_visible: false,
            home_window_maximized: false,
            home_window_restore_x: 110,
            home_window_restore_y: 150,
            home_window_restore_width: 780,
            home_window_restore_height: 660,
            home_window_dragging: false,
            navigator_rail_drag:None,
            home_window_resizing: None,
            home_window_drag_offset_x: 0,
            home_window_drag_offset_y: 0,
            home_location: 0,
            home_previous_location: 0,
            home_selected_item: None,
            home_dragging_item: None,
            home_drag_from_desktop: false,
            trash_grab: None,
            desktop_file_drag: false,
            trash_drag_source: None,
            home_drag_origin_x: 0,
            home_drag_origin_y: 0,
            home_drag_moved: false,
            desktop_items: 0,
            desktop_item_positions: [
                [70, 150],
                [140, 150],
                [210, 150],
                [280, 150],
                [350, 150],
                [420, 150],
                [490, 150],
            ],
            home_note_location: 0,
            home_note_previous_location: 0,
            home_clipboard_note: false,
            desktop_clock: installer_date_time,
            clock_receipt: None,
            desktop_app: DesktopAppKind::None,
            command_window_suspended: false,
            app_window_x: 190,
            app_window_y: 160,
            app_window_width: 600,
            app_window_height: 620,
            app_window_maximized: false,
            app_window_restore_x: 190,
            app_window_restore_y: 160,
            app_window_restore_width: 600,
            app_window_restore_height: 620,
            app_window_dragging: false,
            app_window_resizing: None,
            app_window_drag_offset_x: 0,
            app_window_drag_offset_y: 0,
            editor_tab:0, editor_tab_mask:1,
            editor_document: TextDocument::new(),
            editor_tools: crate::ui::editor_tools::Presentation::new(),
            assistant_session: crate::runtime::identity::StableId::zero(),
            editor_document_path: [0; crate::ui::text_editor::DOCUMENT_PATH_CAPACITY],
            editor_document_path_length: 0,
            editor_memory_revision: None,
            editor_document_name: [0; crate::ui::text_editor::DOCUMENT_NAME_CAPACITY],
            editor_document_name_length: 0,
            editor_dialog: EditorDialog::None,
            editor_pending_action: PendingDocumentAction::None,
            editor_picker: crate::ui::object_picker::Picker::new(),
            editor_scroll_row: 0,
            editor_scroll_dragging: false,
            editor_selection_dragging: false,
            editor_selection_anchor: 0,
            editor_scroll_grab_offset: 0,
            editor_window: crate::ui::editor_chrome::default_window(system.framebuffer_width,system.framebuffer_height),
            command_window: DesktopAppWindowState::new(240, 210, 600, 620),
            authored_host: None,
            task_manager_window: DesktopAppWindowState::new(160, 140, 760, 650),
            browser_window: crate::ui::system_layout::default_browser_window(
                system.framebuffer_width,
                system.framebuffer_height,
            ),
            task_manager_selected: 0,
            task_manager_scroll: 0,
            session_idle: SessionIdleState::new(),
            locked_desktop_layout: LockedDesktopState::new(),
        }
    }

    // ------------------------=
    // FUNC: context
    // DESC: Implements the context operation.
    // ------------------=
    fn context(&self) -> IntentContext {
        IntentContext {
            console_mode: self.mode,
            architecture: core::str::from_utf8(self.system.architecture).unwrap_or("unknown"),
            known_devices: self.system.devices.len(),
            environment: "boot-console",
        }
    }

    // ------------------------=
    // FUNC: reset_input
    // DESC: Implements the reset input operation.
    // ------------------=
    fn reset_input(&mut self) {
        self.command = [0; COMMAND_CAPACITY];
        self.command_length = 0;
        self.command_cursor = 0;
    }

    // ------------------------=
    // FUNC: text_input_focused
    // DESC: Reports whether the current native surface owns an editable text caret.
    // ------------------=
    fn text_input_focused(&self) -> bool {
        if self.ai_chat_composer_focused() { return true; }
        if self.assistant_owner().and_then(|(id,_)|crate::ui::app_assistant::input_caret(id)).is_some() {return true;}
        match self.mode {
            ConsoleMode::Onboarding => {
                (1..=4).contains(&self.system_step) && self.system_focus == 1 || self.system_step == 4 && self.system_focus == 2
            }
            ConsoleMode::Authentication | ConsoleMode::Locked => self.system_focus == 1,
            ConsoleMode::AppLauncher => self.system_focus == 0,
            ConsoleMode::Settings => self.settings_editing,
            ConsoleMode::Desktop => {
                self.ai_chat_focus == 2
                    || self.desktop_app == DesktopAppKind::CommandWindow
                    || self.desktop_app == DesktopAppKind::TextEditor
                    || self.editor_dialog.saves_file()
                    || crate::runtime::with_runtime(|runtime| {
                        runtime
                            .file_navigator
                            .map(|state| state.location_editing || state.rename_editing || state.paste_to_editing)
                    })
                    .flatten()
                    .unwrap_or(false)
            }
            ConsoleMode::Console | ConsoleMode::Repair | ConsoleMode::Startup => true,
            _ => false,
        }
    }

    // ------------------------=
    // FUNC: pointer_over_text_input
    // DESC: Resolves text-hover affordance from the same typed hit geometry used for activation.
    // ------------------=
    fn pointer_over_text_input(&self) -> bool {
        let layout = SystemLayout::new(
            self.system.framebuffer_width,
            self.system.framebuffer_height,
        );
        if let Some((id,window))=self.assistant_owner() {
            if crate::ui::app_assistant::expanded(id) {
                let g=crate::ui::app_assistant::geometry_for_owner(id,window,self.system.framebuffer_width,layout.scale(),true);
                let p=crate::ui::geometry::Point{x:self.system.framebuffer_width as i32*self.pointer_x/1000,y:self.system.framebuffer_height as i32*self.pointer_y/1000};
                if g.panel.contains(p) {return g.composer.contains(p);}
            }
        }
        match self.mode {
            ConsoleMode::Onboarding => matches!(
                layout.onboarding_target(self.system_step, self.pointer_x, self.pointer_y),
                Some(OnboardingTarget::Input | OnboardingTarget::Confirmation)
            ),
            ConsoleMode::Authentication | ConsoleMode::Locked => {
                layout.authentication_target(self.pointer_x, self.pointer_y) == Some(1)
            }
            ConsoleMode::AppLauncher => matches!(
                layout.app_launcher_target(
                    self.pointer_x,
                    self.pointer_y,
                    launcher_visible_count(&self.command[..self.command_length])
                ),
                AppLauncherTarget::Search
            ),
            ConsoleMode::Desktop => {
                let (enabled,minimized) = crate::runtime::ai::with_ai_runtime(|runtime| (runtime.chat.enabled(),runtime.chat.minimized()));
                if enabled
                    && matches!(
                        layout.ai_chat_target(self.pointer_x, self.pointer_y, minimized),
                        Some(AiChatTarget::Composer)
                    )
                {
                    return true;
                }
                if self.home_window_visible
                    && matches!(
                        self.desktop_target(layout),
                        Some(DesktopTarget::HomeLocation)
                    )
                {
                    return true;
                }
                if self.editor_dialog.saves_file() {
                    return matches!(
                        layout.desktop_editor_dialog_target(
                            self.pointer_x,
                            self.pointer_y,
                            self.app_window_x,
                            self.app_window_y,
                            self.app_window_width,
                            self.app_window_height,
                            self.app_window_maximized,
                            false,
                            0,
                        ),
                        Some(EditorDialogTarget::NameField)
                    );
                }
                let window = if self.desktop_app == DesktopAppKind::TextEditor {
                    self.editor_window
                } else {
                    self.command_window
                };
                let target = layout.desktop_app_window_target(
                    self.pointer_x,
                    self.pointer_y,
                    window.x,
                    window.y,
                    window.width,
                    window.height,
                    window.maximized,
                    self.desktop_app == DesktopAppKind::TextEditor,
                );
                if target != DesktopAppWindowTarget::Content {
                    return false;
                }
                if self.desktop_app == DesktopAppKind::TextEditor {
                    let g = self.editor_layout();
                    let p = crate::ui::geometry::Point {
                        x: self.system.framebuffer_width as i32 * self.pointer_x / 1000,
                        y: self.system.framebuffer_height as i32 * self.pointer_y / 1000,
                    };
                    return self.editor_tools.menu == crate::ui::editor_chrome::Menu::None
                        && (g.body.contains(p) || (self.editor_tools.field != crate::ui::editor_tools::Field::None && g.field.contains(p)));
                }
                let geometry = layout.desktop_app_window_geometry(
                    window.x,
                    window.y,
                    window.width,
                    window.height,
                    window.maximized,
                );
                let pointer_y = self.system.framebuffer_height as i32 * self.pointer_y / 1000;
                pointer_y >= geometry.content.bottom() - (50 * layout.scale()) as i32
            }
            ConsoleMode::Settings if self.settings_editing => matches!(
                layout.settings_target(self.pointer_x, self.pointer_y, self.settings_window),
                Some(SettingsTarget::ExpandedAction | SettingsTarget::ContentRow(_))
            ),
            _ => false,
        }
    }

    // ------------------------=
    // FUNC: publish_text_input_presentation
    // DESC: Publishes focused caret and I-beam state immediately before framebuffer composition.
    // ------------------=
    fn publish_text_input_presentation(&self) {
        let (cursor, kind) = if self.mode == ConsoleMode::Onboarding && self.system_step == 4 && self.system_focus == 2 {
            (self.confirmation_cursor, 1)
        } else if self.ai_chat_composer_focused() {
            (crate::runtime::ai::with_ai_runtime(|runtime| runtime.chat.input_cursor()),3)
        } else if let Some(caret)=self.assistant_owner().and_then(|(id,_)|crate::ui::app_assistant::input_caret(id)) {
            (caret,5)
        } else if self.desktop_app == DesktopAppKind::TextEditor
            && self.editor_dialog == EditorDialog::None
        {
            if crate::ui::editor_chrome::terminal::inspect(|state|state.preferences.open&&state.focused){(self.command_cursor,1)}else{(self.editor_document.cursor(), 4)}
        } else {
            let file_cursor = crate::runtime::with_runtime(|runtime| {
                runtime.file_navigator.and_then(|state| {
                    (state.location_editing || state.rename_editing || state.paste_to_editing).then_some(state.editor_cursor)
                })
            })
            .flatten();
            file_cursor
                .map(|cursor| (cursor, 2))
                .unwrap_or((self.command_cursor, 1))
        };
        crate::ui::text_input::set_presentation(
            self.text_input_focused(),
            self.caret_visible,
            cursor,
            kind,
            self.pointer_over_text_input(),
        );
        if let Some(shape) = self.resize_pointer_shape() {
            crate::ui::text_input::set_pointer_shape(shape);
        }
    }

    // ------------------------=
    // FUNC: resize_pointer_shape
    // DESC: Resolves the directional resize pointer for the captured or hovered active window handle.
    // ------------------=
    fn resize_pointer_shape(&self) -> Option<crate::ui::text_input::PointerShape> {
        if let Some(shape)=self.editor_terminal_pointer_shape(){return Some(shape);}
        let preview=crate::ui::file_preview::current();
        if preview.open {
            use crate::ui::text_input::PointerShape as S;
            let x=self.system.framebuffer_width as i32*self.pointer_x/1000;
            let y=self.system.framebuffer_height as i32*self.pointer_y/1000;
            let r=preview.rect;let margin=(8*preview.scale) as i32;
            let left=x>=r.x&&x<r.x+margin;let right=x<r.right()&&x>=r.right()-margin;
            let bottom=y<r.bottom()&&y>=r.bottom()-margin;
            return Some(if preview.menu || !r.contains(crate::ui::geometry::Point{x,y}) {S::Default}
                else if bottom&&left {S::ResizeNorthEastSouthWest}else if bottom&&right {S::ResizeNorthWestSouthEast}
                else if left||right {S::ResizeHorizontal}else if bottom {S::ResizeVertical}else{S::Default});
        }
        let layout = crate::ui::system_layout::SystemLayout::new(
            self.system.framebuffer_width as usize,
            self.system.framebuffer_height as usize,
        );
        let handle = match self.mode {
            ConsoleMode::Desktop => self
                .app_window_resizing
                .or(self.home_window_resizing)
                .or_else(|| {
                    let app_target = (self.desktop_app != DesktopAppKind::None)
                        .then(|| {
                            layout.desktop_app_window_target(
                                self.pointer_x,
                                self.pointer_y,
                                self.app_window_x,
                                self.app_window_y,
                                self.app_window_width,
                                self.app_window_height,
                                self.app_window_maximized,
                                self.desktop_app == DesktopAppKind::TextEditor,
                            )
                        })
                        .unwrap_or(DesktopAppWindowTarget::None);
                    match app_target {
                        DesktopAppWindowTarget::Resize(handle) if !self.app_window_maximized => {
                            Some(handle)
                        }
                        DesktopAppWindowTarget::None
                            if self.home_window_visible && !self.home_window_maximized =>
                        {
                            match self.desktop_target(layout) {
                                Some(DesktopTarget::HomeResize(handle)) => Some(handle),
                                _ => None,
                            }
                        }
                        _ => None,
                    }
                }),
            ConsoleMode::Settings => self.settings_window_resizing.or_else(|| {
                (!self.settings_window.maximized)
                    .then(|| {
                        match layout.settings_target(
                            self.pointer_x,
                            self.pointer_y,
                            self.settings_window,
                        ) {
                            Some(SettingsTarget::Resize(handle)) => Some(handle),
                            _ => None,
                        }
                    })
                    .flatten()
            }),
            _ => None,
        }?;
        crate::ui::text_input::pointer_shape_for_resize_handle(handle)
    }

    // ------------------------=
    // FUNC: clicked_caret_index
    // DESC: Converts the current normalized pointer into a nearest insertion point inside a rendered field.
    // ------------------=
    fn clicked_caret_index(
        &self,
        field: crate::ui::geometry::Rect,
        text_inset: usize,
        length: usize,
    ) -> usize {
        let pointer_x = self.system.framebuffer_width as i32 * self.pointer_x / 1000;
        let scale = (self.system.framebuffer_width as usize / 1000).max(1);
        crate::ui::text_input::caret_from_x(
            pointer_x - field.x - text_inset as i32,
            9 * scale,
            length,
        )
    }

    // ------------------------=
    // FUNC: show_startup
    // DESC: Renders show startup to the active display.
    // ------------------=
    fn show_startup(&mut self) {
        self.accounts_cancel();
        self.cancel_account_password();
        self.mode = ConsoleMode::Startup;
        self.reset_input();
        self.output.clear();
        self.output.write_line(b".___ _______  ___________.___ _______  .___________________.___.________    _________");
        self.output.write_line(b"|   |\\      \\ \\_   _____/|   |\\      \\ |   \\__    ___/\\__  |   |\\_____  \\  /   _____/");
        self.output.write_line(b"|   |/   |   \\ |    __)  |   |/   |   \\|   | |    |    /   |   | /   |   \\ \\_____  \\");
        self.output.write_line(b"|   /    |    \\|     \\   |   /    |    \\   | |    |    \\____   |/    |    \\/        \\");
        self.output.write_line(b"|___\\____|__  /\\___  /   |___\\____|__  /___| |____|    / ______|\\_______  /_______  /");
        self.output.write_line(b"            \\/     \\/                \\/                \\/               \\/        \\/");
        self.pointer_x = 500;
        // Start away from actionable rows. VirtualBox's first click may only
        // capture its relative USB mouse; it must not also launch an option.
        self.pointer_y = 500;
        self.pointer_x_remainder = 0;
        self.pointer_y_remainder = 0;
        self.pointer_pressed = false;
        self.pointer_buttons = 0;
        crate::output_text(b" --[ NODE 01 ]-- SYSTEM ONLINE -- SELECT OPERATION -->\n");
        crate::output_text(
            b"[mouse menu] Install InfinityOS | Repair installation | Recovery console\n",
        );
        crate::output_text(b"[ui] startup selection\n");
    }

    // ------------------------=
    // FUNC: enter_console
    // DESC: Implements the enter console operation.
    // ------------------=
    fn enter_console(&mut self) {
        if !self.current_session.is_zero() {
            self.open_command_window();
            return;
        }
        self.mode = ConsoleMode::Console;
        self.reset_input();
        self.output.clear();
        self.output.write_line(b"Infinity Console");
        self.output
            .write_line(b"Type help or describe what you want.");
        crate::output_text(b"[ui] infinity console\n");
    }

    // ------------------------=
    // FUNC: enter_repair
    // DESC: Implements the enter repair operation.
    // ------------------=
    fn enter_repair(&mut self) {
        self.mode = ConsoleMode::Repair;
        self.reset_input();
        self.output.clear();
        self.output.write_line(b"InfinityOS Repair Environment");
        self.output
            .write_line(b"Storage changes are disabled until explicitly confirmed.");
        self.output
            .write_line(b"Type help to inspect devices and system status.");
        crate::output_text(b"[repair] recovery console started\n");
    }

    // ------------------------=
    // FUNC: show_installer
    // DESC: Renders show installer to the active display.
    // ------------------=
    fn show_installer(&mut self) {
        self.mode = ConsoleMode::Installer;
        self.reset_input();
        self.installer_step = InstallerStep::Welcome;
        self.installer_return_step = InstallerStep::Welcome;
        self.storage_device = None;
        self.storage_plan = None;
        self.installer_error = None;
        self.installer_date_time = firmware_date_time(self.system.firmware_runtime_services);
        self.installer_choice = time_zone_index(self.installer_date_time.utc_offset_minutes);
        self.installer_date_time_part = 0;
        self.installer_focus = if self.installer_has_primary() { 1 } else { 0 };
        self.render_installer();
        crate::output_text(b"[installer] wizard started\n");
    }

    // ------------------------=
    // FUNC: prompt
    // DESC: Implements the prompt operation.
    // ------------------=
    fn prompt(&self) -> &'static [u8] {
        if self.mode == ConsoleMode::Desktop && self.desktop_app == DesktopAppKind::CommandWindow {
            return b"inf > ";
        }
        match self.mode {
            // The startup surface draws its infinity mark directly because
            // the compact bitmap font is intentionally ASCII-only.
            ConsoleMode::Startup => b"",
            ConsoleMode::Console => b"inf > ",
            ConsoleMode::Repair => b"repair > ",
            ConsoleMode::Installer => b"",
            ConsoleMode::Onboarding
            | ConsoleMode::Desktop
            | ConsoleMode::AppLauncher
            | ConsoleMode::SystemMenu
            | ConsoleMode::Settings
            | ConsoleMode::Authentication
            | ConsoleMode::Locked => b"",
        }
    }

    // ------------------------=
    // FUNC: moving_window
    // DESC: Applies the shared low-latency compositor policy to every captured drag and resize.
    // ------------------=
    fn moving_window(&self)->bool {
        let mut native=false;
        #[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
        {native=python_commands::gui_moving();}
        self.pointer_pressed&&(native||self.home_window_dragging||self.app_window_dragging||self.settings_window_dragging
            ||self.home_window_resizing.is_some()||self.app_window_resizing.is_some()||self.settings_window_resizing.is_some())
    }

    // ------------------------=
    // FUNC: redraw
    // DESC: Implements the redraw operation.
    // ------------------=
    fn redraw(&self) {
        if self.mode==ConsoleMode::SystemMenu && self.shell_menu==10 {
            crate::drivers::bluetooth::publish_labels(&self.bluetooth);
        }
        if self.output.remote.is_some() { return; }
        if self.spatial.open || self.spatial.arriving { self.spatial.refresh.set(true); return; }
        self.redraw_scene();
    }

    // ------------------------=
    // FUNC: access_control_pressed
    // DESC: Confines form button feedback to the pressed button's authored hit region.
    // ------------------=
    fn access_control_pressed(&self) -> bool {
        if !self.pointer_pressed || self.mode != ConsoleMode::Onboarding || !(1..=4).contains(&self.system_step) {
            return self.pointer_pressed;
        }
        let layout = SystemLayout::new(self.system.framebuffer_width, self.system.framebuffer_height);
        matches!((self.system_focus, layout.onboarding_target(self.system_step, self.pointer_x, self.pointer_y)),
            (0, Some(OnboardingTarget::Back)) | (3, Some(OnboardingTarget::Primary)))
    }

    // ------------------------=
    // FUNC: redraw_scene
    // DESC: Composes a committed scene; spatial refresh suppresses physical presentation until its overlay is complete.
    // ------------------=
    fn redraw_scene(&self) {
        if matches!(self.mode, ConsoleMode::Startup | ConsoleMode::Installer) {
            if unsafe { (&mut *(&raw mut INPUT_PRESENTATION)).request_scene(false) } {
                self.present_boot_console();
            }
            return;
        }
        if matches!(self.mode, ConsoleMode::Onboarding | ConsoleMode::Authentication | ConsoleMode::Locked) {
            let time=crate::ui::performance::monotonic_ns();
            let key=(self.mode as u32)*65536+(self.system_step as u32)*256+self.system_focus as u32;
            let animate=if self.mode==ConsoleMode::Onboarding && (1..=4).contains(&self.system_step) {
                crate::bootstrap::form_animation_tick
            } else if self.mode!=ConsoleMode::Onboarding && !crate::ui::installer_layout::login_uses_legacy_animation(crate::ui::installer_layout::LOGIN_TEMPLATE_BYTES) {
                crate::bootstrap::login_access_animation_tick
            } else {crate::bootstrap::access_animation_tick};
            animate(key,time.unwrap_or(0)/1_000_000,
                self.access_control_pressed(),self.spatial.state.reduced_motion || time.is_none());
        } else {
            crate::bootstrap::access_animation_leave();
        }
        self.publish_minimized_shelf();
        if matches!(self.mode,ConsoleMode::Desktop|ConsoleMode::Settings|ConsoleMode::SystemMenu|ConsoleMode::AppLauncher) {
            let (e,c,t)=self.desktop_app_windows();
            let active=if self.mode==ConsoleMode::Settings {4} else {match self.desktop_app {
                DesktopAppKind::None=>0,DesktopAppKind::CommandWindow=>1,DesktopAppKind::TextEditor=>2,DesktopAppKind::TaskManager=>3,DesktopAppKind::Browser=>5}};
            let browser=self.browser_window_state();
            unsafe { BROWSER_WINDOW=browser; }
            let mut native=(false,false);
            #[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
            { native=python_commands::gui_visible_and_focused(); }
            crate::ui::desktop_stack::publish([self.home_window_visible,c.visible,e.visible,t.visible,self.settings_open,browser.visible,native.0],if native.1 {6}else{active},self.system_focus);
        }
        self.publish_window_control_snapshot();
        if !matches!(self.mode, ConsoleMode::Desktop | ConsoleMode::Settings) {
            crate::ui::ai_widget::publish_menu(Default::default());
        }
        if !unsafe { (&mut *(&raw mut INPUT_PRESENTATION)).request_scene(self.presenting_fast_motion_frame) } { return; }
        let queued_fast_motion = unsafe { (&mut *(&raw mut INPUT_PRESENTATION)).take_fast_motion() };
        let queued_fast_motion = queued_fast_motion && matches!(self.mode,
            ConsoleMode::Desktop | ConsoleMode::Settings | ConsoleMode::SystemMenu | ConsoleMode::AppLauncher);
        self.publish_command_terminal();
        self.accounts_publish();
        let mut editor_view = self.editor_tools;
        editor_view.selection = self.editor_document.selection(); editor_view.cursor = self.editor_document.cursor();
        editor_view.filename_len = self.editor_document_name_length.min(editor_view.filename.len());
        editor_view.filename[..editor_view.filename_len].copy_from_slice(&self.editor_document_name[..editor_view.filename_len]);
        editor_view.path_len = self.editor_document_path_length.min(editor_view.path.len());
        editor_view.path[..editor_view.path_len].copy_from_slice(&self.editor_document_path[..editor_view.path_len]);
        self.publish_editor_tabs(&mut editor_view);
        crate::ui::editor_tools::publish(editor_view);
        crate::ui::object_picker::publish(self.editor_picker);

        // Terminal geometry, wrapped diagnostics and editor cursor scans are
        // presentation snapshots. Input handlers use the live command buffer,
        // so publish these once after the drain, not for each motion sample.
        self.publish_editor_terminal();
        // Inspection hashes the entire editor buffer. Publish once after the
        // input drain, not once per pointer packet in a coalesced burst.
        crate::ui::app_features::publish(&self.editor_document,self.assistant_owner(),SystemLayout::new(self.system.framebuffer_width,self.system.framebuffer_height).scale());
        crate::runtime::with_runtime(|runtime| { runtime.node_selection = self.selected_node_id; runtime.node_policy_offset = self.node_policy_offset; });
        self.publish_text_input_presentation();
        if matches!(
            self.mode,
            ConsoleMode::Onboarding
                | ConsoleMode::Desktop
                | ConsoleMode::AppLauncher
                | ConsoleMode::SystemMenu
                | ConsoleMode::Settings
                | ConsoleMode::Authentication
                | ConsoleMode::Locked
        ) {
            let screen = match self.mode {
                ConsoleMode::Onboarding => 1,
                ConsoleMode::Desktop => match self.desktop_app {
                    DesktopAppKind::CommandWindow => 8,
                    DesktopAppKind::TextEditor => 9,
                    DesktopAppKind::TaskManager => 10,
                    DesktopAppKind::Browser => 11,
                    DesktopAppKind::None => 2,
                },
                ConsoleMode::AppLauncher => 7,
                ConsoleMode::SystemMenu => 3,
                ConsoleMode::Settings => 4,
                ConsoleMode::Authentication => 5,
                ConsoleMode::Locked => 6,
                _ => 0,
            };
            let mut settings_value = [0u8; 48];
            let mut settings_value_length = 0usize;
            if self.mode == ConsoleMode::Settings
                && !self.settings_editing
                && !matches!(self.system_focus, 6 | 7)
            {
                if self.system_focus==5 {settings_value_length=self.display_modes.label(&mut settings_value);}
                else if self.system_focus == 4 {
                    let minutes = self.user_no_activity_timeout_minutes();
                    settings_value_length = write_minutes_label(&mut settings_value, minutes);
                } else if let Some(machine) =
                    crate::runtime::with_runtime(|runtime| runtime.identity.machine()).flatten()
                {
                    settings_value_length = machine.display_name.as_bytes().len();
                    settings_value[..settings_value_length]
                        .copy_from_slice(machine.display_name.as_bytes());
                }
            }
            // Only mask glyphs and a field separator leave the password editor.
            let mut password_masks = [b'*'; 145];
            let displayed_input = if self.mode == ConsoleMode::Onboarding && self.system_step == 4 {
                let first = self.command_length.min(72);
                password_masks[first] = 0;
                &password_masks[..first + 1 + self.confirmation_length]
            } else if self.mode==ConsoleMode::Desktop && self.desktop_app == DesktopAppKind::TextEditor {
                self.editor_document.bytes()
            } else if self.mode == ConsoleMode::Settings && !self.settings_editing {
                &settings_value[..settings_value_length]
            } else {
                &self.command[..self.command_length]
            };
            let (editor_window, command_window, task_manager_window) = self.desktop_app_windows();
            crate::bootstrap::system_ui_present(
                screen,
                self.system_step,
                displayed_input,
                self.mode == ConsoleMode::Locked
                    || self.mode == ConsoleMode::Authentication
                    || (self.mode == ConsoleMode::Onboarding
                        && crate::ui::installer_layout::configuration_template_input_variable(
                            self.system_step,
                        ) == crate::ui::installer_template::InstallerTemplateVariable::Password),
                self.system_focus,
                self.pointer_x,
                self.pointer_y,
                self.onboarding_validation_error,
                self.home_window_x,
                self.home_window_y,
                self.home_window_width,
                self.home_window_height,
                self.home_window_visible,
                self.home_window_maximized,
                self.home_location,
                self.home_selected_item,
                self.home_dragging_item,
                self.home_note_location,
                self.desktop_items,
                &self.desktop_item_positions,
                self.desktop_clock,
                self.settings_window,
                self.shell_menu,
                &self.output.lines,
                &self.output.lengths,
                self.output.count,
                self.app_window_x,
                self.app_window_y,
                self.app_window_width,
                self.app_window_height,
                self.app_window_maximized,
                self.editor_document.is_saved(),
                self.editor_document.bytes(),
                &self.command[..self.command_length],
                editor_window,
                command_window,
                task_manager_window,
                self.editor_scroll_row,
                self.editor_dialog as u8,
                if self.editor_dialog == EditorDialog::Unsaved {
                    &self.editor_document_name[..self.editor_document_name_length]
                } else {
                    &self.command[..self.command_length]
                },
                self.system_focus,
                self.presenting_fast_motion_frame || queued_fast_motion || self.moving_window(),
            );
            return;
        }
        self.present_boot_console();
    }

    // ------------------------=
    // FUNC: present_boot_console
    // DESC: Presents the startup, installer or terminal scene directly from its own state.
    // ------------------=
    fn present_boot_console(&self) {
        crate::bootstrap::console_present(
            &self.output.lines,
            &self.output.lengths,
            self.output.count,
            self.prompt(),
            &self.command[..self.command_length],
            self.mode == ConsoleMode::Startup,
            if self.mode == ConsoleMode::Installer {
                self.installer_screen()
            } else {
                0
            },
            self.installer_focus,
            self.installer_choice,
            self.installer_date_time,
            self.installer_date_time_part,
            self.mode == ConsoleMode::Installer && self.installer_has_primary(),
            self.storage_device,
            self.pointer_x,
            self.pointer_y,
            self.pointer_pressed,
        );
    }

    // ------------------------=
    // FUNC: input
    // DESC: Implements the input operation.
    // ------------------=
    fn input(&mut self, key: ConsoleKey) {
        if self.mode == ConsoleMode::Onboarding && (1..=4).contains(&self.system_step) {
            self.session_idle.note_activity();
            self.caret_visible = true;
            self.input_onboarding(key);
            self.redraw();
            return;
        }
        if self.mode == ConsoleMode::Desktop && matches!(self.editor_dialog, EditorDialog::TaskScript | EditorDialog::TerminalOpen | EditorDialog::BrowserSave | EditorDialog::TerminalSave) {
            self.session_idle.note_activity();
            self.input_text_editor(key);
            self.redraw();
            return;
        }
        if crate::ui::drop_compass::current().center.is_some() {
            let mut compass=crate::ui::drop_compass::current();
            match key {
                ConsoleKey::Escape=>self.cancel_compass(),
                ConsoleKey::Up=>{compass.selected=Some(0);crate::ui::drop_compass::publish(compass);},
                ConsoleKey::Right=>{compass.selected=Some(1);crate::ui::drop_compass::publish(compass);},
                ConsoleKey::Down=>{compass.selected=Some(2);crate::ui::drop_compass::publish(compass);},
                ConsoleKey::Left=>{compass.selected=Some(3);crate::ui::drop_compass::publish(compass);},
                ConsoleKey::Enter=>{if let Some(i)=compass.selected{crate::ui::drop_compass::publish(crate::ui::drop_compass::Compass::new());self.compass_destination(i,compass.file);}},
                _=>{},
            }
            self.redraw();return;
        }
        self.publish_command_terminal();
        let _terminal_capture=crate::ui::command_terminal::Capture::new(self.command_terminal_visible());
        if matches!(key, ConsoleKey::Escape) && matches!(self.mode, ConsoleMode::Desktop | ConsoleMode::Settings) {
            let mut widgets = crate::ui::desktop_widgets::current();
            if widgets.menu.is_some() {
                let was_adjusting = widgets.adjusting;
                widgets.dismiss_menu();
                crate::ui::desktop_widgets::publish(widgets);
                if was_adjusting { let _ = self.persist_desktop_layout(); }
                self.session_idle.note_activity();
                self.redraw();
                return;
            }
        }
        if self.accounts_focus_guard() { return; }
        if self.mode == ConsoleMode::Settings && self.system_focus == 2 {
            if let ConsoleKey::Shortcut(code)=key {
                if crate::drivers::input::desktop_shortcuts::desktop_action(code,!self.current_session.is_zero(),true).is_some()
                    || matches!(code,b'j'|b'i'|b'K') {self.accounts_cancel();}
            }
        }
        if !self.authentication_success.active() {
            if let Some(reverse) = crate::drivers::input::desktop_shortcuts::switcher_request(
                matches!(key, ConsoleKey::Tab(true)),
                if let ConsoleKey::Shortcut(code) = key { Some(code) } else { None },
                !self.current_session.is_zero(),
                matches!(self.mode, ConsoleMode::Desktop | ConsoleMode::Settings | ConsoleMode::SystemMenu | ConsoleMode::AppLauncher),
            ) {
                if self.mode == ConsoleMode::Settings && self.system_focus == 2 { self.accounts_cancel(); }
                self.cancel_account_password();
                self.spatial_finish_arrival();
                self.title_clicks.cancel();
                self.session_idle.note_activity();
                self.spatial_cycle(reverse);
                return;
            }
        }
        if self.command_terminal_key(key) {self.redraw();return;}
        if self.ssh_terminal_input(key) { self.session_idle.note_activity(); self.redraw(); return; }
        if self.account_password_input(key) { self.session_idle.note_activity(); self.redraw(); return; }
        if self.mode == ConsoleMode::Settings && self.system_focus == 2
            && (self.accounts.mode != crate::ui::accounts::Mode::Browse || matches!(key,ConsoleKey::Tab(_)))
            && self.accounts_key(key) {
            self.session_idle.note_activity();
            self.redraw();
            return;
        }
        let mut peek_dismissed=false;
        crate::ui::desktop_effects::mutate(|effects| peek_dismissed=effects.dismiss_peek());
        if peek_dismissed {
            self.advance_desktop_effects();
            self.redraw();
            if matches!(key,ConsoleKey::Escape) {return;}
        }
        #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
        if self.mode==ConsoleMode::Desktop && weather::key(key){self.session_idle.note_activity();self.redraw();return}
        self.synchronize_workplace();
        if self.mode==ConsoleMode::Desktop && self.desktop_app==DesktopAppKind::CommandWindow
            && self.ai_chat_focus==0 && self.terminal_edit_key(key) {self.session_idle.note_activity();self.redraw();return;}
        if self.preview_key(key) {self.redraw();return;}
        if self.clipboard_menu_key(key) {self.redraw();return;}
        if self.native_gui_key(key) {self.session_idle.note_activity();return;}
        if self.authentication_success.active() {
            return;
        }
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        if matches!(key,ConsoleKey::Escape) && crate::ui::app_launcher::shortcuts::current().drag.is_some() {
            let mut state=crate::ui::app_launcher::shortcuts::current();state.drag=None;
            crate::ui::app_launcher::shortcuts::publish(state);
            crate::ui::app_launcher::shortcuts::cancel_launcher_drag();self.redraw();return;
        }
        if matches!(key, ConsoleKey::Escape) && self.home_dragging_item.is_some() {
            self.home_dragging_item = None;
            self.trash_drag_source = None;
            self.desktop_file_drag = false;
            self.home_drag_from_desktop = false;
            self.home_drag_moved = false;
            crate::ui::desktop_drag::finish(false, 0, true);
            self.redraw(); return;
        }
        if matches!(key,ConsoleKey::Escape) && crate::ui::desktop_widgets::current().menu.is_some() {
            let mut widgets=crate::ui::desktop_widgets::current(); widgets.menu=None;
            crate::ui::desktop_widgets::publish(widgets); self.redraw(); return;
        }
        self.spatial_finish_arrival();
        self.title_clicks.cancel();
        self.session_idle.note_activity();
        self.caret_visible = true;
        if self.spatial.open {
            if self.input_window_assistant(key) {crate::bootstrap::spatial_invalidate_transition();self.redraw();return;}
            self.spatial_input(key); return;
        }
        if self.minimized_shelf_key(key) { return; }
        if matches!(key, ConsoleKey::Shortcut(b'K')) && !self.current_session.is_zero()
            && matches!(self.mode, ConsoleMode::Desktop | ConsoleMode::Settings | ConsoleMode::SystemMenu | ConsoleMode::AppLauncher) {
            self.spatial_open(); return;
        }
        if let ConsoleKey::Shortcut(code) = key {
            use crate::drivers::input::desktop_shortcuts::{desktop_action, DesktopAction};
            let desktop = matches!(self.mode, ConsoleMode::Desktop | ConsoleMode::Settings
                | ConsoleMode::SystemMenu | ConsoleMode::AppLauncher);
            if let Some(action) = desktop_action(code, !self.current_session.is_zero(), desktop) {
                if self.mode == ConsoleMode::AppLauncher { self.close_app_launcher(); }
                if self.mode == ConsoleMode::SystemMenu {self.close_shell_menu();}
                self.ai_chat_focus = 0;
                match action {
                    DesktopAction::Notes => self.open_text_editor(),
                    DesktopAction::Home => { let _ = self.open_file_navigator_window(b"/home/default"); }
                    DesktopAction::Command => self.open_command_window(),
                    DesktopAction::Tasks => self.open_task_manager(),
                    DesktopAction::Lock => { self.lock_session_preserving_desktop(false); }
                    DesktopAction::FocusLens | DesktopAction::PeekThrough => self.desktop_effect_action(action),
                    action => self.window_workflow(action),
                }
                self.redraw();
                return;
            }
        }
        // Global chat access is handled before application-specific shortcuts.
        if matches!(key, ConsoleKey::Shortcut(b'j')) && matches!(self.mode,
            ConsoleMode::Desktop | ConsoleMode::Settings | ConsoleMode::SystemMenu | ConsoleMode::AppLauncher) {
            if matches!(self.mode, ConsoleMode::SystemMenu | ConsoleMode::AppLauncher) {
                if self.mode == ConsoleMode::AppLauncher {
                    crate::ui::app_launcher::launcher_begin_close();
                }
                self.mode = ConsoleMode::Desktop;
                self.shell_menu = 0;
            }
            // Reveal the desktop prompt before transferring keyboard focus to it.
            let layout = SystemLayout::new(self.system.framebuffer_width, self.system.framebuffer_height);
            let composer = layout.ai_chat_geometry(false).composer;
            if self.assistant_owner().is_some_and(|(_, window)| window.intersects(composer)) {
                self.surface_desktop();
            }
            self.set_ai_chat_enabled(true);
            crate::runtime::ai::with_ai_runtime(|runtime| runtime.chat.set_minimized(false));
            self.ai_chat_focus = 2;
            crate::ui::ai_widget::publish_menu(Default::default());
            self.redraw();
            return;
        }
        #[cfg(feature="native-browser")]
        if self.mode==ConsoleMode::Desktop && self.desktop_app==DesktopAppKind::Browser
            && self.ai_chat_focus == 0
            && crate::runtime::browser::presentation().address_focused && !crate::ui::app_assistant::read(0).focused {
            browser_controller::key(self,key);self.redraw();return;
        }
        if matches!(self.mode, ConsoleMode::Desktop | ConsoleMode::Settings) {
            if self.ai_chat_focus != 0 && self.input_ai_chat(key) {
                self.redraw();
                return;
            }
        }
        if self.input_window_assistant(key) {self.redraw();return;}
        if self.mode == ConsoleMode::Desktop {
            #[cfg(feature="native-browser")]
            if self.desktop_app==DesktopAppKind::Browser {
                browser_controller::key(self,key);self.redraw();return;
            }
            if self.desktop_app == DesktopAppKind::CommandWindow {
                self.input_console(key);
                self.redraw();
                return;
            }
            if self.desktop_app == DesktopAppKind::TextEditor {
                if !self.input_editor_terminal(key){self.input_text_editor(key);}
                self.redraw();
                return;
            }
            if self.desktop_app == DesktopAppKind::TaskManager {
                self.input_task_manager(key);
                self.redraw();
                return;
            }
            if self.home_window_visible && self.input_file_navigator(key) {
                self.redraw();
                return;
            }
        }
        match self.mode {
            ConsoleMode::Installer => self.input_installer(key),
            ConsoleMode::Startup => self.input_startup(key),
            ConsoleMode::Console | ConsoleMode::Repair => self.input_console(key),
            ConsoleMode::Onboarding => self.input_onboarding(key),
            ConsoleMode::Desktop
            | ConsoleMode::AppLauncher
            | ConsoleMode::SystemMenu
            | ConsoleMode::Settings => self.input_shell(key),
            ConsoleMode::Authentication | ConsoleMode::Locked => self.input_authentication(key),
        }
        self.redraw();
    }

    // ------------------------=
    // FUNC: ai_chat_preparing
    // DESC: Blocks the composer only while its selected language model is unavailable, independent of microphone calibration.
    // ------------------=
    fn ai_chat_preparing(&self) -> bool {
        crate::runtime::ai::with_ai_runtime(|ai| !ai.chat.widget_ready())
    }

    // ------------------------=
    // FUNC: ai_chat_composer_focused
    // DESC: Gives an explicitly focused desktop prompt priority without leaking its caret into locked or hidden views.
    // ------------------=
    fn ai_chat_composer_focused(&self) -> bool {
        self.ai_chat_focus == 2 && !self.current_session.is_zero()
            && matches!(self.mode,ConsoleMode::Desktop | ConsoleMode::Settings)
            && crate::runtime::ai::with_ai_runtime(|runtime| runtime.chat.enabled() && !runtime.chat.minimized())
    }

    // ------------------------=
    // FUNC: ai_chat_can_stop
    // DESC: Reports real app-generation, chat and voice activity eligible for the explicit shared Stop action.
    // ------------------=
    fn ai_chat_can_stop(&self) -> bool {
        let busy = crate::runtime::ai::with_ai_runtime(|runtime| runtime.app_turn_owner().is_some()
            || runtime.chat.generation_state == crate::runtime::ai::chat::GenerationState::Running)
            || matches!(crate::ui::app_assistant::read(2).generation,
                crate::ui::app_assistant::GenerationStatus::Queued | crate::ui::app_assistant::GenerationStatus::Running);
        #[cfg(target_os="none")]
        let busy = busy || matches!(crate::runtime::ai::voice_conversation::state().0,
            crate::runtime::ai::voice_conversation::State::Recognizing |
            crate::runtime::ai::voice_conversation::State::Submitting |
            crate::runtime::ai::voice_conversation::State::Thinking |
            crate::runtime::ai::voice_conversation::State::Speaking);
        busy
    }

    // ------------------------=
    // FUNC: execute_ai_chat_status_action
    // DESC: Dispatches trusted menu actions through the existing cancellation, permission and Settings paths.
    // ------------------=
    fn execute_ai_chat_status_action(&mut self, action: crate::ui::ai_widget::MenuAction) {
        use crate::ui::ai_widget::{publish_menu,MenuAction};
        publish_menu(Default::default());
        if self.current_session.is_zero() || !self.ai_chat_allowed() { self.ai_chat_focus=0; return; }
        self.ai_chat_focus=6;
        match action {
            MenuAction::Voice => {
                let enabled = self.voice_microphone_allowed();
                self.set_voice_microphone_enabled(!enabled);
                crate::bootstrap::system_ui_settings_changed();
                #[cfg(target_os="none")]
                if !enabled && self.voice_microphone_allowed() {
                    crate::runtime::ai::voice_conversation::start(crate::runtime::execution::SecurityIdentity(self.current_session.0));
                }
            }
            MenuAction::Stop => {
                #[cfg(target_os="none")]
                let resume_listening = self.voice_microphone_allowed() && !matches!(
                    crate::runtime::ai::voice_conversation::state().0,
                    crate::runtime::ai::voice_conversation::State::Off | crate::runtime::ai::voice_conversation::State::Failed);
                crate::runtime::ai::with_ai_runtime(|runtime| runtime.cancel_chat());
                #[cfg(target_os="none")]
                {
                    let owner=crate::runtime::execution::SecurityIdentity(self.current_session.0);
                    crate::runtime::ai::voice_conversation::stop(owner);
                    if resume_listening { crate::runtime::ai::voice_conversation::start(owner); }
                }
            }
            MenuAction::Settings => { self.ai_chat_focus=0; self.open_settings(3); }
        }
    }

    // ------------------------=
    // FUNC: ai_chat_status_menu_pointer
    // DESC: Captures only the open status menu, with inert padding and outside-click dismissal before any underlying action.
    // ------------------=
    fn ai_chat_status_menu_pointer(&mut self, clicked: bool) -> bool {
        use crate::ui::ai_widget::{current_menu,publish_menu,MenuGeometry};
        let mut menu=current_menu();
        if !menu.open {return false;}
        if !matches!(self.mode,ConsoleMode::Desktop | ConsoleMode::Settings) {
            publish_menu(Default::default());return false;
        }
        let layout=SystemLayout::new(self.system.framebuffer_width,self.system.framebuffer_height);
        let minimized=crate::runtime::ai::with_ai_runtime(|runtime|runtime.chat.minimized());
        let anchor=layout.ai_chat_geometry(minimized).status;
        let geometry=MenuGeometry::new(anchor,self.system.framebuffer_width,self.system.framebuffer_height,layout.scale());
        let point=layout.point(self.pointer_x,self.pointer_y);
        let row=geometry.hit(point);
        let covered=self.assistant_owner().is_some_and(|(_,rect)|rect.contains(point));
        if clicked {
            if !covered {
                if let Some(row)=row {
                    menu.selected=row;
                    if let Some(action)=menu.action(self.ai_chat_can_stop()) {
                        self.execute_ai_chat_status_action(action);self.redraw();return true;
                    }
                }
            }
            if covered || (!geometry.panel.contains(point) || anchor.contains(point)) {menu.open=false;}
            publish_menu(menu);self.redraw();return true;
        }
        if !covered {
            if let Some(row)=row {
                if menu.selected!=row {menu.selected=row;publish_menu(menu);self.redraw();}
                return true;
            }
        }
        false
    }

    // ------------------------=
    // FUNC: open_ai_model_menu
    // DESC: Opens explicit catalog selection while retaining the prompt and active task ownership.
    // ------------------=
    fn open_ai_model_menu(&mut self) {
        let selected=crate::runtime::ai::with_ai_runtime(|r|r.chat.selected_model_index());
        self.ai_chat_focus=1;
        crate::ui::ai_widget::publish_model_menu(crate::ui::ai_widget::MenuState{open:true,selected});
    }
    // ------------------------=
    // FUNC: choose_ai_model
    // DESC: Applies an authorized catalog choice through the existing persistent preference path.
    // ------------------=
    fn choose_ai_model(&mut self,index:usize) {
        crate::ui::ai_widget::publish_model_menu(Default::default());
        if self.current_session.is_zero()||!self.ai_chat_allowed(){return;}
        let changed=crate::runtime::ai::with_ai_runtime(|r|{
            let before=r.chat.selected_model();r.chat.select_model_index(index);before!=r.chat.selected_model()
        });
        if changed {crate::bootstrap::system_ui_settings_changed();self.persist_ai_chat_preferences();}
        self.ai_chat_focus=2;
    }
    // ------------------------=
    // FUNC: ai_model_menu_pointer
    // DESC: Uses the same popup geometry for one-click selection and consuming outside dismissal.
    // ------------------=
    fn ai_model_menu_pointer(&mut self,clicked:bool)->bool {
        use crate::ui::ai_widget::{model_menu,publish_model_menu,ModelMenuGeometry};
        let mut menu=model_menu();if !menu.open{return false;}
        if !matches!(self.mode,ConsoleMode::Desktop|ConsoleMode::Settings)||self.current_session.is_zero(){publish_model_menu(Default::default());return false;}
        let layout=SystemLayout::new(self.system.framebuffer_width,self.system.framebuffer_height);
        let geometry=ModelMenuGeometry::new(layout.ai_chat_geometry(false).model,self.system.framebuffer_width,self.system.framebuffer_height,layout.scale());
        let point=layout.point(self.pointer_x,self.pointer_y);
        let browser=self.browser_window_state();
        let covered=self.assistant_owner().is_some_and(|(_,r)|r.contains(point))
            || self.desktop_app==DesktopAppKind::Browser && browser.visible
                && layout.desktop_app_window_geometry(browser.x,browser.y,browser.width,browser.height,browser.maximized).window.contains(point);
        let row=if covered{None}else{geometry.hit(point)};
        if clicked {
            if let Some(index)=row {self.choose_ai_model(index);}
            else {publish_model_menu(Default::default());}
            self.redraw();return true;
        }
        if let Some(index)=row {if menu.selected!=index{menu.selected=index;publish_model_menu(menu);self.redraw();}}
        geometry.panel.contains(point)
    }
    // ------------------------=
    // FUNC: input_ai_model_menu
    // DESC: Supports arrows, Home/End, Enter and Escape without mutating the draft on dismissal.
    // ------------------=
    fn input_ai_model_menu(&mut self,key:ConsoleKey)->bool {
        use crate::ui::ai_widget::{model_menu,publish_model_menu,MODEL_CHOICES};
        let mut menu=model_menu();if !menu.open{return false;}
        match key {
            ConsoleKey::Up|ConsoleKey::Tab(true)=>menu.selected=(menu.selected+MODEL_CHOICES-1)%MODEL_CHOICES,
            ConsoleKey::Down|ConsoleKey::Tab(false)=>menu.selected=(menu.selected+1)%MODEL_CHOICES,
            ConsoleKey::Home=>menu.selected=0,
            ConsoleKey::End=>menu.selected=MODEL_CHOICES-1,
            ConsoleKey::Enter=>{self.choose_ai_model(menu.selected);return true;},
            ConsoleKey::Escape=>menu.open=false,
            _=>{},
        }
        publish_model_menu(menu);true
    }

    // ------------------------=
    // FUNC: input_ai_chat
    // DESC: Handles keyboard navigation, model selection, and bounded chat composer editing.
    // ------------------=
    fn input_ai_chat(&mut self, key: ConsoleKey) -> bool {
        if self.input_ai_model_menu(key){return true;}
        let mut menu = crate::ui::ai_widget::current_menu();
        if menu.open {
            match key {
                ConsoleKey::Up | ConsoleKey::Tab(true) => menu.move_selection(true),
                ConsoleKey::Down | ConsoleKey::Tab(false) => menu.move_selection(false),
                ConsoleKey::Home => menu.selected=0,
                ConsoleKey::End => menu.selected=2,
                ConsoleKey::Enter => {
                    if let Some(action)=menu.action(self.ai_chat_can_stop()) {self.execute_ai_chat_status_action(action);}
                    return true;
                }
                ConsoleKey::Escape => menu.open=false,
                _=>{},
            }
            crate::ui::ai_widget::publish_menu(menu);
            return true;
        }
        if self.image_widget_key(key) {return true;}
        if self.ai_chat_preparing() && matches!(self.ai_chat_focus, 2 | 3)
            && !matches!(key, ConsoleKey::Escape | ConsoleKey::Tab(_) | ConsoleKey::Shortcut(b'm' | b'c')) {
            return true;
        }
        if self.ai_chat_focus==2 {
            match key {
                ConsoleKey::Shortcut(b'c'|b'x')=>{
                    let copied=crate::runtime::ai::with_ai_runtime(|r|self.copy_workplace_text(r.chat.input()));
                    if copied && matches!(key,ConsoleKey::Shortcut(b'x')) {crate::runtime::ai::with_ai_runtime(|r|r.chat.clear_input());}
                    return true;
                },
                ConsoleKey::Shortcut(b'v')=>{
                    let mut bytes=[0;crate::ui::clipboard::MAX_CLIPBOARD_BYTES];
                    if let Ok(n)=self.read_workplace_text(&mut bytes) {crate::runtime::ai::with_ai_runtime(|r|r.chat.paste_input(&bytes[..n]));}
                    return true;
                },
                _=>{},
            }
        }
        match key {
            ConsoleKey::Shortcut(b'm') => {
                self.select_next_chat_model();
                self.ai_chat_focus = 2;
            }
            ConsoleKey::Shortcut(b'c') => {
                crate::runtime::ai::with_ai_runtime(|runtime| runtime.cancel_chat());
            }
            ConsoleKey::Character(_)
            | ConsoleKey::Backspace
            | ConsoleKey::Delete
            | ConsoleKey::Left
            | ConsoleKey::Right
            | ConsoleKey::Home
            | ConsoleKey::End
                if self.ai_chat_focus == 2 =>
            {
                if let Some(edit_key) = text_edit_key(key) {
                    crate::runtime::ai::with_ai_runtime(|runtime| {
                        runtime.chat.edit_input(edit_key)
                    });
                }
            }
            ConsoleKey::Tab(reverse) => {
                self.ai_chat_focus = if reverse {
                    if self.ai_chat_focus <= 1 {
                        6
                    } else {
                        self.ai_chat_focus - 1
                    }
                } else if self.ai_chat_focus >= 6 {
                    1
                } else {
                    self.ai_chat_focus + 1
                };
            }
            ConsoleKey::Enter => match self.ai_chat_focus {
                1 => self.open_ai_model_menu(),
                2 | 3 => {
                    self.submit_ai_chat_input();
                    self.ai_chat_focus = 2;
                }
                4 => crate::runtime::ai::with_ai_runtime(|runtime| {
                    runtime.chat.set_minimized(!runtime.chat.minimized())
                }),
                5 => self.set_ai_chat_enabled(false),
                6 => self.execute_ai_chat_status_action(crate::ui::ai_widget::MenuAction::Stop),
                _ => {}
            },
            ConsoleKey::Escape => {
                let cancelled = crate::runtime::ai::with_ai_runtime(|runtime| runtime.cancel_chat());
                if !cancelled { self.ai_chat_focus = 0; }
            }
            _ => {}
        }
        true
    }

    // ------------------------=
    // FUNC: input_task_manager
    // DESC: Handles live table selection and full keyboard lifecycle/resource actions.
    // ------------------=
    fn input_task_manager(&mut self, key: ConsoleKey) {
        if self.input_task_management(key) { return; }
        let count = crate::runtime::with_runtime(|runtime| {
            runtime.task_manager.task_count(&runtime.execution)
        })
        .unwrap_or(0);
        match key {
            ConsoleKey::Up => {
                self.task_manager_selected = self.task_manager_selected.saturating_sub(1)
            }
            ConsoleKey::Down => {
                self.task_manager_selected =
                    (self.task_manager_selected + 1).min(count.saturating_sub(1))
            }
            ConsoleKey::Delete => self.task_manager_action(0),
            ConsoleKey::Character(b'r' | b'R') => self.task_manager_action(1),
            ConsoleKey::Character(b' ') | ConsoleKey::Enter => self.task_manager_action(2),
            ConsoleKey::Character(b't' | b'T') => self.task_manager_action(3),
            ConsoleKey::Character(b'm' | b'M') => self.task_manager_action(4),
            ConsoleKey::Character(b'l' | b'L') => {
                let _ = self.open_file_navigator_window(b"/home/default");
            }
            ConsoleKey::Escape if self.shell_menu == 10 => self.shell_menu = 0,
            ConsoleKey::Escape => self.close_desktop_app(),
            _ => {}
        }
        self.refresh_task_manager_output();
    }

    // ------------------------=
    // FUNC: task_manager_action
    // DESC: Applies one selected-row end, relaunch, pause/resume, or throttle transition.
    // ------------------=
    fn task_manager_action(&mut self, action: u8) {
        let selected = self.task_manager_selected;
        let task = crate::runtime::with_runtime(|runtime| {
            runtime.task_manager.task_nth(&runtime.execution, selected)
        })
        .flatten();
        let Some(task) = task else { return };
        if action==0 && task.image_identity==crate::runtime::task_manager::IMAGE_TEXT_EDITOR && (!self.editor_document.is_saved() || self.parked_dirty_tab().is_some()) {
            self.open_text_editor();self.request_editor_action(PendingDocumentAction::Close);return;
        }
        if action==1 && (task.image_identity>=crate::runtime::task_manager::IMAGE_PROCESS_BASE || matches!(task.image_identity,crate::runtime::task_manager::IMAGE_NATIVE_C|crate::runtime::task_manager::IMAGE_NATIVE_PYTHON)){return;}
        if action==1 && (task.image_identity==crate::runtime::task_manager::IMAGE_PREVIEW||task.image_identity.wrapping_sub(crate::runtime::task_manager::IMAGE_SCENE_BASE)<=32){return;}
        let changed = crate::runtime::with_runtime(|runtime| match action {
            0 | 5 => runtime
                .task_manager
                .end(&mut runtime.execution, task.handle)
                .ok(),
            1 => runtime
                .task_manager
                .relaunch(&mut runtime.execution, task.handle)
                .ok(),
            2 if task.state == crate::runtime::execution::ContextState::Waiting => runtime
                .task_manager
                .resume(&mut runtime.execution, task.handle)
                .ok(),
            2 => runtime
                .task_manager
                .pause(&mut runtime.execution, task.handle)
                .ok(),
            _ => {
                let mut budget = task.budget;
                if action == 4 {
                    let limits = [4u64,8,16,32,64,128,256,512,1024].map(|mb|mb << 20);
                    let mut eligible = limits.iter().copied().filter(|n| *n >= task.usage.memory_bytes);
                    let Some(next) = eligible.clone().find(|n| *n > budget.memory_limit).or_else(|| eligible.next()) else {return None};
                    budget.memory_limit = next;
                } else {budget.cpu_weight = match budget.cpu_weight {
                    1..=24 => 100,
                    25..=99 => 25,
                    _ => 50,
                };}
                runtime
                    .task_manager
                    .throttle(
                        &mut runtime.execution,
                        task.handle,
                        budget,
                        task.priority,
                    )
                    .ok()
            }
        })
        .flatten()
        .is_some();
        if matches!(action,0|5) && changed {
            self.close_task_surface(task);
        } else if action == 1 && changed {
            self.reopen_task_surface(task);
        }
    }

    // ------------------------=
    // FUNC: close_task_surface
    // DESC: Removes the GUI surface owned by a successfully ended application context.
    // ------------------=
    fn close_task_surface(&mut self, task: crate::runtime::task_manager::TaskSnapshot) {
        use crate::ui::app_launcher::minimized_shelf as shelf;
        match task.image_identity {
            crate::runtime::task_manager::IMAGE_TEXT_EDITOR => shelf::set(shelf::EDITOR,false),
            crate::runtime::task_manager::IMAGE_COMMAND_WINDOW => shelf::set(shelf::COMMAND,false),
            crate::runtime::task_manager::IMAGE_TASK_MANAGER => shelf::set(shelf::TASKS,false),
            _ => {}
        }
        match task.image_identity {
            crate::runtime::task_manager::IMAGE_FILE_NAVIGATOR => {
                let next = crate::runtime::with_runtime(|runtime| {
                    runtime.file_navigators.close_task(task.handle.0);
                    runtime.file_navigators.active_index()
                })
                .flatten();
                if let Some(index) = next {
                    let _ = self.load_file_navigator_window(index);
                } else {
                    self.home_window_visible = false;
                }
            }
            crate::runtime::task_manager::IMAGE_TEXT_EDITOR => self.editor_window.visible = false,
            crate::runtime::task_manager::IMAGE_COMMAND_WINDOW => {
                self.command_window.visible = false
            }
            crate::runtime::task_manager::IMAGE_TASK_MANAGER => {
                self.task_manager_window.visible = false
            }
            crate::runtime::task_manager::IMAGE_SETTINGS => {self.settings_open=false;if self.mode==ConsoleMode::Settings{self.mode=ConsoleMode::Desktop;} shelf::set(shelf::SETTINGS,false);}
            crate::runtime::task_manager::IMAGE_BROWSER => {self.browser_window.visible=false;shelf::set(shelf::BROWSER,false);
                #[cfg(feature="native-browser")] browser_controller::close();}
            crate::runtime::task_manager::IMAGE_SPATIAL => self.spatial_close(),
            crate::runtime::task_manager::IMAGE_LAUNCHER=>{if self.mode==ConsoleMode::AppLauncher{self.enter_desktop();}}
            crate::runtime::task_manager::IMAGE_PREVIEW=>crate::ui::file_preview::close(),
            image if image==crate::runtime::task_manager::IMAGE_SCENE_BASE+crate::ui::installer_template::navigation::scene() as u32=>{self.close_authored_destination();}
            _ => {}
        }
    }

    // ------------------------=
    // FUNC: reopen_task_surface
    // DESC: Restores the visible GUI surface for a successfully relaunched application context.
    // ------------------=
    fn reopen_task_surface(&mut self, task: crate::runtime::task_manager::TaskSnapshot) {
        match task.image_identity {
            crate::runtime::task_manager::IMAGE_FILE_NAVIGATOR => {
                let index = crate::runtime::with_runtime(|runtime| {
                    runtime
                        .file_navigators
                        .launch(b"/home/default", task.handle.0)
                        .ok()
                })
                .flatten();
                if let Some(index) = index {
                    let _ = self.load_file_navigator_window(index);
                }
            }
            crate::runtime::task_manager::IMAGE_TEXT_EDITOR => self.open_text_editor(),
            crate::runtime::task_manager::IMAGE_COMMAND_WINDOW => self.open_command_window(),
            crate::runtime::task_manager::IMAGE_TASK_MANAGER => self.open_task_manager(),
            crate::runtime::task_manager::IMAGE_SETTINGS=>self.open_settings(0),
            #[cfg(feature="native-browser")]
            crate::runtime::task_manager::IMAGE_BROWSER=>browser_controller::open_home(self),
            crate::runtime::task_manager::IMAGE_SPATIAL=>self.holographic_open(),
            crate::runtime::task_manager::IMAGE_LAUNCHER=>self.open_app_launcher(),
            _ => {}
        }
    }

    // ------------------------=
    // FUNC: activate_task_manager_pointer
    // DESC: Hit-tests the Task menu and visible process rows using shared live window geometry.
    // ------------------=
    fn activate_task_manager_pointer(&mut self) -> bool {
        let layout = SystemLayout::new(
            self.system.framebuffer_width,
            self.system.framebuffer_height,
        );
        let scale = layout.scale().max(1);
        let geometry = layout.desktop_app_window_geometry(
            self.app_window_x,
            self.app_window_y,
            self.app_window_width,
            self.app_window_height,
            self.app_window_maximized,
        );
        let point_x = self.system.framebuffer_width as i32 * self.pointer_x / 1000;
        let point_y = self.system.framebuffer_height as i32 * self.pointer_y / 1000;
        if !geometry.window.contains(crate::ui::geometry::Point {
            x: point_x,
            y: point_y,
        }) {
            return false;
        }
        let toolbar_left = geometry.toolbar.x;
        let toolbar_top = geometry.toolbar.y;
        // Window chrome must never be consumed as a process-row click.
        let point = crate::ui::geometry::Point {
            x: point_x,
            y: point_y,
        };
        if !geometry.toolbar.contains(point) && !geometry.content.contains(point) {
            return false;
        }
        let menu_width = 232 * scale as i32;
        if crate::ui::task_management::current().state.tab == crate::ui::task_management::Tab::Processes
            && point_y >= toolbar_top + 6 * scale as i32
            && point_y < toolbar_top + geometry.toolbar.height as i32 - 6 * scale as i32
            && point_x >= toolbar_left + 10 * scale as i32
            && point_x < toolbar_left + 104 * scale as i32
        {
            self.shell_menu = if self.shell_menu == 10 { 0 } else { 10 };
            self.refresh_task_manager_output();
            return true;
        }
        if self.shell_menu == 10 {
            let menu_top = toolbar_top + geometry.toolbar.height as i32 - 2 * scale as i32;
            if point_x >= toolbar_left + 10 * scale as i32
                && point_x < toolbar_left + 10 * scale as i32 + menu_width
                && point_y >= menu_top
                && point_y < menu_top + (crate::ui::app_menu::panel_height(8,false)*scale) as i32
            {
                let Some(action) = crate::ui::app_menu::row_at(point_y - menu_top, 8, scale) else {
                    return true;
                };
                self.shell_menu = 0;
                match action {
                    0 => {
                        let _ = self.open_file_navigator_window(b"/home/default");
                    }
                    1 => self.task_manager_action(1),
                    2 => self.task_manager_action(2),
                    3 => self.task_manager_action(3),
                    4 => self.task_manager_action(0),
                    6 => self.task_manager_action(4),
                    7 => self.task_manager_action(5),
                    _ => self.refresh_task_manager_output(),
                }
                return true;
            }
            self.shell_menu = 0;
        }
        if self.activate_task_management_pointer(geometry, point, scale) { return true; }
        if let Some(row) = layout.task_manager_process_row(self.pointer_x, self.pointer_y, geometry)
        {
            self.task_manager_selected = self.task_manager_scroll + row;
            self.refresh_task_manager_output();
            return true;
        }
        false
    }

    // ------------------------=
    // FUNC: activate_native_app_performance_pointer
    // DESC: Opens and executes the uniform Performance menu at the same header position in every native app.
    // ------------------=
    fn activate_native_app_performance_pointer(&mut self) -> bool {
        if !matches!(self.desktop_app, DesktopAppKind::CommandWindow | DesktopAppKind::TaskManager) { return false; }
        if self.desktop_app == DesktopAppKind::CommandWindow && (!self.command_terminal_visible() || crate::ui::terminal_edit::inspect(|state|state.active)) { return false; }
        let layout = SystemLayout::new(
            self.system.framebuffer_width,
            self.system.framebuffer_height,
        );
        let scale = layout.scale().max(1) as i32;
        let geometry = layout.desktop_app_window_geometry(
            self.app_window_x,
            self.app_window_y,
            self.app_window_width,
            self.app_window_height,
            self.app_window_maximized,
        );
        let point_x = self.system.framebuffer_width as i32 * self.pointer_x / 1000;
        let point_y = self.system.framebuffer_height as i32 * self.pointer_y / 1000;
        let menus = if self.desktop_app == DesktopAppKind::TaskManager {crate::ui::task_management::header_menus(geometry.toolbar,geometry.content.height,scale as usize)} else {crate::ui::command_terminal::Layout::header_menus(geometry.toolbar,scale as usize)};
        let file = menus[0];
        let point = crate::ui::geometry::Point { x: point_x, y: point_y };
        if file.contains(point) {
            self.shell_menu = if self.shell_menu == 21 { 0 } else { 21 };
            crate::ui::command_terminal::mutate(|state| state.menu = crate::ui::command_terminal::Menu::None);
            return true;
        }
        if self.shell_menu == 21 {
            self.shell_menu = 0;
            let row = crate::ui::geometry::Rect { x: file.x,
                y: file.bottom() + crate::ui::app_menu::PANEL_PADDING as i32 * scale,
                width: (232 * scale as u32).min((geometry.toolbar.right()-file.x).max(0) as u32),
                height: crate::ui::app_menu::ROW_HEIGHT as u32 * scale as u32 };
            if row.contains(point) { self.close_desktop_app(); return true; }
        }
        let terminal_header=self.command_terminal_visible() && !crate::ui::terminal_edit::inspect(|s|s.active);
        let header=menus[2];
        let label_left=header.x;
        let label_width=header.width as i32;
        let performance_left=if terminal_header {
            crate::ui::command_terminal::Layout::performance_panel_left(geometry.toolbar,scale as usize)
        } else {label_left.min(geometry.toolbar.right()-232*scale).max(geometry.toolbar.x)};
        if point_y >= header.y
            && point_y < header.bottom()
            && point_x >= label_left
            && point_x < label_left + label_width
        {
            self.shell_menu = if self.shell_menu == 20 { 0 } else { 20 };
            return true;
        }
        if self.shell_menu != 20 {
            return false;
        }
        let menu_top = header.bottom();
        if point_x >= performance_left
            && point_x < performance_left + 232 * scale
            && point_y >= menu_top
            && point_y < menu_top + (crate::ui::app_menu::panel_height(4,false) as i32 * scale)
        {
            let Some(row) = crate::ui::app_menu::row_at(point_y - menu_top, 4, scale as usize) else {
                return true;
            };
            self.shell_menu = 0;
            let image = match self.desktop_app {
                DesktopAppKind::TextEditor => crate::runtime::task_manager::IMAGE_TEXT_EDITOR,
                DesktopAppKind::CommandWindow => crate::runtime::task_manager::IMAGE_COMMAND_WINDOW,
                DesktopAppKind::TaskManager => crate::runtime::task_manager::IMAGE_TASK_MANAGER,
                DesktopAppKind::None | DesktopAppKind::Browser => return true,
            };
            match row {
                0 => self.apply_application_resource_mode(
                    image,
                    crate::runtime::resource_policy::ResourceMode::Restricted,
                ),
                1 => self.apply_application_resource_mode(
                    image,
                    crate::runtime::resource_policy::ResourceMode::Balanced,
                ),
                2 => self.apply_application_resource_mode(
                    image,
                    crate::runtime::resource_policy::ResourceMode::Expanded,
                ),
                _ => self.open_settings(0),
            }
            return true;
        }
        self.shell_menu = 0;
        false
    }

    // ------------------------=
    // FUNC: refresh_task_manager_output
    // DESC: Rebuilds the bounded live graphical task table from authoritative snapshots.
    // ------------------=
    fn refresh_task_manager_output(&mut self) {
        self.refresh_task_automation();
        self.output.clear();
        self.output
            .write_line(b"ID  TASK                 STATE       CPU WEIGHT");
        let selected = self.task_manager_selected;
        crate::runtime::with_runtime(|runtime| {

            let count = runtime.task_manager.task_count(&runtime.execution);
            self.task_manager_selected = selected.min(count.saturating_sub(1));
            self.task_manager_scroll = self.task_manager_selected.saturating_sub(3);
            self.system_focus = self.task_manager_selected;
            for index in self.task_manager_scroll..count.min(self.task_manager_scroll + 5) {
                if let Some(task) = runtime.task_manager.task_nth(&runtime.execution, index) {
                    let id = number_pair(task.handle.0 as usize);
                    self.output.write_segments(&[
                        if index == self.task_manager_selected {
                            b"> ".as_slice()
                        } else {
                            b"  "
                        },
                        &id,
                        b"  ",
                        task_name(runtime,&task),
                        b"  ",
                        context_state_text(task.state),
                    ]);
                }
            }
            if runtime.compute.task_count() != 0 {
                self.output.write_line(b"DISTRIBUTED");
                for index in 0..runtime.compute.task_count().min(3) {
                    if let Some(task) = runtime.task_manager.distributed_task_nth(&runtime.compute, index) {
                        self.output.write_number(b"  Task id: ", task.task_id);
                        self.output.write_segments(&[b"  ", compute_state_text(task.state)]);
                        self.output.write_segments(&[b"  ", compute_locality_text(task.locality), b" / ", compute_durability_text(task.durability)]);
                        self.output.write_hex(b"  Node: ", &task.node.0[..8]);
                        self.output.write_number(b"  Reserved memory: ", task.accounting.reserved_memory_bytes);
                        self.output.write_number(b"  CPU ticks: ", task.accounting.used_cpu_ticks);
                        self.output.write_number(b"  Restarts: ", task.accounting.restart_count as u64);
                        self.output.write_segments(&[b"  Result: ", compute_result_text(task)]);
                    }
                }
            }
        });
    }

    // ------------------------=
    // FUNC: input_file_navigator
    // DESC: Handles native File Navigator location editing, inline rename, selection, and keyboard navigation.
    // ------------------=
    fn input_file_navigator(&mut self, key: ConsoleKey) -> bool {
        let state = crate::runtime::with_runtime(|runtime| runtime.file_navigator).flatten();
        let Some(state) = state else {
            return false;
        };
        if state.context_menu_open {
            match key {
                ConsoleKey::Up | ConsoleKey::Down => {
                    let count = state.context_actions().len();
                    let _ = crate::runtime::with_runtime(|runtime| {
                        if let Some(navigator) = runtime.file_navigator.as_mut() {
                            let current = navigator.menu_selection as usize;
                            navigator.menu_selection = if matches!(key, ConsoleKey::Up) {
                                (current + count - 1) % count
                            } else { (current + 1) % count } as u8;
                        }
                    });
                }
                ConsoleKey::Enter => self.activate_file_navigator_context(state.menu_selection as usize, state),
                ConsoleKey::Escape | ConsoleKey::Left => {
                    let _ = crate::runtime::with_runtime(|runtime| {
                        if let Some(navigator) = runtime.file_navigator.as_mut() {
                            if navigator.context_open_with {
                                navigator.context_open_with = false;
                                navigator.context_set_default = false;
                                navigator.menu_selection = 1;
                            }
                            else { navigator.context_menu_open = false; }
                        }
                    });
                }
                _ => {}
            }
            return true;
        }
        if state.location_editing || state.rename_editing || state.paste_to_editing {
            match key {
                ConsoleKey::Shortcut(b'a')=>{
                    let _=crate::runtime::with_runtime(|r|{if let Some(n)=r.file_navigator.as_mut() {n.editor_selected=true;}});
                },
                ConsoleKey::Shortcut(b'c'|b'x')=>{
                    if self.copy_workplace_text(state.editor_text.as_bytes()) && matches!(key,ConsoleKey::Shortcut(b'x')) {
                        let _=crate::runtime::with_runtime(|r|{if let Some(n)=r.file_navigator.as_mut() {n.editor_text=crate::runtime::object_navigation::ByteText::empty();n.editor_cursor=0;}});
                    }
                },
                ConsoleKey::Shortcut(b'v')=>{
                    let mut value=[0;crate::ui::clipboard::MAX_CLIPBOARD_BYTES];
                    if let Ok(length)=self.read_workplace_text(&mut value) {
                        let _=crate::runtime::with_runtime(|r|{if let Some(n)=r.file_navigator.as_mut() {
                            let mut bytes=[0;crate::runtime::object_navigation::MAX_NAMESPACE_PATH];
                            let mut size=if n.editor_selected {0}else{n.editor_text.as_bytes().len()};
                            if size!=0 {bytes[..size].copy_from_slice(n.editor_text.as_bytes());}
                            let mut caret=if n.editor_selected {0}else{n.editor_cursor};
                            if crate::ui::text_input::paste_ascii(&mut bytes,&mut size,&mut caret,&value[..length]) {
                                if let Ok(text)=crate::runtime::object_navigation::ByteText::new(&bytes[..size]) {n.editor_text=text;n.editor_cursor=caret;n.editor_selected=false;}
                            }
                        }});
                    }
                },
                ConsoleKey::Character(_)
                | ConsoleKey::Backspace
                | ConsoleKey::Delete
                | ConsoleKey::Left
                | ConsoleKey::Right
                | ConsoleKey::Home
                | ConsoleKey::End => {
                    let _ = crate::runtime::with_runtime(|runtime| {
                        runtime.file_navigator.as_mut().map(|navigator| {
                            if navigator.editor_selected {
                                if matches!(key,ConsoleKey::Left|ConsoleKey::Right) {
                                    navigator.editor_cursor=if matches!(key,ConsoleKey::Left) {0}else{navigator.editor_text.as_bytes().len()};
                                    navigator.editor_selected=false;return;
                                }
                                if matches!(key,ConsoleKey::Character(_)|ConsoleKey::Backspace|ConsoleKey::Delete) {
                                    navigator.editor_text=crate::runtime::object_navigation::ByteText::empty();navigator.editor_cursor=0;
                                }
                                navigator.editor_selected=false;
                                if matches!(key,ConsoleKey::Backspace|ConsoleKey::Delete) {return;}
                            }
                            text_edit_key(key).map(|edit_key| {
                                navigator
                                    .editor_text
                                    .edit(&mut navigator.editor_cursor, edit_key)
                            });
                        })
                    });
                }
                ConsoleKey::Escape => {
                    let _ = crate::runtime::with_runtime(|runtime| {
                        runtime
                            .file_navigator
                            .as_mut()
                            .map(|navigator| {navigator.cancel_edit();navigator.dialog_open=None;})
                    });
                }
                ConsoleKey::Enter => self.commit_file_navigator_edit(state),
                _ => {}
            }
            return true;
        }
        if let Some(menu) = state.menu_open {
            match key {
                ConsoleKey::Escape => {
                    let _ = crate::runtime::with_runtime(|runtime| {
                        runtime
                            .file_navigator
                            .as_mut()
                            .map(|navigator| navigator.close_overlays())
                    });
                }
                ConsoleKey::Left | ConsoleKey::Right => {
                    let current = menu.index();
                    let next = if matches!(key, ConsoleKey::Left) {
                        if current == 1 {
                            4
                        } else {
                            current - 1
                        }
                    } else if current == 4 {
                        1
                    } else {
                        current + 1
                    };
                    let _ = crate::runtime::with_runtime(|runtime| {
                        runtime.file_navigator.as_mut().map(|navigator| {
                            navigator.open_menu(
                                crate::runtime::object_navigation::FileNavigatorMenu::from_index(
                                    next,
                                )
                                .unwrap(),
                            )
                        })
                    });
                }
                ConsoleKey::Up | ConsoleKey::Down => {
                    let count = menu.item_count();
                    let _ = crate::runtime::with_runtime(|runtime| {
                        runtime.file_navigator.as_mut().map(|navigator| {
                            let selected = navigator.menu_selection as usize;
                            navigator.menu_selection = if matches!(key, ConsoleKey::Up) {
                                if selected == 0 {
                                    count - 1
                                } else {
                                    selected - 1
                                }
                            } else {
                                (selected + 1) % count
                            } as u8;
                        })
                    });
                }
                ConsoleKey::Enter => {
                    self.activate_file_navigator_menu(menu, state.menu_selection as usize);
                }
                _ => {}
            }
            return true;
        }
        if let Some(dialog) = state.dialog_open {
            match key {
                ConsoleKey::Escape => {
                    let _ = crate::runtime::with_runtime(|runtime| {
                        runtime
                            .file_navigator
                            .as_mut()
                            .map(|navigator| navigator.close_overlays())
                    });
                }
                ConsoleKey::Enter
                    if matches!(
                        dialog,
                        crate::runtime::object_navigation::FileNavigatorDialog::About
                            | crate::runtime::object_navigation::FileNavigatorDialog::Help
                    ) =>
                {
                    let _ = crate::runtime::with_runtime(|runtime| {
                        runtime
                            .file_navigator
                            .as_mut()
                            .map(|navigator| navigator.close_overlays())
                    });
                }
                _ => {}
            }
            return true;
        }
        match key {
            ConsoleKey::Up | ConsoleKey::Down => {
                let count = navigator_child_count(state.active_namespace_ref.as_bytes());
                let _ = crate::runtime::with_runtime(|runtime| {
                    runtime.file_navigator.as_mut().map(|navigator| {
                        navigator.move_selection(count, matches!(key, ConsoleKey::Up))
                    })
                });
                true
            }
            ConsoleKey::Shortcut(c @ (b'c'|b'x'|b'v')) => {self.file_clipboard(c,state);true}
            ConsoleKey::Enter => {
                self.open_file_navigator_selection();
                true
            }
            ConsoleKey::Backspace => {
                self.navigate_file_navigator_parent();
                true
            }
            ConsoleKey::Left => {
                let _ = crate::runtime::with_runtime(|runtime| {
                    runtime
                        .file_navigator
                        .as_mut()
                        .map(|navigator| navigator.back())
                });
                true
            }
            ConsoleKey::Right => {
                let _ = crate::runtime::with_runtime(|runtime| {
                    runtime
                        .file_navigator
                        .as_mut()
                        .map(|navigator| navigator.forward())
                });
                true
            }
            ConsoleKey::Escape if state.context_menu_open => {
                let _ = crate::runtime::with_runtime(|runtime| {
                    runtime
                        .file_navigator
                        .as_mut()
                        .map(|navigator| navigator.context_menu_open = false)
                });
                true
            }
            _ => false,
        }
    }

    // ------------------------=
    // FUNC: commit_file_navigator_edit
    // DESC: Resolves an edited location or atomically renames the selected NamespaceRef.
    // ------------------=
    fn commit_file_navigator_edit(
        &mut self,
        state: crate::runtime::object_navigation::FileNavigatorState,
    ) {
        if let Some(index)=state.sidebar_editing {
            let saved=crate::storage::navigator_location(self.current_user.0,self.current_session.0,index,Some(state.editor_text.as_bytes()));
            let _=crate::runtime::with_runtime(|r|{if let Some(n)=r.file_navigator.as_mut(){
                if let Ok(path)=saved {let _=n.navigate(path.as_bytes());n.cancel_edit();n.dialog_open=None;}
                else {n.workplace_notice=4;}
            }});
            return;
        }
        if state.paste_to_editing {
            let path=state.editor_text.as_bytes();
            let valid=crate::storage::object_inspect_path(path).is_ok_and(|(m,_)|
                m.space==crate::storage::object::Space::Personal && m.content_type==crate::storage::object::ContentType::Namespace);
            if valid {
                let mut destination=state;destination.active_namespace_ref=state.editor_text;
                self.file_clipboard(b'v',destination);
            } else {
                let _=crate::runtime::with_runtime(|r|{if let Some(n)=r.file_navigator.as_mut() {n.workplace_notice=4;}});
            }
            return;
        }
        if state.location_editing {
            let path = state.editor_text.as_bytes();
            if crate::storage::namespace_resolve(path).is_ok() {
                let _ = crate::runtime::with_runtime(|runtime| {
                    runtime.file_navigator.as_mut().map(|navigator| {
                        let result = navigator.navigate(path);
                        navigator.cancel_edit();
                        navigator.dialog_open = None;
                        result
                    })
                });
            }
            return;
        }
        if state.rename_editing {
            if let Some(entry) = navigator_child_nth(
                state.active_namespace_ref.as_bytes(),
                state.selected_index as usize,
            ) {
                if let Ok(destination) = crate::runtime::object_navigation::namespace_child_path(
                    state.active_namespace_ref.as_bytes(),
                    state.editor_text.as_bytes(),
                ) {
                    let _ = crate::storage::namespace_move(
                        &entry.path[..entry.path_len as usize],
                        destination.as_bytes(),
                    );
                }
            }
            let _ = crate::runtime::with_runtime(|runtime| {
                runtime.file_navigator.as_mut().map(|navigator| {
                    navigator.cancel_edit();
                    navigator.dialog_open = None;
                })
            });
        }
    }

    // ------------------------=
    // FUNC: navigate_file_navigator_parent
    // DESC: Navigates the File Navigator to its explicit parent NamespaceRef.
    // ------------------=
    fn navigate_file_navigator_parent(&mut self) {
        let _ = crate::runtime::with_runtime(|runtime| {
            let navigator = runtime.file_navigator.as_mut()?;
            let parent = crate::runtime::object_navigation::parent_path(
                navigator.active_namespace_ref.as_bytes(),
            )
            .ok()?;
            navigator.navigate(parent.as_bytes()).ok()
        });
    }

    // ------------------------=
    // FUNC: open_file_navigator_selection
    // DESC: Resolves and launches the selected object through its persisted compatible application default.
    // ------------------=
    fn open_file_navigator_selection(&mut self) {
        let state = crate::runtime::with_runtime(|runtime| runtime.file_navigator).flatten();
        let Some(state) = state else {
            return;
        };
        if (state.selected_index as usize)
            < crate::runtime::object_navigation::FILE_NAVIGATOR_NAVIGATION_ENTRY_COUNT
        {
            let _ = crate::runtime::with_runtime(|runtime| {
                runtime.file_navigator.as_mut().map(|navigator| {
                    navigator.navigate_navigation_entry(state.selected_index as usize)
                })
            });
            return;
        }
        let Some(entry) = navigator_child_nth(
            state.active_namespace_ref.as_bytes(),
            state.selected_index as usize,
        ) else {
            return;
        };
        let path = &entry.path[..entry.path_len as usize];
        if state.workplace_notice == 8 && crate::runtime::object_navigation::is_personal_trash(state.active_namespace_ref.as_bytes()) {
            self.restore_personal_trash_entry(path);
            return;
        }
        if let Ok((metadata, _)) = crate::storage::object_inspect_path(path) {
            let extension = crate::runtime::application_association::path_extension(path);
            let Some(content_kind) = crate::runtime::application_association::ContentKind::from_u8(metadata.content_type as u8) else {
                self.set_file_navigator_association_notice(5); return;
            };
            let handler = crate::runtime::with_runtime(|runtime| runtime.associations.resolve(content_kind, extension)).and_then(Result::ok);
            match handler {
                Some(handler) => self.open_file_with_handler(path, content_kind, extension, handler),
                _ => self.set_file_navigator_association_notice(5),
            }
        }
    }

    // ------------------------=
    // FUNC: open_file_with_handler
    // DESC: Validates a typed association, carries the selected path into app startup, and reports launch failures in File Navigator.
    // ------------------=
    fn open_file_with_handler(
        &mut self,
        path: &[u8],
        content_type: crate::runtime::application_association::ContentKind,
        extension: &[u8],
        handler: crate::runtime::application_association::ApplicationHandler,
    ) {
        use crate::runtime::application_association::LaunchAdapter;
        let staged = crate::runtime::with_runtime(|runtime| runtime.associations.stage_open(handler, path, content_type, extension));
        if !matches!(staged, Some(Ok(_))) {
            self.set_file_navigator_association_notice(5);
            return;
        }
        let launched = match handler.launch {
            LaunchAdapter::MediaPlayer => {
                #[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
                { python_commands::launch_media(self,Some(path)) }
                #[cfg(not(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64"))))]
                { false }
            }
            LaunchAdapter::TextEditor => {
                self.open_text_editor_path(path)
            }
            LaunchAdapter::FileNavigator => crate::runtime::with_runtime(|runtime| {
                runtime.file_navigator.as_mut().is_some_and(|navigator| navigator.navigate(path).is_ok())
            }).unwrap_or(false),
            LaunchAdapter::InstalledApplication(image) => crate::runtime::with_runtime(|runtime| {
                runtime.task_manager.launch(&mut runtime.execution, image).is_ok()
            }).unwrap_or(false),
        };
        if launched {
            if !matches!(handler.launch, LaunchAdapter::InstalledApplication(_)) {
                let _ = crate::runtime::with_runtime(|runtime| runtime.associations.take_open_request(handler.identity.bytes()));
            }
            self.set_file_navigator_association_notice(7);
        } else {
            let _ = crate::runtime::with_runtime(|runtime| runtime.associations.take_open_request(handler.identity.bytes()));
            self.set_file_navigator_association_notice(6);
        }
    }

    // ------------------------=
    // FUNC: set_file_navigator_association_notice
    // DESC: Publishes one bounded association success or error state in the File Navigator status region.
    // ------------------=
    fn set_file_navigator_association_notice(&mut self, notice: u8) {
        let _ = crate::runtime::with_runtime(|runtime| {
            if let Some(navigator) = runtime.file_navigator.as_mut() { navigator.workplace_notice = notice; }
        });
    }

    // ------------------------=
    // FUNC: open_text_editor_path
    // DESC: Loads one selected UTF-8 NamespaceRef into the native Text Editor window.
    // ------------------=
    fn open_text_editor_path(&mut self, path: &[u8]) -> bool {
        if let Some(tab)=self.existing_editor_tab(path) {
            self.switch_editor_tab(tab);
            self.open_text_editor();
            return true;
        }
        if !crate::storage::object_inspect_path(path).is_ok_and(|(m,_)|m.logical_size as usize<=crate::ui::text_editor::DOCUMENT_CAPACITY){return false;}
        let mut content = [0u8; crate::ui::text_editor::DOCUMENT_CAPACITY];
        let Ok((length, revision)) = crate::storage::editor_read_path(
            self.current_user.0, self.current_session.0, path, &mut content) else {
            return false;
        };
        if !TextDocument::accepts(&content[..length]) {return false;}
        if (self.editor_document_path_length!=0 || !self.editor_document.bytes().is_empty() || !self.editor_document.is_saved()) && !self.new_editor_tab() {return false;}
        if !self.editor_document.open(&content[..length]) {
            return false;
        }
        self.editor_memory_revision = revision;
        let path_length = path.len().min(self.editor_document_path.len());
        self.editor_document_path[..path_length].copy_from_slice(&path[..path_length]);
        self.editor_document_path_length = path_length;
        let name = crate::runtime::object_navigation::namespace_basename(path);
        let name_length = name.len().min(self.editor_document_name.len());
        self.editor_document_name[..name_length].copy_from_slice(&name[..name_length]);
        self.editor_document_name_length = name_length;
        self.detect_editor_language();
        self.editor_scroll_row = 0;
        self.open_text_editor();
        true
    }

    // ------------------------=
    // FUNC: input_text_editor
    // DESC: Applies bounded multiline editing and native close keyboard behavior.
    // ------------------=
    fn input_text_editor(&mut self, key: ConsoleKey) {
        if self.editor_dialog == EditorDialog::Unsaved {
            match key {
                ConsoleKey::Left | ConsoleKey::Up => {
                    self.system_focus = self.system_focus.saturating_sub(1)
                }
                ConsoleKey::Right | ConsoleKey::Down => {
                    self.system_focus = (self.system_focus + 1).min(2)
                }
                ConsoleKey::Tab(reverse) => {
                    self.system_focus = if reverse {
                        (self.system_focus + 2) % 3
                    } else {
                        (self.system_focus + 1) % 3
                    }
                }
                ConsoleKey::Enter => match self.system_focus.min(2) {
                    0 => self.resolve_editor_unsaved(UnsavedDecision::Cancel),
                    1 => self.resolve_editor_unsaved(UnsavedDecision::Discard),
                    _ => self.resolve_editor_unsaved(UnsavedDecision::Save),
                },
                ConsoleKey::Escape => self.resolve_editor_unsaved(UnsavedDecision::Cancel),
                _ => {}
            }
            return;
        }
        if self.editor_dialog != EditorDialog::None {
            if self.editor_picker.field != 2 && self.edit_system_text(key) {
                if self.editor_picker.field == 3 {
                    let len = self.command_length.min(crate::ui::object_picker::PATH);
                    self.editor_picker.query.path[..len].copy_from_slice(&self.command[..len]);
                    self.editor_picker.query.len = len;
                    self.refresh_editor_open_list();
                }
                self.editor_picker.error=0;return;
            }
            if matches!(key, ConsoleKey::Shortcut(b'f' | b'l')) {
                self.select_editor_picker_field(if matches!(key, ConsoleKey::Shortcut(b'f')) {3} else {1});
                return;
            }
            match key {
                ConsoleKey::Tab(_) => {
                    let next=if self.editor_dialog.opens_file() {match (self.editor_picker.field,key) {(2,ConsoleKey::Tab(false))|(3,ConsoleKey::Tab(true))=>1,(1,ConsoleKey::Tab(false))|(2,ConsoleKey::Tab(true))=>3,_=>2}}
                        else {(self.editor_picker.field+1)%3};
                    self.select_editor_picker_field(next);
                }
                ConsoleKey::Up | ConsoleKey::Down => {
                    let rows = self.editor_open_geometry().rows;
                    let picker = &mut self.editor_picker;
                    picker.selected = if matches!(key, ConsoleKey::Up) {picker.selected.saturating_sub(1)}
                        else {(picker.selected+1).min(picker.count.saturating_sub(1))};
                    picker.offset = picker.offset.min(picker.selected).max((picker.selected+1).saturating_sub(rows));
                }
                ConsoleKey::Enter => self.accept_editor_picker(),
                ConsoleKey::Escape => self.close_editor_dialog(),
                _ => {}
            }
            return;
        }
        if self.input_editor_tools(key) { self.reveal_editor_cursor(); return; }
        match key {
            ConsoleKey::Character(character) if (32..=126).contains(&character) => {
                if !self.editor_document.insert(character) {self.editor_tools.notice=b"Document is full (16 KiB). Save and split the file to continue.";}
                self.reveal_editor_cursor();
            }
            ConsoleKey::Enter => {
                let _ = self.editor_document.newline_indented();
                self.reveal_editor_cursor();
            }
            ConsoleKey::Backspace => {
                let _ = self.editor_document.backspace();
                self.reveal_editor_cursor();
            }
            ConsoleKey::Delete => {
                let _ = self.editor_document.delete();
            }
            ConsoleKey::Left => {
                let _ = self.editor_document.move_cursor(-1);
            }
            ConsoleKey::Right => {
                let _ = self.editor_document.move_cursor(1);
            }
            ConsoleKey::Home => {
                let _ = self.editor_document.move_cursor_to_line_edge(false);
            }
            ConsoleKey::End => {
                let _ = self.editor_document.move_cursor_to_line_edge(true);
            }
            ConsoleKey::Up => {
                let _ = self.editor_document.move_cursor_vertical(true);
            }
            ConsoleKey::Down => {
                let _ = self.editor_document.move_cursor_vertical(false);
            }
            ConsoleKey::Tab(false) => { self.editor_document.replace_selection(b"    "); }
            ConsoleKey::Tab(true) => { self.editor_document.outdent_line(); }
            ConsoleKey::Escape => { self.editor_document.set_cursor(self.editor_document.cursor()); self.editor_tools.selecting=false; }
            _ => {}
        }
        self.reveal_editor_cursor();
    }

    // ------------------------=
    // FUNC: enter_onboarding
    // DESC: Starts or resumes the durable first-boot identity workflow.
    // ------------------=
    fn enter_onboarding(&mut self) {
        if !crate::runtime::with_runtime(|r| r.identity.begin_onboarding().is_ok()).unwrap_or(false) {
            return;
        }
        self.mode = ConsoleMode::Onboarding;
        self.system_step = 0;
        self.system_focus = 1;
        self.reset_input();
        crate::runtime::with_runtime(|runtime| {
            if let Some(machine) = runtime.identity.machine() {
                let name = machine.display_name.as_bytes();
                self.onboarding_machine[..name.len()].copy_from_slice(name);
                self.onboarding_machine_length = name.len();
                self.system_step = 2;
            }
            if let Some(user) = runtime.identity.user_nth(0) {
                let handle = user.handle.as_bytes();
                let name = user.display_name.as_bytes();
                self.onboarding_handle[..handle.len()].copy_from_slice(handle);
                self.onboarding_handle_length = handle.len();
                self.onboarding_name[..name.len()].copy_from_slice(name);
                self.onboarding_name_length = name.len();
                self.current_user = user.id;
                // A restarted first boot asks for the existing credential again before
                // completing. This reconstructs authority without persisting a password
                // or relying on volatile wizard input from the interrupted session.
                self.system_step = 4;
            }
        });
        let _ = crate::runtime::persist_identity_state();
        crate::output_text(b"[onboarding] first-boot experience started\n");
    }

    // ------------------------=
    // FUNC: enter_desktop
    // DESC: Enters the minimal authenticated graphical shell.
    // ------------------=
    fn enter_desktop(&mut self) {
        self.accounts_cancel();
        self.cancel_account_password();
        console_clock::load_settings();
        crate::output_text(b"[desktop] enter begin\n");
        self.reset_app_assistant_session();
        self.cancel_node_pairing_input();
        self.mode = ConsoleMode::Desktop;
        self.synchronize_workplace();
        if crate::runtime::with_runtime(|r| r.identity.remember_desktop_user(self.current_user, self.current_session)).unwrap_or(false) {
            let _ = crate::runtime::persist_identity_state();
        }
        self.refresh_task_automation();
        self.desktop_app = DesktopAppKind::None;
        self.system_focus = 0;
        self.ai_chat_focus = 0;
        self.shell_menu = 0;
        self.settings_editing = false;
        self.settings_accent_dirty = false;
        self.settings_primary_dirty = false;
        self.settings_effects_dirty = false;
        self.settings_effect_dragging = None;
        self.settings_timeout_dragging = false;
        self.settings_scroll_dragging = false;
        self.settings_window_dragging = false;
        self.settings_window_resizing = None;
        self.home_window_dragging = false;
        self.home_window_resizing = None;
        self.app_window_dragging = false;
        self.app_window_resizing = None;
        self.home_dragging_item = None;
        crate::ui::desktop_drag::finish(false, 0, true);
        crate::output_text(b"[desktop] state reset\n");
        self.spatial_preserve_world_appearance();
        crate::output_text(b"[desktop] world appearance preserved\n");
        self.sync_icon_theme();
        self.sync_settings_theme();
        self.sync_accent();
        self.sync_primary();
        self.sync_background_effects();
        crate::output_text(b"[desktop] appearance synchronized\n");
        self.spatial_apply_world_appearance();
        crate::output_text(b"[desktop] world appearance applied\n");
        self.sync_ai_chat_preferences();
        crate::output_text(b"[desktop] AI preferences synchronized\n");
        self.refresh_desktop_items();
        crate::output_text(b"[desktop] objects refreshed\n");
        self.reset_input();
        self.voice_autostart_after_ns = crate::runtime::ai::qwen::workers::clock_ns();
        crate::output_text(b"[desktop] voice autostart scheduled\n");
        crate::output_text(b"[shell] top bar ready\n[shell] Infinity menu ready\n[settings] graphical settings ready\n");
    }

    // ------------------------=
    // FUNC: begin_authentication_success
    // DESC: Gates input and starts the shared sign-in or resume success choreography before desktop entry.
    // ------------------=
    fn begin_authentication_success(&mut self, restore_locked_layout: bool) {
        #[cfg(all(target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
        crate::runtime::login_microphone::stop();
        crate::output_text(b"[login] verified; releasing login voice capture\n");
        #[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
        crate::runtime::ai::voice_conversation::sync_login_listener(None);
        crate::output_text(b"[login] login voice released; starting success animation\n");
        self.authentication_restore_locked_layout = restore_locked_layout;
        let _ = crate::system_sounds::play_login_resident();
        self.authentication_tick_ns = crate::ui::performance::monotonic_ns();
        self.authentication_success.begin();
    }

    // ------------------------=
    // FUNC: finish_authentication_success
    // DESC: Commits the authenticated desktop only after the final water-ripple keyframe.
    // ------------------=
    fn finish_authentication_success(&mut self) {
        crate::output_text(b"[login] success animation complete; entering desktop\n");
        let restore_locked_layout = core::mem::replace(
            &mut self.authentication_restore_locked_layout,
            false,
        );
        self.authentication_tick_ns = None;
        self.enter_desktop();
        crate::output_text(b"[login] desktop entered; restoring layout\n");
        if restore_locked_layout {
            if let Some(layout) = self.locked_desktop_layout.restore() {
                self.restore_desktop_layout(layout);
            }
        } else {
            let _ = self.restore_persisted_desktop_layout();
        }
        self.schedule_login_welcome();
        crate::output_text(b"[login] desktop layout restored\n");
    }

    // ------------------------=
    // FUNC: sync_ai_chat_preferences
    // DESC: Applies the authenticated user's persistent chat visibility and model choice.
    // ------------------=
    fn sync_ai_chat_preferences(&mut self) {
        crate::runtime::ai::with_ai_runtime(|runtime| runtime.bind_chat_owner(self.current_user.0));
        let seed=crate::runtime::with_runtime(|runtime|{
            let name=runtime.identity.user(self.current_user)?.display_name;
            let wake=runtime.identity.voice_profile(self.current_user)?.wake_word;
            Some((name,wake))
        }).flatten();
        let document=seed.and_then(|(name,wake)|crate::storage::hermes_memory(
            self.current_user.0,self.current_session.0,name.as_bytes(),wake.phrase(),None).ok());
        crate::runtime::ai::with_ai_runtime(|runtime|runtime.load_hermes_memory(self.current_session.0,document));
        let mut intelligence=[0u8;crate::runtime::ai::intelligence::MAX_STATE_BYTES];
        if let Ok(length)=crate::storage::intelligence_state_load(self.current_user.0,self.current_session.0,&mut intelligence) {
            let _=crate::runtime::ai::with_ai_runtime(|runtime|runtime.restore_intelligence(&intelligence[..length],self.current_user.0,&crate::runtime::ai::intelligence::InstalledCapabilities));
        }
        let preferences =
            crate::runtime::with_runtime(|runtime| runtime.identity.ai_profile(self.current_user))
                .flatten();
        if let Some(profile) = preferences {
            if !profile.chat_enabled { let mut widgets=crate::ui::desktop_widgets::current(); widgets.visible &= !2; crate::ui::desktop_widgets::publish(widgets); }
            let memory = crate::runtime::with_runtime(|runtime| {
                runtime
                    .identity
                    .read_ai_memory(self.current_user, self.current_user)
                    .ok()
            })
            .flatten();
            crate::runtime::ai::with_ai_runtime(|runtime| {
                runtime.chat.set_enabled(profile.chat_enabled);
                runtime
                    .chat
                    .select_model_index(profile.chat_model_index as usize);
                if let Some(memory) = memory {
                    runtime.chat.set_memory(memory);
                }
            });
        }
    }

    // ------------------------=
    // FUNC: submit_ai_chat_input
    // DESC: Submits one chat turn and durably checkpoints any semantic-memory change.
    // ------------------=
    fn submit_ai_chat_input(&mut self) {
        if !self.ai_chat_allowed() || self.ai_chat_preparing() {
            return;
        }
        if crate::runtime::ai::with_ai_runtime(|ai| ai.submit_paired_widget(self.current_user,self.current_session)) { return; }
        if self.submit_decision_widget_input() { return; }
        self.publish_assistant_source_context(true);
        let memory = crate::runtime::ai::with_ai_runtime(|runtime| {
            if !runtime.submit_chat() {
                return None;
            }
            runtime.chat.take_memory_update()
        });
        let Some(memory) = memory else {
            return;
        };
        let user = self.current_user;
        let updated = crate::runtime::with_runtime(|runtime| {
            runtime.identity.update_ai_memory(user, user, memory)
        })
        .transpose()
        .is_ok();
        if updated {
            let _ = crate::runtime::persist_identity_state();
        }
    }

    // ------------------------=
    // FUNC: dispatch_ai_control
    // DESC: Uses the ordinary desktop workflows for bounded AI tools and checks the resulting window state.
    // ------------------=
    fn dispatch_ai_control(&mut self, command: crate::runtime::ai::control::Command) -> Option<bool> {
        use crate::runtime::ai::control::Command;
        if command.requires_app_ready() && (self.editor_dialog != EditorDialog::None || self.settings_editing) { return Some(false); }
        match command {
            Command::ImageGenerate => return Some(self.dispatch_image_generation()),
            Command::Setting(request) => return Some(self.dispatch_setting(request)),
            Command::Gravity(request) => return Some(self.gravity_request(request)),
            Command::Clock(request) => return Some(self.dispatch_clock(request)),
            Command::Memory(request) => return Some(crate::runtime::ai::with_ai_runtime(|ai| ai.memory_action(self.current_user.0,self.current_session.0,request))),
            Command::Shell(action) => {
                use crate::runtime::ai::control::ShellAction as S;
                use crate::drivers::input::desktop_shortcuts::DesktopAction as D;
                match action {
                    S::Logout=>return Some(self.sign_out_session()),
                    S::PreviousMonth|S::NextMonth|S::Today=>{
                        crate::ui::status_menu::navigate(match action {S::PreviousMonth=>-1,S::NextMonth=>1,_=>0});self.open_shell_menu(15);
                    },
                    S::ShowOverview|S::HideOverview=>{
                        let mut state=crate::ui::desktop_widgets::current();
                        if action==S::ShowOverview {state.visible|=1;}else{state.visible&=!1;}
                        crate::ui::desktop_widgets::publish(state);return Some(self.checkpoint_desktop_layout());
                    },
                    S::FocusLens|S::Peek=>self.desktop_effect_action(if action==S::FocusLens {D::FocusLens}else{D::PeekThrough}),
                    _=>self.window_workflow(match action {S::SnapLeft=>D::SnapLeft,S::SnapRight=>D::SnapRight,S::Center=>D::Center,
                        S::NextWindow=>D::Cycle,S::Grow=>D::Grow,_=>D::Shrink}),
                }
                return Some(true);
            },
            Command::SourceUpdateCurrent => return Some(self.dispatch_assistant_source_update()),
            Command::Context(request) => {
                if !self.ai_chat_allowed() {return Some(false);}
                if let Some(app)=request.target {
                    if self.dispatch_ai_window(app,false)!=Some(true) {
                        use crate::runtime::ai::control::App;
                        let open=match app {App::TextEditor=>Command::TextEditor,App::FileNavigator=>Command::FileNavigator,
                            App::Browser=>Command::Browser,App::Settings=>Command::Settings,App::Terminal=>Command::Terminal,
                            App::TaskManager=>Command::TaskManager,App::Launcher=>Command::Launcher};
                        if self.dispatch_ai_control(open)!=Some(true) {return Some(false);}
                    }
                }
                return Some(self.dispatch_context_request(&request.bytes[..request.length]));
            },
            Command::SettingsSection(section) => {self.open_settings(section as usize);return Some(self.settings_open);},
            Command::Spatial => {self.spatial_open();return Some(self.spatial.open);},
            Command::Holographic => {self.holographic_open();return Some(self.spatial.open);},
            Command::WorldShift => {self.worldshift_open();return Some(self.spatial.open);},
            Command::LaunchEntry(index) => {
                let Some(entry)=crate::ui::app_launcher::LAUNCHER_APPS.get(index) else{return Some(false);};
                self.activate_launcher_action(entry.action);return Some(true);
            },
            Command::LaunchGenerated(name) => return Some(self.launch_registered_application(&name.bytes[..name.length])),
            Command::Menu(menu) => {self.open_shell_menu(menu);return Some(self.mode==ConsoleMode::SystemMenu);},
            Command::AiInstructionMapping => {
                self.open_text_editor_path(crate::runtime::ai::mapping::PATH);
                return Some(self.editor_window.visible && self.desktop_app == DesktopAppKind::TextEditor
                    && self.editor_document_path[..self.editor_document_path_length] == *crate::runtime::ai::mapping::PATH);
            },
            Command::Focus(app) => return self.dispatch_ai_window(app, false),
            Command::Close(app) => return self.dispatch_ai_window(app, true),
            Command::NativeWindow(name, action) => {
                let name = &name.bytes[..name.length];
                if let Some(app) = crate::runtime::ai::control::App::named(name) {
                    if self.dispatch_ai_window(app, false) != Some(true) { return Some(false); }
                    let request = match action {
                        crate::ui::window::WindowControl::Minimize => b"minimize".as_slice(),
                        crate::ui::window::WindowControl::Maximize => b"maximize".as_slice(),
                        crate::ui::window::WindowControl::Restore => b"restore".as_slice(),
                        _ => return Some(false),
                    };
                    return Some(self.dispatch_context_request(request));
                }
                return Some(self.dispatch_native_window(Some(name), action).unwrap_or(false));
            },
            Command::CloseActive => {
                if let Some(result) = self.dispatch_native_window(None, crate::ui::window::WindowControl::Close) { return Some(result); }
                if self.spatial.open {self.spatial_close();return Some(true);}
                use crate::runtime::ai::control::App;
                let app = if self.mode == ConsoleMode::AppLauncher { App::Launcher }
                    else if self.mode == ConsoleMode::Settings { App::Settings }
                    else { match self.desktop_app {
                        DesktopAppKind::TextEditor => App::TextEditor,
                        DesktopAppKind::CommandWindow => App::Terminal,
                        DesktopAppKind::TaskManager => App::TaskManager,
                        DesktopAppKind::Browser => App::Browser,
                        DesktopAppKind::None => App::FileNavigator,
                    }};
                return self.dispatch_ai_window(app, true);
            }
            _ => {}
        }
        let image = match command {
            Command::TextEditor => Some(crate::runtime::task_manager::IMAGE_TEXT_EDITOR),
            Command::Terminal => Some(crate::runtime::task_manager::IMAGE_COMMAND_WINDOW),
            Command::TaskManager => Some(crate::runtime::task_manager::IMAGE_TASK_MANAGER),
            _ => None,
        };
        if image.is_some_and(|id| !self.ensure_app_task(id)) { return Some(false); }
        Some(match command {
            Command::TextEditor => { self.open_text_editor(); self.editor_window.visible && self.desktop_app == DesktopAppKind::TextEditor }
            Command::FileNavigator => self.open_file_navigator_window(home_location_path(0)).is_some(),
            Command::Browser => {
                #[cfg(feature="native-browser")]
                { browser_controller::open_home(self); self.browser_window.visible && self.desktop_app == DesktopAppKind::Browser }
                #[cfg(not(feature="native-browser"))]
                { false }
            }
            Command::Settings => { self.open_settings(0); self.settings_open && self.mode == ConsoleMode::Settings }
            Command::Terminal => { self.open_command_window(); self.command_window.visible && self.desktop_app == DesktopAppKind::CommandWindow }
            Command::TaskManager => { self.open_task_manager(); self.task_manager_window.visible && self.desktop_app == DesktopAppKind::TaskManager }
            Command::Launcher => { self.open_app_launcher(); self.mode == ConsoleMode::AppLauncher }
            _ => false,
        })
    }

    // ------------------------=
    // FUNC: dispatch_native_window
    // DESC: Routes owned native Python windows or the existing C UIKit host through their ordinary lifecycle controls.
    // ------------------=
    fn dispatch_native_window(&mut self, name: Option<&[u8]>, action: crate::ui::window::WindowControl) -> Option<bool> {
        #[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
        if let Some(result) = python_commands::gui_control(self, name, action) { return Some(result); }
        #[cfg(all(feature="native-compiler",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
        if compiler_commands::owns_uikit_window(self, name) {
            use crate::ui::{window::WindowControl as W, app_launcher::minimized_shelf as S};
            #[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
            python_commands::release_gui_keyboard();
            match action {
                W::Close => return Some(compiler_commands::close_uikit()),
                W::Focus => self.window_action(S::COMMAND, S::Action::Restore),
                W::Restore => {
                    self.window_action(S::COMMAND, S::Action::Restore);
                    if self.app_window_maximized { self.toggle_window_maximized(1); }
                },
                W::Maximize => self.window_action(S::COMMAND, S::Action::Maximize),
                W::Minimize => { self.window_action(S::COMMAND, S::Action::Restore); self.minimize_desktop_app(); },
            }
            return Some(true);
        }
        let _ = (name, action);
        None
    }

    // ------------------------=
    // FUNC: dispatch_ai_window
    // DESC: Finds an existing app without launching duplicates and preserves native unsaved-document prompts on close.
    // ------------------=
    fn dispatch_ai_window(&mut self, app: crate::runtime::ai::control::App, close: bool) -> Option<bool> {
        use crate::runtime::ai::control::App;
        use crate::ui::app_launcher::minimized_shelf as shelf;
        if app == App::Launcher {
            if self.mode != ConsoleMode::AppLauncher { return Some(false); }
            if close { self.close_app_launcher(); }
            return Some(true);
        }
        let (id, visible) = match app {
            App::TextEditor => (shelf::EDITOR, self.editor_window.visible),
            App::Terminal => (shelf::COMMAND, self.command_window.visible),
            App::TaskManager => (shelf::TASKS, self.task_manager_window.visible),
            App::Browser => (shelf::BROWSER, self.browser_window.visible),
            App::Settings => (shelf::SETTINGS, self.settings_open),
            App::FileNavigator => {
                let index = crate::runtime::with_runtime(|r| r.file_navigators.active_index().or_else(||
                    (0..crate::runtime::object_navigation::MAX_FILE_NAVIGATOR_INSTANCES)
                        .find(|&i| r.file_navigators.window(i).is_some()))).flatten();
                let Some(index) = index else { return Some(false); };
                (index, true)
            }
            App::Launcher => return Some(false),
        };
        if !visible && shelf::current().mask & (1 << id) == 0 { return Some(false); }
        #[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
        python_commands::release_gui_keyboard();
        self.window_action(id, if close { shelf::Action::Close } else { shelf::Action::Restore });
        if close && self.editor_dialog == EditorDialog::Unsaved { return None; }
        if close && app == App::TaskManager && crate::ui::task_management::current().state.mode != crate::ui::task_management::Mode::Browse {
            return None;
        }
        Some(true)
    }

    // ------------------------=
    // FUNC: persist_ai_chat_preferences
    // DESC: Commits desktop chat visibility and selected model to the user's native identity object.
    // ------------------=
    fn persist_ai_chat_preferences(&mut self) {
        let (enabled, model_index) = crate::runtime::ai::with_ai_runtime(|runtime| {
            (
                runtime.chat.enabled(),
                runtime.chat.selected_model_index() as u8,
            )
        });
        let user = self.current_user;
        let updated = crate::runtime::with_runtime(|runtime| {
            runtime
                .identity
                .update_ai_chat_preferences(user, user, enabled, model_index)
        })
        .transpose()
        .is_ok();
        if updated {
            let _ = crate::runtime::persist_identity_state();
        }
    }

    // ------------------------=
    // FUNC: set_ai_chat_enabled
    // DESC: Enables or disables the desktop AI surface and persists the authenticated preference.
    // ------------------=
    fn set_ai_chat_enabled(&mut self, enabled: bool) {
        #[cfg(target_os="none")]
        if !enabled { crate::runtime::ai::voice_conversation::stop(crate::runtime::execution::SecurityIdentity(self.current_session.0)); }
        let mut widgets=crate::ui::desktop_widgets::current();
        if enabled { widgets.visible |= 2; } else { widgets.visible &= !2; }
        crate::ui::desktop_widgets::publish(widgets);
        let _=self.checkpoint_desktop_layout();
        let changed = crate::runtime::ai::with_ai_runtime(|runtime| {
            let changed = runtime.chat.enabled() != enabled;
            runtime.chat.set_enabled(enabled);
            changed
        });
        self.ai_chat_focus = 0;
        if changed {
            crate::bootstrap::system_ui_settings_changed();
            crate::ui::ai_widget::publish_menu(Default::default());
            self.persist_ai_chat_preferences();
        }
    }

    // ------------------------=
    // FUNC: ai_chat_allowed
    // DESC: Reads the authenticated user's durable desktop AI chat grant before widget actions run.
    // ------------------=
    fn ai_chat_allowed(&self) -> bool {
        crate::runtime::with_runtime(|runtime| {
            runtime
                .identity
                .ai_profile(self.current_user)
                .map(|profile| profile.chat_enabled)
        })
        .flatten()
        .unwrap_or(false)
    }

    // ------------------------=
    // FUNC: voice_microphone_allowed
    // DESC: Reads the authenticated user's durable voice and microphone grant for the desktop AI widget.
    // ------------------=
    fn voice_microphone_allowed(&self) -> bool {
        crate::runtime::with_runtime(|runtime| {
            runtime
                .identity
                .voice_profile(self.current_user)
                .map(|profile| {
                    profile.enabled
                        && profile.activation
                            != crate::runtime::identity::VoiceActivation::Disabled
                })
        })
        .flatten()
        .unwrap_or(false)
    }

    // ------------------------=
    // FUNC: set_voice_microphone_enabled
    // DESC: Persists the user's desktop voice and microphone grant and stops capture when revoked.
    // ------------------=
    fn set_voice_microphone_enabled(&mut self, enabled: bool) {
        #[cfg(target_os = "none")]
        if !enabled {
            crate::runtime::ai::voice_conversation::stop(
                crate::runtime::execution::SecurityIdentity(self.current_session.0),
            );
        }
        let activation = if enabled {
            crate::runtime::identity::VoiceActivation::Continuous
        } else {
            crate::runtime::identity::VoiceActivation::Disabled
        };
        let user = self.current_user;
        let updated = crate::runtime::with_runtime(|runtime| {
            runtime
                .identity
                .update_voice_profile(user, user, enabled, activation)
        })
        .is_some_and(|result|result.is_ok());
        if updated {
            let _ = crate::runtime::persist_identity_state();
            self.voice_autostart_after_ns=if enabled{0}else{u64::MAX};
            self.redraw();
        }
    }

    // ------------------------=
    // FUNC: toggle_voice_microphone
    // DESC: Flips the durable voice and microphone grant from Settings using the current user profile.
    // ------------------=
    fn toggle_voice_microphone(&mut self) {
        let enabled = self.voice_microphone_allowed();
        self.set_voice_microphone_enabled(!enabled);
    }

    // ------------------------=
    // FUNC: cycle_voice_wake_word
    // DESC: Selects and persists the next supported local wake phrase for the authenticated user.
    // ------------------=
    fn cycle_voice_wake_word(&mut self) {
        let user = self.current_user;
        let next=crate::runtime::with_runtime(|runtime|runtime.identity.voice_profile(user).map(|p|p.wake_word.next())).flatten();
        let updated=next.is_some_and(|wake|crate::runtime::ai::with_ai_runtime(|runtime|
            runtime.save_hermes_field(b"wake_word",wake.phrase())));
        if updated {
            let _ = crate::runtime::persist_identity_state();
            self.redraw();
        }
    }

    // ------------------------=
    // FUNC: select_next_chat_model
    // DESC: Selects the next installed chat model and persists the choice.
    // ------------------=
    fn select_next_chat_model(&mut self) {
        let changed = crate::runtime::ai::with_ai_runtime(|runtime| {
            let previous = runtime.chat.selected_model();
            runtime.chat.select_next_model();
            previous != runtime.chat.selected_model()
        });
        if changed { crate::bootstrap::system_ui_settings_changed(); }
        self.persist_ai_chat_preferences();
    }

    // ------------------------=
    // FUNC: ensure_app_task
    // DESC: Registers one singleton GUI application's live execution context when needed.
    // ------------------=
    fn ensure_app_task(&mut self, image_identity: u32) -> bool {
        let launched = crate::runtime::with_runtime(|runtime| {
            for index in 0..runtime.execution.count() {
                if let Some(context)=runtime.execution.nth(index).filter(|c|c.image_identity==image_identity && c.service_identity==0) {
                    if context.state!=crate::runtime::execution::ContextState::Stopped {return true;}
                    let handle=context.handle;
                    return runtime.task_manager.relaunch(&mut runtime.execution,handle).is_ok();
                }
            }
            runtime
                    .task_manager
                    .launch(&mut runtime.execution, image_identity).is_ok()
        }).unwrap_or(false);
        if !launched {
            let mut name = crate::runtime::console_execution::Bytes::<48>::new();
            crate::runtime::with_runtime(|runtime| name.write(runtime.task_manager.application_name(image_identity)));
            self.report_launch_error(name.bytes(), b"Task Manager could not start the application (APP-LAUNCH).");
        }
        launched
    }

    // ------------------------=
    // FUNC: end_surface_task
    // DESC: Stops the singleton context on window close; minimizing preserves its handle.
    // ------------------=
    fn end_surface_task(&self,image:u32) {
        crate::runtime::with_runtime(|r|{
            let handle=(0..r.execution.count()).filter_map(|i|r.execution.nth(i))
                .find(|c|c.service_identity==0&&c.image_identity==image&&c.state!=crate::runtime::execution::ContextState::Stopped).map(|c|c.handle);
            if let Some(h)=handle {let _=r.task_manager.end(&mut r.execution,h);}
        });
    }

    // ------------------------=
    // FUNC: open_text_editor
    // DESC: Opens the native multiline Text Editor as an authenticated desktop window.
    // ------------------=
    fn open_text_editor(&mut self) {
        if !self.ensure_app_task(crate::runtime::task_manager::IMAGE_TEXT_EDITOR) {return;}
        crate::ui::app_launcher::minimized_shelf::set(crate::ui::app_launcher::minimized_shelf::EDITOR, false);
        if self.mode != ConsoleMode::Desktop {
            self.enter_desktop();
        }
        self.store_active_app_window();
        self.desktop_app = DesktopAppKind::TextEditor;
        self.editor_window.visible = true;
        self.load_active_app_window();
        self.app_window_dragging = false;
        self.app_window_resizing = None;
        let _ = self.checkpoint_desktop_layout();
    }

    // ------------------------=
    // FUNC: open_command_window
    // DESC: Opens the native Infinity Console language inside a desktop command window.
    // ------------------=
    fn open_command_window(&mut self) {
        if crate::ui::installer_template::navigation::scene() != 0 {
            self.store_active_app_window();
            self.desktop_app = DesktopAppKind::CommandWindow;
            self.load_active_app_window();
        }
        let restored = self.close_authored_destination();
        crate::ui::app_launcher::minimized_shelf::set(crate::ui::app_launcher::minimized_shelf::COMMAND, false);
        if !self.ensure_app_task(crate::runtime::task_manager::IMAGE_COMMAND_WINDOW){return;}
        if self.mode != ConsoleMode::Desktop {
            self.enter_desktop();
        }
        self.store_active_app_window();
        self.desktop_app = DesktopAppKind::CommandWindow;
        self.command_window.visible = true;
        self.load_active_app_window();
        self.app_window_dragging = false;
        self.app_window_resizing = None;
        if !self.command_window_suspended && !restored {
            self.publish_command_terminal();
            let _terminal_capture=crate::ui::command_terminal::Capture::new(true);
            self.reset_input();
            self.output.clear();
            self.print_motd();
        }
        self.command_window_suspended = false;
        crate::output_text(b"[ui] desktop command window opened\n");
        let _ = self.checkpoint_desktop_layout();
    }

    // ------------------------=
    // FUNC: open_task_manager
    // DESC: Opens the live graphical Task Manager and registers its application context.
    // ------------------=
    fn open_task_manager(&mut self) {
        if !self.ensure_app_task(crate::runtime::task_manager::IMAGE_TASK_MANAGER) {return;}
        crate::ui::app_launcher::minimized_shelf::set(crate::ui::app_launcher::minimized_shelf::TASKS, false);
        if self.mode != ConsoleMode::Desktop {
            self.enter_desktop();
        }
        self.store_active_app_window();
        self.desktop_app = DesktopAppKind::TaskManager;
        self.task_manager_window.visible = true;
        self.load_active_app_window();
        self.refresh_task_manager_output();
    }

    // ------------------------=
    // FUNC: checkpoint_active_file_navigator
    // DESC: Commits the active File Navigator state and geometry before another layer is raised.
    // ------------------=
    fn checkpoint_active_file_navigator(&mut self) {
        let state = crate::runtime::with_runtime(|runtime| runtime.file_navigator).flatten();
        let Some(state) = state else { return };
        let window = crate::runtime::object_navigation::FileNavigatorWindow {
            state,
            task_handle: crate::runtime::with_runtime(|runtime| {
                runtime
                    .file_navigators
                    .active_index()
                    .and_then(|index| runtime.file_navigators.window(index))
                    .map(|window| window.task_handle)
            })
            .flatten()
            .unwrap_or(0),
            x: self.home_window_x,
            y: self.home_window_y,
            width: self.home_window_width,
            height: self.home_window_height,
            maximized: self.home_window_maximized,
            visible: self.home_window_visible,
            z_order: crate::runtime::with_runtime(|runtime| {
                runtime
                    .file_navigators
                    .active_index()
                    .and_then(|index| runtime.file_navigators.window(index))
                    .map(|window| window.z_order)
            })
            .flatten()
            .unwrap_or(1),
        };
        let _ =
            crate::runtime::with_runtime(|runtime| runtime.file_navigators.update_active(window));
    }

    // ------------------------=
    // FUNC: load_file_navigator_window
    // DESC: Raises one navigator layer and loads its independent state into the active window engine.
    // ------------------=
    fn load_file_navigator_window(&mut self, index: usize) -> bool {
        // Close/minimize/restore may already have selected the destination slot.
        // Never overwrite that slot with the previously displayed window's state.
        let active = crate::runtime::with_runtime(|runtime| runtime.file_navigators.active_index())
            .flatten();
        if active != Some(index) {
            self.checkpoint_active_file_navigator();
        }
        let window = crate::runtime::with_runtime(|runtime| {
            let window = runtime.file_navigators.raise(index)?;
            runtime.file_navigator = Some(window.state);
            Some(window)
        })
        .flatten();
        let Some(window) = window else { return false };
        self.store_active_app_window();
        self.desktop_app = DesktopAppKind::None;
        self.home_window_x = window.x;
        self.home_window_y = window.y;
        self.home_window_width = window.width;
        self.home_window_height = window.height;
        self.home_window_maximized = window.maximized;
        self.home_window_visible = window.visible;
        true
    }

    // ------------------------=
    // FUNC: open_file_navigator_window
    // DESC: Launches a new independently functional File Navigator layer at the requested namespace.
    // ------------------=
    fn open_file_navigator_window(&mut self, path: &[u8]) -> Option<u16> {
        let named_home=crate::storage::provision_user_home(self.current_user.0).ok();
        let owned_path=named_home.and_then(|home|{
            if path==b"/home/default"{Some(home)}
            else if let Some(child)=path.strip_prefix(b"/home/default/"){home.child(child)}else{None}
        });
        let path=owned_path.as_ref().map(|p|p.as_bytes()).unwrap_or(path);
        let downloads=infinity_browser_core::download::owner_directory(self.current_user.0);
        let path=if path==b"/home/default/downloads"{downloads.as_slice()}else{path};
        self.checkpoint_active_file_navigator();
        let launched = crate::runtime::with_runtime(|runtime| {
            use crate::runtime::{execution::ContextState, task_manager::IMAGE_FILE_NAVIGATOR};
            if runtime.file_navigators.count() == crate::runtime::object_navigation::MAX_FILE_NAVIGATOR_INSTANCES {return None;}
            let stopped = (0..runtime.execution.count()).filter_map(|i| runtime.execution.nth(i))
                .find(|c| c.image_identity == IMAGE_FILE_NAVIGATOR && c.state == ContextState::Stopped)
                .map(|c| c.handle);
            let handle = if let Some(h) = stopped {
                runtime.task_manager.relaunch(&mut runtime.execution,h).ok()?;h
            } else { runtime.task_manager.launch(&mut runtime.execution, IMAGE_FILE_NAVIGATOR).ok()? };
            let index = match runtime.file_navigators.launch(path, handle.0) {
                Ok(index) => index,
                Err(_) => {
                    if stopped.is_some(){let _=runtime.task_manager.end(&mut runtime.execution,handle);}
                    else{let _=runtime.execution.destroy(handle);}
                    return None;
                }
            };
            let window = runtime.file_navigators.window(index)?;
            runtime.file_navigator = Some(window.state);
            Some(window)
        })
        .flatten();
        let Some(window) = launched else { return None };
        self.store_active_app_window();
        self.desktop_app = DesktopAppKind::None;
        self.home_window_x = window.x;
        self.home_window_y = window.y;
        self.home_window_width = window.width;
        self.home_window_height = window.height;
        self.home_window_maximized = window.maximized;
        self.home_window_visible = true;
        self.home_selected_item = None;
        self.enter_desktop();
        Some(window.task_handle)
    }

    // ------------------------=
    // FUNC: inactive_file_navigator_at_pointer
    // DESC: Finds the topmost non-active navigator whose window or attached assistant tab contains the pointer.
    // ------------------=
    fn inactive_file_navigator_at_pointer(&self) -> Option<usize> {
        crate::runtime::with_runtime(|runtime| {
            let active = runtime.file_navigators.active_index();
            if let Some(index) = runtime
                .file_navigators
                .topmost_at(self.pointer_x, self.pointer_y)
                .filter(|index| Some(*index) != active)
            {
                return Some(index);
            }
            let layout = SystemLayout::new(
                self.system.framebuffer_width,
                self.system.framebuffer_height,
            );
            let point = crate::ui::geometry::Point {
                x: self.system.framebuffer_width as i32 * self.pointer_x / 1000,
                y: self.system.framebuffer_height as i32 * self.pointer_y / 1000,
            };
            for layer in (0..crate::runtime::object_navigation::MAX_FILE_NAVIGATOR_INSTANCES).rev()
            {
                let Some((index, navigator)) = runtime.file_navigators.back_to_front(layer) else {
                    continue;
                };
                if Some(index) == active || !navigator.visible {
                    continue;
                }
                let (x, y, width, height) = layout.home_window_geometry_sized(
                    navigator.x,
                    navigator.y,
                    navigator.width,
                    navigator.height,
                    navigator.maximized,
                );
                let window = crate::ui::geometry::Rect {
                    x: x as i32,
                    y: y as i32,
                    width: width as u32,
                    height: height as u32,
                };
                let panel = crate::ui::app_assistant::read(5 + index);
                let toggle = crate::ui::app_assistant::geometry_in_viewport(
                    window,
                    self.system.framebuffer_width,
                    layout.scale(),
                    panel.expanded,
                )
                .toggle;
                if toggle.contains(point) {
                    return Some(index);
                }
            }
            None
        })
        .flatten()
    }

    // ------------------------=
    // FUNC: minimize_desktop_app
    // DESC: Hides a native app without clearing its document, command output, or interaction state.
    // ------------------=
    fn minimize_desktop_app(&mut self) {
        if let Some(id) = self.shelf_app_id() { crate::ui::app_launcher::minimized_shelf::set(id, true); }
        self.store_active_app_window();
        match self.desktop_app {
            DesktopAppKind::TextEditor => self.editor_window.visible = false,
            DesktopAppKind::CommandWindow => {
                self.command_window.visible = false;
                self.command_window_suspended = true;
            }
            DesktopAppKind::TaskManager => self.task_manager_window.visible = false,
            DesktopAppKind::Browser => self.browser_window.visible = false,
            DesktopAppKind::None => return,
        }
        self.desktop_app = DesktopAppKind::None;
        self.app_window_dragging = false;
        self.app_window_resizing = None;
        self.shell_menu = 0;
        let _ = self.checkpoint_desktop_layout();
    }

    // ------------------------=
    // FUNC: close_desktop_app
    // DESC: Guards dirty Text Editor closure and dismisses other active desktop applications immediately.
    // ------------------=
    fn close_desktop_app(&mut self) {
        if self.desktop_app == DesktopAppKind::TaskManager {
            let mut view = crate::ui::task_management::current();
            if view.state.mode != crate::ui::task_management::Mode::Browse {
                view.state.feedback = crate::ui::task_management::Feedback::SaveOrCancel;
                crate::ui::task_management::publish(view);
                self.redraw();
                return;
            }
        }
        if self.desktop_app==DesktopAppKind::CommandWindow && self.terminal_edit_close() {crate::ui::terminal_edit::mutate(|s|s.closing_window=true);self.redraw();return;}
        self.cancel_account_password();
        if self.close_authored_destination() { self.redraw(); return; }
        if self.desktop_app==DesktopAppKind::CommandWindow && compiler_commands::close_uikit() {
            self.redraw();
            return;
        }
        if self.desktop_app == DesktopAppKind::TextEditor && (!self.editor_document.is_saved() || self.parked_dirty_tab().is_some()) {
            self.request_editor_action(PendingDocumentAction::Close);
            return;
        }
        self.close_desktop_app_unchecked();
    }

    // ------------------------=
    // FUNC: close_desktop_app_unchecked
    // DESC: Dismisses the active desktop application after its document lifecycle has explicitly authorized closure.
    // ------------------=
    fn close_desktop_app_unchecked(&mut self) {
        if self.close_authored_destination() { return; }
        #[cfg(feature="native-browser")]
        if self.desktop_app==DesktopAppKind::Browser {browser_controller::close();}
        if let Some(id) = self.shelf_app_id() { crate::ui::app_launcher::minimized_shelf::set(id, false); }
        self.store_active_app_window();
        use crate::runtime::task_manager as tm;
        match self.desktop_app {
            DesktopAppKind::TextEditor=>self.end_surface_task(tm::IMAGE_TEXT_EDITOR),
            DesktopAppKind::CommandWindow=>self.end_surface_task(tm::IMAGE_COMMAND_WINDOW),
            DesktopAppKind::TaskManager=>self.end_surface_task(tm::IMAGE_TASK_MANAGER),
            DesktopAppKind::Browser=>self.end_surface_task(tm::IMAGE_BROWSER), _=>{}
        }
        if self.desktop_app == DesktopAppKind::CommandWindow {
            self.command_window_suspended = false;
        }
        match self.desktop_app {
            DesktopAppKind::TextEditor => {
                self.reset_editor_generation();
                self.editor_window.visible = false;
                self.clear_editor_tabs();
                self.editor_document_path_length = 0;
                self.editor_document_name_length = 0;
                self.editor_scroll_row = 0;
            },
            DesktopAppKind::CommandWindow => self.command_window.visible = false,
            DesktopAppKind::TaskManager => self.task_manager_window.visible = false,
            DesktopAppKind::Browser => self.browser_window.visible = false,
            DesktopAppKind::None => {}
        }
        self.desktop_app = DesktopAppKind::None;
        self.app_window_dragging = false;
        self.app_window_resizing = None;
        self.editor_scroll_dragging = false;
        self.editor_dialog = EditorDialog::None;
        self.editor_pending_action = PendingDocumentAction::None;
        self.reset_input();
        let _ = self.checkpoint_desktop_layout();
    }

    // ------------------------=
    // FUNC: advance_desktop_effects
    // DESC: Samples finite composition effects only on authenticated ordinary desktop surfaces.
    // ------------------=
    fn advance_desktop_effects(&self) -> bool {
        let stack=crate::ui::desktop_stack::current();
        let visible=!self.current_session.is_zero() && !self.spatial.open
            && matches!(self.mode,ConsoleMode::Desktop | ConsoleMode::Settings);
        let active=(visible && stack.visible[stack.active]).then_some(stack.active);
        crate::ui::desktop_effects::advance(crate::ui::performance::monotonic_ns().unwrap_or(0)/1_000_000,
            active,self.spatial.state.reduced_motion)
    }
    // ------------------------=
    // FUNC: desktop_effect_action
    // DESC: Routes keyboard and menu actions to the same focus-preserving presentation state.
    // ------------------=
    fn desktop_effect_action(&mut self,action:crate::drivers::input::desktop_shortcuts::DesktopAction) {
        use crate::drivers::input::desktop_shortcuts::DesktopAction as A;
        let time=crate::ui::performance::monotonic_ns();
        let now=time.unwrap_or(0)/1_000_000;
        let reduced=self.spatial.state.reduced_motion || time.is_none();
        let stack=crate::ui::desktop_stack::current();
        crate::ui::desktop_effects::mutate(|effects| match action {
            A::FocusLens=>effects.toggle_lens(now,reduced),
            A::PeekThrough if stack.visible[stack.active]=>effects.peek(stack.active,now,reduced),
            _=>{},
        });
        self.advance_desktop_effects();
    }
    // ------------------------=
    // FUNC: window_workflow
    // DESC: Arranges or cycles existing windows without reopening applications or changing their buffers.
    // ------------------=
    fn window_workflow(&mut self, action: crate::drivers::input::desktop_shortcuts::DesktopAction) {
        use crate::drivers::input::desktop_shortcuts::DesktopAction as A;
        use window_workflows::{Arrange, Bounds};
        if self.settings_editing || self.editor_dialog != EditorDialog::None { return; }
        self.store_active_app_window();
        let active=if self.mode==ConsoleMode::Settings {4} else {match self.desktop_app {
            DesktopAppKind::CommandWindow=>1, DesktopAppKind::TextEditor=>2,
            DesktopAppKind::TaskManager=>3, DesktopAppKind::Browser=>5, DesktopAppKind::None=>0}};
        if action==A::Cycle {
            let visible=[self.home_window_visible,self.command_window.visible,self.editor_window.visible,
                self.task_manager_window.visible,self.settings_open,self.browser_window.visible];
            if let Some(id)=window_workflows::next_window(visible,active) {
                if id==4 {self.mode=ConsoleMode::Settings;self.system_focus=crate::ui::desktop_stack::current().settings_section;}
                else {self.mode=ConsoleMode::Desktop;self.desktop_app=match id {1=>DesktopAppKind::CommandWindow,
                    2=>DesktopAppKind::TextEditor,3=>DesktopAppKind::TaskManager,5=>DesktopAppKind::Browser,_=>DesktopAppKind::None};
                    self.load_active_app_window();}
                self.ai_chat_focus=0;self.shell_menu=0;
            }
        } else {
            if active==0 && !self.home_window_visible {return;}
            let op=match action {A::SnapLeft=>Arrange::Left,A::SnapRight=>Arrange::Right,
                A::Center=>Arrange::Center,A::Grow=>Arrange::Grow,A::Shrink=>Arrange::Shrink,_=>return};
            let layout=SystemLayout::new(self.system.framebuffer_width,self.system.framebuffer_height);
            let (b,min)=if active==4 {(Bounds{x:self.settings_window.x,y:self.settings_window.y,width:self.settings_window.width,height:self.settings_window.height},(600,420))}
                else if active==0 {(Bounds{x:self.home_window_x,y:self.home_window_y,width:self.home_window_width,height:self.home_window_height},(300,260))}
                else {(Bounds{x:self.app_window_x,y:self.app_window_y,width:self.app_window_width,height:self.app_window_height},(420,layout.desktop_app_minimum_height()))};
            let height=self.system.framebuffer_height.max(1);
            let top=((layout.top_bar_height()+10*layout.scale())*1000/height).max(50) as i32;
            let bottom=(height.saturating_sub(92*layout.scale())*1000/height) as i32;
            let n=window_workflows::arrange(b,op,min,top,bottom);
            if active==4 {self.settings_window.x=n.x;self.settings_window.y=n.y;self.settings_window.width=n.width;self.settings_window.height=n.height;self.settings_window.maximized=false;}
            else if active==0 {self.home_window_x=n.x;self.home_window_y=n.y;self.home_window_width=n.width;self.home_window_height=n.height;self.home_window_maximized=false;self.checkpoint_active_file_navigator();}
            else {self.app_window_x=n.x;self.app_window_y=n.y;self.app_window_width=n.width;self.app_window_height=n.height;self.app_window_maximized=false;self.store_active_app_window();}
        }
        self.app_window_dragging=false;self.home_window_dragging=false;self.settings_window_dragging=false;
        let _=self.checkpoint_desktop_layout();
    }

    // ------------------------=
    // FUNC: title_double_click
    // DESC: Shares time and distance thresholds across all native window title bars.
    // ------------------=
    fn title_double_click(&mut self,id:usize)->bool {
        self.title_clicks.click(id,crate::ui::performance::monotonic_ns(),self.pointer_x,self.pointer_y)
    }

    // ------------------------=
    // FUNC: toggle_window_maximized
    // DESC: Uses the same reversible geometry for title gestures and window control buttons.
    // ------------------=
    fn toggle_window_maximized(&mut self,id:usize) {
        if id==4 {self.settings_window.maximized=!self.settings_window.maximized;self.settings_window_dragging=false;}
        else if id==0 {
            if self.home_window_maximized {
                self.home_window_x=self.home_window_restore_x;self.home_window_y=self.home_window_restore_y;
                self.home_window_width=self.home_window_restore_width;self.home_window_height=self.home_window_restore_height;
            } else {
                self.home_window_restore_x=self.home_window_x;self.home_window_restore_y=self.home_window_y;
                self.home_window_restore_width=self.home_window_width;self.home_window_restore_height=self.home_window_height;
            }
            self.home_window_maximized=!self.home_window_maximized;self.home_window_dragging=false;
            self.checkpoint_active_file_navigator();
        } else {
            if self.app_window_maximized {
                self.app_window_x=self.app_window_restore_x;self.app_window_y=self.app_window_restore_y;
                self.app_window_width=self.app_window_restore_width;self.app_window_height=self.app_window_restore_height;
            } else {
                self.app_window_restore_x=self.app_window_x;self.app_window_restore_y=self.app_window_y;
                self.app_window_restore_width=self.app_window_width;self.app_window_restore_height=self.app_window_height;
            }
            self.app_window_maximized=!self.app_window_maximized;self.app_window_dragging=false;
        }
        let _=self.checkpoint_desktop_layout();
    }

    // ------------------------=
    // FUNC: store_active_app_window
    // DESC: Saves the focused application geometry without disturbing other open windows.
    // ------------------=
    fn store_active_app_window(&mut self) {
        let state = DesktopAppWindowState {
            x: self.app_window_x,
            y: self.app_window_y,
            width: self.app_window_width,
            height: self.app_window_height,
            maximized: self.app_window_maximized,
            visible: true,
        };
        match self.desktop_app {
            DesktopAppKind::TextEditor => self.editor_window = state,
            DesktopAppKind::CommandWindow => self.command_window = state,
            DesktopAppKind::TaskManager => self.task_manager_window = state,
            DesktopAppKind::Browser => self.browser_window = state,
            DesktopAppKind::None => {}
        }
    }

    // ------------------------=
    // FUNC: load_active_app_window
    // DESC: Loads the focused application geometry for independent manipulation.
    // ------------------=
    fn load_active_app_window(&mut self) {
        let state = match self.desktop_app {
            DesktopAppKind::TextEditor => self.editor_window,
            DesktopAppKind::CommandWindow => self.command_window,
            DesktopAppKind::TaskManager => self.task_manager_window,
            DesktopAppKind::Browser => self.browser_window,
            DesktopAppKind::None => return,
        };
        self.app_window_x = state.x;
        self.app_window_y = state.y;
        self.app_window_width = state.width;
        self.app_window_height = state.height;
        self.app_window_maximized = state.maximized;
        self.app_window_restore_x = state.x;
        self.app_window_restore_y = state.y;
        self.app_window_restore_width = state.width;
        self.app_window_restore_height = state.height;
    }

    // ------------------------=
    // FUNC: focus_desktop_app
    // DESC: Raises one already-open application window while preserving the previous window state.
    // ------------------=
    fn focus_desktop_app(&mut self, app: DesktopAppKind) {
        if app == self.desktop_app {
            return;
        }
        self.accounts_cancel();
        self.cancel_account_password();
        self.store_active_app_window();
        self.desktop_app = app;
        self.load_active_app_window();
        self.app_window_dragging = false;
        self.app_window_resizing = None;
        let _ = self.checkpoint_desktop_layout();
    }

    // ------------------------=
    // FUNC: desktop_app_windows
    // DESC: Returns both open window states with the focused window's live geometry applied.
    // ------------------=
    fn desktop_app_windows(
        &self,
    ) -> (
        DesktopAppWindowState,
        DesktopAppWindowState,
        DesktopAppWindowState,
    ) {
        let mut editor = self.editor_window;
        let mut command = self.command_window;
        let mut task_manager = self.task_manager_window;
        let active = DesktopAppWindowState {
            x: self.app_window_x,
            y: self.app_window_y,
            width: self.app_window_width,
            height: self.app_window_height,
            maximized: self.app_window_maximized,
            visible: true,
        };
        match self.desktop_app {
            DesktopAppKind::TextEditor => editor = active,
            DesktopAppKind::CommandWindow => command = active,
            DesktopAppKind::TaskManager => task_manager = active,
            DesktopAppKind::None | DesktopAppKind::Browser => {}
        }
        (editor, command, task_manager)
    }

    // ------------------------=
    // FUNC: browser_window_state
    // DESC: Projects independent browser geometry including a focused live drag or resize.
    // ------------------=
    fn browser_window_state(&self)->DesktopAppWindowState {
        if self.desktop_app==DesktopAppKind::Browser {
            DesktopAppWindowState{x:self.app_window_x,y:self.app_window_y,width:self.app_window_width,
                height:self.app_window_height,maximized:self.app_window_maximized,visible:true}
        } else {self.browser_window}
    }

    // ------------------------=
    // FUNC: capture_desktop_layout
    // DESC: Captures every desktop window and object position before the authenticated surface is hidden.
    // ------------------=
    fn capture_desktop_layout(&mut self) -> DesktopSessionLayout {
        self.store_active_app_window();
        let focused_surface = if self.mode == ConsoleMode::Settings {
            DesktopResumeSurface::Settings
        } else {
            match self.desktop_app {
                DesktopAppKind::TextEditor => DesktopResumeSurface::TextEditor,
                DesktopAppKind::CommandWindow => DesktopResumeSurface::CommandWindow,
                DesktopAppKind::TaskManager => DesktopResumeSurface::TaskManager,
                DesktopAppKind::None | DesktopAppKind::Browser => DesktopResumeSurface::Workspace,
            }
        };
        DesktopSessionLayout {
            home: WindowPlacement::new(
                self.home_window_x,
                self.home_window_y,
                self.home_window_width,
                self.home_window_height,
                self.home_window_maximized,
                self.home_window_visible,
            ),
            settings: WindowPlacement::new(
                self.settings_window.x,
                self.settings_window.y,
                self.settings_window.width,
                self.settings_window.height,
                self.settings_window.maximized,
                self.settings_open,
            ),
            editor: WindowPlacement::new(
                self.editor_window.x,
                self.editor_window.y,
                self.editor_window.width,
                self.editor_window.height,
                self.editor_window.maximized,
                self.editor_window.visible,
            ),
            command: WindowPlacement::new(
                self.command_window.x,
                self.command_window.y,
                self.command_window.width,
                self.command_window.height,
                self.command_window.maximized,
                self.command_window.visible,
            ),
            task_manager: WindowPlacement::new(
                self.task_manager_window.x,
                self.task_manager_window.y,
                self.task_manager_window.width,
                self.task_manager_window.height,
                self.task_manager_window.maximized,
                self.task_manager_window.visible,
            ),
            desktop_item_positions: self.desktop_item_positions,
            focused_surface,
            settings_section: if self.mode==ConsoleMode::Settings {self.system_focus}
                else {crate::ui::desktop_stack::current().settings_section},
            settings_expanded_row: self.settings_window.expanded_row,
            settings_scroll_offset: self.settings_window.scroll_offset,
            input_preferences: crate::ui::input_preferences::current().encode(),
            app_drawer_left: crate::ui::app_launcher::minimized_shelf::current().left,
            app_drawer_floating: crate::ui::app_launcher::minimized_shelf::current().floating,
            widgets: crate::ui::desktop_widgets::current().encode(),
            widget_transparency:crate::ui::desktop_widgets::current().transparency,
            weather_position:crate::ui::desktop_widgets::current().weather_position,
        }
    }

    // ------------------------=
    // FUNC: restore_desktop_layout
    // DESC: Restores the exact pre-lock window geometry, desktop positions, visibility, and focus.
    // ------------------=
    fn restore_desktop_layout(&mut self, layout: DesktopSessionLayout) {
        let _ = crate::runtime::with_runtime(|runtime| runtime.restore_desktop_tasks(layout));
        let mut drawer = crate::ui::app_launcher::minimized_shelf::current();
        drawer.left = layout.app_drawer_left;
        drawer.floating = layout.app_drawer_floating;
        let mut widgets=crate::ui::desktop_widgets::State::decode(layout.widgets);
        widgets.weather_position=layout.weather_position;
        widgets.transparency=layout.widget_transparency;
        crate::ui::desktop_widgets::publish(widgets);
        drawer.drag = None;
        crate::ui::app_launcher::minimized_shelf::publish(drawer);
        crate::ui::input_preferences::apply(crate::ui::input_preferences::Preferences::decode(
            layout.input_preferences,
        ));
        self.home_window_x = layout.home.x;
        self.home_window_y = layout.home.y;
        self.home_window_width = layout.home.width;
        self.home_window_height = layout.home.height;
        self.home_window_maximized = layout.home.maximized;
        self.home_window_visible = layout.home.visible;
        self.home_window_restore_x = layout.home.x;
        self.home_window_restore_y = layout.home.y;
        self.home_window_restore_width = layout.home.width;
        self.home_window_restore_height = layout.home.height;
        self.settings_window.x = layout.settings.x;
        self.settings_window.y = layout.settings.y;
        self.settings_window.width = layout.settings.width;
        self.settings_window.height = layout.settings.height;
        self.settings_window.maximized = layout.settings.maximized;
        self.settings_window.expanded_row = layout.settings_expanded_row;
        self.settings_window.scroll_offset = layout.settings_scroll_offset;
        self.settings_scroll_target = layout.settings_scroll_offset;
        self.settings_window.row_count = if matches!(layout.settings_section, 1 | 3 | 6 | 7 | 8 | 10) {
            8
        } else if layout.settings_section == 5 { 6 } else {
            5
        };
        self.editor_window = DesktopAppWindowState {
            x: layout.editor.x,
            y: layout.editor.y,
            width: layout.editor.width,
            height: layout.editor.height,
            maximized: layout.editor.maximized,
            visible: layout.editor.visible,
        };
        self.command_window = DesktopAppWindowState {
            x: layout.command.x,
            y: layout.command.y,
            width: layout.command.width,
            height: layout.command.height,
            maximized: layout.command.maximized,
            visible: layout.command.visible,
        };
        self.task_manager_window = DesktopAppWindowState {
            x: layout.task_manager.x,
            y: layout.task_manager.y,
            width: layout.task_manager.width,
            height: layout.task_manager.height,
            maximized: layout.task_manager.maximized,
            visible: layout.task_manager.visible,
        };
        self.desktop_item_positions = layout.desktop_item_positions;
        self.settings_open=layout.settings.visible;
        self.checkpoint_active_file_navigator();
        match layout.focused_surface {
            DesktopResumeSurface::Workspace => self.desktop_app = DesktopAppKind::None,
            DesktopResumeSurface::Settings => {
                self.desktop_app = DesktopAppKind::None;
                self.mode = ConsoleMode::Settings;
                self.system_focus = layout.settings_section;
            }
            DesktopResumeSurface::TextEditor => {
                self.desktop_app = DesktopAppKind::TextEditor;
                self.load_active_app_window();
            }
            DesktopResumeSurface::CommandWindow => {
                self.desktop_app = DesktopAppKind::CommandWindow;
                self.load_active_app_window();
            }
            DesktopResumeSurface::TaskManager => {
                self.desktop_app = DesktopAppKind::TaskManager;
                self.load_active_app_window();
                self.refresh_task_manager_output();
            }
        }
    }

    // ------------------------=
    // FUNC: restore_persisted_desktop_layout
    // DESC: Restores the authenticated user's last durable cross-session desktop layout.
    // ------------------=
    fn restore_persisted_desktop_layout(&mut self) -> bool {
        self.restore_editor_terminal();
        self.restore_font_preferences();
        self.restore_desktop_wallpaper();
        self.restore_file_association_preferences();
        let mut appearance = crate::storage::editor_preferences(
            self.current_user.0, self.current_session.0, None,
        ).unwrap_or(crate::ui::editor_tools::preferences::Preferences::new());
        let fonts = crate::runtime::font_preferences::current();
        if !fonts.contains(crate::ui::editor_tools::preferences::FONT_IDS[appearance.font as usize]) {
            appearance.font = crate::ui::editor_tools::preferences::FONT_IDS.iter()
                .position(|id| fonts.contains(*id)).unwrap_or(0) as u8;
        }
        crate::ui::editor_tools::preferences::publish(appearance);
        self.trash_grab = None;
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        self.restore_app_shortcuts();
        crate::ui::desktop_widgets::publish(crate::ui::desktop_widgets::State::new());
        self.spatial_restore_world_appearance();
        crate::ui::input_preferences::apply(crate::ui::input_preferences::Preferences::defaults());
        if self.current_user.is_zero() {
            return false;
        }
        let Some(layout) = crate::runtime::with_runtime(|runtime| {
            runtime.identity.user_desktop_layout(self.current_user)
        })
        .flatten() else {
            return false;
        };
        self.restore_desktop_layout(layout);
        true
    }

    // ------------------------=
    // FUNC: restore_file_association_preferences
    // DESC: Restores the authenticated user's checksum-protected default application choices.
    // ------------------=
    fn restore_file_association_preferences(&mut self) {
        if self.current_user.is_zero() || self.current_session.is_zero() { return; }
        let mut bytes = [0u8; crate::runtime::application_association::ASSOCIATION_STATE_BYTES];
        if crate::storage::file_association_preferences(self.current_user.0, self.current_session.0, None, &mut bytes).is_ok() {
            let _ = crate::runtime::with_runtime(|runtime| runtime.associations.restore_defaults(&bytes));
        }
    }

    // ------------------------=
    // FUNC: persist_file_association_preferences
    // DESC: Atomically stores the authenticated user's current default application choices.
    // ------------------=
    fn persist_file_association_preferences(&mut self) -> bool {
        if self.current_user.is_zero() || self.current_session.is_zero() { return false; }
        let Some(bytes) = crate::runtime::with_runtime(|runtime| runtime.associations.encode_defaults()) else { return false; };
        let mut written = [0u8; crate::runtime::application_association::ASSOCIATION_STATE_BYTES];
        crate::storage::file_association_preferences(
            self.current_user.0, self.current_session.0, Some(&bytes), &mut written,
        ).is_ok()
    }

    // ------------------------=
    // FUNC: checkpoint_desktop_layout
    // DESC: Updates the authenticated user's in-memory desktop record after a settled layout change.
    // ------------------=
    fn checkpoint_desktop_layout(&mut self) -> bool {
        if self.current_user.is_zero() {
            return false;
        }
        let layout = self.capture_desktop_layout();
        let user = self.current_user;
        crate::runtime::with_runtime(|runtime| {
            runtime
                .identity
                .update_user_desktop_layout(user, user, layout)
        })
        .transpose()
        .is_ok()
    }

    // ------------------------=
    // FUNC: persist_desktop_layout
    // DESC: Checkpoints and durably commits the user's complete layout at a session boundary.
    // ------------------=
    fn persist_desktop_layout(&mut self) -> bool {
        self.checkpoint_desktop_layout() && crate::runtime::persist_identity_state()
    }

    // ------------------------=
    // FUNC: lock_session_preserving_desktop
    // DESC: Locks the active identity session only after retaining its complete desktop layout.
    // ------------------=
    fn lock_session_preserving_desktop(&mut self, inactive: bool) -> bool {
        if self.output.remote.is_some(){
            self.cancel_account_password();
            return crate::runtime::with_runtime(|runtime|runtime.identity.lock_session(self.current_session,self.current_user).is_ok()).unwrap_or(false);
        }
        self.accounts_cancel();
        self.cancel_account_password();
        self.cancel_personalization_drag();
        self.spatial_finish_arrival();
        if self.spatial.open { self.spatial_close(); }
        if self.current_session.is_zero() {
            return false;
        }
        let layout = self.capture_desktop_layout();
        let locked = crate::runtime::with_runtime(|runtime| {
            runtime
                .identity
                .lock_session(self.current_session, self.current_user)
        })
        .unwrap_or(Err(crate::runtime::identity::IdentityError::InvalidState))
        .is_ok();
        if locked {
            crate::runtime::ai::with_ai_runtime(|ai| {
                ai.cancel_app_turn();
                ai.cancel_chat();
            });
            crate::ui::desktop_effects::reset();
            self.synchronize_workplace();
            self.cancel_node_pairing_input();
            let _ = self.persist_desktop_layout();
            self.locked_desktop_layout.save(layout);
            self.mode = ConsoleMode::Locked;
            self.system_step = crate::runtime::with_runtime(|r|
                crate::runtime::face_login::account_selection(self.current_user, r.identity.user_count(),
                    |index| r.identity.user_nth(index).map(|user| user.id))).unwrap_or(0);
            self.system_focus = 1;
            self.session_idle.note_activity();
            self.reset_input();
            crate::output_text(if inactive {
                b"[session] locked after inactivity; desktop layout retained\n"
            } else {
                b"[session] locked; desktop layout retained\n"
            });
        }
        locked
    }

    // ------------------------=
    // FUNC: inactive_app_at_pointer
    // DESC: Hit-tests visible non-focused application windows for click-to-raise behavior.
    // ------------------=
    fn inactive_app_at_pointer(&self, layout: SystemLayout) -> Option<DesktopAppKind> {
        if self.desktop_app == DesktopAppKind::None && self.home_window_visible {
            let (left, top, width, height) = layout.home_window_geometry_sized(
                self.home_window_x,
                self.home_window_y,
                self.home_window_width,
                self.home_window_height,
                self.home_window_maximized,
            );
            let pointer_x = self.system.framebuffer_width as i32 * self.pointer_x / 1000;
            let pointer_y = self.system.framebuffer_height as i32 * self.pointer_y / 1000;
            if pointer_x >= left as i32
                && pointer_x < left.saturating_add(width) as i32
                && pointer_y >= top as i32
                && pointer_y < top.saturating_add(height) as i32
            {
                return None;
            }
        }
        let (editor, command, task_manager) = self.desktop_app_windows();
        for (app, state, is_editor) in [
            (DesktopAppKind::TaskManager, task_manager, false),
            (DesktopAppKind::TextEditor, editor, true),
            (DesktopAppKind::CommandWindow, command, false),
        ] {
            if app == self.desktop_app || !state.visible {
                continue;
            }
            if layout.desktop_app_window_target(
                self.pointer_x,
                self.pointer_y,
                state.x,
                state.y,
                state.width,
                state.height,
                state.maximized,
                is_editor,
            ) != DesktopAppWindowTarget::None
            {
                return Some(app);
            }
        }
        None
    }

    // ------------------------=
    // FUNC: activate_clicked_window
    // DESC: Raises the topmost clicked native window using the painter's shared order, preserving all geometry and document state.
    // ------------------=
    fn activate_clicked_window(&mut self,layout:SystemLayout)->bool {
        let stack=crate::ui::desktop_stack::current();
        let (e,c,t)=self.desktop_app_windows();
        let app_rect=|s:DesktopAppWindowState|layout.desktop_app_window_geometry(s.x,s.y,s.width,s.height,s.maximized).window;
        let (x,y,w,h)=layout.home_window_geometry_sized(self.home_window_x,self.home_window_y,
            self.home_window_width,self.home_window_height,self.home_window_maximized);
        let mut home=crate::ui::geometry::Rect{x:x as i32,y:y as i32,width:w as u32,height:h as u32};
        let point=crate::ui::geometry::Point{x:self.system.framebuffer_width as i32*self.pointer_x/1000,
            y:self.system.framebuffer_height as i32*self.pointer_y/1000};
        let navigator=self.inactive_file_navigator_at_pointer();
        if navigator.is_some() {home=crate::ui::geometry::Rect{x:point.x,y:point.y,width:1,height:1};}
        let mut bounds=[home,app_rect(c),app_rect(e),app_rect(t),layout.settings_window_geometry(self.settings_window).window,app_rect(self.browser_window_state())];
        let active_navigator=crate::runtime::with_runtime(|r|r.file_navigators.active_index()).flatten().unwrap_or(0);
        for (id,panel_id) in [(0,5+active_navigator),(1,1),(2,2),(3,3),(4,4),(5,0)] {
            let panel=crate::ui::app_assistant::read(panel_id);
            let toggle=crate::ui::app_assistant::geometry_for_owner(panel_id,bounds[id],self.system.framebuffer_width,
                layout.scale(),panel.expanded).toggle;
            bounds[id]=bounds[id].union(toggle);
        }
        let Some(id)=stack.hit(bounds,point) else{return false;};
        if id==stack.active && !(id==0 && navigator.is_some()) {return false;}
        self.title_clicks.cancel();
        if self.mode==ConsoleMode::Settings && self.settings_editing {return false;}
        self.accounts_cancel();
        self.cancel_account_password();
        self.store_active_app_window();
        if id==4 {self.mode=ConsoleMode::Settings;self.system_focus=stack.settings_section;}
        else {
            self.mode=ConsoleMode::Desktop;
            self.desktop_app=match id {1=>DesktopAppKind::CommandWindow,2=>DesktopAppKind::TextEditor,
                3=>DesktopAppKind::TaskManager,5=>DesktopAppKind::Browser,_=>DesktopAppKind::None};
            self.load_active_app_window();self.system_focus=0;
            if id==0 {if let Some(index)=navigator {let _=self.load_file_navigator_window(index);}}
        }
        self.ai_chat_focus=0; self.shell_menu=0;
        let _=self.checkpoint_desktop_layout(); true
    }

    // ------------------------=
    // FUNC: save_editor_document
    // DESC: Creates or updates the Text Editor document at its authoritative native object path.
    // ------------------=
    fn save_editor_document(&mut self) -> bool {
        if self.editor_document_path_length == 0 {
            self.open_editor_save_as_dialog();
            return false;
        }
        let content = self.editor_document.bytes();
        let result = crate::storage::editor_write_path(
            self.current_user.0, self.current_session.0,
            &self.editor_document_path[..self.editor_document_path_length],
            content,
            self.editor_memory_revision,
        );
        let saved = result.is_ok();
        if let Ok(revision) = result {
            self.editor_memory_revision = revision;
            self.editor_document.save();
            let path = &self.editor_document_path[..self.editor_document_path_length];
            self.editor_tools.notice=if path.eq_ignore_ascii_case(crate::storage::object::PROMPT_CONTEXT_PATH) {
                b"Saved AI preferences. They apply to the next local model request."
            } else if path == crate::runtime::ai::mapping::PATH {b"Saved AI instruction mappings to System Space."}
                else {b"Saved to your Personal Space."};
            crate::output_text(b"[editor] document persisted\n");
            if revision.is_some() { self.reload_editor_memory_profile(); }
        } else {
            self.editor_tools.notice = match result.err() {
                Some(crate::storage::object::ObjectError::InvalidVersion) => b"Memory changed since opening. Save a copy, reopen, then apply your edits.",
                Some(crate::storage::object::ObjectError::CorruptContent) => b"Invalid JSON or protected owner/schema fields changed. Your edits are retained.",
                _ => b"Save failed. Your modified document remains in memory.",
            };
            crate::output_text(b"[editor] save failed\n");
        }
        saved
    }

    // ------------------------=
    // FUNC: open_editor_document
    // DESC: Opens the persisted Personal-space Text Editor document into the active buffer.
    // ------------------=
    fn open_editor_document(&mut self) {
        self.open_editor_document_unchecked();
    }

    // ------------------------=
    // FUNC: open_editor_document_unchecked
    // DESC: Opens the native object picker after the active buffer has passed its dirty-document decision.
    // ------------------=
    fn open_editor_document_unchecked(&mut self) {
        self.begin_file_picker(EditorDialog::Open);
    }

    // ------------------------=
    // FUNC: task_script_selectable
    // DESC: Lists Python files the active account may provide to an automation worker.
    // ------------------=
    fn task_script_selectable(&self, path: &[u8]) -> bool {
        crate::runtime::automation::validate_path(path).is_ok() && crate::storage::object_inspect_path(path).is_ok_and(|(meta,_)|
            crate::runtime::native_python_scope::readable(meta.owner.0,self.current_user.0,
                meta.space == crate::storage::object::Space::Personal,path))
    }

    // ------------------------=
    // FUNC: browse_task_script
    // DESC: Starts the native chooser at the signed-in user's home directory.
    // ------------------=
    fn browse_task_script(&mut self) {
        if let Ok(home)=crate::storage::provision_user_home(self.current_user.0) {
            self.editor_picker.set_location(home.as_bytes());
        }
        self.begin_file_picker(EditorDialog::TaskScript);
    }

    // ------------------------=
    // FUNC: begin_file_picker
    // DESC: Opens the Pool chooser with the requesting action as its destination.
    // ------------------=
    fn begin_file_picker(&mut self, action: EditorDialog) {
        self.editor_dialog = action;
        self.editor_picker.query = crate::ui::object_picker::Entry::empty();
        if self.editor_picker.location.len==0 { self.editor_picker.set_location(b"/"); }
        self.editor_picker.field=2; self.editor_picker.error=0;
        self.reset_input(); self.refresh_editor_open_list();
    }

    // ------------------------=
    // FUNC: request_editor_action
    // DESC: Performs a safe document transition immediately or presents the blocking Save, Discard, Cancel sheet.
    // ------------------=
    fn request_editor_action(&mut self, action: PendingDocumentAction) {
        if matches!(action,PendingDocumentAction::New|PendingDocumentAction::Open) || self.editor_document.is_saved() {
            self.perform_editor_action(action);
            return;
        }
        self.editor_pending_action = action;
        self.editor_dialog = EditorDialog::Unsaved;
        self.system_focus = 2;
        self.editor_tools.menu = crate::ui::editor_chrome::Menu::None;
        self.editor_tools.finish_tool();
        self.reset_input();
    }

    // ------------------------=
    // FUNC: reset_editor_generation
    // DESC: Ends the old document's source transaction before an authorized close, new buffer, or open transition.
    // ------------------=
    fn reset_editor_generation(&mut self) {
        crate::runtime::ai::with_ai_runtime(|ai| ai.cancel_editor_request());
        crate::ui::app_assistant::write(2, crate::ui::app_assistant::Panel::new());
    }

    // ------------------------=
    // FUNC: perform_editor_action
    // DESC: Applies an already-authorized close, new-buffer, or open-picker transition exactly once.
    // ------------------=
    fn perform_editor_action(&mut self, action: PendingDocumentAction) {
        self.editor_pending_action = PendingDocumentAction::None;
        self.editor_dialog = EditorDialog::None;
        match action {
            PendingDocumentAction::Close => {
                if let Some(i)=self.parked_dirty_tab() {
                    self.close_editor_tab();
                    self.switch_editor_tab(i);
                    self.request_editor_action(PendingDocumentAction::Close);
                } else {self.close_desktop_app_unchecked();}
            }
            PendingDocumentAction::CloseTab => self.close_editor_tab(),
            PendingDocumentAction::New => {self.new_editor_tab();}
            PendingDocumentAction::Open => self.open_editor_document_unchecked(),
            PendingDocumentAction::None => {}
        }
    }

    // ------------------------=
    // FUNC: resolve_editor_unsaved
    // DESC: Applies one explicit dirty-document decision while retaining unsaved bytes on cancellation or failed save.
    // ------------------=
    fn resolve_editor_unsaved(&mut self, decision: UnsavedDecision) {
        let action = self.editor_pending_action;
        match crate::ui::text_editor::resolve_unsaved_decision(
            action,
            decision,
            self.editor_document_path_length != 0,
        ) {
            UnsavedTransition::Stay => self.close_editor_dialog(),
            UnsavedTransition::Perform(action) => self.perform_editor_action(action),
            UnsavedTransition::Save(action) => {
                if self.save_editor_document() {
                    self.perform_editor_action(action);
                }
            }
            UnsavedTransition::SaveAs(action) => {
                self.editor_pending_action = action;
                self.open_editor_save_as_dialog();
            }
        }
    }

    // ------------------------=
    // FUNC: editor_open_geometry
    // DESC: Uses the current window bounds for keyboard and wheel navigation in the Open sheet.
    // ------------------=
    fn editor_open_geometry(&self) -> crate::ui::object_picker::Geometry {
        let layout = SystemLayout::new(self.system.framebuffer_width,self.system.framebuffer_height);
        let content = layout.desktop_app_window_geometry(self.app_window_x,self.app_window_y,
            self.app_window_width,self.app_window_height,self.app_window_maximized).content;
        crate::ui::object_picker::geometry(content,layout.scale(),self.editor_dialog.saves_file())
    }

    // ------------------------=
    // FUNC: open_selected_editor_document
    // DESC: Loads the selected native Text object and retains its stable namespace reference for later versioned saves.
    // ------------------=
    fn open_selected_editor_document(&mut self) {
        if self.editor_picker.selected>=self.editor_picker.count {return;}
        let entry=self.editor_picker.entries[self.editor_picker.selected];
        if entry.folder {
            self.editor_picker.set_location(entry.bytes());
            self.editor_picker.field = 2;
            self.reset_input();
            self.refresh_editor_open_list();
            return;
        }
        self.open_editor_entry(entry);
    }

    // ------------------------=
    // FUNC: open_editor_entry
    // DESC: Opens a selected or directly addressed file through the same authenticated editor adapter.
    // ------------------=
    fn open_editor_entry(&mut self, entry: crate::ui::object_picker::Entry) {
        if self.editor_dialog == EditorDialog::TerminalOpen {
            if self.load_terminal_edit(entry.bytes()) { self.close_editor_dialog(); }
            else { self.editor_picker.error = 3; }
            return;
        }
        if self.editor_dialog == EditorDialog::TaskScript {
            use crate::ui::task_management::{self as tasks, Field, Mode, Target};
            let mut view = tasks::current();
            if !view.can_manage || view.owner != self.current_user.0 || view.session != self.current_session.0
                || !matches!(view.state.mode, Mode::Create | Mode::Edit) {
                self.close_editor_dialog();
                return;
            }
            if !self.task_script_selectable(entry.bytes()) { self.editor_picker.error=6; return; }
            view.state.fields[1] = Field::from_bytes(entry.bytes());
            view.state.focus = Target::Field(1);
            tasks::publish(view);
            self.close_editor_dialog();
            return;
        }
        if self.open_text_editor_path(entry.bytes()) { self.close_editor_dialog(); return; }
        self.editor_picker.error=3;
    }

    // ------------------------=
    // FUNC: delete_editor_document
    // DESC: Removes the persisted Personal-space document and resets the editor buffer.
    // ------------------=
    fn delete_editor_document(&mut self) {
        if self.editor_document_path_length != 0
            && crate::storage::object_remove_path(
                &self.editor_document_path[..self.editor_document_path_length],
            )
            .is_ok()
        {
            self.reset_editor_generation();
            self.editor_document.clear();
            self.editor_document_path_length = 0;
            self.editor_document_name_length = 0;
            self.editor_scroll_row = 0;
            crate::output_text(b"[editor] document deleted\n");
        } else {
            crate::output_text(b"[editor] delete failed\n");
        }
    }

    // ------------------------=
    // FUNC: open_editor_save_as_dialog
    // DESC: Opens a bounded native-object naming sheet without changing the active document.
    // ------------------=
    fn open_editor_save_as_dialog(&mut self) {
        self.editor_dialog=EditorDialog::SaveAs;
        self.editor_picker.query=crate::ui::object_picker::Entry::empty();
        if self.editor_picker.location.len==0
            || self.editor_picker.location.bytes()==crate::storage::object::LEGACY_DOCUMENTS_PATH {
            self.editor_picker.set_location(crate::storage::object::DOCUMENTS_PATH);
        }
        self.editor_picker.name.len=self.editor_document_name_length;
        self.editor_picker.name.path[..self.editor_document_name_length]
            .copy_from_slice(&self.editor_document_name[..self.editor_document_name_length]);
        self.editor_picker.field=2; self.editor_picker.error=0;
        self.select_editor_picker_field(0);
        self.refresh_editor_open_list();
    }

    // ------------------------=
    // FUNC: select_editor_picker_field
    // DESC: Preserves the filename while switching native filename/location text fields.
    // ------------------=
    fn select_editor_picker_field(&mut self, field:u8) {
        if self.editor_picker.field==1 && field!=1 && self.editor_picker.location.bytes()!=&self.command[..self.command_length] {
            if !self.editor_picker.set_location(&self.command[..self.command_length]) {self.editor_picker.error=1;return;}
            self.refresh_editor_open_list();
        }
        if self.editor_picker.field==0 {
            let length=self.command_length.min(crate::ui::object_picker::PATH);
            self.editor_picker.name.path[..length].copy_from_slice(&self.command[..length]);
            self.editor_picker.name.len=length;
        }
        self.editor_picker.field=field; self.reset_input();
        let value=if field==0 {self.editor_picker.name} else if field==1 {self.editor_picker.location}
            else if field==3 {self.editor_picker.query} else {crate::ui::object_picker::Entry::empty()};
        self.command[..value.len].copy_from_slice(value.bytes());
        self.command_length=value.len; self.command_cursor=value.len;
    }

    // ------------------------=
    // FUNC: accept_editor_picker
    // DESC: Applies an entered location, navigates a folder, or saves/opens the chosen Pool object.
    // ------------------=
    fn accept_editor_picker(&mut self) {
        if self.editor_picker.field==1 {
            if !self.editor_picker.set_location(&self.command[..self.command_length]) {
                self.editor_picker.error=1; return;
            }
            let entry = self.editor_picker.location;
            self.editor_picker.field = 2;
            self.reset_input();
            if self.editor_dialog.opens_file() && crate::storage::object_inspect_path(entry.bytes())
                .is_ok_and(|(metadata, _)| metadata.kind != crate::storage::object::ObjectType::NamespaceNode)
            {
                self.editor_picker.parent();
                self.refresh_editor_open_list();
                self.open_editor_entry(entry);
            } else {
                self.refresh_editor_open_list();
            }
            return;
        }
        if self.editor_picker.field==2 && self.editor_picker.selected<self.editor_picker.count
            && self.editor_picker.entries[self.editor_picker.selected].folder {
            self.open_selected_editor_document();return;
        }
        if self.editor_dialog.opens_file() {self.open_selected_editor_document();}
        else {self.save_editor_document_as();}
    }

    // ------------------------=
    // FUNC: save_editor_document_as
    // DESC: Creates a distinct named Text object at the selected Pool namespace and reports collisions without overwriting.
    // ------------------=
    fn save_editor_document_as(&mut self) {
        if self.editor_picker.field==0 {self.select_editor_picker_field(2);}
        let name=self.editor_picker.name;
        let Some(path)=self.editor_picker.destination(name.bytes()) else {self.editor_picker.error=1;return;};
        if self.editor_dialog == EditorDialog::TerminalSave {
            if self.save_terminal_to(Some(path.bytes())) { self.close_editor_dialog(); }
            else { self.editor_picker.error=if crate::storage::namespace_resolve(path.bytes()).is_ok(){2}else{4}; }
            return;
        }
        if crate::storage::namespace_resolve(path.bytes()).is_ok() {self.editor_picker.error=2;return;}
        #[cfg(feature="native-browser")]
        if self.editor_dialog == EditorDialog::BrowserSave {
            if browser_controller::save_download(self,Some(path.bytes())) {self.close_editor_dialog();}
            else {self.editor_picker.error=4;}
            return;
        }
        if crate::storage::object_create_note_at(name.bytes(),self.editor_document.bytes(),path.bytes()).is_err() {
            self.editor_picker.error=4;return;
        }
        // Save As changes the path included in assistant_revision. Validate the
        // approved source before that rename, then bind compilation to the saved path.
        let source_revision = self.assistant_revision();
        self.editor_document_path[..path.len].copy_from_slice(path.bytes());
        self.editor_document_path_length=path.len;
        self.editor_document_name[..name.len].copy_from_slice(name.bytes());
        self.editor_document_name_length=name.len;
        self.detect_editor_language();
        self.editor_document.save();
        let pending = self.editor_pending_action;
        let mut panel = crate::ui::app_assistant::read(2);
        let resume = panel.finish_compile_save(pending == PendingDocumentAction::None, source_revision);
        if resume { panel.document_revision = self.assistant_revision(); }
        crate::ui::app_assistant::write(2, panel);
        self.editor_dialog = EditorDialog::None;
        self.system_focus = 0;
        self.reset_input();
        self.output.clear();
        if pending != PendingDocumentAction::None {
            self.perform_editor_action(pending);
        } else if resume { self.apply_window_assistant(2); }
    }

    // ------------------------=
    // FUNC: close_editor_dialog
    // DESC: Closes the editor naming or object-picker sheet and clears its transient input.
    // ------------------=
    fn close_editor_dialog(&mut self) {
        if matches!(self.editor_dialog, EditorDialog::TerminalOpen | EditorDialog::TaskScript | EditorDialog::BrowserSave | EditorDialog::TerminalSave) {
            self.editor_dialog = EditorDialog::None;
            self.reset_input();
            return;
        }
        let mut panel = crate::ui::app_assistant::read(2);
        panel.finish_compile_save(false, self.assistant_revision());
        crate::ui::app_assistant::write(2, panel);
        self.editor_dialog = EditorDialog::None;
        self.editor_pending_action = PendingDocumentAction::None;
        self.system_focus = 0;
        self.reset_input();
        self.output.clear();
    }

    // ------------------------=
    // FUNC: editor_document_count
    // DESC: Counts discoverable Personal document namespace references for bounded picker navigation.
    // ------------------=
    fn editor_document_count(&self) -> usize { self.editor_picker.count }

    // ------------------------=
    // FUNC: refresh_editor_open_list
    // DESC: Browses real Pool references with explicit and inferred folders; presentation never drives object identity.
    // ------------------=
    fn refresh_editor_open_list(&mut self) {
        self.editor_picker.count=0; self.editor_picker.selected=0; self.editor_picker.offset=0;
        if self.editor_dialog == EditorDialog::Open && self.editor_picker.location.bytes().eq_ignore_ascii_case(b"/System") {
            let path = crate::storage::object::PROMPT_CONTEXT_PATH;
            let name = crate::runtime::object_navigation::namespace_basename(path);
            if let Some(entry) = self.editor_picker.destination(name) {
                if crate::storage::namespace_resolve(entry.bytes()).is_ok() {
                    self.editor_picker.add(entry.bytes(), false);
                }
            }
        }
        for index in 0..256 {
            let Ok(Some(entry))=crate::storage::namespace_list_nth(self.editor_picker.location.bytes(),index) else {break;};
            let path=&entry.path[..entry.path_len as usize];
            let folder=crate::storage::object_inspect_path(path).map(|(m,_)|
                m.kind==crate::storage::object::ObjectType::NamespaceNode).unwrap_or(false);
            if folder || self.editor_dialog != EditorDialog::TaskScript || self.task_script_selectable(path) {
                self.editor_picker.add(path,folder);
            }
        }
    }

    // ------------------------=
    // FUNC: desktop_reference_paths
    // DESC: Maps one Home presentation item to its native source and Desktop namespace projections.
    // ------------------=
    fn desktop_reference_paths(home: crate::storage::object::user_home::Path,item: usize) -> Option<(crate::storage::object::user_home::Path,crate::storage::object::user_home::Path)> {
        let name = *[b"documents".as_slice(),b"downloads",b"pictures",b"music",b"videos",b"projects"].get(item)?;
        Some((home.child(name)?,home.child(b"desktop")?.child(name)?))
    }

    // ------------------------=
    // FUNC: open_personal_trash
    // DESC: Opens the authenticated account collection and routes purge through confirmation.
    // ------------------=
    fn open_personal_trash(&mut self, action: usize) {
        let Some(path) = crate::storage::provision_user_home(self.current_user.0).ok().and_then(|h|h.child(b"trash")) else {return;};
        let reuse = self.home_window_visible && self.desktop_app == DesktopAppKind::None
            && crate::runtime::with_runtime(|r|r.file_navigator.is_some_and(|n|n.active_namespace_ref.as_bytes()==path.as_bytes())).unwrap_or(false);
        if !reuse && self.open_file_navigator_window(path.as_bytes()).is_none() {return;}
        if action == 2 {
            crate::runtime::with_runtime(|r| {
                if let Some(n) = r.file_navigator.as_mut() { n.open_dialog(crate::runtime::object_navigation::FileNavigatorDialog::EmptyTrash); }
            });
        } else if action == 1 { self.set_file_navigator_association_notice(8); }
    }

    // ------------------------=
    // FUNC: restore_personal_trash_entry
    // DESC: Returns the selected account-owned reference and reports any occupied destination.
    // ------------------=
    fn restore_personal_trash_entry(&mut self, path: &[u8]) {
        let trash = crate::storage::provision_user_home(self.current_user.0).ok().and_then(|h|h.child(b"trash"));
        let allowed = self.workplace_authorized(true) && trash.is_some_and(|root|
            path.strip_prefix(root.as_bytes()).is_some_and(|suffix|suffix.starts_with(b"/")))
            && crate::storage::object_inspect_path(path).is_ok_and(|(m,_)|m.owner.0 == self.current_user.0);
        let restored = allowed && crate::storage::trash_restore(path).is_ok();
        self.set_file_navigator_association_notice(if restored {9} else {10});
        self.refresh_desktop_items();
    }

    // ------------------------=
    // FUNC: move_drag_to_trash
    // DESC: Requires a writable personal reference beneath the signed-in user's home before moving it.
    // ------------------=
    fn move_drag_to_trash(&mut self, path: &[u8]) {
        let home = crate::storage::provision_user_home(self.current_user.0).ok();
        let allowed = home.is_some_and(|home| path.strip_prefix(home.as_bytes()).is_some_and(|s|s.starts_with(b"/") && s != b"/trash"))
            && self.workplace_authorized(true)
            && crate::storage::object_inspect_path(path).is_ok_and(|(m,_)|m.owner.0==self.current_user.0);
        if allowed && crate::storage::trash_move(path).is_ok() { self.refresh_desktop_items(); }
        else { self.open_personal_trash(0); self.set_file_navigator_association_notice(12); }
    }

    // ------------------------=
    // FUNC: refresh_desktop_items
    // DESC: Reconstructs visible Desktop references from the persistent human namespace.
    // ------------------=
    fn refresh_desktop_items(&mut self) {
        self.refresh_desktop_preview_files();
        let mut items = 0u8;
        let home = crate::storage::provision_user_home(self.current_user.0).ok();
        for item in 0..6usize {
            if let Some((_, target)) = home.and_then(|h|Self::desktop_reference_paths(h,item)) {
                if crate::storage::namespace_resolve(target.as_bytes()).is_ok() {
                    items |= 1u8 << item;
                }
            }
        }
        self.desktop_items = items;
    }

    // ------------------------=
    // FUNC: place_desktop_reference
    // DESC: Persists a second namespace reference and records its current Desktop presentation point.
    // ------------------=
    fn place_desktop_reference(&mut self, item: usize) {
        let Some((source, target)) = crate::storage::provision_user_home(self.current_user.0).ok().and_then(|h|Self::desktop_reference_paths(h,item)) else {
            return;
        };
        if crate::storage::namespace_ensure_link(source.as_bytes(), target.as_bytes()).is_ok() {
            self.desktop_items |= 1u8 << item;
            self.desktop_item_positions[item] =
                [self.pointer_x.clamp(35, 950), self.pointer_y.clamp(90, 880)];
            crate::output_text(b"[objects] Desktop reference committed\n");
        } else {
            crate::output_text(b"[objects] Desktop reference could not be committed\n");
        }
    }

    // ------------------------=
    // FUNC: desktop_item_at_pointer
    // DESC: Hit-tests persistent Desktop references using their normalized presentation bounds.
    // ------------------=
    fn desktop_item_at_pointer(&self) -> Option<usize> {
        for item in (0..7usize).rev() {
            if self.desktop_items & (1u8 << item) == 0 {
                continue;
            }
            let [x, y] = self.desktop_item_positions[item];
            if (x - 34..=x + 34).contains(&self.pointer_x)
                && (y - 32..=y + 48).contains(&self.pointer_y)
            {
                return Some(item);
            }
        }
        None
    }

    // ------------------------=
    // FUNC: desktop_target
    // DESC: Resolves a pointer target from the same live Home bounds used by the renderer.
    // ------------------=
    fn desktop_target(&self, layout: SystemLayout) -> Option<DesktopTarget> {
        if self.home_window_visible {
            let overlay = crate::runtime::with_runtime(|runtime| {
                let state = runtime.file_navigator?;
                let menu = state.menu_open.map(|value| value.index()).unwrap_or(0);
                let menu_items = state.menu_open.map(|value| value.item_count()).unwrap_or(0);
                let dialog = match state.dialog_open {
                    Some(crate::runtime::object_navigation::FileNavigatorDialog::EmptyTrash) => 1,
                    Some(crate::runtime::object_navigation::FileNavigatorDialog::About) => 2,
                    Some(crate::runtime::object_navigation::FileNavigatorDialog::Help) => 3,
                    Some(crate::runtime::object_navigation::FileNavigatorDialog::Location) => 4,
                    None => 0,
                };
                layout.file_navigator_overlay_target(
                    self.pointer_x,
                    self.pointer_y,
                    self.home_window_x,
                    self.home_window_y,
                    self.home_window_width,
                    self.home_window_height,
                    self.home_window_maximized,
                    menu,
                    menu_items,
                    dialog,
                )
            })
            .flatten();
            if overlay.is_some() {
                return overlay;
            }
        }
        let target = layout.desktop_target_sized(
            self.pointer_x,
            self.pointer_y,
            self.home_window_x,
            self.home_window_y,
            self.home_window_width,
            self.home_window_height,
            self.home_window_visible,
            self.home_window_maximized,
        );
        if matches!(
            target,
            Some(DesktopTarget::HomeItem(_)) | Some(DesktopTarget::HomeContent)
        ) {
            return self
                .file_navigator_item_at_pointer(layout)
                .map(DesktopTarget::HomeItem)
                .or(Some(DesktopTarget::HomeContent));
        }
        target
    }

    // ------------------------=
    // FUNC: file_navigator_item_at_pointer
    // DESC: Maps live list or grid geometry to a direct-child index in the active NamespaceRef.
    // ------------------=
    fn file_navigator_item_at_pointer(&self, layout: SystemLayout) -> Option<usize> {
        let state = crate::runtime::with_runtime(|runtime| runtime.file_navigator).flatten()?;
        let (left, top, width, height) = layout.home_window_geometry_sized(
            self.home_window_x,
            self.home_window_y,
            self.home_window_width,
            self.home_window_height,
            self.home_window_maximized,
        );
        let scale = layout.scale();
        let point_x =
            self.system.framebuffer_width as usize * self.pointer_x.max(0) as usize / 1000;
        let point_y =
            self.system.framebuffer_height as usize * self.pointer_y.max(0) as usize / 1000;
        let contents = layout.navigator_contents(crate::ui::geometry::Rect {
            x: left as i32, y: top as i32, width: width as u32, height: height as u32,
        });
        if !contents.contains(layout.point(self.pointer_x,self.pointer_y)) { return None; }
        let grid_x = contents.x as usize + 28 * scale;
        let grid_y = contents.y as usize + crate::ui::system_layout::NAVIGATOR_CONTENT_INSET * scale;
        if point_x < grid_x.saturating_sub(18 * scale) || point_y < grid_y.saturating_sub(8 * scale)
        {
            return None;
        }
        let count = navigator_child_count(state.active_namespace_ref.as_bytes());
        let index = if state.view_mode == crate::runtime::object_navigation::ViewMode::List {
            (state.scroll_offset + point_y.saturating_sub(grid_y)) / (34 * scale)
        } else {
            let gap = (contents.width as usize).saturating_sub(55 * scale) / 4;
            let tile_step = (self.system.framebuffer_height as usize / 23).max(34) + 40 * scale;
            let column = (point_x.saturating_sub(grid_x) / gap.max(1)).min(3);
            let row = (state.scroll_offset+point_y.saturating_sub(grid_y)) / tile_step.max(1);
            row * 4 + column
        };
        (index < count).then_some(index)
    }

    // ------------------------=
    // FUNC: open_settings
    // DESC: Opens one Settings section without accidentally activating its first value.
    // ------------------=
    fn open_settings(&mut self, section: usize) {
        crate::ui::controls::choices::close();
        if !self.ensure_app_task(crate::runtime::task_manager::IMAGE_SETTINGS) {return;}
        self.accounts_cancel();
        self.cancel_account_password();
        self.cancel_personalization_drag();
        crate::ui::app_launcher::minimized_shelf::set(crate::ui::app_launcher::minimized_shelf::SETTINGS, false);
        self.display_modes=crate::install_boot::DisplayModes::load(self.system.firmware_runtime_services,[self.system.framebuffer_width as u32,self.system.framebuffer_height as u32]);
        self.settings_open=true;
        self.cancel_node_pairing_input();
        self.store_active_app_window();
        self.mode = ConsoleMode::Settings;
        self.system_focus = section.min(10);
        self.settings_window.row_count = if matches!(self.system_focus, 1 | 6 | 7 | 8 | 10) {
            8
        } else if self.system_focus == 3 {
            8
        } else if self.system_focus == 5 { 6 } else {
            5
        };
        self.settings_editing = false;
        self.settings_window.expanded_row = matches!(self.system_focus, 6 | 7).then_some(0);
        self.settings_window.scroll_offset = 0;
        self.settings_scroll_target = 0;
        self.settings_window.control_focus = 0;
        self.settings_window_dragging = false;
        self.settings_window_resizing = None;
        self.settings_accent_dirty = false;
        self.settings_primary_dirty = false;
        self.settings_effects_dirty = false;
        self.settings_effect_dragging = None;
        self.settings_timeout_dragging = false;
        self.settings_scroll_dragging = false;
        self.reset_input();
        let _ = self.checkpoint_desktop_layout();
    }

    // ------------------------=
    // FUNC: toggle_settings_row
    // DESC: Opens one inline Settings detail well, closes it on a second activation, and reveals lower rows safely.
    // ------------------=
    fn toggle_settings_row(&mut self, row: usize) {
        if self.system_focus==5 && row==5 {self.open_shell_menu(10);return;}
        crate::bootstrap::system_ui_settings_changed();
        if self.system_focus==4 && row==4 {
            let result=crate::runtime::with_runtime(|r| {
                let enabled=r.identity.user_profile(self.current_user).is_some_and(|p|p.face_login_enabled);
                r.identity.set_face_login(self.current_user,self.current_user,!enabled)
            });
            if matches!(result,Some(Ok(()))) {let _=crate::runtime::persist_identity_state();}
        }
        if self.system_focus == 10 {
            let mut preferences = crate::ui::input_preferences::current();
            preferences.cycle(row);
            crate::ui::input_preferences::apply(preferences);
            let _ = self.persist_desktop_layout();
            return;
        }
        self.settings_window.expanded_row = if self.settings_window.expanded_row == Some(row) {
            None
        } else {
            Some(row.min(self.settings_window.row_count.saturating_sub(1)))
        };
        let layout = SystemLayout::new(
            self.system.framebuffer_width,
            self.system.framebuffer_height,
        );
        let window = layout.settings_window_geometry_for_section(self.settings_window, self.system_focus);
        let desired_scroll = layout.settings_reveal_scroll(self.settings_window, self.system_focus);
        let maximum_scroll = window.maximum_scroll;
        self.settings_scroll_target = desired_scroll.min(maximum_scroll);
        self.settings_window.scroll_offset = self.settings_window.scroll_offset.min(maximum_scroll);
    }

    // ------------------------=
    // FUNC: scroll_settings
    // DESC: Moves all Settings sections toward bounded logical scroll targets while leaving navigation focus unchanged.
    // ------------------=
    fn scroll_settings(&mut self, direction: i8) {
        if self.system_focus == 2 { self.accounts_scroll(direction); return; }
        self.cancel_personalization_drag();
        let amount = crate::ui::input_preferences::current().wheel(direction);
        let distance = amount.unsigned_abs() as usize * 20;
        let maximum_scroll = SystemLayout::new(
            self.system.framebuffer_width,
            self.system.framebuffer_height,
        )
        .settings_window_geometry_for_section(self.settings_window, self.system_focus)
        .maximum_scroll;
        if amount < 0 {
            self.settings_scroll_target = self.settings_scroll_target.saturating_sub(distance);
        } else {
            self.settings_scroll_target = self
                .settings_scroll_target
                .saturating_add(distance)
                .min(maximum_scroll);
        }
        self.settings_window.scroll_offset = self.settings_scroll_target;
    }

    // ------------------------=
    // FUNC: editor_scroll_geometry
    // DESC: Computes live wrapped-row and proportional scrollbar geometry for the active Text Editor.
    // ------------------=
    fn editor_scroll_geometry(&self) -> crate::ui::system_layout::EditorScrollGeometry {
        let g = self.editor_layout();
        let rows = crate::ui::text_editor::visual_line_count(self.editor_document.bytes(), g.columns().max(1));
        g.scrollbar(rows, self.editor_scroll_row)
    }

    // ------------------------=
    // FUNC: scroll_editor
    // DESC: Scrolls the native Text Editor by bounded visual rows while preserving object content and selection state.
    // ------------------=
    fn scroll_editor(&mut self, direction: i8) {
        let maximum = self.editor_scroll_geometry().maximum_scroll;
        let amount = crate::ui::input_preferences::current().wheel(direction);
        let distance = amount.unsigned_abs() as usize;
        if amount < 0 {
            self.editor_scroll_row = self.editor_scroll_row.saturating_sub(distance);
        } else {
            self.editor_scroll_row = self.editor_scroll_row.saturating_add(distance).min(maximum);
        }
    }

    // ------------------------=
    // FUNC: dispatch_setting
    // DESC: Applies direct settings requests through authenticated identity storage and the shared live appearance projections.
    // ------------------=
    fn dispatch_setting(&mut self, request: crate::runtime::ai::control::setting_command::Request) -> bool {
        use crate::runtime::ai::control::setting_command::Request as R;
        let user = self.current_user;
        if let R::World{bytes,length}=request {
            let allowed=crate::runtime::with_runtime(|r|
                crate::runtime::ai::settings::authorize(&r.identity,self.current_session,user).is_ok()).unwrap_or(false);
            return allowed && bytes.get(..length).is_some_and(|name|self.spatial_select_named_world(name));
        }
        let changed = crate::runtime::with_runtime(|runtime| {
            crate::runtime::ai::settings::apply(&mut runtime.identity, self.current_session, user, request).is_ok()
        }).unwrap_or(false);
        if !changed { return false; }
        if matches!(request,R::Name{..}) && self.settings_open && self.system_focus==0 {
            self.settings_editing=false;
        }
        crate::bootstrap::system_ui_settings_changed();
        let saved = crate::runtime::persist_identity_state();
        match request {
            R::Theme(_)=>self.sync_settings_theme(),
            R::Primary(_)=>self.sync_primary(),
            R::Accent(_)=>self.sync_accent(),
            R::Opacity(_)|R::Blur(_)=>self.sync_background_effects(),
            _=>{},
        }
        let verified=crate::runtime::with_runtime(|r|crate::runtime::ai::settings::matches(&r.identity,user,request)).unwrap_or(false);
        saved && verified
    }

    // ------------------------=
    // FUNC: sync_settings_theme
    // DESC: Restores the persisted theme through the same skin service used by Settings and every OS surface.
    // ------------------=
    fn sync_settings_theme(&mut self) {
        let _ = crate::runtime::with_runtime(|runtime| {
            let profile = runtime.identity.user_profile(self.current_user)?;
            let theme = profile.theme.as_bytes();
            let light = theme.eq_ignore_ascii_case(b"Diagnostic Light");
            if !light && !theme.eq_ignore_ascii_case(b"Cosmic Dark") { return None; }
            Some(runtime.ui.skins.activate(crate::ui::skin::SkinId::from_bytes(
                if light { b"infinity.diagnostic.light" } else { b"infinity.default.dark" }),
                crate::ui::skin::AppearanceScope::User))
        });
    }

    // ------------------------=
    // FUNC: sync_icon_theme
    // DESC: Applies the authenticated user's durable icon selection to every live UI surface.
    // ------------------=
    fn sync_icon_theme(&mut self) {
        let user = self.current_user;
        let _ = crate::runtime::with_runtime(|runtime| {
            let selection = runtime
                .identity
                .user_profile(user)
                .map(|profile| profile.icon_theme)
                .unwrap_or(0);
            runtime.ui.icons.activate(selection)
        });
    }

    // ------------------------=
    // FUNC: sync_accent
    // DESC: Applies the authenticated user's durable accent to every live semantic UI surface.
    // ------------------=
    fn sync_accent(&mut self) {
        let user = self.current_user;
        let _ = crate::runtime::with_runtime(|runtime| {
            let accent = runtime
                .identity
                .user_profile(user)
                .map(|profile| profile.accent_rgb)
                .unwrap_or(crate::runtime::identity::DEFAULT_ACCENT_RGB);
            runtime
                .ui
                .skins
                .set_accent(accent, crate::ui::skin::AppearanceScope::User)
        });
    }

    // ------------------------=
    // FUNC: sync_primary
    // DESC: Applies the durable machine primary color to every live frosted OS surface.
    // ------------------=
    fn sync_primary(&mut self) {
        let _ = crate::runtime::with_runtime(|runtime| {
            runtime.ui.skins.set_primary(
                runtime.identity.primary_rgb(),
                crate::ui::skin::AppearanceScope::Machine,
            )
        });
    }

    // ------------------------=
    // FUNC: sync_background_effects
    // DESC: Applies durable machine glass opacity and blur to every live semantic panel.
    // ------------------=
    fn sync_background_effects(&mut self) {
        let _ = crate::runtime::with_runtime(|runtime| {
            let (opacity, blur) = runtime.identity.background_effects();
            runtime.ui.skins.set_background_effects(
                opacity,
                blur,
                crate::ui::skin::AppearanceScope::Machine,
            )
        });
    }

    // ------------------------=
    // FUNC: preview_background_effect
    // DESC: Applies one slider value live without persisting every captured pointer sample.
    // ------------------=
    fn preview_background_effect(&mut self, row: usize, value: u8) {
        let changed = crate::runtime::with_runtime(|runtime| {
            let (mut opacity, mut blur) = runtime.ui.skins.background_effects();
            if row == 4 {
                opacity = value.clamp(40, 100);
            } else if row == 5 {
                blur = value.min(8);
            } else {
                return Err(crate::ui::skin::SkinError::InvalidAccent);
            }
            runtime.ui.skins.set_background_effects(
                opacity,
                blur,
                crate::ui::skin::AppearanceScope::Machine,
            )
        })
        .transpose()
        .is_ok();
        if changed {
            self.settings_effects_dirty = true;
        }
    }

    // ------------------------=
    // FUNC: commit_background_effects
    // DESC: Commits the previewed glass effects once to durable machine appearance state.
    // ------------------=
    fn commit_background_effects(&mut self) {
        if !self.settings_effects_dirty {
            return;
        }
        let user = self.current_user;
        let changed = crate::runtime::with_runtime(|runtime| {
            let (opacity, blur) = runtime.ui.skins.background_effects();
            runtime
                .identity
                .update_background_effects(user, opacity, blur)
        })
        .transpose()
        .is_ok();
        if changed {
            let _ = crate::runtime::persist_identity_state();
        }
        self.settings_effects_dirty = false;
    }

    // ------------------------=
    // FUNC: cycle_background_effect
    // DESC: Provides keyboard stepping for the same typed opacity and blur values used by pointer dragging.
    // ------------------=
    fn cycle_background_effect(&mut self, row: usize) {
        let (opacity, blur) =
            crate::runtime::with_runtime(|runtime| runtime.ui.skins.background_effects())
                .unwrap_or((88, 4));
        if row == 4 {
            self.preview_background_effect(row, if opacity >= 100 { 40 } else { opacity + 4 });
        } else if row == 5 {
            self.preview_background_effect(row, if blur >= 8 { 0 } else { blur + 1 });
        }
        self.commit_background_effects();
    }

    // ------------------------=
    // FUNC: user_no_activity_timeout_minutes
    // DESC: Reads the authenticated user's effective inactivity-lock deadline.
    // ------------------=
    fn user_no_activity_timeout_minutes(&self) -> u8 {
        crate::runtime::with_runtime(|runtime| {
            runtime
                .identity
                .user_profile(self.current_user)
                .map(|profile| profile.no_activity_timeout_minutes)
        })
        .flatten()
        .unwrap_or(crate::runtime::identity::DEFAULT_NO_ACTIVITY_TIMEOUT_MINUTES)
    }

    // ------------------------=
    // FUNC: preview_user_no_activity_timeout
    // DESC: Applies a bounded slider value to the live user profile without a durable write per pointer sample.
    // ------------------=
    fn preview_user_no_activity_timeout(&mut self, minutes: u8) {
        let _ = crate::runtime::with_runtime(|runtime| {
            runtime.identity.update_user_no_activity_timeout(
                self.current_user,
                self.current_user,
                minutes,
            )
        });
    }

    // ------------------------=
    // FUNC: commit_user_no_activity_timeout
    // DESC: Commits the selected user inactivity-lock deadline once after slider capture ends.
    // ------------------=
    fn commit_user_no_activity_timeout(&mut self) {
        let _ = crate::runtime::persist_identity_state();
    }

    // ------------------------=
    // FUNC: cycle_user_no_activity_timeout
    // DESC: Advances the inactivity deadline through practical keyboard-accessible presets.
    // ------------------=
    fn cycle_user_no_activity_timeout(&mut self) {
        const PRESETS: [u8; 8] = [1, 5, 10, 15, 30, 45, 60, 120];
        let current = self.user_no_activity_timeout_minutes();
        let next = PRESETS
            .iter()
            .position(|value| *value >= current)
            .map(|index| PRESETS[(index + 1) % PRESETS.len()])
            .unwrap_or(PRESETS[0]);
        self.preview_user_no_activity_timeout(next);
        self.commit_user_no_activity_timeout();
        self.session_idle.note_activity();
    }

    // ------------------------=
    // FUNC: preview_primary
    // DESC: Applies one primary picker color live without writing every pointer sample.
    // ------------------=
    fn preview_primary(&mut self, primary_rgb: u32) {
        let changed = crate::runtime::with_runtime(|runtime| {
            runtime
                .ui
                .skins
                .set_primary(primary_rgb, crate::ui::skin::AppearanceScope::Machine)
        })
        .transpose()
        .is_ok();
        if changed {
            self.settings_primary_dirty = true;
        }
    }

    // ------------------------=
    // FUNC: commit_primary
    // DESC: Commits the previewed primary color once to durable machine appearance state.
    // ------------------=
    fn commit_primary(&mut self) {
        if !self.settings_primary_dirty {
            return;
        }
        let user = self.current_user;
        let changed = crate::runtime::with_runtime(|runtime| {
            runtime
                .identity
                .update_primary(user, runtime.ui.skins.primary_rgb())
        })
        .transpose()
        .is_ok();
        if changed {
            let _ = crate::runtime::persist_identity_state();
        }
        self.settings_primary_dirty = false;
    }

    // ------------------------=
    // FUNC: adjust_primary
    // DESC: Adjusts the primary theme color from typed picker coordinates and previews it live.
    // ------------------=
    fn adjust_primary(&mut self, target: SettingsAccentTarget) {
        let current = crate::runtime::with_runtime(|runtime| runtime.ui.skins.primary_rgb())
            .unwrap_or(crate::runtime::identity::DEFAULT_PRIMARY_RGB);
        let (mut hue, mut saturation, mut value) = crate::ui::skin::rgb_to_hsv(current);
        match target {
            SettingsAccentTarget::Spectrum {
                saturation: next_saturation,
                value: next_value,
            } => {
                saturation = next_saturation;
                value = next_value.max(20);
            }
            SettingsAccentTarget::Hue(next_hue) => hue = next_hue,
        }
        self.preview_primary(crate::ui::skin::hsv_to_rgb(hue, saturation, value));
    }

    // ------------------------=
    // FUNC: cycle_primary
    // DESC: Provides keyboard-only primary surface selection from restrained frosted presets.
    // ------------------=
    fn cycle_primary(&mut self) {
        const PRESETS: [u32; 6] = [0x0d2238, 0x162a46, 0x251f42, 0x142f36, 0x35233d, 0x273041];
        let current = crate::runtime::with_runtime(|runtime| runtime.ui.skins.primary_rgb())
            .unwrap_or(PRESETS[0]);
        let next = PRESETS
            .iter()
            .position(|value| *value == current)
            .map(|index| PRESETS[(index + 1) % PRESETS.len()])
            .unwrap_or(PRESETS[0]);
        self.preview_primary(next);
        self.commit_primary();
    }

    // ------------------------=
    // FUNC: preview_accent
    // DESC: Applies one picker color immediately without performing a durable write for every mouse sample.
    // ------------------=
    fn preview_accent(&mut self, accent_rgb: u32) {
        let changed = crate::runtime::with_runtime(|runtime| {
            runtime
                .ui
                .skins
                .set_accent(accent_rgb, crate::ui::skin::AppearanceScope::User)
        })
        .transpose()
        .is_ok();
        if changed {
            self.settings_accent_dirty = true;
        }
    }

    // ------------------------=
    // FUNC: commit_accent
    // DESC: Commits the previewed accent once to the authenticated user profile and durable identity state.
    // ------------------=
    fn commit_accent(&mut self) {
        if !self.settings_accent_dirty {
            return;
        }
        let user = self.current_user;
        let changed = crate::runtime::with_runtime(|runtime| {
            let accent = runtime.ui.skins.accent_rgb();
            runtime.identity.update_user_accent(user, user, accent)
        })
        .transpose()
        .is_ok();
        if changed {
            let _ = crate::runtime::persist_identity_state();
        }
        self.settings_accent_dirty = false;
    }

    // ------------------------=
    // FUNC: adjust_accent
    // DESC: Adjusts the active accent from a typed picker coordinate and previews it live.
    // ------------------=
    fn adjust_accent(&mut self, target: SettingsAccentTarget) {
        let current = crate::runtime::with_runtime(|runtime| runtime.ui.skins.accent_rgb())
            .unwrap_or(crate::runtime::identity::DEFAULT_ACCENT_RGB);
        let (mut hue, mut saturation, mut value) = crate::ui::skin::rgb_to_hsv(current);
        match target {
            SettingsAccentTarget::Spectrum {
                saturation: next_saturation,
                value: next_value,
            } => {
                saturation = next_saturation;
                value = next_value.max(32);
            }
            SettingsAccentTarget::Hue(next_hue) => hue = next_hue,
        }
        self.preview_accent(crate::ui::skin::hsv_to_rgb(hue, saturation, value));
    }

    // ------------------------=
    // FUNC: cycle_accent
    // DESC: Provides keyboard-only accent selection by advancing through a polished preset palette.
    // ------------------=
    fn cycle_accent(&mut self) {
        const PRESETS: [u32; 8] = [
            0x4da3ff, 0x6f8cff, 0xa56dff, 0xe65cc8, 0xff6b78, 0xffa62b, 0x33d69f, 0x38d8ff,
        ];
        let current = crate::runtime::with_runtime(|runtime| runtime.ui.skins.accent_rgb())
            .unwrap_or(PRESETS[0]);
        let next = PRESETS
            .iter()
            .position(|value| *value == current)
            .map(|index| PRESETS[(index + 1) % PRESETS.len()])
            .unwrap_or(PRESETS[0]);
        self.preview_accent(next);
        self.commit_accent();
    }

    // ------------------------=
    // FUNC: cycle_icon_theme
    // DESC: Selects, persists, and immediately applies the next complete desktop icon family.
    // ------------------=
    fn cycle_icon_theme(&mut self) {
        let next = crate::runtime::with_runtime(|runtime| {
            let current = runtime
                .identity
                .user_profile(self.current_user)
                .map(|profile| profile.icon_theme)
                .unwrap_or(runtime.ui.icons.active() as u8);
            crate::ui::icon_theme::IconThemeId::from_u8(current)
                .unwrap_or(crate::ui::icon_theme::IconThemeId::CrystalBlueGlass)
                .next() as u8
        })
        .unwrap_or(0);
        self.select_icon_theme(next);
    }

    // ------------------------=
    // FUNC: select_icon_theme
    // DESC: Persists and immediately applies one explicitly selected installed icon family.
    // ------------------=
    fn select_icon_theme(&mut self, selection: u8) {
        let user = self.current_user;
        let changed = crate::runtime::with_runtime(|runtime| {
            runtime
                .identity
                .update_user_icon_theme(user, user, selection)?;
            runtime
                .ui
                .icons
                .activate(selection)
                .map_err(|_| crate::runtime::identity::IdentityError::InvalidInput)?;
            Ok::<(), crate::runtime::identity::IdentityError>(())
        })
        .transpose()
        .is_ok();
        if changed {
            let _ = crate::runtime::persist_identity_state();
            crate::output_text(b"[appearance] icon family transaction committed\n");
        }
    }

    // ------------------------=
    // FUNC: network_page
    // DESC: Returns the selected Network settings page independently from sidebar focus.
    // ------------------=
    fn network_page(&self) -> usize {
        self.settings_window.expanded_row.unwrap_or(0).min(6)
    }

    // ------------------------=
    // FUNC: cancel_node_pairing_input
    // DESC: Releases the exact trusted input lease and erases its transient input when its owning surface is dismissed.
    // ------------------=
    fn cancel_node_pairing_input(&mut self) {
        if let Some(lease) = self.node_input_lease.take() {
            crate::runtime::with_runtime(|runtime| {
                let _ = runtime.ui.trusted.release_secure_input(lease);
            });
            self.settings_editing = false;
            self.onboarding_validation_error = false;
            self.reset_input();
        }
    }

    // ------------------------=
    // FUNC: node_settings_page
    // DESC: Returns the selected node-management page independently from sidebar focus.
    // ------------------=
    fn node_settings_page(&self) -> usize {
        self.settings_window.expanded_row.unwrap_or(0).min(4)
    }

    // ------------------------=
    // FUNC: network_static_configuration
    // DESC: Reads the current typed static IPv4 transaction as defaults for incremental editing.
    // ------------------=
    fn network_static_configuration(&self) -> ([u8; 4], u8, Option<[u8; 4]>, u32) {
        crate::runtime::with_runtime(|runtime| {
            let address = (0..runtime.network.interfaces.address_count())
                .filter_map(|index| runtime.network.interfaces.address_nth(index))
                .find(|value| {
                    value.interface_id == 2
                        && value.source == crate::runtime::network::types::AddressSource::Static
                });
            let route = (0..runtime.network.interfaces.route_count())
                .filter_map(|index| runtime.network.interfaces.route_nth(index))
                .find(|value| value.interface_id == 2 && value.prefix_length == 0);
            let octets = match address.map(|value| value.address) {
                Some(crate::runtime::network::types::IpAddress::V4(value)) => value,
                _ => [10, 0, 2, 15],
            };
            let gateway = match route.and_then(|value| value.next_hop) {
                Some(crate::runtime::network::types::IpAddress::V4(value)) => Some(value),
                _ => None,
            };
            (
                octets,
                address.map(|value| value.prefix_length).unwrap_or(24),
                gateway,
                route.map(|value| value.metric).unwrap_or(100),
            )
        })
        .unwrap_or(([10, 0, 2, 15], 24, None, 100))
    }

    // ------------------------=
    // FUNC: commit_network_edit
    // DESC: Validates and commits one edited address or resolver field through typed Settings authority.
    // ------------------=
    fn commit_network_edit(&mut self) -> bool {
        let page = self.network_page();
        let control = self.settings_window.control_focus.min(5);
        let input = &self.command[..self.command_length];
        if page == 2 {
            let (mut address, mut prefix, mut gateway, mut metric) =
                self.network_static_configuration();
            match control {
                1 => {
                    address = match parse_ipv4(input) {
                        Some(value) => value,
                        None => return false,
                    }
                }
                2 => {
                    prefix = match parse_bounded_number(input, 32) {
                        Some(value) => value as u8,
                        None => return false,
                    }
                }
                3 => {
                    gateway = match parse_ipv4(input) {
                        Some(value) => Some(value),
                        None => return false,
                    }
                }
                4 => {
                    metric = match parse_bounded_number(input, 65_535) {
                        Some(value) => value,
                        None => return false,
                    }
                }
                _ => return false,
            }
            return crate::runtime::configure_static_ipv4_from_settings(
                address, prefix, gateway, metric, 0,
            );
        }
        if page == 3 && matches!(control, 1 | 2) {
            let Some(server) = parse_ipv4(input) else {
                return false;
            };
            let (enabled, mut primary, mut secondary) = crate::runtime::with_runtime(|runtime| {
                let to_v4 = |value| match value {
                    Some(crate::runtime::network::types::IpAddress::V4(octets)) => Some(octets),
                    _ => None,
                };
                (
                    runtime.network.resolver.enabled(),
                    to_v4(runtime.network.resolver.server(0)),
                    to_v4(runtime.network.resolver.server(1)),
                )
            })
            .unwrap_or((true, None, None));
            if control == 1 {
                primary = Some(server);
            } else {
                secondary = Some(server);
            }
            return crate::runtime::configure_resolver_from_settings(
                enabled, primary, secondary, 0,
            );
        }
        false
    }

    // ------------------------=
    // FUNC: activate_network_control
    // DESC: Executes the focused Network page control through typed runtime configuration operations.
    // ------------------=
    fn activate_network_control(&mut self, control: usize) {
        if self.settings_editing {
            if !self.commit_network_edit() {
                return;
            }
            self.settings_editing = false;
            self.reset_input();
        }
        self.settings_window.control_focus = control.min(5);
        match (self.network_page(), control.min(5)) {
            (0, index @ 0..=3) => {
                let mode = [
                    crate::runtime::network::types::NetworkSetupMode::Automatic,
                    crate::runtime::network::types::NetworkSetupMode::Wired,
                    crate::runtime::network::types::NetworkSetupMode::Wireless,
                    crate::runtime::network::types::NetworkSetupMode::Offline,
                ][index];
                let _ =
                    crate::runtime::reconfigure_network_from_settings(mode, 0, index as u64 + 1);
            }
            (1, 1) => {
                let enabled = crate::runtime::with_runtime(|runtime| {
                    runtime
                        .network
                        .interfaces
                        .interface(2)
                        .map(|value| value.enabled)
                })
                .flatten()
                .unwrap_or(false);
                let _ = crate::runtime::set_network_interface_from_settings(!enabled, 0);
            }
            (2, 0) => {
                let _ = crate::runtime::configure_dynamic_ipv4_from_settings(0);
            }
            (2, 1..=4) | (3, 1..=2) => {
                self.settings_editing = true;
                self.reset_input();
            }
            (3, 0) => {
                let (enabled, primary, secondary) = crate::runtime::with_runtime(|runtime| {
                    let to_v4 = |value| match value {
                        Some(crate::runtime::network::types::IpAddress::V4(octets)) => Some(octets),
                        _ => None,
                    };
                    (
                        runtime.network.resolver.enabled(),
                        to_v4(runtime.network.resolver.server(0)),
                        to_v4(runtime.network.resolver.server(1)),
                    )
                })
                .unwrap_or((true, None, None));
                let _ = crate::runtime::configure_resolver_from_settings(
                    !enabled, primary, secondary, 0,
                );
            }
            (3, 3) => {
                let _ = crate::runtime::configure_resolver_from_settings(true, None, None, 0);
            }
            (3, 5) => {
                if let Some((enabled, primary, secondary)) =
                    crate::runtime::with_runtime(|runtime| {
                        let ipv4 = |address| match address {
                            Some(crate::runtime::network::types::IpAddress::V4(value)) => {
                                Some(value)
                            }
                            _ => None,
                        };
                        (
                            runtime.network.resolver.enabled(),
                            ipv4(runtime.network.resolver.server(0)),
                            ipv4(runtime.network.resolver.server(1)),
                        )
                    })
                {
                    let _ = crate::runtime::configure_resolver_from_settings(
                        enabled, primary, secondary, 0,
                    );
                }
            }
            (4, 5) => {
                let _ = crate::runtime::remove_default_network_route_from_settings(0);
            }
            (5, index @ 0..=4) => self.activate_settings_content_row(index),
            (5, 5) => self.activate_settings_content_row(0),
            (6, 0) => {
                let current =
                    crate::runtime::with_runtime(|runtime| runtime.network.policy.default_action())
                        .unwrap_or(crate::runtime::network::types::PolicyAction::Deny);
                let next = match current {
                    crate::runtime::network::types::PolicyAction::Deny => {
                        crate::runtime::network::types::PolicyAction::Ask
                    }
                    crate::runtime::network::types::PolicyAction::Ask => {
                        crate::runtime::network::types::PolicyAction::Allow
                    }
                    _ => crate::runtime::network::types::PolicyAction::Deny,
                };
                let _ = crate::runtime::set_network_default_policy_from_settings(next, 0);
            }
            (6, 5) => {
                let _ = crate::runtime::set_network_default_policy_from_settings(
                    crate::runtime::network::types::PolicyAction::Deny,
                    0,
                );
            }
            _ => {}
        }
    }

    // ------------------------=
    // FUNC: select_next_node
    // DESC: Changes the operator selection by stable NodeId only after an explicit selection action.
    // ------------------=
    fn select_next_node(&mut self) {
        self.selected_node_id = crate::runtime::with_runtime(|runtime| {
            let mut found_current = self.selected_node_id.is_none();
            for node in runtime.nodes.discovered_nodes().iter().flatten() {
                if found_current {
                    return Some(node.id);
                }
                if Some(node.id) == self.selected_node_id {
                    found_current = true;
                }
            }
            runtime
                .nodes
                .discovered_nodes()
                .iter()
                .flatten()
                .next()
                .map(|node| node.id)
        })
        .flatten();
    }

    // ------------------------=
    // FUNC: confirm_selected_node_pairing
    // DESC: Confirms the selected pairing only from six digits manually entered through protected Trusted UI.
    // ------------------=
    fn confirm_selected_node_pairing(&mut self) -> bool {
        use crate::runtime::iop::{NodeOperationV1, OperationId, NODE_OPERATION_HUMAN_APPROVED};
        if self.command_length != 6 || self.command[..6].iter().any(|byte| !byte.is_ascii_digit()) { return false; }
        let Some(code) = parse_u32_decimal(&self.command[..6]) else { return false; };
        let Some(now) = crate::runtime::node_client::clock() else { return false; };
        let selected = self.selected_node_id;
        let prepared = crate::runtime::with_runtime(|runtime| {
            let peer = selected?;
            let verification = runtime.node_transport.trust.verification(runtime.nodes.local_id()?, peer)?;
            let lease = self.node_input_lease?;
            if now >= lease.expires_at || runtime.ui.trusted.authorize_trusted_window(lease).is_err() { return None; }
            Some((verification, lease))
        }).flatten();
        let Some((verification, lease)) = prepared else { return false; };
        let operation = OperationId::NodePairConfirm;
        let request = NodeOperationV1 { node_id: verification.peer.0, handle: verification.pairing, scope: verification.scope, lease_deadline: 0, operation: operation.machine_id(), rights: 0, value: code, flags: NODE_OPERATION_HUMAN_APPROVED, schema_version: 1 };
        let changed = crate::runtime::node_client::submit(self.current_user, self.current_session, operation, request).is_ok();
        if changed {
            let _ = crate::runtime::with_runtime(|runtime| runtime.ui.trusted.release_secure_input(lease));
            self.node_input_lease = None;
        }
        changed
    }

    // ------------------------=
    // FUNC: activate_node_control
    // DESC: Converts a selected GUI action to typed IOP; the router owns authority, durable commit and publication.
    // ------------------=
    fn activate_node_control(&mut self, control: usize) {
        use crate::runtime::iop::{NodeOperationV1, OperationId};
        use crate::runtime::node::types::{PolicyDecision, TrustState};
        let page = self.node_settings_page();
        let control = control.min(5);
        self.settings_window.control_focus = control;
        if page == 3 && control == 5 {
            self.node_policy_offset = (self.node_policy_offset + 5) % 15;
            return;
        }
        if page == 3 && self.node_policy_offset + control >= 12 { return; }
        if matches!((page, control), (0, 0) | (1, 0) | (2, 0)) {
            self.select_next_node();
            return;
        }
        if page == 1 && control == 3 {
            let pending = crate::runtime::with_runtime(|runtime| {
                self.selected_node_id.and_then(|peer| runtime.nodes.local_id().and_then(|local| runtime.node_transport.trust.verification(local, peer))).is_some()
            }).unwrap_or(false);
            if pending {
                self.node_input_lease = crate::runtime::node_client::begin_pairing_input(self.current_user, self.current_session).ok();
                if self.node_input_lease.is_some() { self.settings_editing = true; self.onboarding_validation_error = false; self.reset_input(); }
                else { self.onboarding_validation_error = true; }
            }
            return;
        }
        let selected = self.selected_node_id;
        let prepared = crate::runtime::with_runtime(|runtime| {
            let node = runtime.nodes.discovered_nodes().iter().flatten().find(|node| Some(node.id) == selected)?;
            let mut request = NodeOperationV1 { node_id: node.id.0, handle: 0, scope: node.policy.scope, lease_deadline: node.policy.expires_at, operation: 0, rights: 0, value: 0, flags: 0, schema_version: 1 };
            let operation = match (page, control) {
                (0, 1) if matches!(node.trust, TrustState::Trusted | TrustState::Restricted) => OperationId::NodeRevokeTrust,
                (0, 4) => OperationId::NodeBlock,
                (0, 3) => OperationId::NodeSessionOpen,
                (1, 1) => OperationId::NodePairBegin,
                (1, 4) => {
                    request.handle = runtime.nodes.pairings().iter().flatten().find(|pairing| pairing.peer == node.id && pairing.state == crate::runtime::node::types::PairingState::AwaitingConfirmation)?.id;
                    OperationId::NodePairCancel
                }
                (2, 1) => OperationId::NodeJoin,
                (2, 4) => OperationId::NodeLeave,
                (3, category @ 0..=4) => {
                    let category = self.node_policy_offset + category;
                    request.flags = category as u32;
                    request.value = match node.policy.categories[category] { PolicyDecision::Deny => 2, PolicyDecision::SessionOnly => 1, _ => 0 };
                    OperationId::NodePolicyUpdate
                }
                _ => return None,
            };
            request.operation = operation.machine_id();
            Some((operation, request))
        }).flatten();
        if let Some((operation, request)) = prepared {
            self.onboarding_validation_error = crate::runtime::node_client::submit(self.current_user, self.current_session, operation, request).is_err();
        }
    }

    // ------------------------=
    // FUNC: activate_settings_content_row
    // DESC: Executes the selected typed settings row without coupling row and navigation focus.
    // ------------------=
    fn activate_settings_content_row(&mut self, row: usize) {
        crate::bootstrap::system_ui_settings_changed();
        match (self.system_focus, row) {
            (8, 0) => crate::runtime::storage_view::open(self.current_user, self.current_session),
            (8, 1) => crate::runtime::storage_view::open(self.current_user, self.current_session),
            (8, 2) => crate::runtime::storage_view::select_node(),
            (8, 3) => crate::runtime::storage_view::select_next(),
            (8, 4) => crate::runtime::storage_view::select_placement(),
            (8, 5..=7) => {
                let view=crate::runtime::storage_view::snapshot();
                if let Some(object)=view.objects[view.selected.min(7)] {
                    if crate::ui::controls::transition(
                        crate::ui::controls::Value::Radio{selected:object.desired.saturating_sub(1)as usize,count:3},
                        crate::ui::controls::Input::Select(row-5),view.ready&&!view.failed).is_some() {
                        crate::runtime::storage_view::set_policy((row-4)as u8);
                    }
                }
            }
            (0, 0) => {
                self.settings_editing = true;
                self.reset_input();
                if let Some(machine)=crate::runtime::with_runtime(|r|r.identity.machine()).flatten() {
                    let name=machine.display_name.as_bytes();
                    self.command_length=name.len().min(self.command.len());
                    self.command[..self.command_length].copy_from_slice(&name[..self.command_length]);
                    self.command_cursor=self.command_length;
                }
            }
            (1, 0) => {
                let light = crate::runtime::with_runtime(|runtime| runtime.ui.skins.active().id
                    == crate::ui::skin::SkinId::from_bytes(b"infinity.default.dark")).unwrap_or(false);
                self.dispatch_setting(crate::runtime::ai::control::setting_command::Request::Theme(light));
            }
            (1, 1) => self.cycle_icon_theme(),
            (1, 2) => self.cycle_primary(),
            (1, 3) => self.cycle_accent(),
            (1, 4 | 5) => self.cycle_background_effect(row),
            (3, 0) => {
                let current = crate::runtime::with_runtime(|runtime| {
                    runtime.identity.ai_profile(self.current_user)
                })
                .flatten();
                if let Some(profile) = current {
                    let next = if profile.provider_policy
                        == crate::runtime::identity::AiProviderPolicy::LocalOnly
                    {
                        crate::runtime::identity::AiProviderPolicy::PreferLocal
                    } else {
                        crate::runtime::identity::AiProviderPolicy::LocalOnly
                    };
                    let _ = crate::runtime::with_runtime(|runtime| {
                        runtime.identity.update_ai_profile(
                            self.current_user,
                            self.current_user,
                            next,
                        )
                    });
                    let _ = crate::runtime::persist_identity_state();
                }
            }
            (3, 1) => {
                let enabled = crate::runtime::ai::with_ai_runtime(|runtime| runtime.chat.enabled());
                self.set_ai_chat_enabled(!enabled);
            }
            (3, 2) => self.select_next_chat_model(),
            (3, 6) => {
                let _ = crate::runtime::with_runtime(|r| {
                    let enabled = r.identity.ai_profile(self.current_user).map(|p| p.speech_output_enabled).unwrap_or(false);
                    r.identity.update_speech_output(self.current_user, self.current_user, !enabled)
                });
                let _ = crate::runtime::persist_identity_state();
                crate::runtime::ai::voice_output::stop(crate::runtime::execution::SecurityIdentity(self.current_session.0));
            }
            (3, 4) | (4, 1) => self.toggle_voice_microphone(),
            (3, 5) => self.cycle_voice_wake_word(),
            (3, 7) => {
                let user = self.current_user;
                let next=crate::runtime::with_runtime(|r|r.identity.voice_profile(user)
                    .and_then(|p|crate::ui::controls::next_choice(p.output_voice as usize,5))).flatten();
                if next.is_some_and(|i|crate::runtime::ai::with_ai_runtime(|ai|ai.save_hermes_field(
                    b"output_voice",crate::runtime::ai::hermes_profile::VOICES[i]))) {
                    crate::bootstrap::system_ui_settings_changed();
                }
            }
            (5,0)=>{let modes=self.display_modes.detected();if !modes.is_empty(){
                let index=modes.iter().position(|m|*m==self.display_modes.selected()).map_or(0,|i|(i+1)%modes.len());self.apply_display_choice(index);}},
            (4, 3) => self.cycle_user_no_activity_timeout(),
            (6, profile @ 0..=4) => {
                let profile_id = profile as u32 + 1;
                if crate::runtime::activate_network_profile_from_settings(
                    profile_id,
                    0,
                    profile_id as u64,
                ) {
                    self.settings_window.expanded_row = Some(profile);
                }
            }
            _ => {}
        }
    }

    // ------------------------=
    // FUNC: save_machine_name
    // DESC: Commits an edited machine name through the identity service, retaining input on failure.
    // ------------------=
    fn save_machine_name(&mut self) {
        if !self.settings_editing || self.system_focus!=0 || self.command_length==0 { return; }
        let mut bytes=[0;48];let length=self.command_length;
        if length>bytes.len(){return;}
        bytes[..length].copy_from_slice(&self.command[..length]);
        if self.dispatch_setting(crate::runtime::ai::control::setting_command::Request::Name{bytes,length}) {
            self.reset_input();
        }else{self.settings_editing=true;}

    }
    // ------------------------=
    // FUNC: activate_settings_row_control
    // DESC: Routes mouse and keyboard activation through one semantic row binding, preserving native authorization and persistence.
    // ------------------=
    fn activate_settings_row_control(&mut self, row: usize) {
        if self.system_focus==5 && row==5 {self.open_shell_menu(10);return;}
        if row >= self.settings_window.row_count { return; }
        use crate::ui::installer_template::{settings_row_interaction,SettingsRowInteraction as I};
        match settings_row_interaction(self.system_focus,row) {
            I::Cycle => self.show_settings_choices(row),
            I::Details if self.system_focus == 10 && row == 7 => self.toggle_settings_row(row),
            I::Toggle if self.system_focus==10 || (self.system_focus==4 && row==4) => {
                self.toggle_settings_row(row);
                self.settings_window.expanded_row=None;
            }
            I::Toggle | I::Select => self.activate_settings_content_row(row),
            I::Edit => {
                self.settings_window.expanded_row=None;
                if !self.settings_editing { self.activate_settings_content_row(row); }
            }
            I::Details => self.toggle_settings_row(row),
        }
    }

    // ------------------------=
    // FUNC: settings_row_keyboard
    // DESC: Gives every ordinary Settings row visible keyboard focus and the same Enter/Space action as a click, with bounded scroll reveal.
    // ------------------=
    fn settings_row_keyboard(&mut self, key: ConsoleKey) -> bool {
        use crate::ui::controls::{SETTINGS_ROW_FOCUS as BASE,settings_tab_focus};
        let rows=self.settings_window.row_count;
        let focus=self.settings_window.control_focus;
        let row=focus.checked_sub(BASE).filter(|&row|row<rows);
        if let Some(open)=self.settings_window.expanded_row {
            use crate::ui::controls::choices;
            let count=choices::count(self.system_focus,open);
            if count>0 {
                let current=choices::focus();
                match key {
                    ConsoleKey::Escape|ConsoleKey::Tab(_)=>self.dismiss_settings_choices(),
                    ConsoleKey::Enter|ConsoleKey::Character(b' ')=>self.commit_settings_choice(open,current),
                    ConsoleKey::Up|ConsoleKey::Down|ConsoleKey::Home|ConsoleKey::End=>{
                        choices::highlight(match key {ConsoleKey::Up=>current.saturating_sub(1),ConsoleKey::Down=>current+1,ConsoleKey::Home=>0,_=>count-1});
                        self.reveal_settings_choice(open);
                    }
                    _=>{}
                }
                return true;
            }
        }
        let next=match key {
            ConsoleKey::Tab(backwards)=>settings_tab_focus(focus,rows,backwards),
            ConsoleKey::Right if row.is_none()=>BASE,
            ConsoleKey::Enter if row.is_none()=>BASE,
            ConsoleKey::Left | ConsoleKey::Escape if row.is_some()=>0,
            ConsoleKey::Up if row.is_some()=>BASE+row.unwrap().saturating_sub(1),
            ConsoleKey::Down if row.is_some()=>BASE+(row.unwrap()+1).min(rows.saturating_sub(1)),
            ConsoleKey::Home if row.is_some()=>BASE,
            ConsoleKey::End if row.is_some()=>BASE+rows.saturating_sub(1),
            ConsoleKey::Enter | ConsoleKey::Character(b' ') if row.is_some()=> {
                self.activate_settings_row_control(row.unwrap()); return true;
            }
            _=>return false,
        };
        self.settings_window.control_focus=next;
        if let Some(row)=next.checked_sub(BASE).filter(|&row|row<rows) {
            let layout=SystemLayout::new(self.system.framebuffer_width,self.system.framebuffer_height);
            let window=layout.settings_window_geometry_for_section(self.settings_window,self.system_focus);
            let bounds=layout.settings_row_geometry_for_section(self.settings_window,row,self.system_focus).summary;
            let delta=if bounds.y<window.viewport.y {bounds.y-window.viewport.y}
                else {(bounds.bottom()-window.viewport.bottom()).max(0)};
            let scroll=self.settings_window.scroll_offset.saturating_add_signed(delta as isize).min(window.maximum_scroll);
            self.settings_window.scroll_offset=scroll;self.settings_scroll_target=scroll;
        }
        true
    }

    // ------------------------=
    // FUNC: open_shell_menu
    // DESC: Opens one native top-bar menu and selects its first actionable row.
    // ------------------=
    fn open_shell_menu(&mut self, menu: usize) {
        self.accounts_cancel();
        self.cancel_account_password();
        if menu==0 {
            let mut view=crate::ui::installer_template::navigation::View::new();
            if let Some(menu)=crate::ui::desktop_template::menu(){view.selected=view.count(&menu).saturating_sub(1);view.step(&menu,true);}
            crate::ui::installer_template::navigation::publish(view);
        }
        if self.mode != ConsoleMode::SystemMenu {
            self.shell_return_mode=self.mode;
            self.shell_return_focus=self.system_focus;
            self.store_active_app_window();
        }
        self.mode = ConsoleMode::SystemMenu;
        self.shell_menu = menu.min(18);
        self.system_focus = 0;
    }

    // ------------------------=
    // FUNC: close_shell_menu
    // DESC: Dismisses the menu without dropping app focus, resetting input or discarding Settings edits.
    // ------------------=
    fn close_shell_menu(&mut self) {
        self.mode=if self.shell_return_mode==ConsoleMode::Settings {ConsoleMode::Settings} else {ConsoleMode::Desktop};
        self.system_focus=self.shell_return_focus;
        self.shell_menu=0;
    }

    // ------------------------=
    // FUNC: open_app_launcher
    // DESC: Opens the native installed application launcher with an empty live search query.
    // ------------------=
    fn open_app_launcher(&mut self) {
        if !self.ensure_app_task(crate::runtime::task_manager::IMAGE_LAUNCHER) {return;}
        // Voice/typed intents do not pass through the pointer or keyboard input
        // boundary. Finish the retained world arrival before painting a new
        // surface, or its next frame can overwrite the launcher contents.
        self.spatial_finish_arrival();
        self.accounts_cancel();
        self.cancel_account_password();
        self.store_active_app_window();
        self.refresh_generated_launcher();
        crate::ui::app_launcher::launcher_open();
        self.launcher_tick_ns = crate::ui::performance::monotonic_ns();
        self.launcher_scroll_dragging = false;
        self.mode = ConsoleMode::AppLauncher;
        self.system_focus = 0;
        self.reset_input();
    }

    // ------------------------=
    // FUNC: close_app_launcher
    // DESC: Begins the native launcher exit transition while retaining its composited surface.
    // ------------------=
    fn close_app_launcher(&mut self) {
        crate::ui::app_launcher::launcher_begin_close();
    }

    // ------------------------=
    // FUNC: report_launch_error
    // DESC: Journals a supervisor-supplied launch reason and surfaces it in the invoking interface.
    // ------------------=
    fn report_launch_error(&mut self, app: &[u8], reason: &'static [u8]) {
        #[cfg(any(target_arch="aarch64", target_arch="x86_64"))]
        let _ = crate::storage::app_errors::record(app, certificate_time(self.system.firmware_runtime_services),
            "launch", format_args!("{}", core::str::from_utf8(reason).unwrap_or("Launch rejected")));
        self.output.write_line(reason);
        crate::ui::app_launcher::set_launch_notice(reason);
    }

    // ------------------------=
    // FUNC: activate_launcher_action
    // DESC: Routes one typed launcher entry into a real Home, Settings, Text Editor, or Command surface.
    // ------------------=
    fn activate_launcher_action(&mut self, action: LauncherAction) {
        match action {
            LauncherAction::Home(location) => {
                self.home_previous_location = self.home_location;
                self.home_location = location.min(8);
                let path = home_location_path(self.home_location);
                if self.open_file_navigator_window(path).is_none() {
                    self.report_launch_error(b"FileNavigator", b"File Navigator could not allocate a window (APP-LAUNCH).");
                }
            }
            LauncherAction::Settings(section) => self.open_settings(section),
            LauncherAction::TextEditor => self.open_text_editor(),
            LauncherAction::InfinityFabric => {
                #[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
                match python_commands::launch_fabric(self) {
                    Ok(())=>self.close_app_launcher(),
                    Err(message)=>self.report_launch_error(b"InfinityFabric",message),
                }
            }
            LauncherAction::InfinityMemory => {
                #[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
                match python_commands::launch_memory(self) {
                    Ok(())=>self.close_app_launcher(),
                    Err(message)=>crate::ui::app_launcher::set_launch_notice(message),
                }
            }
            LauncherAction::MediaPlayer => {
                #[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
                if python_commands::launch_media(self,None) { self.close_app_launcher(); }
                else { crate::ui::app_launcher::set_launch_notice(b"Media Player could not start (APP-LAUNCH)."); }
            }
            LauncherAction::InfinityCode => {
                // The IDE owns a native GUI window; launching it must not
                // create or focus an unrelated terminal window.
                #[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
                match python_commands::launch_infinitycode(self) {
                    Ok(())=>self.close_app_launcher(),
                    Err(message)=>crate::ui::app_launcher::set_launch_notice(message),
                }
            },
            LauncherAction::CommandWindow => self.open_command_window(),
            LauncherAction::TaskManager => self.open_task_manager(),
            LauncherAction::HolographicDesktop => self.holographic_open(),
            LauncherAction::WorldShift => self.worldshift_open(),
            LauncherAction::Generated(id) => self.launch_registered_identity(id),
            LauncherAction::Browser => {
                #[cfg(feature="native-browser")]
                browser_controller::open_home(self);
            },
        }
    }

    // ------------------------=
    // FUNC: activate_launcher_focus
    // DESC: Activates the currently focused filtered application.
    // ------------------=
    fn activate_launcher_focus(&mut self) {
        let query = &self.command[..self.command_length];
        let visible = launcher_visible_count(query);
        let Some(focus) = crate::ui::app_launcher::navigation::activation_focus(self.system_focus, visible) else { return; };
        self.system_focus = focus;
        if (1..=visible).contains(&self.system_focus) {
            if let Some(entry) = launcher_visible_entry(query, self.system_focus - 1) {
                self.activate_launcher_action(entry.action);
            }
            return;
        }

    }

    // ------------------------=
    // FUNC: reveal_launcher_focus
    // DESC: Smoothly reveals a keyboard-focused application row inside the bounded grid viewport.
    // ------------------=
    fn reveal_launcher_focus(&self, visible: usize) {
        if !(1..=visible).contains(&self.system_focus) {
            return;
        }
        let layout = SystemLayout::new(
            self.system.framebuffer_width,
            self.system.framebuffer_height,
        );
        let geometry = layout.app_launcher_geometry();
        let scroll = layout.app_launcher_scroll_geometry(visible);
        let row = (self.system_focus - 1) / crate::ui::app_launcher::LAUNCHER_COLUMNS;
        let top = row.saturating_mul(geometry.grid_row_height);
        let bottom = top.saturating_add(geometry.grid_row_height);
        let current = crate::ui::app_launcher::launcher_presentation().scroll;
        let viewport = geometry.grid_viewport.height as usize;
        let desired = if top < current {
            top
        } else if bottom > current.saturating_add(viewport) {
            bottom.saturating_sub(viewport)
        } else {
            current
        };
        let _ = crate::ui::app_launcher::launcher_scroll_to(desired, scroll.maximum_scroll);
    }

    // ------------------------=
    // FUNC: shell_menu_item_count
    // DESC: Returns the bounded row count for the currently open native menu.
    // ------------------=
    fn shell_menu_item_count(&self) -> usize {
        if self.shell_menu==0 {if let Some(menu)=crate::ui::desktop_template::menu(){return crate::ui::installer_template::navigation::view().count(&menu);}}
        if self.shell_menu >= 8 {
            return crate::ui::status_menu::items(self.shell_menu).len();
        }
        match self.shell_menu {
            1 => 5,
            2 => 6,
            3 => 5,
            4 | 5 => 4,
            _ => 10,
        }
    }

    // ------------------------=
    // FUNC: show_shell_notice
    // DESC: Opens Infinity Console with a visible explanation for a context-sensitive menu action.
    // ------------------=
    fn show_shell_notice(&mut self, notice: &[u8]) {
        self.open_command_window();
        self.output.write_line(notice);
    }

    // ------------------------=
    // FUNC: activate_shell_menu_item
    // DESC: Executes the selected menu command through real shell, settings, session, or firmware behavior.
    // ------------------=
    fn activate_shell_menu_item(&mut self) {
        if self.shell_menu==0&&crate::ui::desktop_template::menu().is_some(){self.activate_authored_menu();return;}
        if self.shell_menu >= 8 {
            use crate::ui::status_menu::Action;
            if let Some((_, action)) =
                crate::ui::status_menu::items(self.shell_menu).get(self.system_focus)
            {
                match *action {
                    Action::FocusLens | Action::PeekThrough => {
                        self.close_shell_menu();
                        self.desktop_effect_action(if *action==Action::FocusLens {
                            crate::drivers::input::desktop_shortcuts::DesktopAction::FocusLens
                        } else {crate::drivers::input::desktop_shortcuts::DesktopAction::PeekThrough});
                    }
                    Action::SnapLeft | Action::SnapRight | Action::CenterWindow | Action::NextWindow | Action::GrowWindow | Action::ShrinkWindow => {
                        use crate::drivers::input::desktop_shortcuts::DesktopAction as A;
                        let command=match *action {Action::SnapLeft=>A::SnapLeft,Action::SnapRight=>A::SnapRight,
                            Action::CenterWindow=>A::Center,Action::NextWindow=>A::Cycle,Action::GrowWindow=>A::Grow,_=>A::Shrink};
                        self.close_shell_menu();self.window_workflow(command);
                    }
                    Action::Bluetooth(index) => {
                        if index>0 && self.workplace_authorized(false) {
                            self.bluetooth.request(index-1,crate::ui::performance::monotonic_ns().unwrap_or(0)/1_000_000);
                        }
                    }
                    Action::Settings(section) => self.open_settings(section),
                    Action::Devices(row) => {
                        self.open_settings(5);
                        self.toggle_settings_row(row);
                    }
                    Action::Launcher => self.open_app_launcher(),
                    Action::Spatial => self.spatial_open(),
                    Action::Files => {
                        self.enter_desktop();
                        let _ = self.open_file_navigator_window(b"/home/default");
                    }
                    Action::Lock => {
                        let _ = self.lock_session_preserving_desktop(false);
                    }
                    Action::Restart | Action::Shutdown => self.open_shell_menu(if *action==Action::Restart {17} else {18}),
                    Action::Cancel => self.close_shell_menu(),
                    Action::ConfirmRestart | Action::ConfirmShutdown => {
                        let _=self.persist_desktop_layout();
                        if *action==Action::ConfirmRestart {reboot(self.system.firmware_runtime_services);}
                        else {shutdown(self.system.firmware_runtime_services);}
                    }
                    Action::PreviousMonth | Action::Today | Action::NextMonth => {
                        crate::ui::status_menu::navigate(match action {
                            Action::PreviousMonth => -1,
                            Action::NextMonth => 1,
                            _ => 0,
                        });
                        self.shell_menu = if self.shell_menu == 15 { 16 } else { 15 };
                    }
                }
            }
            return;
        }
        match (self.shell_menu, self.system_focus) {
            (0, 0) => self.open_settings(9),
            (0, 1) => self.open_settings(0),
            (0, 2) => self.open_settings(2),
            (0, 3) => self.open_settings(3),
            (0, 4) => self.open_settings(6),
            (0, 5) => self.open_settings(4),
            (0, 6) => {
                let _ = self.lock_session_preserving_desktop(false);
            }
            (0, 7) => { let _ = self.sign_out_session(); }
            (0, 8) => {
                self.open_shell_menu(17);
            }
            (0, 9) => {
                self.open_shell_menu(18);
            }
            (1, 0) => self.enter_console(),
            (1, 1) => {
                self.home_window_x = 30;
                self.home_window_y = 400;
                self.home_window_visible = true;
                self.enter_desktop();
            }
            (1, 2) => {
                self.home_window_visible = true;
                self.home_previous_location = self.home_location;
                self.home_location = 7;
                self.home_selected_item = Some(5);
                self.enter_desktop();
                crate::output_text(b"[objects] Projects collection opened for new project\n");
            }
            (1, 3) => self.open_settings(0),
            (1, 4) => {
                self.home_window_visible = false;
                self.enter_desktop();
            }
            (2, 0 | 1) => {
                core::mem::swap(
                    &mut self.home_note_location,
                    &mut self.home_note_previous_location,
                );
                self.enter_desktop();
            }
            (2, 2) => {
                if self.home_selected_item == Some(6) {
                    self.home_clipboard_note = true;
                    self.home_note_previous_location = self.home_note_location;
                    self.home_note_location = 9;
                }
                self.enter_desktop();
            }
            (2, 3) => {
                self.home_clipboard_note = self.home_selected_item == Some(6);
                self.enter_desktop();
            }
            (2, 4) => {
                if self.home_clipboard_note {
                    self.home_note_previous_location = self.home_note_location;
                    self.home_note_location = self.home_location;
                    self.home_selected_item = Some(6);
                }
                self.enter_desktop();
            }
            (2, 5) => {
                self.home_selected_item =
                    (self.home_note_location == self.home_location).then_some(6);
                self.enter_desktop();
            }
            (3, 0) => {
                self.home_window_visible = true;
                self.enter_desktop();
            }
            (3, 1) => {
                self.home_window_x = 30;
                self.home_window_y = 400;
                self.home_window_visible = true;
                self.home_window_maximized = false;
                self.enter_desktop();
            }
            (3, 2) => self.enter_desktop(),
            (3, 3) => {
                self.desktop_clock = firmware_date_time(self.system.firmware_runtime_services);
                self.enter_desktop();
            }
            (3, 4) => self.open_settings(1),
            (4, 0) => {
                self.home_window_visible = false;
                self.enter_desktop();
            }
            (4, 1) => {
                self.home_window_visible = true;
                self.home_window_maximized = false;
                self.home_window_x = self.home_window_restore_x;
                self.home_window_y = self.home_window_restore_y;
                self.enter_desktop();
            }
            (4, 2) => {
                self.home_window_visible = true;
                self.home_window_maximized = false;
                self.home_window_x = 30;
                self.home_window_y = 400;
                self.enter_desktop();
            }
            (4, 3) => self.open_settings(0),
            (5, 0 | 3) => self.open_settings(9),
            (5, 1) => self.show_shell_notice(
                b"Ctrl+Shift: N notes, E files, T console, P tasks, L lock; H/B tile left/right, G center, W next app, U/I resize. Double-click titles to maximize.",
            ),
            (5, 2) => {
                self.open_command_window();
                self.system_status();
            }
            _ => self.enter_desktop(),
        }
    }

    // ------------------------=
    // FUNC: activate_status_item
    // DESC: Routes one top-bar status control to truthful settings, search, or menu functionality.
    // ------------------=
    fn activate_status_item(&mut self, item: usize) {
        if item == 7 {
            crate::ui::status_menu::navigate(0);
        }
        let menu = 8 + item.min(7);
        if self.mode == ConsoleMode::SystemMenu
            && (self.shell_menu == menu || item == 7 && self.shell_menu == 16)
        {
            self.close_shell_menu();
        } else {
            self.open_shell_menu(menu);
        }
    }

    // ------------------------=
    // FUNC: edit_system_text
    // DESC: Applies bounded private text editing without sending credentials to logs or events.
    // ------------------=
    fn edit_system_text(&mut self, key: ConsoleKey) -> bool {
        if matches!(key,ConsoleKey::Shortcut(b'v')) && self.workplace_authorized(false)
            && !matches!(self.mode,ConsoleMode::Authentication|ConsoleMode::Locked|ConsoleMode::Onboarding|ConsoleMode::Installer) {
            let mut bytes=[0;crate::ui::clipboard::MAX_CLIPBOARD_BYTES];
            if let Ok(n)=self.read_workplace_text(&mut bytes) {
                crate::ui::text_input::paste_ascii(&mut self.command,&mut self.command_length,&mut self.command_cursor,&bytes[..n]);
            }
            return true;
        }
        match key {
            ConsoleKey::Character(character) => crate::ui::text_input::insert_ascii(
                &mut self.command,
                &mut self.command_length,
                &mut self.command_cursor,
                character,
            ),
            ConsoleKey::Backspace => crate::ui::text_input::backspace(
                &mut self.command,
                &mut self.command_length,
                &mut self.command_cursor,
            ),
            ConsoleKey::Delete => crate::ui::text_input::delete(
                &mut self.command,
                &mut self.command_length,
                &mut self.command_cursor,
            ),
            ConsoleKey::Left => {
                crate::ui::text_input::move_caret(&mut self.command_cursor, self.command_length, -1)
            }
            ConsoleKey::Right => {
                crate::ui::text_input::move_caret(&mut self.command_cursor, self.command_length, 1)
            }
            ConsoleKey::Home => {
                crate::ui::text_input::move_caret(&mut self.command_cursor, self.command_length, -2)
            }
            ConsoleKey::End => {
                crate::ui::text_input::move_caret(&mut self.command_cursor, self.command_length, 2)
            }
            _ => false,
        }
    }

    // ------------------------=
    // FUNC: select_onboarding_network
    // DESC: Stages one pointer or keyboard-selected first-boot network mode through the native runtime.
    // ------------------=
    fn select_onboarding_network(&mut self, index: usize) -> bool {
        let mode = match index {
            0 => crate::runtime::network::types::NetworkSetupMode::Wired,
            1 => crate::runtime::network::types::NetworkSetupMode::Wireless,
            _ => crate::runtime::network::types::NetworkSetupMode::Offline,
        };
        crate::runtime::select_network_mode_from_onboarding(mode)
    }

    // ------------------------=
    // FUNC: input_onboarding
    // DESC: Advances modular first-boot steps and commits identity and connectivity changes.
    // ------------------=
    fn input_onboarding(&mut self, key: ConsoleKey) {
        #[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
        if self.system_step==7 {self.input_face_setup(key);return;}
        #[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
        if self.system_step==9 {self.input_voice_setup(key);return;}
        if self.system_step == 4 {
            if self.system_focus == 1 && self.command_length >= self.onboarding_secret.len() && matches!(key, ConsoleKey::Character(_)) { return; }
            if let ConsoleKey::Tab(reverse) = key {
                self.system_focus = (self.system_focus + if reverse {3} else {1}) % 4;
                return;
            }
            if self.system_focus == 2 {
                use crate::ui::text_input as edit;
                let len = &mut self.confirmation_length;
                let cursor = &mut self.confirmation_cursor;
                match key {
                    ConsoleKey::Character(c) => {edit::insert_ascii(&mut self.confirmation,len,cursor,c);}
                    ConsoleKey::Backspace => {edit::backspace(&mut self.confirmation,len,cursor);}
                    ConsoleKey::Delete => {edit::delete(&mut self.confirmation,len,cursor);}
                    ConsoleKey::Left => {edit::move_caret(cursor,*len,-1);}
                    ConsoleKey::Right => {edit::move_caret(cursor,*len,1);}
                    ConsoleKey::Home => {edit::move_caret(cursor,*len,-2);}
                    ConsoleKey::End => {edit::move_caret(cursor,*len,2);}
                    ConsoleKey::Enter | ConsoleKey::Escape => {}
                    _ => return,
                }
                if !matches!(key, ConsoleKey::Enter | ConsoleKey::Escape) {
                    self.onboarding_validation_error = false;
                    return;
                }
            }
            if matches!(key, ConsoleKey::Enter) && self.system_focus == 1 {
                self.system_focus = 2;
                return;
            }
            if matches!(key, ConsoleKey::Escape) || matches!(key, ConsoleKey::Enter) && self.system_focus == 0 {
                self.clear_password_confirmation();
            }
        }
        if self.system_step == 6 {
            if matches!(key, ConsoleKey::Tab(_)) {
                let reverse = matches!(key, ConsoleKey::Tab(true));
                self.system_focus = match (reverse, self.system_focus) {
                    (false, 0) => 2,
                    (false, 2) => 3,
                    (false, 3) => 4,
                    (false, 4) => 1,
                    (false, _) => 0,
                    (true, 0) => 1,
                    (true, 1) => 4,
                    (true, 4) => 3,
                    (true, 3) => 2,
                    (true, _) => 0,
                };
                return;
            }
            if matches!(key, ConsoleKey::Up | ConsoleKey::Down) {
                self.system_focus = match (matches!(key, ConsoleKey::Up), self.system_focus) {
                    (true, 2) => 4,
                    (true, 3) => 2,
                    (true, _) => 3,
                    (false, 2) => 3,
                    (false, 3) => 4,
                    (false, _) => 2,
                };
                return;
            }
            if matches!(key, ConsoleKey::Left | ConsoleKey::Right) {
                self.system_focus = if matches!(key, ConsoleKey::Left) {
                    0
                } else {
                    1
                };
                return;
            }
            if matches!(key, ConsoleKey::Enter) && (2..=4).contains(&self.system_focus) {
                self.onboarding_validation_error =
                    !self.select_onboarding_network(self.system_focus - 2);
                if !self.onboarding_validation_error {
                    self.system_focus = 1;
                }
                return;
            }
        }
        if crate::ui::installer_layout::configuration_template_input_variable(self.system_step)
            != crate::ui::installer_template::InstallerTemplateVariable::None
            && self.system_focus == 1
            && self.edit_system_text(key)
        {
            self.onboarding_validation_error = false;
            return;
        }
        if (1..=3).contains(&self.system_step) {
            if let ConsoleKey::Tab(reverse) = key {
                self.system_focus = match (self.system_focus, reverse) {
                    (0, false) | (3, true) => 1,
                    (1, false) | (0, true) => 3,
                    _ => 0,
                };
                return;
            }
        }
        if matches!(
            key,
            ConsoleKey::Tab(_) | ConsoleKey::Left | ConsoleKey::Right
        ) && self.system_step > 0
            && self.system_step != 6
        {
            let reverse = matches!(key, ConsoleKey::Tab(true) | ConsoleKey::Left);
            self.system_focus = if reverse {
                if self.system_focus == 0 {
                    1
                } else {
                    0
                }
            } else if self.system_focus == 1 {
                0
            } else {
                1
            };
            return;
        }
        if matches!(key, ConsoleKey::Escape) && self.system_step > 0 {
            self.system_step = if self.system_step==8 && cfg!(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64"))) {9} else {self.system_step-1};
            self.system_focus = 1;
            self.onboarding_validation_error = false;
            self.restore_onboarding_input();
            return;
        }
        if !matches!(key, ConsoleKey::Enter) {
            return;
        }
        if self.system_step > 0 && self.system_focus == 0 {
            self.system_step = if self.system_step==8 && cfg!(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64"))) {9} else {self.system_step-1};
            self.system_focus = 1;
            self.onboarding_validation_error = false;
            self.restore_onboarding_input();
            return;
        }
        match self.system_step {
            0 => self.system_step = 1,
            1..=4 => {
                let variable = crate::ui::installer_layout::configuration_template_input_variable(
                    self.system_step,
                );
                if !self.commit_onboarding_input(variable)
                    || !self.materialize_onboarding_identity()
                {
                    self.onboarding_validation_error = true;
                    return;
                }
                if self.system_step == 4 { self.clear_password_confirmation(); }
                self.system_step += 1;
            }
            5 => {
                let selected = crate::runtime::with_runtime(|runtime| {
                    let state = runtime.network.setup_snapshot();
                    if state.wired_available {
                        crate::runtime::network::types::NetworkSetupMode::Wired
                    } else if state.wireless_available {
                        crate::runtime::network::types::NetworkSetupMode::Wireless
                    } else {
                        crate::runtime::network::types::NetworkSetupMode::Offline
                    }
                })
                .unwrap_or(crate::runtime::network::types::NetworkSetupMode::Offline);
                let _ = crate::runtime::select_network_mode_from_onboarding(selected);
                self.system_step = 6;
            }
            6 => {
                if !crate::runtime::apply_network_mode_from_onboarding(0, 0x4f4e_424f_4152_4401) {
                    self.onboarding_validation_error = true;
                    return;
                }
                self.system_step = 7;
            }
            _ => {
                if !self.materialize_onboarding_identity() {
                    self.onboarding_validation_error = true;
                    return;
                }
                if let Some(variable) = self.missing_onboarding_variable() {
                    self.system_step = crate::ui::installer_layout::configuration_template_step_for_input_variable(variable)
                        .unwrap_or(1);
                    self.system_focus = 1;
                    self.onboarding_validation_error = true;
                    self.restore_onboarding_input();
                    return;
                }
                let Some(session) = crate::runtime::complete_onboarding_durable(
                    self.current_user, &self.onboarding_secret[..self.onboarding_secret_length], 4,
                ) else {
                    self.onboarding_validation_error = true;
                    return;
                };
                self.current_session = session.id;
                crate::ui::app_launcher::minimized_shelf::publish(crate::ui::app_launcher::minimized_shelf::State::new());
                for byte in &mut self.onboarding_secret {
                    *byte = 0;
                }
                self.onboarding_secret_length = 0;
                crate::output_text(
                    b"[onboarding] complete\n[session] authenticated session active\n",
                );
                self.enter_desktop();
                self.schedule_login_welcome();
                return;
            }
        }
        self.reset_input();
        self.system_focus = if self.system_step == 6 { 2 } else { 1 };
        self.onboarding_validation_error = false;
        let _ = crate::runtime::persist_identity_state();
    }

    // ------------------------=
    // FUNC: input_face_setup
    // DESC: Handles optional explicit camera setup without creating sessions or changing password authentication.
    // ------------------=
    #[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
    fn input_face_setup(&mut self,key:ConsoleKey) {
        use crate::runtime::{face_setup::Stage,face_setup_host as face};
        if let ConsoleKey::Tab(reverse)=key {
            let count=if face::view(|s|s.saved()){5}else{4};
            self.system_focus=(self.system_focus+if reverse{count-1}else{1})%count;return;
        }
        if matches!(key,ConsoleKey::Escape) || (matches!(key,ConsoleKey::Enter) && self.system_focus==0) {
            face::cancel();self.system_step=6;self.system_focus=1;self.reset_input();return;
        }
        if self.system_focus==4 && face::view(|s|s.saved()) {
            if matches!(key,ConsoleKey::Enter|ConsoleKey::Character(b' ')){self.toggle_auto_biometrics();}return;
        }
        if self.system_focus==2 {
            if matches!(key,ConsoleKey::Enter) && face::view(|state|state.stage()==Stage::Review) {
                face::cancel();self.system_focus=1;return;
            }
            let editable=face::view(|state|matches!(state.stage(),Stage::Idle|Stage::Cancelled|Stage::Failed(_)));
            if editable && !matches!(key,ConsoleKey::Enter) {
                if self.command_length<64 || !matches!(key,ConsoleKey::Character(_)) {self.edit_system_text(key);}
                return;
            }
        }
        if !matches!(key,ConsoleKey::Enter) {return;}
        if self.system_focus==3 {
            face::cancel();self.system_step=9;self.system_focus=1;self.reset_input();return;
        }
        let (stage,pending)=face::view(|state|(state.stage(),state.pending()));
        if pending {return;}
        self.onboarding_validation_error=false;
        match stage {
            Stage::Idle|Stage::Cancelled|Stage::Failed(_)=>{
                let name=core::str::from_utf8(&self.command[..self.command_length]).unwrap_or("");
                self.onboarding_validation_error=!face::start(self.current_user,
                    &self.onboarding_secret[..self.onboarding_secret_length],name);
            }
            Stage::Photos(_)=>self.onboarding_validation_error=face::capture().is_err(),
            Stage::Review=>self.onboarding_validation_error=face::verify().is_err(),
            Stage::Passed=>{face::cancel();self.system_step=9;self.system_focus=1;self.reset_input();}
            _=>(),
        }
    }

    // ------------------------=
    // FUNC: input_voice_setup
    // DESC: Controls explicit voice enrollment, retry and optional skip after facial setup.
    // ------------------=
    #[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
    fn input_voice_setup(&mut self,key:ConsoleKey){
        use crate::runtime::voice_identity_host as voice;
        if let ConsoleKey::Tab(reverse)=key{let count=if voice::snapshot().0==voice::Stage::Saved{4}else{3};self.system_focus=(self.system_focus+if reverse{count-1}else{1})%count;return;}
        if self.system_focus==3 && voice::snapshot().0==voice::Stage::Saved {
            if matches!(key,ConsoleKey::Enter|ConsoleKey::Character(b' ')){self.toggle_auto_biometrics();}return;
        }
        if matches!(key,ConsoleKey::Escape)||(matches!(key,ConsoleKey::Enter)&&self.system_focus==0){voice::cancel();self.system_step=7;self.system_focus=1;return;}
        if !matches!(key,ConsoleKey::Enter){return;}
        if self.system_focus==2{voice::cancel();self.system_step=8;self.system_focus=1;return;}
        let stage=voice::snapshot().0;
        if stage==voice::Stage::Saved{voice::cancel();self.system_step=8;self.system_focus=1;return;}
        if matches!(stage,voice::Stage::Idle|voice::Stage::Failed(voice::Failure::Unauthorized|voice::Failure::Storage)){
            if !voice::begin_enrollment(self.current_user,&self.onboarding_secret[..self.onboarding_secret_length]){return;}
        }
        voice::record();
    }

    // ------------------------=
    // FUNC: toggle_auto_biometrics
    // DESC: Persists the shared enrollment choice for the current account without changing desktop audio preferences.
    // ------------------=
    fn toggle_auto_biometrics(&mut self) {
        crate::runtime::with_runtime(|r| {
            if let Some(p)=r.identity.user_profile(self.current_user) {
                let _=r.identity.set_auto_biometrics(self.current_user,self.current_user,!p.auto_biometrics_enabled);
            }
        });
        self.redraw();
    }

    // ------------------------=
    // FUNC: clear_password_confirmation
    // DESC: Discards the verification entry when leaving the password page.
    // ------------------=
    fn clear_password_confirmation(&mut self) {
        self.confirmation.fill(0);
        self.confirmation_length = 0;
        self.confirmation_cursor = 0;
    }

    // ------------------------=
    // FUNC: commit_onboarding_input
    // DESC: Stores the current field bytes in the runtime variable selected by the saved UI template.
    // ------------------=
    fn commit_onboarding_input(
        &mut self,
        variable: crate::ui::installer_template::InstallerTemplateVariable,
    ) -> bool {
        use crate::ui::installer_template::InstallerTemplateVariable;
        match variable {
            InstallerTemplateVariable::MachineNodeName => {
                if self.command_length == 0 || self.command_length > self.onboarding_machine.len() {
                    return false;
                }
                self.onboarding_machine_length = self.command_length;
                self.onboarding_machine[..self.onboarding_machine_length]
                    .copy_from_slice(&self.command[..self.onboarding_machine_length]);
            }
            InstallerTemplateVariable::ProfileName => {
                if self.command_length == 0 || self.command_length > self.onboarding_handle.len() {
                    return false;
                }
                self.onboarding_handle_length = self.command_length;
                self.onboarding_handle[..self.onboarding_handle_length]
                    .copy_from_slice(&self.command[..self.onboarding_handle_length]);
            }
            InstallerTemplateVariable::DisplayName => {
                if self.command_length == 0 || self.command_length > self.onboarding_name.len() {
                    return false;
                }
                self.onboarding_name_length = self.command_length;
                self.onboarding_name[..self.onboarding_name_length]
                    .copy_from_slice(&self.command[..self.onboarding_name_length]);
            }
            InstallerTemplateVariable::Password => {
                if self.command_length < 8 || self.command_length > self.onboarding_secret.len()
                    || self.command[..self.command_length] != self.confirmation[..self.confirmation_length] {
                    return false;
                }
                self.onboarding_secret_length = self.command_length;
                self.onboarding_secret[..self.onboarding_secret_length]
                    .copy_from_slice(&self.command[..self.onboarding_secret_length]);
            }
            // Enrollment consumes its profile label in input_face_setup;
            // it must not overwrite the account profile or password fields.
            InstallerTemplateVariable::FacialProfileName | InstallerTemplateVariable::None => return false,
        }
        true
    }

    // ------------------------=
    // FUNC: materialize_onboarding_identity
    // DESC: Creates ready identity objects whenever their template-bound variables have been collected.
    // ------------------=
    fn materialize_onboarding_identity(&mut self) -> bool {
        if crate::runtime::with_runtime(|runtime| runtime.identity.machine().is_none())
            .unwrap_or(true)
            && self.onboarding_machine_length > 0
        {
            let architecture = if self.system.architecture == b"x86_64" {
                2
            } else if self.system.architecture == b"AArch64" {
                3
            } else {
                1
            };
            let created = crate::runtime::with_runtime(|runtime| {
                runtime.identity.create_machine(
                    &self.onboarding_machine[..self.onboarding_machine_length],
                    architecture,
                    1,
                    1,
                )
            })
            .is_some_and(|result| result.is_ok());
            if !created {
                return false;
            }
        }
        if self.current_user.is_zero()
            && self.onboarding_handle_length > 0
            && self.onboarding_name_length > 0
        {
            let created = crate::runtime::create_onboarding_user(
                    &self.onboarding_handle[..self.onboarding_handle_length],
                    &self.onboarding_name[..self.onboarding_name_length],
                    2,
                );
            let Ok(user) = created else {
                return false;
            };
            self.current_user = user.id;
        }
        if !self.current_user.is_zero() && crate::storage::provision_user_home(self.current_user.0).is_err(){return false;}
        if !self.current_user.is_zero() && self.onboarding_secret_length >= 8 {
            let credential = crate::runtime::with_runtime(|runtime| {
                if runtime.identity.has_password_credential(self.current_user) {
                    runtime
                        .identity
                        .authenticate(
                            self.current_user,
                            &self.onboarding_secret[..self.onboarding_secret_length],
                            3,
                        )
                        .map(|_| ())
                } else {
                    runtime
                        .identity
                        .create_password(
                            self.current_user,
                            &self.onboarding_secret[..self.onboarding_secret_length],
                            3,
                        )
                        .map(|_| ())
                }
            })
            .is_some_and(|result| result.is_ok());
            if !credential {
                return false;
            }
        }
        true
    }

    // ------------------------=
    // FUNC: missing_onboarding_variable
    // DESC: Returns the first required template variable whose durable identity state is incomplete.
    // ------------------=
    fn missing_onboarding_variable(
        &self,
    ) -> Option<crate::ui::installer_template::InstallerTemplateVariable> {
        use crate::ui::installer_template::InstallerTemplateVariable;
        if self.onboarding_machine_length == 0 {
            Some(InstallerTemplateVariable::MachineNodeName)
        } else if self.onboarding_handle_length == 0 {
            Some(InstallerTemplateVariable::ProfileName)
        } else if self.onboarding_name_length == 0 {
            Some(InstallerTemplateVariable::DisplayName)
        } else if self.onboarding_secret_length < 8 {
            Some(InstallerTemplateVariable::Password)
        } else {
            None
        }
    }

    // ------------------------=
    // FUNC: restore_onboarding_input
    // DESC: Restores previously committed first-boot values when navigating backward without exposing secrets externally.
    // ------------------=
    fn restore_onboarding_input(&mut self) {
        self.reset_input();
        let (source, length): (&[u8], usize) =
            match crate::ui::installer_layout::configuration_template_input_variable(
                self.system_step,
            ) {
                crate::ui::installer_template::InstallerTemplateVariable::MachineNodeName => {
                    (&self.onboarding_machine, self.onboarding_machine_length)
                }
                crate::ui::installer_template::InstallerTemplateVariable::ProfileName => {
                    (&self.onboarding_handle, self.onboarding_handle_length)
                }
                crate::ui::installer_template::InstallerTemplateVariable::DisplayName => {
                    (&self.onboarding_name, self.onboarding_name_length)
                }
                crate::ui::installer_template::InstallerTemplateVariable::Password => {
                    (&self.onboarding_secret, self.onboarding_secret_length)
                }
                _ => (&[], 0),
            };
        let copied = length.min(COMMAND_CAPACITY).min(source.len());
        self.command[..copied].copy_from_slice(&source[..copied]);
        self.command_length = copied;
        self.command_cursor = copied;
    }

    // ------------------------=
    // FUNC: input_authentication
    // DESC: Authenticates login or unlock secrets with useful but non-revealing failure behavior.
    // ------------------=
    fn input_authentication(&mut self, key: ConsoleKey) {
        if matches!(key, ConsoleKey::Tab(true)) {
            self.system_focus = (self.system_focus + 10) % 11;
            return;
        }
        if matches!(key, ConsoleKey::Tab(false)) {
            self.system_focus = (self.system_focus + 1) % 11;
            return;
        }
        if self.mode == ConsoleMode::Authentication
            && self.system_focus == 0
            && matches!(
                key,
                ConsoleKey::Up | ConsoleKey::Left | ConsoleKey::Down | ConsoleKey::Right
            )
        {
            let count = crate::runtime::with_runtime(|runtime| runtime.identity.user_count())
                .unwrap_or(0)
                .max(1);
            if matches!(key, ConsoleKey::Up | ConsoleKey::Left) {
                self.system_step = (self.system_step + count - 1) % count;
            } else {
                self.system_step = (self.system_step + 1) % count;
            }
            self.reset_input();
            return;
        }
        if self.system_focus == 1 && self.edit_system_text(key) {
            return;
        }
        if !matches!(key, ConsoleKey::Enter) {
            return;
        }
        match self.system_focus {
            0 if self.mode == ConsoleMode::Locked => { self.system_focus = 1; return; }
            0 => {
                let count = crate::runtime::with_runtime(|runtime| runtime.identity.user_count())
                    .unwrap_or(0)
                    .max(1);
                self.system_step = (self.system_step + 1) % count;
                self.reset_input();
                return;
            }
            3 => {
                #[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
                {
                    let account=if self.mode==ConsoleMode::Locked {Some(self.current_user)}else{
                        crate::runtime::with_runtime(|r|r.identity.user_nth(self.system_step).map(|u|u.id)).flatten()};
                    crate::runtime::login_microphone::stop();
                    let started=account.is_some_and(crate::runtime::voice_identity_host::start_login);
                    // Biometric state is not credential text. Invalidate the access
                    // scene so its button feedback is painted even when focus
                    // and password contents have not changed.
                    crate::bootstrap::system_ui_settings_changed();
                    self.redraw();
                    crate::output_text(b"[authentication] ");
                    crate::output_text(if started {b"Speak naturally. Verifying your voice before facial recognition."}
                        else {crate::runtime::voice_identity_host::caption().unwrap_or(b"Voice sign-in is unavailable or already in progress")});
                    crate::output_text(b"\n");
                }
                return;
            }
            4 if self.mode == ConsoleMode::Authentication => {
                self.enter_onboarding();
                return;
            }
            5 => {
                crate::output_text(
                    b"[authentication] recovery requires a trusted recovery capability\n",
                );
                return;
            }
            6 => {
                crate::output_text(b"[authentication] options available after sign in\n");
                return;
            }
            7 => {
                shutdown(self.system.firmware_runtime_services);
            }
            8 => {
                reboot(self.system.firmware_runtime_services);
            }
            9 => {
                crate::output_text(b"[network] local network settings requested\n");
                return;
            }
            10 => {
                crate::output_text(
                    b"[accessibility] high contrast and keyboard navigation available\n",
                );
                return;
            }
            _ => {}
        }
        if self.command_length == 0 || !matches!(self.system_focus, 1 | 2) {
            self.system_focus = 1;
            return;
        }
        if self.mode == ConsoleMode::Locked {
            let result = crate::runtime::with_runtime(|runtime| {
                runtime.identity.unlock_session(
                    self.current_session,
                    &self.command[..self.command_length],
                    10,
                )
            })
            .unwrap_or(Err(crate::runtime::identity::IdentityError::InvalidState));
            self.reset_input();
            if result.is_ok() {
                self.begin_authentication_success(true);
            } else {
                crate::output_text(b"[authentication] verification failed\n");
            }
            return;
        }
        let user =
            crate::runtime::with_runtime(|runtime| runtime.identity.user_nth(self.system_step))
                .flatten();
        let Some(user) = user else {
            self.reset_input();
            return;
        };
        let result = crate::runtime::with_runtime(|runtime| {
            runtime
                .identity
                .create_session(user.id, &self.command[..self.command_length], 10)
        })
        .unwrap_or(Err(crate::runtime::identity::IdentityError::InvalidState));
        self.reset_input();
        if let Ok(session) = result {
            self.current_user = user.id;
            self.current_session = session.id;
            crate::ui::app_launcher::minimized_shelf::publish(crate::ui::app_launcher::minimized_shelf::State::new());
            self.begin_authentication_success(false);
        } else {
            crate::output_text(b"[authentication] verification failed\n");
        }
    }

    // ------------------------=
    // FUNC: input_shell
    // DESC: Navigates the top-bar menu and functional Settings pages using shared typed services.
    // ------------------=
    fn input_shell(&mut self, key: ConsoleKey) {
        if self.account_password_input(key) || self.accounts_key(key) { return; }
        if self.settings_font_key(key) {return;}
        if self.mode == ConsoleMode::AppLauncher {
            if matches!(key, ConsoleKey::Escape) {
                if crate::ui::app_launcher::navigation::clear_before_dismiss(self.command_length) {
                    self.reset_input();
                    self.system_focus = 0;
                    let _ = crate::ui::app_launcher::launcher_scroll_to(0, 0);
                } else { self.close_app_launcher(); }
                return;
            }
            if matches!(key, ConsoleKey::Character(b'/')) && self.command_length == 0 {
                self.system_focus = 0;
                return;
            }
            if matches!(
                key,
                ConsoleKey::Character(_)
                    | ConsoleKey::Backspace
                    | ConsoleKey::Delete
                    | ConsoleKey::Home
                    | ConsoleKey::End
            ) {
                if self.edit_system_text(key) {
                    self.system_focus =
                        if launcher_visible_count(&self.command[..self.command_length]) > 0 {
                            1
                        } else {
                            0
                        };
                    let visible = launcher_visible_count(&self.command[..self.command_length]);
                    let _ = crate::ui::app_launcher::launcher_scroll_to(0, 0);
                    self.reveal_launcher_focus(visible);
                }
                return;
            }
            let visible = launcher_visible_count(&self.command[..self.command_length]);
            use crate::ui::app_launcher::navigation::{next_focus, Direction};
            let direction = match key {
                ConsoleKey::Up => Some(Direction::Up),
                ConsoleKey::Down => Some(Direction::Down),
                ConsoleKey::Left => Some(Direction::Left),
                ConsoleKey::Right => Some(Direction::Right),
                ConsoleKey::Tab(true) => Some(Direction::Previous),
                ConsoleKey::Tab(false) => Some(Direction::Next),
                _ => None,
            };
            if let Some(direction) = direction {
                self.system_focus = next_focus(self.system_focus, visible, 0, crate::ui::app_launcher::LAUNCHER_COLUMNS, direction);
                self.reveal_launcher_focus(visible);
                return;
            }
            if matches!(key, ConsoleKey::Enter) {
                self.activate_launcher_focus();
            }
            return;
        }
        if self.mode == ConsoleMode::Desktop {
            if matches!(key, ConsoleKey::Character(b'/')) {
                self.open_app_launcher();
            } else if matches!(key, ConsoleKey::Enter | ConsoleKey::Tab(_)) {
                self.open_shell_menu(0);
            }
            return;
        }
        if self.mode == ConsoleMode::Settings && self.system_focus == 6 && self.settings_editing {
            if matches!(key, ConsoleKey::Escape) {
                self.settings_editing = false;
                self.reset_input();
                return;
            }
            if matches!(key, ConsoleKey::Enter) {
                if self.command_length > 0 && self.commit_network_edit() {
                    self.settings_editing = false;
                    self.onboarding_validation_error = false;
                    self.reset_input();
                } else {
                    self.onboarding_validation_error = true;
                }
                return;
            }
            let _ = self.edit_system_text(key);
            return;
        }
        if self.mode == ConsoleMode::Settings && self.system_focus == 7 && self.settings_editing {
            if matches!(key, ConsoleKey::Escape) {
                self.cancel_node_pairing_input();
                self.settings_editing = false;
                self.onboarding_validation_error = false;
                self.reset_input();
                return;
            }
            if matches!(key, ConsoleKey::Enter) {
                if self.confirm_selected_node_pairing() {
                    self.settings_editing = false;
                    self.onboarding_validation_error = false;
                    self.reset_input();
                } else {
                    self.onboarding_validation_error = true;
                }
                return;
            }
            if matches!(key, ConsoleKey::Character(byte) if byte.is_ascii_digit())
                || matches!(
                    key,
                    ConsoleKey::Backspace
                        | ConsoleKey::Delete
                        | ConsoleKey::Left
                        | ConsoleKey::Right
                )
            {
                let _ = self.edit_system_text(key);
                if self.command_length > 6 {
                    self.command_length = 6;
                    self.command_cursor = self.command_cursor.min(6);
                }
            }
            return;
        }
        if self.mode == ConsoleMode::Settings && self.settings_editing {
            if self.edit_system_text(key) {
                return;
            }
            if matches!(key, ConsoleKey::Escape) {
                self.settings_editing = false;
                self.reset_input();
                return;
            }
            if matches!(key, ConsoleKey::Enter) { self.save_machine_name(); }
            return;
        }
        if self.mode == ConsoleMode::Settings && self.system_focus == 6 {
            match key {
                ConsoleKey::Escape => self.enter_desktop(),
                ConsoleKey::Left => {
                    self.settings_window.expanded_row = Some((self.network_page() + 6) % 7);
                    self.settings_window.scroll_offset = 0;
                    self.settings_scroll_target = 0;
                    self.settings_window.control_focus = 0;
                }
                ConsoleKey::Right => {
                    self.settings_window.expanded_row = Some((self.network_page() + 1) % 7);
                    self.settings_window.scroll_offset = 0;
                    self.settings_scroll_target = 0;
                    self.settings_window.control_focus = 0;
                }
                ConsoleKey::Up | ConsoleKey::Tab(true) => {
                    self.settings_window.control_focus =
                        (self.settings_window.control_focus + 5) % 6;
                }
                ConsoleKey::Down | ConsoleKey::Tab(false) => {
                    self.settings_window.control_focus =
                        (self.settings_window.control_focus + 1) % 6;
                }
                ConsoleKey::Enter => {
                    self.activate_network_control(self.settings_window.control_focus)
                }
                _ => {}
            }
            return;
        }
        if self.mode == ConsoleMode::Settings && self.system_focus == 7 {
            match key {
                ConsoleKey::Escape => self.enter_desktop(),
                ConsoleKey::Left => {
                    self.settings_window.expanded_row = Some((self.node_settings_page() + 4) % 5);
                    self.settings_window.scroll_offset = 0;
                    self.settings_scroll_target = 0;
                    self.settings_window.control_focus = 0;
                }
                ConsoleKey::Right => {
                    self.settings_window.expanded_row = Some((self.node_settings_page() + 1) % 5);
                    self.settings_window.scroll_offset = 0;
                    self.settings_scroll_target = 0;
                    self.settings_window.control_focus = 0;
                }
                ConsoleKey::Up | ConsoleKey::Tab(true) => {
                    self.settings_window.control_focus =
                        (self.settings_window.control_focus + 5) % 6;
                }
                ConsoleKey::Down | ConsoleKey::Tab(false) => {
                    self.settings_window.control_focus =
                        (self.settings_window.control_focus + 1) % 6;
                }
                ConsoleKey::Enter => self.activate_node_control(self.settings_window.control_focus),
                _ => {}
            }
            return;
        }
        if self.mode==ConsoleMode::Settings && self.settings_row_keyboard(key) { return; }
        if self.mode==ConsoleMode::SystemMenu {
            if self.authored_menu_key(key){return;}
            match key {
                ConsoleKey::Escape=>{self.close_shell_menu();return;}
                ConsoleKey::Left | ConsoleKey::Right=>{
                    self.open_shell_menu(crate::ui::status_menu::adjacent(self.shell_menu,matches!(key,ConsoleKey::Right)));return;
                }
                ConsoleKey::Home=>{self.system_focus=0;return;}
                ConsoleKey::End=>{self.system_focus=self.shell_menu_item_count().saturating_sub(1);return;}
                _=>{}
            }
        }
        if matches!(key, ConsoleKey::Escape) {
            self.enter_desktop();
            return;
        }
        if matches!(
            key,
            ConsoleKey::Up | ConsoleKey::Left | ConsoleKey::Tab(true)
        ) {
            let count = if self.mode == ConsoleMode::SystemMenu {
                self.shell_menu_item_count()
            } else {
                11
            };
            self.system_focus = (self.system_focus + count - 1) % count;
            if self.mode == ConsoleMode::Settings {
                self.settings_window.row_count = if matches!(self.system_focus, 1 | 6 | 7 | 8 | 10) {
                    8
                } else if self.system_focus == 3 {
                    8
                } else if self.system_focus == 5 { 6 } else {
                    5
                };
                self.settings_window.expanded_row = matches!(self.system_focus, 6 | 7).then_some(0);
                self.settings_window.scroll_offset = 0;
                self.settings_scroll_target = 0;
            }
            return;
        }
        if matches!(
            key,
            ConsoleKey::Down | ConsoleKey::Right | ConsoleKey::Tab(false)
        ) {
            let count = if self.mode == ConsoleMode::SystemMenu {
                self.shell_menu_item_count()
            } else {
                11
            };
            self.system_focus = (self.system_focus + 1) % count;
            if self.mode == ConsoleMode::Settings {
                self.settings_window.row_count = if matches!(self.system_focus, 1 | 6 | 7 | 8 | 10) {
                    8
                } else if self.system_focus == 3 {
                    8
                } else if self.system_focus == 5 { 6 } else {
                    5
                };
                self.settings_window.expanded_row = matches!(self.system_focus, 6 | 7).then_some(0);
                self.settings_window.scroll_offset = 0;
                self.settings_scroll_target = 0;
            }
            return;
        }
        if !matches!(key, ConsoleKey::Enter) {
            return;
        }
        if self.mode == ConsoleMode::Settings {
            if self.system_focus == 0 {
                self.activate_settings_content_row(0);
            }
            if self.system_focus == 1 {
                self.activate_settings_content_row(0);
                crate::output_text(b"[appearance] skin transaction committed\n");
            }
            if self.system_focus == 3 {
                self.activate_settings_content_row(0);
            }
            if self.system_focus == 4 {
                if self.settings_window.expanded_row == Some(4) {
                    self.toggle_settings_row(4);
                } else if self.settings_window.expanded_row == Some(3) {
                    self.activate_settings_content_row(3);
                } else {
                    self.toggle_settings_row(3);
                }
            }
            return;
        }
        self.activate_shell_menu_item();
    }

    // ------------------------=
    // FUNC: input_installer
    // DESC: Handles input installer input or state transitions.
    // ------------------=
    fn input_installer(&mut self, key: ConsoleKey) {
        if matches!(key, ConsoleKey::Help) {
            if self.installer_step == InstallerStep::Help {
                self.installer_step = self.installer_return_step;
            } else if self.installer_step != InstallerStep::Provisioning {
                self.installer_return_step = self.installer_step;
                self.installer_step = InstallerStep::Help;
            }
            self.installer_focus = self.default_installer_focus();
            self.render_installer();
            crate::output_text(b"[installer] help toggled\n");
            return;
        }
        if self.installer_step == InstallerStep::Confirm && matches!(key, ConsoleKey::Escape) {
            self.installer_back();
            self.render_installer();
            return;
        }
        if matches!(key, ConsoleKey::Escape) && self.installer_step != InstallerStep::Provisioning {
            self.show_startup();
            return;
        }
        if self.installer_step == InstallerStep::DateTime
            && matches!(
                key,
                ConsoleKey::Up | ConsoleKey::Down | ConsoleKey::Left | ConsoleKey::Right
            )
            && self.installer_focus >= 2
        {
            if self.installer_focus == 4 {
                self.adjust_installer_time_zone(matches!(key, ConsoleKey::Left | ConsoleKey::Down));
            } else if matches!(key, ConsoleKey::Left | ConsoleKey::Right) {
                self.move_installer_date_time_part(matches!(key, ConsoleKey::Left));
            } else {
                self.adjust_installer_date_time(matches!(key, ConsoleKey::Down));
            }
            crate::output_text(b"[installer] date-time configuration changed\n");
            return;
        }
        if matches!(
            key,
            ConsoleKey::Tab(_)
                | ConsoleKey::Up
                | ConsoleKey::Down
                | ConsoleKey::Left
                | ConsoleKey::Right
        ) {
            let reverse = matches!(
                key,
                ConsoleKey::Tab(true) | ConsoleKey::Up | ConsoleKey::Left
            );
            self.move_installer_focus(reverse);
            return;
        }
        if !matches!(key, ConsoleKey::Enter) {
            return;
        }
        self.activate_installer_focus();
    }

    // ------------------------=
    // FUNC: activate_installer_focus
    // DESC: Initializes activate installer focus state.
    // ------------------=
    fn activate_installer_focus(&mut self) {
        if self.installer_step == InstallerStep::Provisioning {
            return;
        }
        if self.installer_focus == 0 && self.installer_has_back() {
            self.installer_back();
            if self.mode == ConsoleMode::Installer {
                self.render_installer();
            }
            return;
        }
        if self.installer_step == InstallerStep::DateTime && self.installer_focus >= 2 {
            self.installer_focus = if self.installer_focus >= 4 {
                1
            } else {
                self.installer_focus + 1
            };
            crate::output_text(b"[installer] date-time field accepted\n");
            return;
        }
        match self.installer_step {
            InstallerStep::Welcome => self.installer_step = InstallerStep::Hierarchy,
            InstallerStep::Hierarchy => {
                self.storage_device = StorageManager::discover();
                self.installer_step = InstallerStep::Discovery;
            }
            InstallerStep::Discovery if self.storage_device.is_some() => {
                self.installer_step = InstallerStep::Details
            }
            InstallerStep::Details => self.installer_step = InstallerStep::DateTime,
            InstallerStep::DateTime => {
                match self.storage_device.map(|device| {
                    StorageManager::plan_entire_disk(
                        device,
                        StorageProfile::SharedDynamic,
                        self.installer_date_time,
                    )
                }) {
                    Some(Ok(plan)) => {
                        self.storage_plan = Some(plan);
                        self.installer_step = InstallerStep::Preview;
                    }
                    Some(Err(error)) => {
                        self.installer_error = Some(error);
                        report_storage_error(error);
                        self.installer_step = InstallerStep::Failed;
                    }
                    None => {
                        self.installer_error = Some(StorageError::NoDevice);
                        report_storage_error(StorageError::NoDevice);
                        self.installer_step = InstallerStep::Failed;
                    }
                }
            }
            InstallerStep::Preview => {
                self.installer_step = InstallerStep::Confirm;
                crate::output_text(b"[installer] confirmation popup opened\n");
            }
            InstallerStep::Confirm => {
                let authorized =
                    crate::runtime::with_runtime(|runtime| runtime.installer_authorized(0))
                        .unwrap_or(false);
                if !authorized {
                    self.installer_error = Some(StorageError::InvalidPlan);
                    self.installer_step = InstallerStep::Failed;
                    self.output
                        .write_line(b"Installer capability lease is unavailable.");
                    return;
                }
                crate::output_text(b"[installer] destructive confirmation accepted\n");
                crate::runtime::with_runtime(|runtime| {
                    runtime.installer_record(crate::runtime::EVENT_INSTALLER_PLAN_CONFIRMED, 0);
                });
                self.installer_step = InstallerStep::Provisioning;
                self.installer_work.confirm();
            }
            InstallerStep::Complete => {
                let registered = self.storage_plan.as_ref().is_some_and(|plan| {
                    crate::install_boot::prepare(self.system.firmware_runtime_services,
                        plan.esp_uuid, plan.esp_first_lba, plan.esp_last_lba)
                });
                if !registered {
                    self.output.write_line(b"Could not register the installed UEFI boot target. Remove the installer media before restarting.");
                    return;
                }
                crate::output_text(b"[install] reboot countdown started\n");
                crate::bootstrap::installer_reboot_countdown();
                crate::output_text(b"[install] firmware reboot requested\n");
                reboot(self.system.firmware_runtime_services);
            }
            InstallerStep::Failed => self.show_startup(),
            _ => {}
        }
        self.installer_focus = self.default_installer_focus();
        self.render_installer();
    }

    // ------------------------=
    // FUNC: installer_has_back
    // DESC: Handles installer has back input or state transitions.
    // ------------------=
    fn installer_has_back(&self) -> bool {
        !matches!(
            self.installer_step,
            InstallerStep::Provisioning | InstallerStep::Complete
        )
    }

    // ------------------------=
    // FUNC: installer_has_primary
    // DESC: Handles installer has primary input or state transitions.
    // ------------------=
    fn installer_has_primary(&self) -> bool {
        !matches!(
            self.installer_step,
            InstallerStep::Provisioning | InstallerStep::Help
        ) && !(self.installer_step == InstallerStep::Discovery && self.storage_device.is_none())
    }

    // ------------------------=
    // FUNC: move_installer_focus
    // DESC: Implements the move installer focus operation.
    // ------------------=
    fn move_installer_focus(&mut self, reverse: bool) {
        if self.installer_step == InstallerStep::DateTime {
            const ORDER: [usize; 5] = [2, 3, 4, 1, 0];
            let current = ORDER
                .iter()
                .position(|value| *value == self.installer_focus)
                .unwrap_or(0);
            let next = if reverse {
                (current + ORDER.len() - 1) % ORDER.len()
            } else {
                (current + 1) % ORDER.len()
            };
            self.installer_focus = ORDER[next];
            if self.installer_focus == 2 && self.installer_date_time_part > 2 {
                self.installer_date_time_part = 0;
            } else if self.installer_focus == 3 && !(3..=4).contains(&self.installer_date_time_part)
            {
                self.installer_date_time_part = 3;
            }
            crate::output_text(b"[installer] focus moved\n");
            return;
        }
        let back = self.installer_has_back();
        let primary = self.installer_has_primary();
        if back && primary {
            self.installer_focus = 1 - self.installer_focus.min(1);
        } else if back {
            self.installer_focus = 0;
        } else if primary {
            self.installer_focus = 1;
        }
        crate::output_text(if self.installer_focus == 0 {
            if reverse {
                b"[installer] focus=back reverse\n"
            } else {
                b"[installer] focus=back\n"
            }
        } else if reverse {
            b"[installer] focus=primary reverse\n"
        } else {
            b"[installer] focus=primary\n"
        });
    }

    // ------------------------=
    // FUNC: default_installer_focus
    // DESC: Implements the default installer focus operation.
    // ------------------=
    fn default_installer_focus(&self) -> usize {
        if self.installer_step == InstallerStep::Confirm {
            // A destructive action must never receive default focus. The user
            // must deliberately move from Cancel to Erase & Install.
            0
        } else if self.installer_step == InstallerStep::DateTime {
            2
        } else if self.installer_has_primary() {
            1
        } else {
            0
        }
    }

    // ------------------------=
    // FUNC: time_zone_choice
    // DESC: Returns the currently selected typed time-zone choice.
    // ------------------=
    fn time_zone_choice(&self) -> TimeZoneChoice {
        TIME_ZONES[self.installer_choice.min(TIME_ZONES.len() - 1)]
    }

    // ------------------------=
    // FUNC: adjust_installer_time_zone
    // DESC: Cycles time-zone choices and updates the persisted typed ID and UTC offset.
    // ------------------=
    fn adjust_installer_time_zone(&mut self, reverse: bool) {
        self.installer_choice = if reverse {
            (self.installer_choice + TIME_ZONES.len() - 1) % TIME_ZONES.len()
        } else {
            (self.installer_choice + 1) % TIME_ZONES.len()
        };
        let zone = self.time_zone_choice();
        self.installer_date_time.time_zone_id = zone.id;
        self.installer_date_time.utc_offset_minutes = zone.offset_minutes;
    }

    // ------------------------=
    // FUNC: select_installer_time_zone_from_map
    // DESC: Resolves a map longitude to the closest supported typed time zone.
    // ------------------=
    fn select_installer_time_zone_from_map(&mut self, longitude: i32) {
        let longitude=longitude.clamp(-180,180);
        let mut selected = 0usize;
        let mut distance = i32::MAX;
        for (index, zone) in TIME_ZONES.iter().enumerate() {
            let candidate = (zone.longitude_degrees as i32 - longitude).abs();
            if candidate < distance {
                selected = index;
                distance = candidate;
            }
        }
        self.installer_choice = selected;
        let zone = self.time_zone_choice();
        self.installer_date_time.time_zone_id = zone.id;
        self.installer_date_time.utc_offset_minutes = zone.offset_minutes;
    }

    // ------------------------=
    // FUNC: move_installer_date_time_part
    // DESC: Moves between date or clock components without changing their values.
    // ------------------=
    fn move_installer_date_time_part(&mut self, reverse: bool) {
        if self.installer_focus == 2 {
            let part = self.installer_date_time_part.min(2) as i32;
            self.installer_date_time_part = wrap_installer_value(part, 0, 2, reverse) as usize;
        } else if self.installer_focus == 3 {
            let part = if (3..=4).contains(&self.installer_date_time_part) {
                self.installer_date_time_part as i32
            } else {
                3
            };
            self.installer_date_time_part = wrap_installer_value(part, 3, 4, reverse) as usize;
        }
    }

    // ------------------------=
    // FUNC: adjust_installer_date_time
    // DESC: Adjusts the active calendar or clock component while preserving a valid Gregorian date.
    // ------------------=
    fn adjust_installer_date_time(&mut self, reverse: bool) {
        if self.installer_focus == 2 {
            self.installer_date_time_part = self.installer_date_time_part.min(2);
            match self.installer_date_time_part {
                0 => {
                    self.installer_date_time.year = wrap_installer_value(
                        self.installer_date_time.year as i32,
                        2020,
                        2199,
                        reverse,
                    ) as u16;
                }
                1 => {
                    self.installer_date_time.month =
                        wrap_installer_value(self.installer_date_time.month as i32, 1, 12, reverse)
                            as u8;
                }
                _ => {
                    let maximum = crate::storage::days_in_month(
                        self.installer_date_time.year,
                        self.installer_date_time.month,
                    );
                    self.installer_date_time.day = wrap_installer_value(
                        self.installer_date_time.day as i32,
                        1,
                        maximum as i32,
                        reverse,
                    ) as u8;
                }
            }
            let maximum = crate::storage::days_in_month(
                self.installer_date_time.year,
                self.installer_date_time.month,
            );
            self.installer_date_time.day = self.installer_date_time.day.min(maximum);
        } else if self.installer_focus == 3 {
            if !(3..=4).contains(&self.installer_date_time_part) {
                self.installer_date_time_part = 3;
            }
            if self.installer_date_time_part == 3 {
                self.installer_date_time.hour =
                    wrap_installer_value(self.installer_date_time.hour as i32, 0, 23, reverse)
                        as u8;
            } else {
                self.installer_date_time.minute =
                    wrap_installer_value(self.installer_date_time.minute as i32, 0, 59, reverse)
                        as u8;
            }
            self.installer_date_time.second = 0;
        }
    }

    // ------------------------=
    // FUNC: installer_back
    // DESC: Handles installer back input or state transitions.
    // ------------------=
    fn installer_back(&mut self) {
        self.installer_step = match self.installer_step {
            InstallerStep::Welcome | InstallerStep::Failed => {
                self.show_startup();
                return;
            }
            InstallerStep::Hierarchy => InstallerStep::Welcome,
            InstallerStep::Discovery => InstallerStep::Hierarchy,
            InstallerStep::Details => InstallerStep::Discovery,
            InstallerStep::DateTime => InstallerStep::Details,
            InstallerStep::Preview => InstallerStep::DateTime,
            InstallerStep::Confirm => {
                crate::output_text(b"[installer] confirmation popup cancelled\n");
                InstallerStep::Preview
            }
            InstallerStep::Help => self.installer_return_step,
            step => step,
        };
        self.installer_focus = self.default_installer_focus();
        crate::output_text(b"[installer] action=back\n");
    }

    // ------------------------=
    // FUNC: installer_screen
    // DESC: Handles installer screen input or state transitions.
    // ------------------=
    fn installer_screen(&self) -> u8 {
        match self.installer_step {
            InstallerStep::Welcome => 1,
            InstallerStep::Hierarchy => 2,
            InstallerStep::Discovery => 3,
            InstallerStep::Details => 4,
            InstallerStep::DateTime => 5,
            InstallerStep::Preview => 6,
            InstallerStep::Confirm => 7,
            InstallerStep::Provisioning => 8,
            InstallerStep::Complete => 9,
            InstallerStep::Failed => 10,
            InstallerStep::Help => 11,
        }
    }

    // ------------------------=
    // FUNC: render_installer
    // DESC: Renders render installer to the active display.
    // ------------------=
    fn render_installer(&mut self) {
        self.output.clear();
        match self.installer_step {
            InstallerStep::Welcome => {
                self.output.write_line(b"YOUR NEW SYSTEM STARTS HERE.");
                self.output.write_line(b"LET'S CREATE YOUR INFINITY POOL.");
                self.output.write_line(b"ONE SIMPLE HOME FOR YOUR SYSTEM,");
                self.output
                    .write_line(b"YOUR APPS, AND EVERYTHING YOU CREATE.");
                self.output
                    .write_line(b"WE'LL GUIDE YOU THROUGH EVERY CHOICE.");
                self.output
                    .write_line(b"NOTHING CHANGES UNTIL YOU APPROVE IT.");
            }
            InstallerStep::Help => {
                self.output.write_line(b"SETUP HELP");
                self.output
                    .write_line(b"TAB or ARROWS moves the highlighted choice.");
                self.output
                    .write_line(b"ENTER activates the highlighted choice.");
                self.output
                    .write_line(b"ESC returns to the startup screen.");
                self.output
                    .write_line(b"F1 returns to your previous setup step.");
                self.output
                    .write_line(b"No disk changes occur before final approval.");
            }
            InstallerStep::Hierarchy => {
                self.output
                    .write_line(b"ONE DISK BECOMES ONE INFINITY POOL.");
                self.output
                    .write_line(b"THE POOL ORGANIZES FOUR PROTECTED AREAS:");
                self.output
                    .write_line(b"SYSTEM | PERSONAL | APPLICATIONS | RECOVERY");
            }
            InstallerStep::Discovery => {
                self.output.write_line(b"CHOOSE A DISK");
                if let Some(device) = self.storage_device {
                    self.output.write_segments(&[b"Disk: ", device.model()]);
                    self.output
                        .write_number_suffix(b"Size: ", device.capacity_mib(), b" MiB");
                    self.output.write_segments(&[b"Connection: ", device.bus]);
                    self.output.write_line(if device.has_gpt {
                        b"Contents: Existing partitions found"
                    } else {
                        b"Contents: Empty disk"
                    });
                    self.output.write_line(b"ENTER: Use this disk");
                } else {
                    self.output
                        .write_line(b"No compatible disk found. ESC to go back.");
                }
            }
            InstallerStep::Details => {
                if let Some(device) = self.storage_device {
                    self.output.write_line(b"DISK SUMMARY");
                    self.output.write_segments(&[b"Name: ", device.model()]);
                    self.output
                        .write_number(b"Size in MiB: ", device.capacity_mib());
                    self.output.write_segments(&[b"Connection: ", device.bus]);
                    self.output.write_line(if device.has_gpt {
                        b"Current contents: Existing partitions"
                    } else {
                        b"Current contents: Empty"
                    });
                    self.output.write_line(b"ENTER: Continue to date and time");
                }
            }
            InstallerStep::DateTime => {
                self.output.write_line(b"SET DATE, TIME, AND TIME ZONE");
                self.output
                    .write_line(b"THESE SETTINGS ARE SAVED INTO THE INSTALLED SYSTEM.");
            }
            InstallerStep::Preview => {
                if let Some(plan) = self.storage_plan {
                    self.output
                        .write_line(b"REVIEW INSTALLATION - THIS ERASES THE DISK");
                    self.output
                        .write_segments(&[b"Disk: ", plan.target.model()]);
                    self.output
                        .write_line(b"Creates: EFI boot area + Infinity Container");
                    self.output
                        .write_line(b"Pool areas: System | Personal | Applications | Recovery");
                    self.output.write_date_time(b"Local time: ", plan.date_time);
                    self.output
                        .write_segments(&[b"Time zone: ", self.time_zone_choice().label]);
                }
            }
            InstallerStep::Confirm => {
                if let Some(plan) = self.storage_plan {
                    // Keep the reviewed plan visible behind the modal confirmation.
                    self.output
                        .write_line(b"REVIEW INSTALLATION - THIS ERASES THE DISK");
                    self.output
                        .write_segments(&[b"Disk: ", plan.target.model()]);
                    self.output
                        .write_line(b"Creates: EFI boot area + Infinity Container");
                    self.output
                        .write_line(b"Pool areas: System | Personal | Applications | Recovery");
                    self.output.write_date_time(b"Local time: ", plan.date_time);
                    self.output
                        .write_segments(&[b"Time zone: ", self.time_zone_choice().label]);
                }
            }
            InstallerStep::Provisioning => {
                self.output.write_line(b"PROVISIONING STORAGE...");
                self.output
                    .write_line(b"Writing GPT, EFI boot environment, and container");
                self.output
                    .write_line(b"Creating pool and four shared-capacity Spaces");
                self.output
                    .write_line(b"Installing and verifying InfinityOS components");
            }
            InstallerStep::Complete => {
                self.output.write_line(b"INSTALLATION VERIFIED");
                self.output
                    .write_line(b"[OK] EFI boot + Infinity Container metadata");
                self.output
                    .write_line(b"[OK] Pool: System | Personal | Applications | Recovery");
                self.output.write_line(b"[OK] System Generation 1 ACTIVE");
                self.output
                    .write_line(b"[OK] Kernel + required components + bootloader");
                self.output
                    .write_line(b"ENTER: Reboot into installed InfinityOS");
            }
            InstallerStep::Failed => {
                self.output
                    .write_line(b"ERROR: INSTALLATION COULD NOT BE COMPLETED");
                if let Some(error) = self.installer_error {
                    self.output.write_line(storage_error_text(error));
                }
                self.output
                    .write_line(b"No complete-state marker was written.");
                self.output
                    .write_line(b"Check serial diagnostics. ENTER or ESC to return.");
            }
        }
    }

    // ------------------------=
    // FUNC: edit_input
    // DESC: Implements the edit input operation.
    // ------------------=
    fn edit_input(&mut self, key: ConsoleKey) -> bool {
        self.edit_system_text(key)
    }

    // ------------------------=
    // FUNC: input_startup
    // DESC: Handles input startup input or state transitions.
    // ------------------=
    fn input_startup(&mut self, key: ConsoleKey) {
        if self.edit_input(key) {
            return;
        }
        match key {
            ConsoleKey::Enter => {
                if self.command_length == 1 && self.command[0] == b'1' {
                    self.show_installer();
                } else if self.command_length == 1 && self.command[0] == b'2' {
                    self.enter_repair();
                } else if self.command_length == 1 && self.command[0] == b'3' {
                    self.enter_console();
                } else if &self.command[..self.command_length] == b"install"
                    || (self.command_length == 0 && self.pointer_y < 760)
                {
                    self.show_installer();
                } else if &self.command[..self.command_length] == b"repair"
                    || (self.command_length == 0 && self.pointer_y < 810)
                {
                    self.enter_repair();
                } else if &self.command[..self.command_length] == b"console"
                    || &self.command[..self.command_length] == b"recovery"
                    || self.command_length == 0
                {
                    self.enter_console();
                } else {
                    self.output
                        .write_line(b"Type install, repair, or console; or select an option.");
                    self.reset_input();
                }
            }
            ConsoleKey::Tab(reverse) => self.move_startup_focus(reverse),
            ConsoleKey::Up | ConsoleKey::Left => self.move_startup_focus(true),
            ConsoleKey::Down | ConsoleKey::Right => self.move_startup_focus(false),
            ConsoleKey::Escape => self.reset_input(),
            _ => {}
        }
    }

    // ------------------------=
    // FUNC: move_startup_focus
    // DESC: Implements the move startup focus operation.
    // ------------------=
    fn move_startup_focus(&mut self, reverse: bool) {
        self.pointer_x = 500;
        self.pointer_y = if reverse {
            if self.pointer_y < 760 {
                835
            } else if self.pointer_y < 810 {
                735
            } else {
                785
            }
        } else if self.pointer_y < 760 {
            785
        } else if self.pointer_y < 810 {
            835
        } else {
            735
        };
        crate::output_text(if self.pointer_y < 760 {
            b"[startup] focus=installer\n"
        } else if self.pointer_y < 810 {
            b"[startup] focus=repair\n"
        } else {
            b"[startup] focus=console\n"
        });
    }

    // ------------------------=
    // FUNC: pointer
    // DESC: Implements the pointer operation.
    // ------------------=
    fn pointer(&mut self, delta_x: i16, delta_y: i16, buttons: u8) {
        if self.authentication_success.active() {
            return;
        }
        if matches!(self.mode, ConsoleMode::Console | ConsoleMode::Repair) {
            return;
        }
        let button_changed =
            crate::ui::input_preferences::current().buttons(buttons) != self.pointer_buttons;
        if delta_x == 0 && delta_y == 0 && !button_changed {
            return;
        }
        self.session_idle.note_activity();
        if delta_x != 0 || delta_y != 0 || button_changed {
            crate::bootstrap::note_pointer_activity();
        }
        // Pointer positions use a square 0..1000 coordinate space while the
        // framebuffer is 16:9. One raw count on each physical axis should
        // travel approximately the same number of screen pixels.
        #[cfg(target_arch = "aarch64")]
        let (accelerated_x, accelerated_y) = {
            // Keep one-count movements precise and accelerate only sustained
            // gestures. The previous 6x top gain amplified a drained USB burst
            // into a large jump. Numerators use a /4 fixed-point gain.
            let magnitude = core::cmp::max((delta_x as i32).abs(), (delta_y as i32).abs());
            let gain_numerator = if magnitude <= 2 {
                6
            } else if magnitude <= 6 {
                8
            } else if magnitude <= 16 {
                10
            } else if magnitude <= 32 {
                12
            } else {
                14
            };
            let fixed_x = delta_x as i32 * gain_numerator + self.pointer_x_remainder;
            self.pointer_x_remainder = fixed_x % 4;
            // The normalized pointer space is square but the display is 16:9;
            // the 16/9 term keeps physical X/Y travel isotropic.
            let fixed_y = delta_y as i32 * gain_numerator * 16 + self.pointer_y_remainder;
            self.pointer_y_remainder = fixed_y % 36;
            // Each HID report reaches acceleration separately. Preserve its
            // complete reported travel instead of clamping fast gestures;
            // the final screen-coordinate clamp below still keeps the cursor
            // safely inside the framebuffer.
            (fixed_x / 4, fixed_y / 36)
        };
        #[cfg(not(target_arch = "aarch64"))]
        let accelerated_x = delta_x as i32 * 3;
        #[cfg(not(target_arch = "aarch64"))]
        let accelerated_y = delta_y as i32 * 3;
        let preferences = crate::ui::input_preferences::current();
        let dx = if preferences.acceleration {
            accelerated_x
        } else {
            delta_x as i32 * 2
        };
        let dy = if preferences.acceleration {
            accelerated_y
        } else {
            delta_y as i32 * 2
        };
        let x = dx * preferences.speed as i32 + self.preference_pointer_remainder[0];
        let y = dy * preferences.speed as i32 + self.preference_pointer_remainder[1];
        self.preference_pointer_remainder = [x % 4, y % 4];
        let (accelerated_x, accelerated_y) = (x / 4, y / 4);
        // The pointer is a screen-level device, not a console-panel device.
        // Keep only a small edge inset so the cursor remains visible.
        let previous_position = (self.pointer_x, self.pointer_y);
        self.pointer_x = (self.pointer_x + accelerated_x).clamp(8, 992);
        self.pointer_y = (self.pointer_y + accelerated_y).clamp(8, 992);
        self.pointer_interaction(buttons, previous_position);
    }

    // ------------------------=
    // FUNC: native_gui_event
    // DESC: Forwards normalized input only from the authenticated ordinary desktop, never from login, setup or secure overlays.
    // ------------------=
    fn native_gui_event(&self,event:crate::ui::input::UiEvent<'_>,scroll_y:i32)->bool {
        #[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
        if matches!(self.mode,ConsoleMode::Desktop|ConsoleMode::Settings) && !self.spatial.open && !self.authentication_success.active() {
            let event=match event {
                crate::ui::input::UiEvent::Pointer{position,phase,button}=>crate::ui::input::UiEvent::Pointer {
                    position:crate::ui::geometry::Point {
                        x:(position.x as i64*self.system.framebuffer_width as i64/1000) as i32,
                        y:(position.y as i64*self.system.framebuffer_height as i64/1000) as i32,
                    },phase,button}, other=>other,
            };
            if let crate::ui::input::UiEvent::Pointer{position,phase,..}=event {
                let stack=crate::ui::desktop_stack::current();
                let layout=SystemLayout::new(self.system.framebuffer_width,self.system.framebuffer_height);
                let (e,c,t)=self.desktop_app_windows();
                let rect=|w:DesktopAppWindowState|layout.desktop_app_window_geometry(w.x,w.y,w.width,w.height,w.maximized).window;
                let (x,y,w,h)=layout.home_window_geometry_sized(self.home_window_x,self.home_window_y,self.home_window_width,self.home_window_height,self.home_window_maximized);
                let bounds=[crate::ui::geometry::Rect{x:x as i32,y:y as i32,width:w as u32,height:h as u32},rect(c),rect(e),rect(t),layout.settings_window_geometry(self.settings_window).window,rect(self.browser_window_state())];
                for id in stack.order.into_iter().rev() {
                    if id==crate::ui::desktop_stack::NATIVE {break;}
                    if stack.visible[id] && bounds[id].contains(position) {
                        if phase==crate::ui::input::PointerPhase::Down {python_commands::release_gui_keyboard();}
                        return false;
                    }
                }
            }
            return python_commands::gui_input(self,event,scroll_y);
        }
        let _=(event,scroll_y);false
    }
    // ------------------------=
    // FUNC: native_gui_key
    // DESC: Preserves typed key semantics for native toolkits while retaining OS shortcuts and routing real key press/release pairs.
    // ------------------=
    fn native_gui_key(&self,key:ConsoleKey)->bool {
        use crate::ui::input::{Key,UiEvent};
        if matches!(key,ConsoleKey::Tab(true)) || matches!(key,ConsoleKey::Shortcut(code)
            if code.is_ascii_uppercase() || matches!(code,b'j'|0x80|0x81)) {
            #[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
            python_commands::release_gui_keyboard();
            return false;
        }
        let (key,modifiers)=match key {
            ConsoleKey::Character(byte)=>(Key::Character(byte as char),0),
            ConsoleKey::Shortcut(byte) if byte.is_ascii()=>(Key::Character(byte as char),2),
            ConsoleKey::SelectMove(direction)=>(match direction {
                -1=>Key::Left,1=>Key::Right,-2=>Key::Up,2=>Key::Down,
                -3=>Key::Home,3=>Key::End,_=>return false,
            },1),
            ConsoleKey::Enter=>(Key::Enter,0),ConsoleKey::Escape=>(Key::Escape,0),
            ConsoleKey::Backspace=>(Key::Backspace,0),ConsoleKey::Delete=>(Key::Delete,0),
            ConsoleKey::Tab(back)=>(Key::Tab,u8::from(back)),
            ConsoleKey::Left=>(Key::Left,0),ConsoleKey::Right=>(Key::Right,0),
            ConsoleKey::Up=>(Key::Up,0),ConsoleKey::Down=>(Key::Down,0),
            ConsoleKey::Home=>(Key::Home,0),ConsoleKey::End=>(Key::End,0),_=>return false,
        };
        if !self.native_gui_event(UiEvent::Key{key,pressed:true,modifiers},0){return false;}
        let _=self.native_gui_event(UiEvent::Key{key,pressed:false,modifiers},0);true
    }
    // ------------------------=
    // FUNC: pointer_scroll
    // DESC: Consumes wheel motion inside Settings as content scrolling instead of changing the selected navigation section.
    // ------------------=
    fn pointer_scroll(&mut self, vertical: i8) -> bool {
        if matches!(self.editor_dialog,EditorDialog::Open|EditorDialog::SaveAs|EditorDialog::TaskScript|EditorDialog::TerminalOpen|EditorDialog::BrowserSave|EditorDialog::TerminalSave) && self.mode == ConsoleMode::Desktop {
            let g = self.editor_open_geometry();
            let layout = SystemLayout::new(self.system.framebuffer_width, self.system.framebuffer_height);
            if g.list.contains(layout.point(self.pointer_x,self.pointer_y)) || g.rail.contains(layout.point(self.pointer_x,self.pointer_y)) {
                self.editor_picker.offset = self.editor_picker.offset.saturating_add_signed(crate::ui::input_preferences::current().wheel(vertical) as isize)
                    .min(self.editor_picker.count.saturating_sub(g.rows));
                self.redraw();
            }
            return true;
        }
        if self.authored_menu_scroll(vertical){return true;}
        if self.assistant_owner().is_some_and(|(id,_)|id==crate::ui::app_assistant::NATIVE_OWNER)
            && self.scroll_window_assistant(vertical) {self.redraw();return true;}
        if self.native_gui_event(crate::ui::input::UiEvent::Pointer {
            position:crate::ui::geometry::Point{x:self.pointer_x,y:self.pointer_y},
            phase:crate::ui::input::PointerPhase::Scroll,button:0},vertical as i32) {self.session_idle.note_activity();return true;}
        if self.scroll_command_terminal(vertical)||self.scroll_editor_terminal(vertical){return true;}
        let mut preview=crate::ui::file_preview::current();
        if preview.open && self.workplace_authorized(false) && preview.owner==self.current_session.0 {
            preview.scroll_by(-(vertical as isize)*3);crate::ui::file_preview::publish(preview);self.redraw();return true;
        }
        let mut dismissed=false;
        if vertical!=0 {crate::ui::desktop_effects::mutate(|effects| dismissed=effects.dismiss_peek());}
        if dismissed {self.advance_desktop_effects();self.redraw();return true;}
        if self.authentication_success.active() {
            return true;
        }
        self.spatial_finish_arrival();
        if self.scroll_window_assistant(vertical) {self.redraw();return true;}
        if self.spatial.open {return self.spatial_scroll(vertical);}
        if self.minimized_shelf_scroll(vertical) { return true; }
        #[cfg(feature="native-browser")]
        if self.mode==ConsoleMode::Desktop && self.desktop_app==DesktopAppKind::Browser
            && browser_controller::scroll(self,vertical) {self.redraw();return true;}
        if vertical == 0 {
            return false;
        }
        self.session_idle.note_activity();
        if self.mode==ConsoleMode::Desktop && self.desktop_app==DesktopAppKind::TaskManager
            && crate::ui::task_management::current().state.tab==crate::ui::task_management::Tab::Processes {
            let count=crate::runtime::with_runtime(|r|r.task_manager.task_count(&r.execution)).unwrap_or(0);
            self.task_manager_selected=(self.task_manager_selected as isize-vertical as isize).clamp(0,count.saturating_sub(1) as isize) as usize;
            self.refresh_task_manager_output();self.redraw();return true;
        }
        if self.mode == ConsoleMode::AppLauncher {
            let layout = SystemLayout::new(
                self.system.framebuffer_width,
                self.system.framebuffer_height,
            );
            let visible = launcher_visible_count(&self.command[..self.command_length]);
            let maximum = layout.app_launcher_scroll_geometry(visible).maximum_scroll;
            let distance = crate::ui::input_preferences::current().wheel(vertical)
                * (24 * layout.scale()) as i32;
            if crate::ui::app_launcher::launcher_scroll_by(distance, maximum) {
                self.redraw();
            }
            return true;
        }
        if self.mode == ConsoleMode::Settings {
            self.scroll_settings(vertical);
            self.redraw();
            return true;
        }
        if self.mode == ConsoleMode::Desktop {
            let layout = SystemLayout::new(
                self.system.framebuffer_width,
                self.system.framebuffer_height,
            );
            let chat = crate::runtime::ai::with_ai_runtime(|runtime| runtime.chat);
            let point = layout.point(self.pointer_x, self.pointer_y);
            let covered = self
                .assistant_owner()
                .is_some_and(|(_, window)| window.contains(point));
            if chat.enabled()
                && !chat.minimized()
                && !covered
                && layout.ai_chat_geometry(false).timeline.contains(point)
            {
                let amount = crate::ui::input_preferences::current().wheel(vertical) as isize;
                let distance = amount.saturating_mul((87 * layout.scale()) as isize);
                let changed = crate::runtime::ai::with_ai_runtime(|runtime| {
                    runtime.chat.scroll_timeline(distance)
                });
                if changed {
                    self.redraw();
                }
                return true;
            }
        }
        if self.mode == ConsoleMode::Desktop && self.desktop_app == DesktopAppKind::TextEditor {
            if self.editor_tools.menu != crate::ui::editor_chrome::Menu::None {
                let amount = crate::ui::input_preferences::current().wheel(vertical);
                self.editor_tools.menu_step(if amount < 0 { -1 } else { 1 });
                self.redraw();
                return true;
            }
            self.scroll_editor(vertical);
            self.redraw();
            return true;
        }
        if self.mode == ConsoleMode::Desktop && self.home_window_visible {
            let state = crate::runtime::with_runtime(|runtime| runtime.file_navigator).flatten();
            let Some(state) = state else {
                return false;
            };
            let scale = (self.system.framebuffer_width as usize / 1000).max(1);
            let layout = crate::ui::system_layout::SystemLayout::new(
                self.system.framebuffer_width,
                self.system.framebuffer_height,
            );
            let (x,y,width,height) = layout.home_window_geometry_sized(
                self.home_window_x,
                self.home_window_y,
                self.home_window_width,
                self.home_window_height,
                self.home_window_maximized,
            );
            let total = navigator_child_count(state.active_namespace_ref.as_bytes());
            let extent = if state.view_mode == crate::runtime::object_navigation::ViewMode::List {
                34 * scale
            } else {
                (self.system.framebuffer_height / 23).max(34) + 40 * scale
            };
            let contents = layout.navigator_contents(crate::ui::geometry::Rect { x:x as i32, y:y as i32, width:width as u32, height:height as u32 });
            let viewport = (contents.height as usize).saturating_sub(crate::ui::system_layout::NAVIGATOR_CONTENT_INSET * scale);
            let _ = crate::runtime::with_runtime(|runtime| {
                runtime.file_navigator.as_mut().map(|navigator| {
                    navigator.scroll_by(
                        crate::ui::input_preferences::current().wheel(vertical) as isize * 12,
                        if state.view_mode==crate::runtime::object_navigation::ViewMode::List{total}else{total.div_ceil(4)},
                        viewport,
                        extent,
                    );
                })
            });
            self.redraw();
            return true;
        }
        false
    }

    // ------------------------=
    // FUNC: activate_file_navigator_context
    // DESC: Dispatches object and background context actions through typed storage operations.
    // ------------------=
    fn activate_file_navigator_context(
        &mut self,
        action: usize,
        state: crate::runtime::object_navigation::FileNavigatorState,
    ) {
        use crate::runtime::object_navigation::ContextAction as A;
        let Some(action) = state.context_actions().get(action).copied() else { return; };
        if action==A::PasteTo {
            let _=crate::runtime::with_runtime(|r|{if let Some(n)=r.file_navigator.as_mut() {
                n.begin_paste_to();
            }});
            return;
        }
        if matches!(action,A::Copy|A::Cut|A::Paste) {
            let mut state=state;state.selected_index=state.context_item;
            self.file_clipboard(match action {A::Copy=>b'c',A::Cut=>b'x',_=>b'v'},state);return;
        }
        if matches!(action, A::OpenWith | A::SetDefaultWith | A::Back) {
            let _ = crate::runtime::with_runtime(|runtime| {
                if let Some(navigator) = runtime.file_navigator.as_mut() {
                    navigator.context_open_with = action != A::Back;
                    navigator.context_set_default = action == A::SetDefaultWith;
                    navigator.menu_selection = if action == A::Back { 1 } else { 0 };
                }
            });
            return;
        }
        if action == A::Unavailable { return; }
        let selected =
            state.context_item != crate::runtime::object_navigation::FILE_NAVIGATOR_NO_SELECTION;
        if selected
            && (state.context_item as usize)
                < crate::runtime::object_navigation::FILE_NAVIGATOR_NAVIGATION_ENTRY_COUNT
        {
            if action == A::Open {
                self.open_file_navigator_selection();
            }
            let _ = crate::runtime::with_runtime(|runtime| {
                runtime
                    .file_navigator
                    .as_mut()
                    .map(|navigator| navigator.context_menu_open = false)
            });
            return;
        }
        let entry = if selected {
            navigator_child_nth(
                state.active_namespace_ref.as_bytes(),
                state.context_item as usize,
            )
        } else {
            None
        };
        if let Some(entry) = entry {
            let path = &entry.path[..entry.path_len as usize];
            if let Some(handler_index) = action.handler_index() {
                if let Ok((metadata, _)) = crate::storage::object_inspect_path(path) {
                    let extension = crate::runtime::application_association::path_extension(path);
                    let Some(content_kind) = crate::runtime::application_association::ContentKind::from_u8(metadata.content_type as u8) else {
                        self.set_file_navigator_association_notice(5); return;
                    };
                    let handler = crate::runtime::with_runtime(|runtime| {
                        runtime.associations.compatible_nth(content_kind, extension, handler_index)
                    }).flatten();
                    if let Some(handler) = handler {
                        if state.context_set_default {
                            let saved = crate::runtime::with_runtime(|runtime| {
                                runtime.associations.set_default(content_kind, extension, handler.identity.bytes()).is_ok()
                            }).unwrap_or(false) && self.persist_file_association_preferences();
                            if !saved {
                                self.set_file_navigator_association_notice(6);
                                return;
                            }
                        }
                        self.open_file_with_handler(path, content_kind, extension, handler);
                    } else {
                        self.set_file_navigator_association_notice(5);
                    }
                }
            } else {
            match action {
                A::Preview => self.preview_file(path),
                A::SetWallpaper => self.set_desktop_wallpaper(path,true),
                A::Open => self.open_file_navigator_selection(),
                A::Rename => {
                    let name = crate::runtime::object_navigation::namespace_basename(path);
                    let _ = crate::runtime::with_runtime(|runtime| {
                        runtime
                            .file_navigator
                            .as_mut()
                            .map(|navigator| navigator.begin_rename(name))
                    });
                    return;
                }
                A::Duplicate => self.copy_file_navigator_entry(path, state.active_namespace_ref.as_bytes()),
                A::Restore => {
                    self.restore_personal_trash_entry(path);
                }
                A::Trash => self.move_drag_to_trash(path),
                _ => {}
            }
            }
        } else {
            match action {
                A::NewFolder => self.create_file_navigator_folder(state.active_namespace_ref.as_bytes()),
                A::List => {
                    let _ = crate::runtime::with_runtime(|runtime| {
                        runtime.file_navigator.as_mut().map(|navigator| {
                            navigator.view_mode = crate::runtime::object_navigation::ViewMode::List
                        })
                    });
                }
                A::Grid => {
                    let _ = crate::runtime::with_runtime(|runtime| {
                        runtime.file_navigator.as_mut().map(|navigator| {
                            navigator.view_mode = crate::runtime::object_navigation::ViewMode::Grid
                        })
                    });
                }
                A::Sort => {
                    let _ = crate::runtime::with_runtime(|runtime| {
                        runtime.file_navigator.as_mut().map(|navigator| {
                            navigator.sort_key = 0;
                            navigator.sort_descending = !navigator.sort_descending;
                        })
                    });
                }
                _ => {}
            }
        }
        let _ = crate::runtime::with_runtime(|runtime| {
            runtime
                .file_navigator
                .as_mut()
                .map(|navigator| navigator.context_menu_open = false)
        });
    }

    // ------------------------=
    // FUNC: configure_file_navigator_context_handlers
    // DESC: Populates the native chooser from every installed compatible OS or custom application handler.
    // ------------------=
    fn configure_file_navigator_context_handlers(&mut self, item: Option<usize>) {
        use crate::runtime::application_association::LaunchAdapter;
        use crate::runtime::object_navigation::{ByteText, OpenTarget};
        let Some(index) = item.filter(|index| *index >= crate::runtime::object_navigation::FILE_NAVIGATOR_NAVIGATION_ENTRY_COUNT) else { return; };
        let Some(state) = crate::runtime::with_runtime(|runtime| runtime.file_navigator).flatten() else { return; };
        let Some(entry) = navigator_child_nth(state.active_namespace_ref.as_bytes(), index) else { return; };
        let path = &entry.path[..entry.path_len as usize];
        let Ok((metadata, _)) = crate::storage::object_inspect_path(path) else { return; };
        let Some(content_kind) = crate::runtime::application_association::ContentKind::from_u8(metadata.content_type as u8) else { return; };
        let extension = crate::runtime::application_association::path_extension(path);
        let Some((labels, count, default_handler, target)) = crate::runtime::with_runtime(|runtime| {
            let mut labels = [ByteText::<32>::empty(); 8];
            let mut count = 0usize;
            let mut default_handler = u8::MAX;
            let mut target = OpenTarget::Unsupported;
            while count < labels.len() {
                let Some(handler) = runtime.associations.compatible_nth(content_kind, extension, count) else { break; };
                labels[count] = ByteText::new(handler.display_name.bytes()).unwrap_or(ByteText::empty());
                if runtime.associations.is_default(content_kind, extension, handler.identity.bytes()) {
                    default_handler = count as u8;
                }
                if count == 0 {
                    target = match handler.launch {
                        LaunchAdapter::TextEditor => OpenTarget::TextEditor,
                        LaunchAdapter::FileNavigator => OpenTarget::FileNavigator,
                        LaunchAdapter::MediaPlayer | LaunchAdapter::InstalledApplication(_) => OpenTarget::Unsupported,
                    };
                }
                count += 1;
            }
            if count > 0 && default_handler == u8::MAX { default_handler = 0; }
            (labels, count as u8, default_handler, target)
        }) else { return; };
        let _ = crate::runtime::with_runtime(|runtime| {
            if let Some(navigator) = runtime.file_navigator.as_mut() {
                navigator.context_handler_labels = labels;
                navigator.context_image = metadata.kind != crate::storage::object::ObjectType::NamespaceNode && crate::ui::user_wallpaper::image_path(path);
                navigator.context_handler_count = count;
                navigator.context_default_handler = default_handler;
                navigator.context_target = target;
            }
        });
    }

    // ------------------------=
    // FUNC: activate_file_navigator_menu
    // DESC: Executes one typed app-local File Navigator menu action against live navigator or storage state.
    // ------------------=
    fn activate_file_navigator_menu(
        &mut self,
        menu: crate::runtime::object_navigation::FileNavigatorMenu,
        item: usize,
    ) {
        use crate::runtime::object_navigation::{FileNavigatorAction, FileNavigatorDialog};

        match menu.action(item) {
            Some(FileNavigatorAction::NewWindow) => {
                let path = crate::runtime::with_runtime(|runtime| {
                    runtime
                        .file_navigator
                        .map(|navigator| navigator.active_namespace_ref)
                })
                .flatten()
                .unwrap_or_else(|| {
                    crate::runtime::object_navigation::ByteText::new(b"/home/default").unwrap()
                });
                let _ = self.open_file_navigator_window(path.as_bytes());
            }
            Some(FileNavigatorAction::Settings) => {
                self.checkpoint_active_file_navigator();
                self.open_settings(0);
            }
            Some(FileNavigatorAction::EmptyTrash) => {
                let _ = crate::runtime::with_runtime(|runtime| {
                    runtime
                        .file_navigator
                        .as_mut()
                        .map(|navigator| navigator.open_dialog(FileNavigatorDialog::EmptyTrash))
                });
            }
            Some(FileNavigatorAction::About) => {
                let _ = crate::runtime::with_runtime(|runtime| {
                    runtime
                        .file_navigator
                        .as_mut()
                        .map(|navigator| navigator.open_dialog(FileNavigatorDialog::About))
                });
            }
            Some(FileNavigatorAction::SetPerformance(mode)) => {
                let mode = match mode {
                    crate::runtime::object_navigation::PerformanceMode::Restricted => {
                        crate::runtime::resource_policy::ResourceMode::Restricted
                    }
                    crate::runtime::object_navigation::PerformanceMode::Balanced => {
                        crate::runtime::resource_policy::ResourceMode::Balanced
                    }
                    crate::runtime::object_navigation::PerformanceMode::Expanded => {
                        crate::runtime::resource_policy::ResourceMode::Expanded
                    }
                };
                self.apply_application_resource_mode(
                    crate::runtime::task_manager::IMAGE_FILE_NAVIGATOR,
                    mode,
                );
            }
            Some(FileNavigatorAction::PerformanceSettings) => {
                self.checkpoint_active_file_navigator();
                self.open_settings(0);
            }
            Some(FileNavigatorAction::SetView(view_mode)) => {
                let _ = crate::runtime::with_runtime(|runtime| {
                    runtime.file_navigator.as_mut().map(|navigator| {
                        navigator.view_mode = view_mode;
                        navigator.close_overlays();
                    })
                });
            }
            Some(FileNavigatorAction::TogglePreview) => {
                let _ = crate::runtime::with_runtime(|runtime| {
                    runtime.file_navigator.as_mut().map(|navigator| {
                        navigator.inspector_open = !navigator.inspector_open;
                        navigator.menu_open = None;
                    })
                });
            }
            Some(FileNavigatorAction::Navigate(location)) => {
                self.home_previous_location = self.home_location;
                self.home_location = location;
                let destination=crate::storage::navigator_location(self.current_user.0,self.current_session.0,location,None);
                let Ok(destination)=destination else{return;};
                let _ = crate::runtime::with_runtime(|runtime| {
                    runtime.file_navigator.as_mut().map(|navigator| {
                        let result = navigator.navigate(destination.as_bytes());
                        navigator.menu_open = None;
                        result
                    })
                });
                self.home_selected_item = None;
            }
            Some(FileNavigatorAction::CustomLocation) => {
                let _ = crate::runtime::with_runtime(|runtime| {
                    runtime.file_navigator.as_mut().map(|navigator| {
                        navigator.begin_location_edit();
                        navigator.open_dialog(FileNavigatorDialog::Location);
                        navigator.location_editing = true;
                    })
                });
            }
            Some(FileNavigatorAction::Help) => {
                let _ = crate::runtime::with_runtime(|runtime| {
                    runtime
                        .file_navigator
                        .as_mut()
                        .map(|navigator| navigator.open_dialog(FileNavigatorDialog::Help))
                });
            }
            None => {
                let _ = crate::runtime::with_runtime(|runtime| {
                    runtime
                        .file_navigator
                        .as_mut()
                        .map(|navigator| navigator.close_overlays())
                });
            }
        }
    }

    // ------------------------=
    // FUNC: apply_application_resource_mode
    // DESC: Applies one trusted menu preset to persistent policy and every live context for the application.
    // ------------------=
    fn apply_application_resource_mode(
        &mut self,
        image_identity: u32,
        mode: crate::runtime::resource_policy::ResourceMode,
    ) {
        let _ = crate::runtime::with_runtime(|runtime| {
            let app_id = crate::runtime::resource_policy::AppId(image_identity);
            if runtime
                .resources
                .set_mode_from_trusted_ui(app_id, mode)
                .is_err()
            {
                return;
            }
            let policy = runtime.resources.effective_policy(
                app_id,
                crate::runtime::resource_policy::ApplicationManifestRequest::balanced(),
                crate::runtime::resource_policy::SystemCapacity {
                    logical_compute_units: 4,
                    memory_bytes: 8 * 1024 * 1024,
                    gpu_available: false,
                    npu_available: false,
                },
                crate::runtime::resource_policy::SystemConditions {
                    on_battery: false,
                    low_power: false,
                    thermal_pressure: false,
                    foreground: true,
                },
            );
            let Ok(policy) = policy else { return };
            let mut handles = [None; crate::runtime::execution::MAX_CONTEXTS];
            let mut count = 0usize;
            for index in 0..runtime.execution.count() {
                if let Some(context) = runtime.execution.nth(index) {
                    if context.image_identity == image_identity {
                        handles[count] = Some(context.handle);
                        count += 1;
                    }
                }
            }
            for handle in handles[..count].iter().flatten().copied() {
                let _ = runtime
                    .resources
                    .apply_to_context(&mut runtime.execution, handle, policy);
            }
        });
    }

    // ------------------------=
    // FUNC: activate_file_navigator_dialog
    // DESC: Applies one modal File Navigator action with explicit confirmation for destructive Trash removal.
    // ------------------=
    fn activate_file_navigator_dialog(&mut self, action: usize) {
        use crate::runtime::object_navigation::FileNavigatorDialog;

        let state = crate::runtime::with_runtime(|runtime| runtime.file_navigator).flatten();
        let Some(state) = state else { return };
        match (state.dialog_open, action) {
            (Some(FileNavigatorDialog::EmptyTrash), 0) => {
                if !self.workplace_authorized(true) || crate::storage::trash_empty_personal(self.current_user.0).is_err() { self.set_file_navigator_association_notice(11); }
                self.refresh_desktop_items();
                let _ = crate::runtime::with_runtime(|runtime| {
                    runtime
                        .file_navigator
                        .as_mut()
                        .map(|navigator| navigator.close_overlays())
                });
            }
            (Some(FileNavigatorDialog::Location), 0) => {
                self.commit_file_navigator_edit(state);
            }
            (Some(FileNavigatorDialog::Location), 2) => {}
            (_, 1) => {
                let _ = crate::runtime::with_runtime(|runtime| {
                    runtime
                        .file_navigator
                        .as_mut()
                        .map(|navigator| navigator.close_overlays())
                });
            }
            _ => {}
        }
    }

    // ------------------------=
    // FUNC: create_file_navigator_folder
    // DESC: Creates a collision-free New Folder namespace in the visible location.
    // ------------------=
    fn create_file_navigator_folder(&mut self, parent: &[u8]) {
        for suffix in 0..100usize {
            let mut name = [0u8; 24];
            let length = if suffix == 0 {
                name[..10].copy_from_slice(b"New Folder");
                10
            } else {
                name[..11].copy_from_slice(b"New Folder ");
                11 + write_decimal(&mut name[11..], suffix)
            };
            let Ok(path) =
                crate::runtime::object_navigation::namespace_child_path(parent, &name[..length])
            else {
                return;
            };
            if crate::storage::namespace_create(path.as_bytes()).is_ok() {
                return;
            }
        }
    }

    // ------------------------=
    // FUNC: copy_file_navigator_entry
    // DESC: Copies an object beside its source with a collision-free Finder-style suffix.
    // ------------------=
    fn copy_file_navigator_entry(&mut self, source: &[u8], parent: &[u8]) {
        let leaf = crate::runtime::object_navigation::namespace_basename(source);
        for suffix in 0..100usize {
            let mut name = [0u8; 64];
            let base = leaf.len().min(48);
            name[..base].copy_from_slice(&leaf[..base]);
            let mut length = base;
            let marker = if suffix == 0 {
                b" copy".as_slice()
            } else {
                b" copy ".as_slice()
            };
            name[length..length + marker.len()].copy_from_slice(marker);
            length += marker.len();
            if suffix != 0 {
                length += write_decimal(&mut name[length..], suffix);
            }
            let Ok(destination) =
                crate::runtime::object_navigation::namespace_child_path(parent, &name[..length])
            else {
                return;
            };
            if crate::storage::object_copy_path(source, destination.as_bytes()).is_ok() {
                return;
            }
        }
    }

    // ------------------------=
    // FUNC: present_continuous_motion
    // DESC: Coalesces held-pointer visual updates onto the display clock while presenting release state immediately.
    // ------------------=
    fn present_continuous_motion(&mut self, released: bool) {
        if self.continuous_motion_frames.request(released) {
            self.redraw();
        }
    }

    // ------------------------=
    // FUNC: file_panel_pointer
    // DESC: Consumes modal input before the owning app or any covered window handles it.
    // ------------------=
    fn file_panel_pointer(&mut self, clicked: bool) {
        let layout = SystemLayout::new(self.system.framebuffer_width,self.system.framebuffer_height);
        if clicked {
            if self.editor_dialog == EditorDialog::Unsaved {
                if let Some(target) = layout.desktop_editor_unsaved_target(
                    self.pointer_x,
                    self.pointer_y,
                    self.app_window_x,
                    self.app_window_y,
                    self.app_window_width,
                    self.app_window_height,
                    self.app_window_maximized,
                ) {
                    match target {
                        EditorDialogTarget::Cancel => {
                            self.resolve_editor_unsaved(UnsavedDecision::Cancel)
                        }
                        EditorDialogTarget::Discard => {
                            self.resolve_editor_unsaved(UnsavedDecision::Discard)
                        }
                        EditorDialogTarget::Save => {
                            self.resolve_editor_unsaved(UnsavedDecision::Save)
                        }
                        _ => {}
                    }
                }
                self.redraw();
                return;
            }
            let count = self.editor_document_count();
            if let Some(target) = layout.desktop_editor_dialog_target(
                self.pointer_x,
                self.pointer_y,
                self.app_window_x,
                self.app_window_y,
                self.app_window_width,
                self.app_window_height,
                self.app_window_maximized,
                self.editor_dialog.opens_file(),
                count,
            ) {
                let content=layout.desktop_app_window_geometry(self.app_window_x,self.app_window_y,
                    self.app_window_width,self.app_window_height,self.app_window_maximized).content;
                let g=crate::ui::object_picker::geometry(content,layout.scale(),self.editor_dialog.saves_file());
                let first = self.editor_picker.offset;
                match target {
                    EditorDialogTarget::Scroll(offset) => self.editor_picker.offset = offset,
                    EditorDialogTarget::Search => self.select_editor_picker_field(3),
                    EditorDialogTarget::Place(i) => {
                        let home = if (1..=3).contains(&i) {crate::storage::provision_user_home(self.current_user.0).ok()} else {None};
                        let folder = home.and_then(|h| h.child([b"desktop".as_slice(), b"documents", b"downloads"][i-1]));
                        let path = match i {0 => Some(b"/".as_slice()), 4 => Some(b"/System".as_slice()), _ => folder.as_ref().map(|p|p.as_bytes())};
                        if let Some(path) = path {
                            self.select_editor_picker_field(2);
                            self.editor_picker.set_location(path);
                            self.refresh_editor_open_list();
                        }
                    }
                    EditorDialogTarget::NameField => self.select_editor_picker_field(0),
                    EditorDialogTarget::LocationField => self.select_editor_picker_field(1),
                    EditorDialogTarget::Parent => {
                        self.select_editor_picker_field(2); self.editor_picker.parent(); self.refresh_editor_open_list();
                    }
                    EditorDialogTarget::Previous => self.editor_picker.selected=self.editor_picker.selected.saturating_sub(g.rows),
                    EditorDialogTarget::Next => self.editor_picker.selected=(self.editor_picker.selected+g.rows).min(count.saturating_sub(1)),
                    EditorDialogTarget::Row(index) => {
                        self.select_editor_picker_field(2);
                        self.editor_picker.selected=(first+index).min(count.saturating_sub(1));
                        if self.editor_dialog.opens_file() {
                            if first+index < count && self.title_double_click(256+self.editor_picker.selected) {
                                self.open_selected_editor_document();
                            }
                        } else if count>0 && self.editor_picker.entries[self.editor_picker.selected].folder {
                            self.open_selected_editor_document();
                        } else if count>0 && self.editor_dialog.saves_file() {
                            let entry=self.editor_picker.entries[self.editor_picker.selected];
                            let name=crate::runtime::object_navigation::namespace_basename(entry.bytes());
                            let n=name.len().min(47); self.editor_picker.name.path[..n].copy_from_slice(&name[..n]);
                            self.editor_picker.name.len=n; self.select_editor_picker_field(0);
                        }
                    }
                    EditorDialogTarget::Cancel => self.close_editor_dialog(),
                    EditorDialogTarget::Accept => {
                        if self.editor_dialog.saves_file() {
                            if self.editor_picker.field==1 {self.select_editor_picker_field(2);}
                            if self.editor_picker.field!=1 {self.save_editor_document_as();}
                        } else {self.accept_editor_picker();}
                    }
                    EditorDialogTarget::Discard | EditorDialogTarget::Save => {}
                }
            }
        }
        if clicked { self.redraw(); } else { crate::bootstrap::system_ui_cursor(self.pointer_x,self.pointer_y); }
    }

    // ------------------------=
    // FUNC: pointer_interaction
    // DESC: Handles pointer interaction input or state transitions.
    // ------------------=
    fn pointer_interaction(&mut self, buttons: u8, previous_position: (i32, i32)) {
        if self.accounts_focus_guard() { return; }
        // Record motion even when a captured UI control consumes the event. A
        // batched scene update takes precedence and paints this same position.
        let _=input_cursor_presentation(self.pointer_x,self.pointer_y);
        let previous_system_focus=self.system_focus;
        let buttons = crate::ui::input_preferences::current().buttons(buttons);
        if self.installer_work.busy() {
            #[cfg(feature="installer")]
            if buttons & 1 != 0 && self.pointer_buttons & 1 == 0 {
                let x=self.pointer_x*self.system.framebuffer_width as i32/1000;
                let y=self.pointer_y*self.system.framebuffer_height as i32/1000;
                crate::bootstrap::installer_disclosure(Some((x,y)));
            }
            self.pointer_buttons = buttons;
            self.pointer_pressed = buttons & crate::drivers::input::pointer::BUTTON_LEFT != 0;
            if input_cursor_presentation(self.pointer_x, self.pointer_y) {
                crate::bootstrap::system_ui_cursor(self.pointer_x, self.pointer_y);
            }
            return;
        }
        let desktop_polish_changed = matches!(
            self.mode,
            ConsoleMode::Desktop | ConsoleMode::Settings | ConsoleMode::AppLauncher
        ) && crate::ui::desktop_polish::publish(
            self.system.framebuffer_width,
            self.system.framebuffer_height,
            self.pointer_x,
            self.pointer_y,
        );
        // Activate on the press edge. VirtualBox can consume the release packet
        // used to capture a relative USB pointer, so release-edge activation
        // makes a visibly moving mouse appear unable to click.
        let left_button = buttons & crate::drivers::input::pointer::BUTTON_LEFT != 0;
        let right_button = buttons & crate::drivers::input::pointer::BUTTON_RIGHT != 0;
        let clicked =
            left_button && self.pointer_buttons & crate::drivers::input::pointer::BUTTON_LEFT == 0;
        let right_clicked = right_button
            && self.pointer_buttons & crate::drivers::input::pointer::BUTTON_RIGHT == 0;
        #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
        if clicked||right_clicked{weather::blur();}
        let back_clicked = buttons & crate::drivers::input::pointer::BUTTON_BACK != 0
            && self.pointer_buttons & crate::drivers::input::pointer::BUTTON_BACK == 0;
        let forward_clicked = buttons & crate::drivers::input::pointer::BUTTON_FORWARD != 0
            && self.pointer_buttons & crate::drivers::input::pointer::BUTTON_FORWARD == 0;
        let released = !left_button && self.pointer_pressed;
        let prior_buttons = self.pointer_buttons;
        if (left_button && !clicked && (self.app_window_dragging || self.home_window_dragging || self.settings_window_dragging)) || right_clicked {
            self.title_clicks.cancel();
        }
        self.pointer_pressed = left_button;
        self.pointer_buttons = buttons;
        if self.spatial.open {
            self.spatial_finish_arrival();
            if self.pointer_window_assistant(clicked) {
                crate::bootstrap::spatial_invalidate_transition();
                if clicked { self.redraw(); }
            } else {
                self.spatial_pointer(clicked,released);
            }
            return;
        }
        if self.mode == ConsoleMode::Desktop && self.editor_dialog != EditorDialog::None {
            self.file_panel_pointer(clicked);
            return;
        }
        if matches!(self.mode, ConsoleMode::Startup | ConsoleMode::Installer) {
            let screen = self.installer_screen();
            let old_focus = self.installer_focus;
            self.boot_pointer(clicked);
            let hover_changed = self.mode == ConsoleMode::Installer && {
                let target = crate::ui::installer_layout::installer_navigation_target;
                target(screen, previous_position.0, previous_position.1)
                    != target(screen, self.pointer_x, self.pointer_y)
            };
            if self.mode != ConsoleMode::Installer || prior_buttons != buttons
                || self.installer_focus != old_focus || hover_changed {
                self.redraw();
            } else {
                crate::bootstrap::system_ui_cursor(self.pointer_x, self.pointer_y);
            }
            return;
        }
        if self.mode == ConsoleMode::Onboarding && (1..=4).contains(&self.system_step) {
            let layout = SystemLayout::new(self.system.framebuffer_width, self.system.framebuffer_height);
            let target = layout.onboarding_target(self.system_step, self.pointer_x, self.pointer_y);
            if clicked {
                match target {
                    Some(OnboardingTarget::Input) => {
                        self.system_focus = 1;
                        if let Some(field) = layout.onboarding_input_geometry(self.system_step) {
                            self.command_cursor = self.clicked_caret_index(field, 16 * layout.scale(), self.command_length);
                        }
                        self.caret_visible = true;
                    }
                    Some(OnboardingTarget::Confirmation) => {
                        self.system_focus = 2;
                        if let Some(field) = layout.onboarding_confirmation_geometry(self.system_step) {
                            self.confirmation_cursor = self.clicked_caret_index(field, 16 * layout.scale(), self.confirmation_length);
                        }
                        self.caret_visible = true;
                    }
                    Some(OnboardingTarget::Back | OnboardingTarget::Primary) => {
                        self.system_focus = if target == Some(OnboardingTarget::Back) { 0 } else { 3 };
                        self.input_onboarding(ConsoleKey::Enter);
                    }
                    _ => {}
                }
            }
            if clicked && target.is_some() || released {
                self.redraw();
            } else {
                crate::bootstrap::system_ui_cursor(self.pointer_x, self.pointer_y);
            }
            return;
        }
        {
            let mut compass=crate::ui::drop_compass::current();
            if compass.center.is_some() {
                let point=crate::ui::geometry::Point{x:self.pointer_x*self.system.framebuffer_width as i32/1000,y:self.pointer_y*self.system.framebuffer_height as i32/1000};
                let changed=compass.advance(point,left_button,crate::ui::performance::monotonic_ns().unwrap_or(0)/1_000_000,self.system.framebuffer_width,self.system.framebuffer_height);
                if right_clicked || clicked && compass.selected.is_none(){self.cancel_compass();}
                let action=compass.activate(clicked,released,right_clicked);
                crate::ui::drop_compass::publish(compass);
                if let Some((index,file))=action {self.compass_destination(index,file);}
                if changed||clicked||released||right_clicked {self.redraw();}else{crate::bootstrap::system_ui_cursor(self.pointer_x,self.pointer_y);}
                return;
            }
        }
        if let Some((gx,gy,ox,oy,moved))=self.trash_grab {
            let (w,h)=(self.system.framebuffer_width,self.system.framebuffer_height);
            let moved=moved || crate::ui::desktop_drag::crossed_threshold([ox,oy],[self.pointer_x,self.pointer_y],w,h);
            if moved && w>0 && h>0 {
                let mut state=crate::ui::desktop_widgets::current();
                state.trash_position=Some([(self.pointer_x-gx*1000/w as i32).clamp(0,1000) as u16,(self.pointer_y-gy*1000/h as i32).clamp(0,1000) as u16]);
                crate::ui::desktop_widgets::publish(state);
            }
            self.trash_grab=left_button.then_some((gx,gy,ox,oy,moved));
            if released {if moved {let _=self.checkpoint_desktop_layout();}else{self.open_personal_trash(0);}}
            self.present_continuous_motion(released);return;
        }
        if self.continue_scroll_capture(left_button,released){return;}
        if self.command_terminal_pointer(clicked,left_button) {self.present_continuous_motion(clicked||released);return;}
        if (crate::ui::desktop_widgets::current().menu.is_some() || crate::ui::desktop_widgets::current().drag.is_some())
            && self.desktop_widgets_pointer(clicked, right_clicked) { return; }
        let preview_before=crate::ui::file_preview::current();
        if self.preview_pointer(clicked,left_button) {if preview_before!=crate::ui::file_preview::current(){self.present_continuous_motion(clicked||released);}else{crate::bootstrap::system_ui_cursor(self.pointer_x,self.pointer_y);}return;}
        if right_clicked && self.desktop_preview_menu() {self.redraw();return;}
        let window_controls_changed=self.publish_window_controls();
        if window_controls_changed {self.redraw();}
        if self.mode==ConsoleMode::AppLauncher && self.pointer_window_assistant(clicked) {
            if clicked {self.redraw();}return;
        }
        if clicked || right_clicked {
            let mut dismissed=false;
            crate::ui::desktop_effects::mutate(|effects| dismissed=effects.dismiss_peek());
            if dismissed {self.advance_desktop_effects();self.redraw();}
        }
        if self.clipboard_menu_pointer(clicked,right_clicked) {self.redraw();return;}
        if let Some((id,bounds))=self.assistant_owner().filter(|(id,_)|*id==crate::ui::app_assistant::NATIVE_OWNER) {
            let scale=SystemLayout::new(self.system.framebuffer_width,self.system.framebuffer_height).scale();
            let geometry=crate::ui::app_assistant::geometry_for_owner(id,bounds,self.system.framebuffer_width,scale,true);
            let point=crate::ui::geometry::Point{x:self.pointer_x*self.system.framebuffer_width as i32/1000,
                y:self.pointer_y*self.system.framebuffer_height as i32/1000};
            if geometry.panel.contains(point) && self.pointer_window_assistant(clicked) {self.redraw();return;}
        }
        let mut native_handled = false;
        for (mask,button) in [(1u8,1u8),(2,3),(4,2)] {
            if (prior_buttons ^ buttons) & mask != 0 {
                native_handled |= self.native_gui_event(crate::ui::input::UiEvent::Pointer {
                    position:crate::ui::geometry::Point{x:self.pointer_x,y:self.pointer_y},
                    phase:if buttons&mask!=0 {crate::ui::input::PointerPhase::Down}else{crate::ui::input::PointerPhase::Up},button},0);
            }
        }
        native_handled |= self.native_gui_event(crate::ui::input::UiEvent::Pointer {
            position:crate::ui::geometry::Point{x:self.pointer_x,y:self.pointer_y},phase:crate::ui::input::PointerPhase::Move,button:0},0);
        if native_handled {
            if clicked || right_clicked {self.redraw();}
            self.session_idle.note_activity();
            // Native clients consume motion asynchronously; the shell cursor
            // must advance even when the client has no new frame to present.
            crate::bootstrap::system_ui_cursor(self.pointer_x,self.pointer_y);
            return;
        }
        #[cfg(feature="native-browser")]
        if browser_controller::pointer(self,buttons,true) {crate::bootstrap::system_ui_cursor(self.pointer_x,self.pointer_y);return;}
        self.spatial_finish_arrival();
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        if self.app_shortcuts_pointer(clicked, released) {return;}
        if self.ai_model_menu_pointer(clicked) { return; }
        if self.ai_chat_status_menu_pointer(clicked) { return; }
        if self.minimized_shelf_pointer(clicked, right_clicked) { return; }
        if self.desktop_widgets_pointer(clicked, right_clicked) { return; }
        let layout = SystemLayout::new(
            self.system.framebuffer_width,
            self.system.framebuffer_height,
        );
        if self.editor_selection_dragging && self.mode==ConsoleMode::Desktop && self.desktop_app==DesktopAppKind::TextEditor {
            if released {self.editor_selection_dragging=false;}
            else if left_button && !clicked {let at=self.editor_pointer_index(layout);self.editor_document.select(self.editor_selection_anchor,at);self.redraw();return;}
        }
        if clicked && matches!(self.mode,ConsoleMode::Desktop|ConsoleMode::Settings)
            && self.editor_dialog==EditorDialog::None && !self.app_window_dragging
            && self.app_window_resizing.is_none() && !self.settings_window_dragging
            && self.settings_window_resizing.is_none() && self.activate_clicked_window(layout) {
            // Activation loads the hit window's geometry and application state.
            // Keep dispatching this press to that window: consuming it here made
            // close/minimize (and title dragging) require a second click.
            self.redraw();
        }
        if clicked && self.dispatch_window_control(layout) {self.redraw();return;}
        if !self.app_window_dragging && self.app_window_resizing.is_none()
            && self.pointer_editor_terminal(clicked,released){return;}
        if matches!(self.mode,ConsoleMode::Desktop|ConsoleMode::Settings) && !self.app_window_dragging && self.app_window_resizing.is_none()
            && !self.settings_window_dragging && self.settings_window_resizing.is_none() && self.pointer_window_assistant(clicked) {
            if clicked {self.redraw();} else {
                self.publish_text_input_presentation();
                crate::bootstrap::system_ui_cursor(self.pointer_x, self.pointer_y);
            }
            return;
        }
        if !self.app_window_dragging && self.app_window_resizing.is_none() && !self.editor_scroll_dragging
            && self.pointer_editor_chrome(clicked) {
            if clicked {self.redraw();} else {
                self.publish_text_input_presentation();
                crate::bootstrap::system_ui_cursor(self.pointer_x, self.pointer_y);
            }
            return;
        }
        if self.mode == ConsoleMode::Desktop && (back_clicked || forward_clicked) {
            let _ = crate::runtime::with_runtime(|runtime| {
                runtime.file_navigator.as_mut().map(|navigator| {
                    if back_clicked {
                        navigator.back()
                    } else {
                        navigator.forward()
                    }
                })
            });
            self.redraw();
            return;
        }
        if matches!(
            self.mode,
            ConsoleMode::Onboarding | ConsoleMode::Authentication | ConsoleMode::Locked
        ) {
            #[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
            if self.mode==ConsoleMode::Onboarding && self.system_step==9 {
                let layout=crate::ui::voice_setup_layout::Layout::new(self.system.framebuffer_width as usize,self.system.framebuffer_height as usize);
                let point=crate::ui::geometry::Point{x:self.pointer_x*self.system.framebuffer_width as i32/1000,y:self.pointer_y*self.system.framebuffer_height as i32/1000};
                let toggle=crate::runtime::voice_identity_host::snapshot().0==crate::ui::voice_setup_layout::Stage::Saved
                    && crate::ui::voice_setup_layout::binding(b"voiceGuidance",self.system.framebuffer_width as usize,self.system.framebuffer_height as usize).is_some_and(|r|r.contains(point));
                if let Some(target)=if toggle{Some(3)}else{layout.hit(point)}{self.system_focus=target;if clicked{self.input_voice_setup(ConsoleKey::Enter);}}
                if clicked{self.redraw();}else{crate::bootstrap::system_ui_cursor(self.pointer_x,self.pointer_y);}return;
            }
            #[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
            if self.mode==ConsoleMode::Onboarding && self.system_step==7 {
                let previous_focus=self.system_focus;
                let face=crate::ui::face_setup_layout::Layout::new(self.system.framebuffer_width as usize,self.system.framebuffer_height as usize);
                let point=crate::ui::geometry::Point{x:self.pointer_x*self.system.framebuffer_width as i32/1000,
                    y:self.pointer_y*self.system.framebuffer_height as i32/1000};
                let toggle=crate::runtime::face_setup_host::view(|s|s.saved())&&face.guidance.contains(point);
                if let Some(target)=if toggle{Some(4)}else{face.hit(point)} {
                    self.system_focus=target;
                    let retake=target==2 && crate::runtime::face_setup_host::view(|state|state.stage()==crate::runtime::face_setup::Stage::Review);
                    if clicked && (target!=2 || retake) {self.input_face_setup(ConsoleKey::Enter);}
                }
                if clicked || previous_focus!=self.system_focus {self.redraw();}
                else {crate::bootstrap::system_ui_cursor(self.pointer_x,self.pointer_y);}
                return;
            }
            if self.mode == ConsoleMode::Authentication || self.mode == ConsoleMode::Locked {
                if let Some(target) = layout.authentication_target(self.pointer_x, self.pointer_y) {
                    self.system_focus = target;
                    if clicked && target == 1 {
                        let field = layout.authentication_password_geometry();
                        self.command_cursor = self.clicked_caret_index(
                            field,
                            field.height as usize,
                            self.command_length,
                        );
                    }
                    if clicked && target != 1 {
                        self.input_authentication(ConsoleKey::Enter);
                    }
                }
            } else if let Some(target) =
                layout.onboarding_target(self.system_step.min(7), self.pointer_x, self.pointer_y)
            {
                match target {
                    OnboardingTarget::Back => self.system_focus = 0,
                    OnboardingTarget::Primary => self.system_focus = 1,
                    OnboardingTarget::NetworkChoice(index) => self.system_focus = index + 2,
                    OnboardingTarget::Input | OnboardingTarget::Confirmation => return,
                }
                if clicked {
                    self.input_onboarding(ConsoleKey::Enter);
                }
            }
        } else if self.mode == ConsoleMode::Desktop {
            let chat_state = crate::runtime::ai::with_ai_runtime(|runtime| {
                (runtime.chat.enabled(), runtime.chat.minimized())
            });
            // Widgets are painted below application surfaces. Do not dispatch a
            // covered widget's controls before the foreground window's controls.
            let browser=self.browser_window_state();
            let over_browser=self.desktop_app==DesktopAppKind::Browser && browser.visible
                && layout.desktop_app_window_geometry(browser.x,browser.y,browser.width,browser.height,browser.maximized)
                    .window.contains(layout.point(self.pointer_x,self.pointer_y));
            let over_window = over_browser || self.assistant_owner().map(|(_, rect)| rect.contains(
                crate::ui::geometry::Point {
                    x: self.pointer_x * self.system.framebuffer_width as i32 / 1000,
                    y: self.pointer_y * self.system.framebuffer_height as i32 / 1000,
                })).unwrap_or(false);
            if clicked && chat_state.0 && !over_window && self.resize_pointer_shape().is_none() {
                if self.image_widget_pointer(clicked) {return;}
                if let Some(target) =
                    layout.ai_chat_target(self.pointer_x, self.pointer_y, chat_state.1)
                {
                    if self.ai_chat_preparing() && matches!(target,
                        AiChatTarget::Composer | AiChatTarget::Send | AiChatTarget::Timeline) {
                        self.ai_chat_focus = 0;
                        return;
                    }
                    match target {
                        AiChatTarget::Status => {
                            self.ai_chat_focus=6;
                            self.execute_ai_chat_status_action(crate::ui::ai_widget::MenuAction::Stop);
                        }
                        AiChatTarget::Model => {
                            self.open_ai_model_menu();
                        }
                        AiChatTarget::Composer => {
                            self.ai_chat_focus = 2;
                            self.caret_visible = true;
                            let field = layout.ai_chat_geometry(chat_state.1).composer;
                            crate::runtime::ai::with_ai_runtime(|runtime| {
                                let view=crate::ui::ai_widget::prompt_viewport(runtime.chat.input(),runtime.chat.input_cursor(),
                                    (field.width as usize).saturating_sub(24*layout.scale()),layout.scale());
                                let cursor=crate::ui::ai_widget::caret_at(runtime.chat.input(),view,
                                    layout.point(self.pointer_x,self.pointer_y).x-field.x-(12*layout.scale())as i32,layout.scale());
                                runtime.chat.set_input_cursor(cursor);
                            });
                        }
                        AiChatTarget::Send => {
                            self.ai_chat_focus = 3;
                            self.submit_ai_chat_input();
                        }
                        AiChatTarget::Minimize => {
                            self.ai_chat_focus = 4;
                            crate::runtime::ai::with_ai_runtime(|runtime| {
                                runtime.chat.set_minimized(!runtime.chat.minimized())
                            });
                        }
                        AiChatTarget::Close => self.set_ai_chat_enabled(false),
                        AiChatTarget::Timeline => {
                            self.ai_chat_focus = 0;
                            let timeline = layout.ai_chat_geometry(false).timeline;
                            let (offset, maximum) = crate::runtime::ai::with_ai_runtime(|runtime| {
                                (
                                    runtime.chat.timeline_scroll_offset(),
                                    runtime.chat.timeline_maximum_scroll(),
                                )
                            });
                            let scrollbar = layout.ai_chat_scroll_geometry(
                                false,
                                maximum.saturating_add(layout.ai_chat_geometry(false).transcript_viewport(layout.scale()).height as usize),
                                offset,
                            );
                            let point = layout.point(self.pointer_x, self.pointer_y);
                            let rail=crate::ui::geometry::Rect{x:scrollbar.track.x-5*layout.scale() as i32,width:scrollbar.track.width+10*layout.scale() as u32,..scrollbar.track};
                            if maximum != 0 && rail.contains(point) {
                                if point.y>=scrollbar.thumb.y&&point.y<scrollbar.thumb.bottom(){
                                    self.ai_chat_scroll_grab=Some(point.y-scrollbar.thumb.y);self.redraw();return;
                                }
                                let direction = if point.y < scrollbar.thumb.y { -1 } else { 1 };
                                let distance = direction
                                    * (timeline.height as isize * 4 / 5).max(1);
                                crate::runtime::ai::with_ai_runtime(|runtime| {
                                    runtime.chat.scroll_timeline(distance)
                                });
                            }
                        }
                    }
                    self.redraw();
                    return;
                }
            }
            if clicked {
                self.ai_chat_focus = 0;
            }
            if self.editor_scroll_dragging {
                let geometry = self.editor_scroll_geometry();
                if left_button || released {
                    self.editor_scroll_row = layout.desktop_editor_scroll_offset_for_thumb(
                        self.pointer_y,
                        geometry,
                        self.editor_scroll_grab_offset,
                    );
                }
                if released {
                    self.editor_scroll_dragging = false;
                }
                self.present_continuous_motion(released);
                return;
            } else if let Some(corner) = self.app_window_resizing {
                if left_button || released {
                    let (minimum_width, minimum_height) =
                        if self.desktop_app == DesktopAppKind::TaskManager {
                            (620, 500)
                        } else {
                            (420, layout.desktop_app_minimum_height())
                        };
                    let resized = crate::ui::system_layout::resize_native_window(
                        self.app_window_x,
                        self.app_window_y,
                        self.app_window_width,
                        self.app_window_height,
                        corner,
                        self.pointer_x,
                        self.pointer_y,
                        minimum_width,
                        minimum_height,
                    );
                    self.app_window_x = resized.0;
                    self.app_window_y = resized.1;
                    self.app_window_width = resized.2;
                    self.app_window_height = resized.3;
                }
                if released {
                    self.app_window_resizing = None;
                    let _ = self.checkpoint_desktop_layout();
                }
                self.present_continuous_motion(released);
                return;
            } else if self.app_window_dragging {
                if left_button {
                    (self.app_window_x,self.app_window_y)=crate::ui::system_layout::movable_window_position(
                        self.pointer_x-self.app_window_drag_offset_x,
                        self.pointer_y-self.app_window_drag_offset_y,
                        self.app_window_width,self.app_window_height);
                }
                if released {
                    self.app_window_dragging = false;
                    let _ = self.checkpoint_desktop_layout();
                }
                self.present_continuous_motion(released);
                return;
            } else if self.desktop_app != DesktopAppKind::None {
                #[cfg(feature="native-browser")]
                if self.desktop_app==DesktopAppKind::Browser && browser_controller::pointer(self,buttons,false) {crate::bootstrap::system_ui_cursor(self.pointer_x,self.pointer_y);return;}
                if clicked {
                    #[cfg(feature="native-browser")]
                    if self.desktop_app==DesktopAppKind::Browser && browser_controller::chrome_pointer(self) {
                        self.redraw();return;
                    }
                    if self.activate_native_app_performance_pointer() {
                        self.redraw();
                        return;
                    }
                    if self.desktop_app == DesktopAppKind::TaskManager
                        && self.activate_task_manager_pointer()
                    {
                        self.redraw();
                        return;
                    }
                    if self.desktop_app == DesktopAppKind::TextEditor
                        && self.editor_dialog == EditorDialog::None
                    {
                        let scroll_geometry = self.editor_scroll_geometry();
                        if let Some(scroll_target) = layout.desktop_editor_scroll_target(
                            self.pointer_x,
                            self.pointer_y,
                            scroll_geometry,
                        ) {
                            match scroll_target {
                                EditorScrollTarget::Page(_) => {
                                    self.editor_scroll_grab_offset =
                                        scroll_geometry.thumb.height as i32 / 2;
                                    self.editor_scroll_row = layout
                                        .desktop_editor_scroll_offset_for_thumb(
                                            self.pointer_y,
                                            scroll_geometry,
                                            self.editor_scroll_grab_offset,
                                        );
                                    self.editor_scroll_dragging = true;
                                }
                                EditorScrollTarget::Thumb => {
                                    let pointer_y = self.system.framebuffer_height as i32
                                        * self.pointer_y
                                        / 1000;
                                    self.editor_scroll_grab_offset =
                                        pointer_y.saturating_sub(scroll_geometry.thumb.y);
                                    self.editor_scroll_dragging = true;
                                }
                            }
                            self.redraw();
                            return;
                        }
                    }
                    let app_target = layout.desktop_app_window_target(
                        self.pointer_x,
                        self.pointer_y,
                        self.app_window_x,
                        self.app_window_y,
                        self.app_window_width,
                        self.app_window_height,
                        self.app_window_maximized,
                        self.desktop_app == DesktopAppKind::TextEditor,
                    );
                    if app_target != DesktopAppWindowTarget::Title {self.title_clicks.cancel();}
                    match app_target {
                        DesktopAppWindowTarget::Resize(corner) if !self.app_window_maximized => {
                            self.app_window_resizing = Some(corner);
                        }
                        DesktopAppWindowTarget::Title => {
                            let id=match self.desktop_app {DesktopAppKind::CommandWindow=>1,DesktopAppKind::TextEditor=>2,_=>3};
                            if self.title_double_click(id) {self.toggle_window_maximized(id);}
                            else if !self.app_window_maximized {
                                self.app_window_dragging = true;
                                self.app_window_drag_offset_x = self.pointer_x - self.app_window_x;
                                self.app_window_drag_offset_y = self.pointer_y - self.app_window_y;
                            }
                        }
                        DesktopAppWindowTarget::Minimize => {
                            self.minimize_desktop_app();
                        }
                        DesktopAppWindowTarget::Close => {
                            self.close_desktop_app();
                        }
                        DesktopAppWindowTarget::Maximize => {
                            if self.app_window_maximized {
                                self.app_window_x = self.app_window_restore_x;
                                self.app_window_y = self.app_window_restore_y;
                                self.app_window_width = self.app_window_restore_width;
                                self.app_window_height = self.app_window_restore_height;
                            } else {
                                self.app_window_restore_x = self.app_window_x;
                                self.app_window_restore_y = self.app_window_y;
                                self.app_window_restore_width = self.app_window_width;
                                self.app_window_restore_height = self.app_window_height;
                            }
                            self.app_window_maximized = !self.app_window_maximized;
                            let _ = self.checkpoint_desktop_layout();
                        }
                        DesktopAppWindowTarget::NewDocument => {
                            self.request_editor_action(PendingDocumentAction::New);
                        }
                        DesktopAppWindowTarget::OpenDocument => self.open_editor_document(),
                        DesktopAppWindowTarget::SaveDocument => {
                            self.save_editor_document();
                        }
                        DesktopAppWindowTarget::SaveAsDocument => {
                            self.open_editor_save_as_dialog();
                        }
                        DesktopAppWindowTarget::DeleteDocument => self.delete_editor_document(),
                        DesktopAppWindowTarget::None => {
                            if let Some(app) = self.inactive_app_at_pointer(layout) {
                                self.focus_desktop_app(app);
                            } else if let Some(index) = self.inactive_file_navigator_at_pointer() {
                                let _ = self.load_file_navigator_window(index);
                            } else {
                                match self.desktop_target(layout) {
                                    Some(DesktopTarget::InfinityMenu) => self.open_shell_menu(0),
                                    Some(DesktopTarget::TopMenu(menu)) => {
                                        self.open_shell_menu(menu)
                                    }
                                    Some(DesktopTarget::Status(item)) => {
                                        self.activate_status_item(item)
                                    }
                                    Some(DesktopTarget::Dock(0)) => self.open_app_launcher(),
                                    _ => {}
                                }
                            }
                        }
                        DesktopAppWindowTarget::Content => {
                            if self.desktop_app == DesktopAppKind::TextEditor {
                                let _ = self.pointer_editor_chrome(true);
                            } else if self.desktop_app == DesktopAppKind::CommandWindow {
                                if crate::ui::installer_template::navigation::scene() != 0 {
                                    self.redraw();
                                    return;
                                }
                                let geometry = layout.desktop_app_window_geometry(
                                    self.app_window_x,
                                    self.app_window_y,
                                    self.app_window_width,
                                    self.app_window_height,
                                    self.app_window_maximized,
                                );
                                if crate::ui::native_uikit::presentation().active {
                                    let pixel_x=self.system.framebuffer_width as i32*self.pointer_x/1000;
                                    let pixel_y=self.system.framebuffer_height as i32*self.pointer_y/1000;
                                    let local_x=pixel_x.saturating_sub(geometry.content.x).max(0) as u32;
                                    let local_y=pixel_y.saturating_sub(geometry.content.y).max(0) as u32;
                                    if compiler_commands::activate_uikit(local_x,local_y,
                                        geometry.content.width,geometry.content.height,layout.scale() as u32) {self.redraw();}
                                    return;
                                }
                                let scale = layout.scale();
                                let field = crate::ui::geometry::Rect {
                                    x: geometry.content.x + (74 * scale) as i32,
                                    y: geometry.content.bottom() - (50 * scale) as i32,
                                    width: geometry
                                        .content
                                        .width
                                        .saturating_sub((92 * scale) as u32),
                                    height: (42 * scale) as u32,
                                };
                                self.command_cursor =
                                    self.clicked_caret_index(field, 0, self.command_length);
                            }
                        }
                        DesktopAppWindowTarget::Title | DesktopAppWindowTarget::Resize(_) => {}
                    }
                    if app_target != DesktopAppWindowTarget::None {
                        self.redraw();
                        return;
                    }
                }
            }
            // activate_clicked_window already selected the topmost surface.
            // Searching inactive rectangles here would raise a covered window
            // and steal this press from the navigator in front of it.
            let navigator_context = crate::runtime::with_runtime(|runtime| runtime.file_navigator)
                .flatten()
                .filter(|state| state.context_menu_open);
            if clicked {
                if let Some(context) = navigator_context {
                    let row = layout.file_navigator_context_action(
                        context.context_x,
                        context.context_y,
                        self.pointer_x,
                        self.pointer_y,
                        context.context_actions().len(),
                    );
                    if let Some(action) = row {
                        self.activate_file_navigator_context(action, context);
                    } else {
                        let _ = crate::runtime::with_runtime(|runtime| {
                            runtime
                                .file_navigator
                                .as_mut()
                                .map(|navigator| navigator.context_menu_open = false)
                        });
                    }
                    self.redraw();
                    return;
                }
            }
            if right_clicked && self.home_window_visible {
                if let Some(DesktopTarget::HomeSidebar(index))=self.desktop_target(layout) {
                    if index<9 || index==11 {
                        if let Ok(path)=crate::storage::navigator_location(self.current_user.0,self.current_session.0,index,None){
                            crate::runtime::with_runtime(|r|{if let Some(n)=r.file_navigator.as_mut(){
                                n.begin_location_edit();n.sidebar_editing=Some(index);n.editor_text=path;
                                n.editor_cursor=path.as_bytes().len();n.workplace_notice=0;
                                n.open_dialog(crate::runtime::object_navigation::FileNavigatorDialog::Location);
                            }});
                            self.redraw();return;
                        }
                    }
                }
                let target = self.desktop_target(layout);
                if matches!(
                    target,
                    Some(DesktopTarget::HomeItem(_)) | Some(DesktopTarget::HomeContent)
                ) {
                    let item = match target {
                        Some(DesktopTarget::HomeItem(index)) => Some(index),
                        _ => None,
                    };
                    let _ = crate::runtime::with_runtime(|runtime| {
                        runtime.file_navigator.as_mut().map(|navigator| {
                            navigator.open_context_menu(
                                self.pointer_x.min(800),
                                self.pointer_y.min(780),
                                item,
                            );
                        })
                    });
                    self.configure_file_navigator_context_handlers(item);
                    self.redraw();
                    return;
                }
            }
            if let Some(corner) = self.home_window_resizing {
                if left_button || released {
                    let resized = crate::ui::system_layout::resize_home_window(
                        self.home_window_x,
                        self.home_window_y,
                        self.home_window_width,
                        self.home_window_height,
                        corner,
                        self.pointer_x,
                        self.pointer_y,
                    );
                    self.home_window_x = resized.0;
                    self.home_window_y = resized.1;
                    self.home_window_width = resized.2;
                    self.home_window_height = resized.3;
                }
                if released {
                    self.home_window_resizing = None;
                    self.checkpoint_active_file_navigator();
                    let _ = self.checkpoint_desktop_layout();
                }
                self.present_continuous_motion(released);
                return;
            } else if let Some(item) = self.home_dragging_item {
                if (left_button || released) && crate::ui::desktop_drag::crossed_threshold(
                    [self.home_drag_origin_x,self.home_drag_origin_y], [self.pointer_x,self.pointer_y],
                    self.system.framebuffer_width,self.system.framebuffer_height)
                {
                    self.home_drag_moved = true;
                }
                let now = crate::ui::performance::monotonic_ns().unwrap_or(0) / 1_000_000;
                let position = if self.home_drag_from_desktop {
                    crate::ui::desktop_drag::anchored_position(self.desktop_item_positions[item],
                        [self.home_drag_origin_x, self.home_drag_origin_y], [self.pointer_x, self.pointer_y])
                } else { [self.pointer_x.clamp(35,950), self.pointer_y.clamp(90,880)] };
                if self.home_drag_moved && (left_button || released) {
                    crate::ui::desktop_drag::motion(item, position,
                        self.home_drag_from_desktop.then(|| self.desktop_item_positions[item]),
                        now, self.spatial.state.reduced_motion);
                    if left_button && self.trash_drag_source.is_some() {
                        let mut compass=crate::ui::drop_compass::current();
                        if compass.pending.is_none(){compass.arm(crate::ui::geometry::Point{x:self.pointer_x*self.system.framebuffer_width as i32/1000,y:self.pointer_y*self.system.framebuffer_height as i32/1000},now,true);crate::ui::drop_compass::publish(compass);}
                    }
                }
                if released {
                    let target = self.desktop_target(layout);
                    let width = self.system.framebuffer_width;
                    let height = self.system.framebuffer_height;
                    let point = crate::ui::geometry::Point{x:self.pointer_x*width as i32/1000,y:self.pointer_y*height as i32/1000};
                    let trash = target == Some(DesktopTarget::Dock(7)) || (target.is_none() &&
                        crate::ui::desktop_widgets::current().position_trash(crate::ui::desktop_polish::trash_rect(width,height,layout.scale()),width,height).contains(point));
                    if self.home_drag_moved && trash {
                        if let Some(source) = self.trash_drag_source.take() { self.move_drag_to_trash(&source.path[..source.length]); }
                    } else if self.home_drag_from_desktop {
                        if self.home_drag_moved {
                            self.desktop_item_positions[item] = position;
                        }
                    } else if !self.home_drag_moved {
                        if item == 7 && self.desktop_file_drag {
                            if let Some(file) = self.trash_drag_source { self.preview_file(&file.path[..file.length]); }
                        } else { self.open_file_navigator_selection(); }
                    } else if self.home_drag_moved {
                        match target {
                            Some(DesktopTarget::HomeSidebar(location)) if item == 6 => {
                                self.home_note_previous_location = self.home_note_location;
                                self.home_note_location = location;
                                self.home_previous_location = self.home_location;
                                self.home_location = location;
                                crate::output_text(b"[objects] notes.txt moved by drag and drop\n");
                            }
                            None if self.pointer_y > 55 && self.pointer_y < 900 => {
                                self.place_desktop_reference(item);
                            }
                            _ => {}
                        }
                    }
                    crate::ui::desktop_drag::finish(self.home_drag_from_desktop && self.home_drag_moved,
                        now, self.spatial.state.reduced_motion);
                    self.desktop_file_drag = false;
                    self.trash_drag_source = None;
                    self.home_dragging_item = None;
                    self.home_drag_from_desktop = false;
                    self.home_drag_moved = false;
                    let _ = self.checkpoint_desktop_layout();
                }
                self.present_continuous_motion(released);
                return;
            } else if self.home_window_dragging {
                if left_button {
                    (self.home_window_x,self.home_window_y)=crate::ui::system_layout::movable_window_position(
                        self.pointer_x-self.home_window_drag_offset_x,
                        self.pointer_y-self.home_window_drag_offset_y,
                        self.home_window_width,self.home_window_height);
                }
                if released {
                    self.home_window_dragging = false;
                    self.checkpoint_active_file_navigator();
                    let _ = self.checkpoint_desktop_layout();
                }
                self.present_continuous_motion(released);
                return;
            } else if clicked {
                let target = self.desktop_target(layout);
                if matches!(target,Some(DesktopTarget::HomeContent|DesktopTarget::HomeItem(_))) && self.start_navigator_rail(layout){return;}
                if target != Some(DesktopTarget::HomeTitle) {self.title_clicks.cancel();}
                if !matches!(
                    target,
                    Some(DesktopTarget::HomeMenu(_))
                        | Some(DesktopTarget::HomeMenuItem(_))
                        | Some(DesktopTarget::HomeDialogAction(_))
                ) {
                    let _ = crate::runtime::with_runtime(|runtime| {
                        runtime.file_navigator.as_mut().map(|navigator| {
                            if navigator.dialog_open.is_none() {
                                navigator.menu_open = None;
                            }
                        })
                    });
                }
                match target {
                    Some(DesktopTarget::HomeResize(corner)) => {
                        self.home_window_resizing = Some(corner);
                    }
                    Some(DesktopTarget::HomeTitle) => {
                        if self.title_double_click(0) {self.toggle_window_maximized(0);}
                        else if !self.home_window_maximized {
                            self.home_window_dragging = true;
                            self.home_window_drag_offset_x = self.pointer_x - self.home_window_x;
                            self.home_window_drag_offset_y = self.pointer_y - self.home_window_y;
                        }
                    }
                    Some(DesktopTarget::HomeControl(0)) => {
                        self.checkpoint_active_file_navigator();
                        let next = crate::runtime::with_runtime(|runtime| {
                            runtime.file_navigators.minimize_active()
                        })
                        .flatten();
                        if let Some(next) = next {
                            let index = crate::runtime::with_runtime(|runtime| {
                                runtime.file_navigators.active_index()
                            })
                            .flatten();
                            if let Some(index) = index {
                                let _ = self.load_file_navigator_window(index);
                            }
                            self.home_window_visible = next.visible;
                        } else {
                            self.home_window_visible = false;
                        }
                        let _ = self.checkpoint_desktop_layout();
                    }
                    Some(DesktopTarget::HomeControl(2)) => {
                        self.checkpoint_active_file_navigator();
                        let next = crate::runtime::with_runtime(|runtime| {
                            runtime.file_navigators.close_active()
                        })
                        .flatten();
                        if let Some(next) = next {
                            let index = crate::runtime::with_runtime(|runtime| {
                                runtime.file_navigators.active_index()
                            })
                            .flatten();
                            if let Some(index) = index {
                                let _ = self.load_file_navigator_window(index);
                            }
                            self.home_window_visible = next.visible;
                        } else {
                            self.home_window_visible = false;
                            self.home_selected_item = None;
                        }
                        let _ = self.checkpoint_desktop_layout();
                    }
                    Some(DesktopTarget::HomeControl(1)) => {
                        if self.home_window_maximized {
                            self.home_window_x = self.home_window_restore_x;
                            self.home_window_y = self.home_window_restore_y;
                            self.home_window_width = self.home_window_restore_width;
                            self.home_window_height = self.home_window_restore_height;
                        } else {
                            self.home_window_restore_x = self.home_window_x;
                            self.home_window_restore_y = self.home_window_y;
                            self.home_window_restore_width = self.home_window_width;
                            self.home_window_restore_height = self.home_window_height;
                        }
                        self.home_window_maximized = !self.home_window_maximized;
                        let _ = self.checkpoint_desktop_layout();
                    }
                    Some(DesktopTarget::HomeMenu(menu)) => {
                        if let Some(menu) =
                            crate::runtime::object_navigation::FileNavigatorMenu::from_index(menu)
                        {
                            let _ = crate::runtime::with_runtime(|runtime| {
                                runtime
                                    .file_navigator
                                    .as_mut()
                                    .map(|navigator| navigator.open_menu(menu))
                            });
                        }
                    }
                    Some(DesktopTarget::HomeMenuItem(item)) => {
                        let menu = crate::runtime::with_runtime(|runtime| {
                            runtime
                                .file_navigator
                                .and_then(|navigator| navigator.menu_open)
                        })
                        .flatten();
                        if let Some(menu) = menu {
                            self.activate_file_navigator_menu(menu, item);
                        }
                    }
                    Some(DesktopTarget::HomeDialogAction(action)) => {
                        self.activate_file_navigator_dialog(action);
                    }
                    Some(DesktopTarget::HomeToolbar(action)) => {
                        let _ = crate::runtime::with_runtime(|runtime| {
                            let Some(navigator) = runtime.file_navigator.as_mut() else {
                                return;
                            };
                            match action {
                                0 => {
                                    let _ = navigator.back();
                                }
                                1 => {
                                    let _ = navigator.forward();
                                }
                                2 => {
                                    if let Ok(parent) =
                                        crate::runtime::object_navigation::parent_path(
                                            navigator.active_namespace_ref.as_bytes(),
                                        )
                                    {
                                        let _ = navigator.navigate(parent.as_bytes());
                                    }
                                }
                                3 => {
                                    navigator.view_mode =
                                        crate::runtime::object_navigation::ViewMode::List
                                }
                                4 => {
                                    navigator.view_mode =
                                        crate::runtime::object_navigation::ViewMode::Grid
                                }
                                _ => {}
                            }
                        });
                        self.home_selected_item = None;
                    }
                    Some(DesktopTarget::HomeLocation) => {
                        let (left, top, width, _) = layout.home_window_geometry_sized(
                            self.home_window_x,
                            self.home_window_y,
                            self.home_window_width,
                            self.home_window_height,
                            self.home_window_maximized,
                        );
                        let scale = layout.scale();
                        let field = crate::ui::geometry::Rect {
                            x: (left + 100 * scale) as i32,
                            y: (top + crate::ui::system_layout::NAVIGATOR_TOOL_Y * scale + 5 * scale) as i32,
                            width: width.saturating_sub(250 * scale) as u32,
                            height: (28 * scale) as u32,
                        };
                        let length = crate::runtime::with_runtime(|runtime| {
                            runtime
                                .file_navigator
                                .map(|navigator| navigator.active_namespace_ref.as_bytes().len())
                        })
                        .flatten()
                        .unwrap_or(0);
                        let cursor = self.clicked_caret_index(field, 14 * scale, length);
                        let _ = crate::runtime::with_runtime(|runtime| {
                            runtime.file_navigator.as_mut().map(|navigator| {
                                navigator.begin_location_edit();
                                navigator.editor_cursor = cursor;
                            })
                        });
                    }
                    Some(DesktopTarget::HomeSidebar(location)) => {
                        self.home_previous_location = self.home_location;
                        self.home_location = location;
                        let Ok(destination)=crate::storage::navigator_location(self.current_user.0,self.current_session.0,location,None) else{return;};
                        let path=destination.as_bytes();
                        let _ = crate::runtime::with_runtime(|runtime| {
                            runtime
                                .file_navigator
                                .as_mut()
                                .map(|navigator| navigator.navigate(path))
                        });
                        self.home_selected_item = None;
                    }
                    Some(DesktopTarget::HomeItem(item)) => {
                        self.home_selected_item = Some(item);
                        let _ = crate::runtime::with_runtime(|runtime| {
                            runtime.file_navigator.as_mut().map(|navigator| {
                                navigator.selected_index = item as u16;
                                navigator.context_menu_open = false;
                            })
                        });
                        self.desktop_file_drag = false;
                        self.trash_drag_source = crate::runtime::with_runtime(|r|r.file_navigator).flatten()
                            .and_then(|n|navigator_child_nth(n.active_namespace_ref.as_bytes(),item))
                            .map(|entry|crate::ui::file_preview::DesktopFile::from_path(&entry.path[..entry.path_len as usize]));
                        let source = self.trash_drag_source.unwrap_or(crate::ui::file_preview::EMPTY_FILE);
                        crate::ui::desktop_drag::set_name(crate::runtime::object_navigation::namespace_basename(&source.path[..source.length]));
                        self.home_dragging_item = Some(item);
                        self.home_drag_from_desktop = false;
                        self.home_drag_origin_x = self.pointer_x;
                        self.home_drag_origin_y = self.pointer_y;
                        self.home_drag_moved = false;
                    }
                    Some(DesktopTarget::InfinityMenu) => {
                        self.open_shell_menu(0);
                    }
                    Some(DesktopTarget::TopMenu(menu)) => self.open_shell_menu(menu),
                    Some(DesktopTarget::Status(item)) => self.activate_status_item(item),
                    Some(DesktopTarget::Dock(index)) => {
                        if let Some(entry)=crate::ui::app_launcher::shortcuts::current().pinned(index) {
                            self.activate_launcher_action(entry.action);
                            self.redraw();
                            return;
                        }
                        match DESKTOP_DOCK_ENTRIES.get(index).map(|entry| entry.action) {
                            Some(DockAction::Launcher) => self.open_app_launcher(),
                            Some(DockAction::Files) => {
                                let restored = crate::runtime::with_runtime(|runtime| {
                                    runtime.file_navigators.restore_minimized()
                                })
                                .flatten();
                                if let Some(index) = restored {
                                    let _ = self.load_file_navigator_window(index);
                                } else {
                                    let _ = self.open_file_navigator_window(b"/home/default");
                                }
                            }
                            Some(DockAction::Settings) => self.open_settings(0),
                            Some(DockAction::About) => self.open_settings(9),
                            Some(DockAction::AiVoice) => self.open_settings(3),
                            Some(DockAction::Appearance) => self.open_settings(1),
                            Some(DockAction::SpatialDesktop) => {
                                self.spatial_open();
                                return;
                            }
                            Some(DockAction::Trash) => self.open_personal_trash(0),
                            None => {}
                        }
                    }
                    Some(DesktopTarget::HomeContent) => {
                        self.home_selected_item = None;
                        let _ = crate::runtime::with_runtime(|runtime| {
                            runtime.file_navigator.as_mut().map(|navigator| {
                                navigator.selected_index =
                                    crate::runtime::object_navigation::FILE_NAVIGATOR_NO_SELECTION;
                                navigator.context_menu_open = false;
                            })
                        });
                    }
                    None => {
                        if let Some(item) = self.desktop_item_at_pointer() {
                            self.desktop_file_drag = false;
                            self.trash_drag_source = crate::storage::provision_user_home(self.current_user.0).ok().and_then(|h|Self::desktop_reference_paths(h,item)).map(|(_,path)|crate::ui::file_preview::DesktopFile::from_path(path.as_bytes()));
                            let source = self.trash_drag_source.unwrap_or(crate::ui::file_preview::EMPTY_FILE);
                            crate::ui::desktop_drag::set_name(crate::runtime::object_navigation::namespace_basename(&source.path[..source.length]));
                            self.home_dragging_item = Some(item);
                            self.home_drag_from_desktop = true;
                            self.home_drag_origin_x = self.pointer_x;
                            self.home_drag_origin_y = self.pointer_y;
                            self.home_drag_moved = false;
                            if self.trash_drag_source.is_some() { self.arm_file_compass(); }
                        }
                    }
                    _ => {}
                }
            }
        } else if self.mode == ConsoleMode::AppLauncher {
            let visible = launcher_visible_count(&self.command[..self.command_length]);
            let geometry = layout.app_launcher_geometry();
            let scroll = layout.app_launcher_scroll_geometry(visible);
            let target = layout.app_launcher_target(self.pointer_x, self.pointer_y, visible);
            let presentation = crate::ui::app_launcher::launcher_presentation();
            if let Some(source) = presentation.drag_source {
                if left_button || released {
                    crate::ui::app_launcher::launcher_update_drag(match target {
                        AppLauncherTarget::App(index)=>Some(index), _=>None,
                    },self.pointer_x,self.pointer_y);
                }
                let presentation=crate::ui::app_launcher::launcher_presentation();
                if released && presentation.drag_moved {
                    if let Some(entry)=crate::ui::app_launcher::launcher_visible_entry(&self.command[..self.command_length],source) {
                        if self.pin_at_pointer(entry) {return;}
                    }
                }
                #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
                if (left_button || released) && presentation.drag_moved && target==AppLauncherTarget::Dismiss {
                    if let Some(id)=crate::ui::app_launcher::launcher_visible_app_id(&self.command[..self.command_length],source) {
                        let mut shortcuts=crate::ui::app_launcher::shortcuts::current();
                        shortcuts.begin(id as usize,self.pointer_x,self.pointer_y,true);
                        crate::ui::app_launcher::shortcuts::publish(shortcuts);
                        crate::ui::app_launcher::shortcuts::cancel_launcher_drag();
                        self.mode=ConsoleMode::Desktop;
                        self.reset_input();
                        if released {self.app_shortcuts_pointer(false,true);}
                        self.redraw();return;
                    }
                }
                if left_button {
                    let pointer_y = self.system.framebuffer_height as i32 * self.pointer_y / 1000;
                    let edge = (28 * layout.scale()) as i32;
                    if pointer_y < geometry.grid_viewport.y.saturating_add(edge) {
                        let _ = crate::ui::app_launcher::launcher_scroll_by(
                            -(12 * layout.scale() as i32),
                            scroll.maximum_scroll,
                        );
                    } else if pointer_y > geometry.grid_viewport.bottom().saturating_sub(edge) {
                        let _ = crate::ui::app_launcher::launcher_scroll_by(
                            12 * layout.scale() as i32,
                            scroll.maximum_scroll,
                        );
                    }
                    let drag_target = match target {
                        AppLauncherTarget::App(index) => Some(index),
                        _ => None,
                    };
                    let _ = crate::ui::app_launcher::launcher_update_drag(
                        drag_target,
                        self.pointer_x,
                        self.pointer_y,
                    );
                }
                if released {
                    match crate::ui::app_launcher::launcher_finish_drag(
                        &self.command[..self.command_length],
                    ) {
                        crate::ui::app_launcher::LauncherRelease::Activate(index) => {
                            self.system_focus = index + 1;
                            self.activate_launcher_focus();
                        }
                        crate::ui::app_launcher::LauncherRelease::Reordered => {
                            self.system_focus = source.min(visible.saturating_sub(1)) + 1;
                            #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
                            self.save_app_shortcuts();
                        }
                        crate::ui::app_launcher::LauncherRelease::None => {}
                    }
                }
                self.present_continuous_motion(released);
                return;
            }
            if self.launcher_scroll_dragging {
                if left_button || released {
                    let pointer_y = self.system.framebuffer_height as i32 * self.pointer_y / 1000;
                    let track_top = geometry.scrollbar_track.y;
                    let travel = geometry
                        .scrollbar_track
                        .height
                        .saturating_sub(scroll.thumb.height)
                        as usize;
                    let thumb_top = pointer_y
                        .saturating_sub(self.launcher_scroll_grab_offset)
                        .saturating_sub(track_top)
                        .clamp(0, travel.min(i32::MAX as usize) as i32)
                        as usize;
                    let offset = if travel == 0 {
                        0
                    } else {
                        thumb_top.saturating_mul(scroll.maximum_scroll) / travel
                    };
                    let _ =
                        crate::ui::app_launcher::launcher_scroll_to(offset, scroll.maximum_scroll);
                }
                if released {
                    self.launcher_scroll_dragging = false;
                }
                self.present_continuous_motion(released);
                return;
            }
            match target {
                AppLauncherTarget::Search => {
                    self.system_focus = 0;
                    if clicked {
                        let field = layout.app_launcher_geometry().search;
                        self.command_cursor = self.clicked_caret_index(
                            field,
                            50 * layout.scale(),
                            self.command_length,
                        );
                    }
                }
                AppLauncherTarget::App(index) => {
                    self.system_focus = index + 1;
                    if clicked {
                        crate::ui::app_launcher::launcher_begin_drag(
                            index,
                            self.pointer_x,
                            self.pointer_y,
                        );
                    }
                }
                AppLauncherTarget::Close
                | AppLauncherTarget::DockToggle
                | AppLauncherTarget::Dismiss
                    if clicked =>
                {
                    self.close_app_launcher();
                }
                AppLauncherTarget::ScrollbarThumb if clicked => {
                    let pointer_y = self.system.framebuffer_height as i32 * self.pointer_y / 1000;
                    self.launcher_scroll_grab_offset = pointer_y.saturating_sub(scroll.thumb.y);
                    self.launcher_scroll_dragging = true;
                }
                AppLauncherTarget::ScrollbarTrack if clicked => {
                    self.launcher_scroll_grab_offset = scroll.thumb.height as i32 / 2;
                    self.launcher_scroll_dragging = true;
                    let pointer_y = self.system.framebuffer_height as i32 * self.pointer_y / 1000;
                    let travel = geometry
                        .scrollbar_track
                        .height
                        .saturating_sub(scroll.thumb.height)
                        as usize;
                    let thumb_top = pointer_y
                        .saturating_sub(geometry.scrollbar_track.y)
                        .saturating_sub(scroll.thumb.height as i32 / 2)
                        .clamp(0, travel.min(i32::MAX as usize) as i32)
                        as usize;
                    let offset = if travel == 0 {
                        0
                    } else {
                        thumb_top.saturating_mul(scroll.maximum_scroll) / travel
                    };
                    let _ =
                        crate::ui::app_launcher::launcher_scroll_to(offset, scroll.maximum_scroll);
                }
                AppLauncherTarget::Panel
                | AppLauncherTarget::ScrollbarThumb
                | AppLauncherTarget::ScrollbarTrack
                | AppLauncherTarget::Close
                | AppLauncherTarget::DockToggle
                | AppLauncherTarget::Dismiss => {}
            }
        } else if self.mode == ConsoleMode::SystemMenu {
            if !clicked && self.shell_menu<17 {
                let hovered=match self.desktop_target(layout) {
                    Some(DesktopTarget::InfinityMenu)=>Some(0),
                    Some(DesktopTarget::TopMenu(menu))=>Some(menu),
                    Some(DesktopTarget::Status(item))=>Some(8+item.min(7)),_=>None};
                if let Some(menu)=hovered {
                    if menu!=self.shell_menu && !(menu==15 && self.shell_menu==16) {self.open_shell_menu(menu);self.redraw();return;}
                }
            }
            if clicked {
                match self.desktop_target(layout) {
                    Some(DesktopTarget::InfinityMenu) => {
                        if self.shell_menu==0 {self.close_shell_menu();} else {self.open_shell_menu(0);}
                        self.redraw();
                        return;
                    }
                    Some(DesktopTarget::TopMenu(menu)) => {
                        if self.shell_menu==menu {self.close_shell_menu();} else {self.open_shell_menu(menu);}
                        self.redraw();
                        return;
                    }
                    Some(DesktopTarget::Status(item)) => {
                        self.activate_status_item(item);
                        self.redraw();
                        return;
                    }
                    _ => {}
                }
            }
            if self.authored_menu_pointer(clicked){self.redraw();return;}
            match layout.system_menu_target(self.shell_menu, self.pointer_x, self.pointer_y) {
                SystemMenuTarget::Item(index) => {
                    self.system_focus = index;
                    if clicked {
                        self.input_shell(ConsoleKey::Enter);
                    }
                }
                SystemMenuTarget::Dismiss if clicked => self.close_shell_menu(),
                SystemMenuTarget::Dismiss => {}
            }
        } else if self.mode == ConsoleMode::Settings {
            if self.accounts_pointer(layout, clicked) {
                if clicked { self.redraw(); }
                return;
            }
            if self.settings_font_pointer(layout, clicked) {
                self.redraw();
                return;
            }
            if self.settings_personalization_pointer(layout, clicked, released, left_button) {
                self.present_continuous_motion(released);
                return;
            }
            if self.settings_timeout_dragging {
                if left_button {
                    let value = layout.settings_slider_drag_value_for_section(
                        self.pointer_x,
                        self.settings_window,
                        3,
                        crate::runtime::identity::MAX_NO_ACTIVITY_TIMEOUT_MINUTES - 1,
                        4,
                    );
                    self.preview_user_no_activity_timeout(value.saturating_add(1));
                }
                if released {
                    self.settings_timeout_dragging = false;
                    self.commit_user_no_activity_timeout();
                }
                self.present_continuous_motion(released);
                return;
            } else if let Some(row) = self.settings_effect_dragging {
                if left_button {
                    let maximum = if row == 4 { 15 } else { 8 };
                    let value = layout.settings_slider_drag_value_for_section(
                        self.pointer_x,
                        self.settings_window,
                        row,
                        maximum,
                        1,
                    );
                    self.preview_background_effect(
                        row,
                        if row == 4 { 40 + value * 4 } else { value },
                    );
                }
                if released {
                    self.settings_effect_dragging = None;
                    self.commit_background_effects();
                }
                self.present_continuous_motion(released);
                return;
            } else if self.system_focus == 4 && left_button && clicked {
                if let Some(value) = layout.settings_slider_target_for_section(
                    self.pointer_x,
                    self.pointer_y,
                    self.settings_window,
                    3,
                    crate::runtime::identity::MAX_NO_ACTIVITY_TIMEOUT_MINUTES - 1,
                    4,
                ) {
                    self.settings_timeout_dragging = true;
                    self.preview_user_no_activity_timeout(value.saturating_add(1));
                    self.redraw();
                    return;
                }
            } else if self.settings_scroll_dragging {
                if left_button || released {
                    let offset = layout.settings_scroll_offset_for_thumb_in_section(
                        self.pointer_y,
                        self.settings_window,
                        self.settings_scroll_grab_offset,
                        self.system_focus,
                    );
                    self.settings_window.scroll_offset = offset;
                    self.settings_scroll_target = offset;
                }
                if released {
                    self.settings_scroll_dragging = false;
                }
                self.present_continuous_motion(released);
                return;
            } else if let Some(corner) = self.settings_window_resizing {
                if left_button || released {
                    let resized = crate::ui::system_layout::resize_native_window(
                        self.settings_window.x,
                        self.settings_window.y,
                        self.settings_window.width,
                        self.settings_window.height,
                        corner,
                        self.pointer_x,
                        self.pointer_y,
                        600,
                        420,
                    );
                    self.settings_window.x = resized.0;
                    self.settings_window.y = resized.1;
                    self.settings_window.width = resized.2;
                    self.settings_window.height = resized.3;
                }
                if released {
                    self.settings_window_resizing = None;
                    let _ = self.checkpoint_desktop_layout();
                }
                self.present_continuous_motion(released);
                return;
            } else if self.settings_window_dragging {
                if left_button {
                    (self.settings_window.x,self.settings_window.y)=crate::ui::system_layout::movable_window_position(
                        self.pointer_x-self.settings_window_drag_offset_x,
                        self.pointer_y-self.settings_window_drag_offset_y,
                        self.settings_window.width,self.settings_window.height);
                }
                if released {
                    self.settings_window_dragging = false;
                    let _ = self.checkpoint_desktop_layout();
                }
                self.present_continuous_motion(released);
                return;
            } else if self.system_focus == 1 && left_button {
                if clicked {
                    if let Some(row) = self
                        .settings_window
                        .expanded_row
                        .filter(|row| matches!(row, 4 | 5))
                    {
                        let maximum = if row == 4 { 15 } else { 8 };
                        if let Some(value) = layout.settings_slider_target_for_section(
                            self.pointer_x,
                            self.pointer_y,
                            self.settings_window,
                            row,
                            maximum,
                            1,
                        ) {
                            self.settings_effect_dragging = Some(row);
                            self.preview_background_effect(
                                row,
                                if row == 4 { 40 + value * 4 } else { value },
                            );
                            self.redraw();
                            return;
                        }
                    }
                }
                if let Some(target) = layout.settings_primary_target(
                    self.pointer_x,
                    self.pointer_y,
                    self.settings_window,
                ) {
                    self.adjust_primary(target);
                    self.present_continuous_motion(false);
                    return;
                }
                if let Some(target) = layout.settings_accent_target(
                    self.pointer_x,
                    self.pointer_y,
                    self.settings_window,
                ) {
                    self.adjust_accent(target);
                    self.present_continuous_motion(false);
                    return;
                }
            }
            if released && self.settings_primary_dirty {
                self.commit_primary();
                self.redraw();
                return;
            }
            if released && self.settings_accent_dirty {
                self.commit_accent();
                self.redraw();
                return;
            }
            if clicked && self.system_focus == 1 {
                if let Some(theme) = layout.settings_icon_theme_target(
                    self.pointer_x,
                    self.pointer_y,
                    self.settings_window,
                ) {
                    self.select_icon_theme(theme);
                    self.redraw();
                    return;
                }
            }
            if clicked && self.system_focus == 6 {
                if let Some(target) = layout.network_settings_target(
                    self.pointer_x,
                    self.pointer_y,
                    self.settings_window,
                ) {
                    match target {
                        NetworkSettingsTarget::Page(index) => {
                            self.settings_window.expanded_row = Some(index.min(6));
                            self.settings_window.scroll_offset = 0;
                            self.settings_scroll_target = 0;
                            self.settings_window.control_focus = 0;
                            self.settings_editing = false;
                            self.reset_input();
                        }
                        NetworkSettingsTarget::Control(index) => {
                            self.activate_network_control(index)
                        }
                    }
                    self.redraw();
                    return;
                }
            }
            if clicked {
                if let Some(row)=self.settings_window.expanded_row {
                    let count=crate::ui::controls::choices::count(self.system_focus,row);
                    if count>0 {
                        let point=layout.point(self.pointer_x,self.pointer_y);
                        if layout.settings_window_geometry_for_section(self.settings_window,self.system_focus).viewport.contains(point) {
                            if let Some(index)=(0..count).find(|&i|layout.settings_choice_item(self.settings_window,self.system_focus,row,i).contains(point)){
                                self.commit_settings_choice(row,index);
                                self.redraw();
                                return;
                            }
                        }
                        let target=layout.settings_target_for_section(self.pointer_x,self.pointer_y,self.settings_window,self.system_focus);
                        if !matches!(target,Some(SettingsTarget::ScrollThumb | SettingsTarget::ScrollPage(_))) {
                            self.dismiss_settings_choices();
                            self.redraw();
                            return;
                        }
                    }
                }
            }
            if clicked && self.system_focus == 7 {
                if let Some(target) = layout.node_settings_target(
                    self.pointer_x,
                    self.pointer_y,
                    self.settings_window,
                ) {
                    match target {
                        NetworkSettingsTarget::Page(index) => {
                            self.settings_window.expanded_row = Some(index.min(4));
                            self.cancel_node_pairing_input();
                            self.settings_window.scroll_offset = 0;
                            self.settings_scroll_target = 0;
                            self.settings_window.control_focus = 0;
                        }
                        NetworkSettingsTarget::Control(index) => self.activate_node_control(index),
                    }
                    self.redraw();
                    return;
                }
            }
            if let Some(target) = layout.settings_target_for_section(
                self.pointer_x,
                self.pointer_y,
                self.settings_window,
                self.system_focus,
            ) {
                match target {
                    SettingsTarget::WorldShiftHero if clicked => {
                        self.worldshift_open();
                        return;
                    }
                    SettingsTarget::Section(index) if clicked => {
                        self.accounts_cancel();
                        self.cancel_node_pairing_input();
                        self.system_focus = index;
                        self.settings_window.row_count = if matches!(index, 1 | 6 | 7 | 8 | 10) {
                            8
                        } else if index == 3 {
                            8
                        } else if index == 5 { 6 } else {
                            5
                        };
                        self.settings_editing = false;
                        self.settings_window.expanded_row = matches!(index, 6 | 7).then_some(0);
                        self.settings_window.scroll_offset = 0;
                        self.settings_scroll_target = 0;
                        self.settings_window.control_focus = 0;
                        self.reset_input();
                    }
                    SettingsTarget::ContentRow(row)
                        if clicked && !matches!(self.system_focus, 6 | 7) =>
                    {
                        self.settings_window.control_focus=crate::ui::controls::SETTINGS_ROW_FOCUS+row;
                        self.activate_settings_row_control(row);
                    }
                    SettingsTarget::SaveMachineName => {if clicked {self.save_machine_name();}},
                    SettingsTarget::ExpandedAction if clicked => {
                        if let Some(row) = self.settings_window.expanded_row {
                            self.activate_settings_content_row(row);
                        }
                    }
                    SettingsTarget::ScrollPage(_) if clicked => {
                        let geometry = layout.settings_window_geometry_for_section(
                            self.settings_window,
                            self.system_focus,
                        );
                        self.settings_scroll_grab_offset =
                            geometry.scrollbar_thumb.height as i32 / 2;
                        self.settings_window.scroll_offset = layout
                            .settings_scroll_offset_for_thumb_in_section(
                                self.pointer_y,
                                self.settings_window,
                                self.settings_scroll_grab_offset,
                                self.system_focus,
                            );
                        self.settings_scroll_target = self.settings_window.scroll_offset;
                        self.settings_scroll_dragging = true;
                    }
                    SettingsTarget::ScrollThumb if clicked => {
                        let geometry = layout.settings_window_geometry_for_section(
                            self.settings_window,
                            self.system_focus,
                        );
                        let pointer_y =
                            self.system.framebuffer_height as i32 * self.pointer_y / 1000;
                        self.settings_scroll_grab_offset =
                            pointer_y.saturating_sub(geometry.scrollbar_thumb.y);
                        self.settings_scroll_dragging = true;
                    }
                    SettingsTarget::Title if clicked => {
                        if self.title_double_click(4) {self.toggle_window_maximized(4);}
                        else if !self.settings_window.maximized {
                            self.settings_window_dragging = true;
                            self.settings_window_drag_offset_x = self.pointer_x - self.settings_window.x;
                            self.settings_window_drag_offset_y = self.pointer_y - self.settings_window.y;
                        }
                    }
                    SettingsTarget::Resize(corner)
                        if clicked && !self.settings_window.maximized =>
                    {
                        self.settings_window_resizing = Some(corner)
                    }
                    SettingsTarget::WindowControl(control @ (0 | 2)) if clicked => {
                        crate::ui::app_launcher::minimized_shelf::set(crate::ui::app_launcher::minimized_shelf::SETTINGS, control == 0);
                        if control==2{self.end_surface_task(crate::runtime::task_manager::IMAGE_SETTINGS);}
                        self.settings_open=false;
                        self.enter_desktop();
                        let _ = self.checkpoint_desktop_layout();
                    }
                    SettingsTarget::WindowControl(1) if clicked => {
                        self.settings_window.maximized = !self.settings_window.maximized;
                        let _ = self.checkpoint_desktop_layout();
                    }
                    SettingsTarget::Section(_)
                    | SettingsTarget::WorldShiftHero
                    | SettingsTarget::ContentRow(_)
                    | SettingsTarget::ExpandedAction
                    | SettingsTarget::ScrollPage(_)
                    | SettingsTarget::ScrollThumb
                    | SettingsTarget::Title
                    | SettingsTarget::Resize(_)
                    | SettingsTarget::WindowControl(_) => {}
                }
            }
        }
        if matches!(self.mode,ConsoleMode::Onboarding|ConsoleMode::Authentication|ConsoleMode::Locked)
            && !clicked && !right_clicked && !released && previous_system_focus==self.system_focus {
            crate::bootstrap::system_ui_cursor(self.pointer_x,self.pointer_y);
        } else if buttons == 0
            && !released
            && !clicked
            && !right_clicked
            && matches!(self.mode, ConsoleMode::Desktop | ConsoleMode::Settings)
        {
            self.publish_text_input_presentation();
            if desktop_polish_changed && !window_controls_changed {
                self.redraw();
            } else {
                crate::bootstrap::system_ui_cursor(self.pointer_x, self.pointer_y);
            }
        } else {
            self.redraw();
        }
    }

    // ------------------------=
    // FUNC: boot_pointer
    // DESC: Routes startup and installer input before inspecting any desktop windows or widgets.
    // ------------------=
    fn boot_pointer(&mut self, clicked: bool) {
        if self.mode == ConsoleMode::Startup && clicked {
            if (180..=820).contains(&self.pointer_x) && (710..=758).contains(&self.pointer_y) {
                crate::output_text(b"[mouse] Installer selected\n");
                self.show_installer();
            } else if (180..=820).contains(&self.pointer_x) && (760..=808).contains(&self.pointer_y)
            {
                crate::output_text(b"[mouse] Repair selected\n");
                self.enter_repair();
            } else if (180..=820).contains(&self.pointer_x) && (810..=858).contains(&self.pointer_y)
            {
                crate::output_text(b"[mouse] Console selected\n");
                self.enter_console();
            }
        } else if self.mode == ConsoleMode::Installer {
            if self.installer_step==InstallerStep::DateTime && clicked {
                use crate::ui::installer_layout::{installer_date_time_target,InstallerDateTimeTarget};
                match installer_date_time_target(self.pointer_x,self.pointer_y,self.system.framebuffer_width,self.system.framebuffer_height) {
                    Some(InstallerDateTimeTarget::Field{focus,part,adjustment})=>{
                        self.installer_focus=focus;
                        if let Some(part)=part {self.installer_date_time_part=part;}
                        if adjustment!=0 {
                            if focus==4 {self.adjust_installer_time_zone(adjustment<0);}
                            else {self.adjust_installer_date_time(adjustment<0);}
                        }
                    },
                    Some(InstallerDateTimeTarget::Map{longitude})=>{
                        self.installer_focus=4;
                        self.select_installer_time_zone_from_map(i32::from(longitude));
                    },
                    None=>{},
                }
            }
            let popup = self.installer_step == InstallerStep::Confirm && !crate::ui::installer_layout::authored_confirmation();
            let confirmation_target = if popup {
                crate::ui::installer_layout::installer_confirmation_target(
                    self.pointer_x,
                    self.pointer_y,
                )
            } else {
                None
            };
            let navigation_target=crate::ui::installer_layout::installer_navigation_target(
                self.installer_screen(),self.pointer_x,self.pointer_y);
            let over_back = self.installer_has_back()
                && if popup {
                    confirmation_target
                        == Some(crate::ui::installer_layout::InstallerConfirmationTarget::Cancel)
                } else {
                    navigation_target==Some(0)
                };
            let over_primary = self.installer_has_primary()
                && if popup {
                    confirmation_target
                        == Some(crate::ui::installer_layout::InstallerConfirmationTarget::Install)
                } else {
                    navigation_target==Some(1)
                };
            if over_back {
                self.installer_focus = 0;
            }
            if over_primary {
                self.installer_focus = 1;
            }
            // Match the startup selector's press-edge activation: firmware
            // pointer capture can consume release packets. Paint the depressed
            // state first; held motion and the later release cannot activate
            // another step because neither is a new press edge.
            if clicked && (over_back || over_primary) {
                self.redraw();
                crate::output_text(if over_back {
                    b"[installer] mouse=back\n"
                } else {
                    b"[installer] mouse=primary\n"
                });
                self.activate_installer_focus();
            }
        }
    }

    // ------------------------=
    // FUNC: pointer_absolute
    // DESC: Handles pointer absolute input or state transitions.
    // ------------------=
    fn pointer_absolute(&mut self, x: i32, y: i32, buttons: u8) {
        if self.authentication_success.active() {
            return;
        }
        if matches!(self.mode, ConsoleMode::Console | ConsoleMode::Repair) {
            return;
        }
        let next_x = x.clamp(0, 1000);
        let next_y = y.clamp(0, 1000);
        let normalized_buttons = crate::ui::input_preferences::current().buttons(buttons);
        if !crate::drivers::input::pointer::absolute_pointer_state_changed(
            self.pointer_x,
            self.pointer_y,
            self.pointer_buttons,
            next_x,
            next_y,
            normalized_buttons,
        ) {
            return;
        }
        self.session_idle.note_activity();
        crate::bootstrap::note_pointer_activity();
        let previous_position = (self.pointer_x, self.pointer_y);
        self.pointer_x = next_x;
        self.pointer_y = next_y;
        self.pointer_interaction(buttons, previous_position);
    }

    // ------------------------=
    // FUNC: input_console
    // DESC: Handles input console input or state transitions.
    // ------------------=
    fn input_console(&mut self, key: ConsoleKey) {
        if self.terminal_edit_key(key) || self.command_terminal_key(key) || self.pager_key(key) {return;}
        if self.account_password_input(key) { return; }
        if self.mode==ConsoleMode::Desktop&&self.desktop_app==DesktopAppKind::CommandWindow&&crate::ui::installer_template::navigation::scene()!=0 {
            if matches!(key,ConsoleKey::Escape){self.close_desktop_app();}
            return;
        }
        #[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
        if python_commands::input(self,key){return;}
        #[cfg(all(feature="native-compiler",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
        if compiler_commands::input(self,key) {return;}
        if self.workplace_console_key(key) {return;}
        if self.edit_input(key) {
            return;
        }
        match key {
            ConsoleKey::Escape => {
                if self.current_session.is_zero() {
                    self.show_startup();
                } else {
                    self.enter_desktop();
                }
            }
            ConsoleKey::Enter => self.execute_input(),
            _ => {}
        }
    }

    // ------------------------=
    // FUNC: execute_input
    // DESC: Executes one shared command and separates its completed output from the next prompt.
    // ------------------=
    fn execute_input(&mut self) {
        let submitted = self.command_length != 0;
        self.execute_input_inner();
        if submitted && !self.log_reader.active { self.output.finish_command(); }
    }

    // ------------------------=
    // FUNC: execute_input_inner
    // DESC: Routes local and authenticated remote input through the same native command implementations.
    // ------------------=
    fn execute_input_inner(&mut self) {
        self.publish_command_terminal();
        let _terminal_capture=crate::ui::command_terminal::Capture::new(self.command_terminal_visible());
        if self.command_terminal_visible() && !self.ssh_terminal.active && self.workplace_authorized(false)
            && self.command[..self.command_length].trim_ascii().eq_ignore_ascii_case(b"disk") {
            self.disk_open(); self.reset_input(); return;
        }
        if self.command_terminal_visible() && !self.ssh_terminal.active && self.command[..self.command_length].trim_ascii().eq_ignore_ascii_case(b"top") {
            crate::ui::command_terminal::mutate(|s|{s.monitor=true;s.monitor_row=0;s.changed();});self.reset_input();return;
        }
        if self.command_terminal_visible() && !self.ssh_terminal.active && self.command[..self.command_length].trim_ascii().eq_ignore_ascii_case(b"help") {
            crate::ui::command_terminal::mutate(|s|{s.open_help();});self.reset_input();return;
        }
        if self.command_terminal_visible() && self.command[..self.command_length]==*b"clear" {crate::ui::command_terminal::mutate(|s|s.clear());self.output.clear();self.reset_input();return;}
        if self.command_length == 0 {
            return;
        }
        let command = self.command;
        let length = self.command_length;
        let private=self.command_history.private() || infinity_enterprise_core::sensitive(&command[..length]) || console_accounts_cli::sensitive_command(&command[..length]);
        if !private && self.output.remote.is_none() {self.output.write_segments(&[self.prompt(), &command[..length]]);}
        if !private && self.workplace_authorized(false) {self.command_history.record(&command[..length]);}
        if self.shell_environment(&command[..length]) {self.reset_input();return;}
        if matches!(command_word(&command[..length],0),Some(b"cat"|b"tail")) {self.log_command(&command[..length]);self.reset_input();return;}
        if self.image_command(&command[..length]) || self.automation_command(&command[..length]) || self.llm_command(&command[..length]) { self.reset_input(); return; }
        if command_word(&command[..length],0).is_some_and(|w|w.eq_ignore_ascii_case(b"cd"))
            && self.workplace_authorized(false) {
            self.execute_native_navigation_command(&command[..length]);self.reset_input();return;
        }
        #[cfg(all(target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
        if self.ssh_command(&command[..length]) {self.reset_input();return;}
        if self.utility_command(&command[..length]) {self.reset_input();return;}
        if self.execute_workplace(&command[..length]) {self.reset_input();return;}
        if self.clock_command(&command[..length]) {self.reset_input();return;}
        if self.generated_application_command(&command[..length]) {self.reset_input();return;}
        #[cfg(all(feature="native-compiler",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
        if compiler_commands::command(self,&command[..length]) {self.reset_input();return;}
        #[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
        if python_commands::command(self,&command[..length]) {self.reset_input();return;}
        if &command[..length] == b"spatial" {
            self.reset_input();
            crate::bootstrap::spatial_animation_timings(true);
            self.spatial_open();
            return;
        }
        if &command[..length] == b"spatialperf" {
            let values = crate::bootstrap::spatial_animation_timings(false);
            for (label, indices) in [(b"Frames / mean us: ".as_slice(), (0,1)),
                (b"P95 / worst us: ", (2,3)), (b"Capture / paint us: ",(4,5)),
                (b"Fade / scanout us: ",(6,7))] {
                let mut line=[0u8;96];
                line[..label.len()].copy_from_slice(label);
                let mut n=label.len();
                n+=write_decimal(&mut line[n..],values[indices.0] as usize);
                line[n..n+3].copy_from_slice(b" / "); n+=3;
                n+=write_decimal(&mut line[n..],values[indices.1] as usize);
                self.output.write_line(&line[..n]);
            }
            self.reset_input();
            return;
        }
        if &command[..length] == b"inputdiag" {
            self.output
                .write_number(b"Shell buttons: ", u64::from(self.pointer_buttons));
            #[cfg(target_arch = "aarch64")]
            {
                let sources = crate::drivers::input::uefi::button_sources();
                let mut line = [b' '; 64];
                let prefix = b"FW abs/rel, async, USB0-7: ";
                line[..prefix.len()].copy_from_slice(prefix);
                let mut length = prefix.len();
                for value in sources {
                    length += write_decimal(&mut line[length..], value as usize);
                    line[length] = b' ';
                    length += 1;
                }
                self.output.write_line(&line[..length]);
            }
            self.reset_input();
            return;
        }
        if &command[..length] == b"uiperf" {
            if let Some(summary) = crate::ui::performance::snapshot() {
                self.output
                    .write_number(b"Timed frames: ", summary.timed_samples as u64);
                for (label, value) in [
                    (b"Average us: ".as_slice(), summary.average_ns),
                    (b"P95 us: ", summary.p95_ns),
                    (b"Worst us: ", summary.worst_ns),
                ] {
                    if let Some(value) = value {
                        self.output.write_number(label, value / 1000);
                    }
                }
                self.output
                    .write_number(b"Latest damaged pixels: ", summary.latest.damaged_pixels);
                self.output
                    .write_number(b"Screen pixels: ", summary.latest.screen_pixels);
            } else {
                self.output.write_line(b"Renderer measurements unavailable.");
            }
            self.reset_input();
            return;
        }
        let resolved_alias = crate::runtime::with_runtime(|runtime| {
            runtime
                .shell_profiles
                .as_ref()
                .and_then(|profiles| profiles.resolve(&command[..length]).ok())
        })
        .flatten();
        if let Some(resolution) = resolved_alias {
            if !resolution.native {
                self.output.write_segments(&[
                    b"Resolved profile ",
                    &profile_id_text(resolution.resolved_profile),
                    b" -> ",
                    resolution.canonical.as_bytes(),
                ]);
            }
            if self.execute_native_navigation_command(resolution.canonical.as_bytes()) {
                self.reset_input();
                return;
            }
        }
        if self.current_session != crate::runtime::identity::StableId::zero()
            && crate::runtime::console_execution::handles(&command[..length]) {
            let now = crate::ui::performance::monotonic_ns().unwrap_or(0) / 1_000_000_000;
            let outcome = crate::runtime::with_runtime(|runtime| crate::runtime::console_execution::execute(
                runtime, self.current_user, self.current_session, &command[..length], now));
            if let Some(outcome) = outcome {
                if let Some(remote)=self.output.remote.as_mut(){
                    remote.status=outcome.status;remote.diagnostic=outcome.diagnostic;
                    remote.stdout.write(outcome.stdout.bytes());remote.stderr.write(outcome.stderr.bytes());
                }else{
                    for bytes in [outcome.stdout.bytes(), outcome.stderr.bytes()] {
                        for line in bytes.split(|byte| *byte == b'\n').filter(|line| !line.is_empty()) { self.output.write_line(line); }
                    }
                }
                self.reset_input(); return;
            }
        }
        if self.execute_language_command(&command[..length]) {
            self.reset_input();
            return;
        }
        if self.execute_runtime_command(&command[..length]) {
            self.reset_input();
            return;
        }
        if self.execute_ai_command(&command[..length]) {
            self.reset_input();
            return;
        }
        if self.execute_storage_command(&command[..length]) {
            self.reset_input();
            return;
        }
        #[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
        if python_commands::path_command(self,&command[..length]) {self.reset_input();return;}
        let input = core::str::from_utf8(&command[..length]).unwrap_or("");
        let context = self.context();
        match self.intent.resolve(input, &context) {
            Ok(resolved) => {
                if resolved.source == ResolutionSource::BuiltInIntent {
                    self.output
                        .write_segments(&[b"Interpreted as: ", resolved.canonical_command]);
                }
                let policy = KnownOperationPolicy;
                if policy.authorize(resolved.operation, &context) {
                    self.dispatch(resolved.operation);
                } else {
                    self.output.fail(crate::runtime::console_execution::Diagnostic::Denied);
                    self.output
                        .write_line(b"That operation is not permitted in this context.");
                }
            }
            Err(_) => {
                let correlation = command_correlation(&command[..length]);
                let plan = crate::runtime::with_runtime(|runtime| {
                    runtime.resolve_console_intent(&command[..length], 0, correlation)
                })
                .and_then(Result::ok);
                if let Some(plan) = plan {
                    if plan.ambiguous {
                        self.output
                            .write_line(b"Local AI needs clarification; no operation executed.");
                    } else if let Some(planned) = plan.operations[0] {
                        self.output
                            .write_line(b"Interpreted locally by local-intent-v1.");
                        self.output
                            .write_number(b"Confidence: ", plan.confidence_milli as u64);
                        if let Some(operation) = system_operation_from_iop(planned.operation) {
                            self.dispatch(operation);
                        } else {
                            self.output
                                .write_line(b"The proposed typed operation is unavailable.");
                        }
                    }
                } else {
                    self.output.fail(crate::runtime::console_execution::Diagnostic::Syntax);
                    self.output
                        .write_line(b"I couldn't determine what operation you intended.");
                    self.output
                        .write_line(b"Try help, or describe what you want another way.");
                }
            }
        }
        self.reset_input();
    }

    // ------------------------=
    // FUNC: execute_native_navigation_command
    // DESC: Dispatches Milestone 8 vocabulary through typed Namespace, Object, Trash, Shell, and Application operations.
    // ------------------=
    fn execute_native_navigation_command(&mut self, command: &[u8]) -> bool {
        let first = command_word(command, 0).unwrap_or(&[]);
        if first == b"path" && command_word(command, 1).is_none() {
            self.output.write_line(self.navigation_context.path());
            return true;
        }
        if first.eq_ignore_ascii_case(b"cd") || first==b"idir" {
            let target = command_tail(command, 1).unwrap_or(b"home");
            let result = self.navigation_context.navigate(target, |path| {
                crate::storage::namespace_resolve(path).is_ok()
            });
            match result {
                Ok(path) => self.output.write_line(path),
                Err(_) => self
                    .output
                    .write_line(b"Namespace navigation denied or unavailable."),
            }
            return true;
        }
        if matches!(first,b"list"|b"ls"|b"dir"|b"commands") {return self.utility_command(command);}
        if matches!(
            first,
            b"examine" | b"resolve" | b"versions" | b"references" | b"relationships"
        ) {
            let Some(target) = command_word(command, 1) else {
                self.output
                    .write_line(b"A NamespaceRef or ObjectId is required.");
                return true;
            };
            match crate::storage::namespace_resolve(target) {
                Ok(id) => {
                    self.output.write_id(b"ObjectId: ", id);
                    if first == b"resolve" {
                        self.output.write_line(target);
                    } else if first == b"versions" {
                        if let Ok((_, count, current)) = crate::storage::object_history(target) {
                            self.output.write_number(b"Versions: ", count as u64);
                            self.output
                                .write_number(b"Current version: ", current as u64);
                        }
                    } else if first == b"references" {
                        for index in 0..32usize {
                            let mut path = [0u8; 96];
                            let Some(length) =
                                crate::storage::object_reference_nth(id, index, &mut path)
                            else {
                                break;
                            };
                            self.output.write_line(&path[..length]);
                        }
                    } else if first == b"relationships" {
                        self.output.write_line(
                            b"Typed semantic relationships available through Object.Relationships.",
                        );
                    } else if let Ok((metadata, references)) =
                        crate::storage::object_inspect_path(target)
                    {
                        self.output
                            .write_number(b"Object type: ", metadata.kind as u64);
                        self.output
                            .write_number(b"Reference count: ", references as u64);
                        self.output
                            .write_number(b"Version: ", metadata.current_version as u64);
                        self.output
                            .write_number(b"Logical bytes: ", metadata.logical_size as u64);
                    }
                }
                Err(error) => self.storage_error(error),
            }
            return true;
        }
        if first == b"find" {
            let query = command_tail(command, 1).unwrap_or(&[]);
            let mut found = 0usize;
            for index in 0..128usize {
                let mut path = [0u8; 96];
                let Some((length, _)) = crate::storage::namespace_entry(index, &mut path) else {
                    break;
                };
                if ascii_contains_case_insensitive(&path[..length], query) {
                    self.output.write_line(&path[..length]);
                    found += 1;
                    if found == 32 {
                        break;
                    }
                }
            }
            self.output.write_number(b"Search results: ", found as u64);
            return true;
        }
        if first == b"preview" {
            if let Some(target)=command_tail(command,1) {
                let target=if target.len()>=2 && target.first()==Some(&b'"') && target.last()==Some(&b'"') {&target[1..target.len()-1]}else{target};
                self.preview_file(target);
            }else{self.output.write_line(b"Usage: preview <path>");}
            return true;
        }
        if first == b"wallpaper" {
            if let Some(target)=command_tail(command,1){
                let target=if target.len()>=2&&target.first()==Some(&b'"')&&target.last()==Some(&b'"'){&target[1..target.len()-1]}else{target};
                self.set_desktop_wallpaper(target,true);
            }else{self.output.write_line(b"Usage: wallpaper <image-path>");}
            return true;
        }
        if first == b"open" {
            let Some(target) = command_word(command, 1) else {
                return true;
            };
            #[cfg(feature="native-browser")]
            {
                let mut url=[0u8;2048];
                match infinity_browser_core::omnibox::web_association(target,&mut url) {
                    Ok(Some(length))=>{browser_controller::request_access(self,&url[..length]);return true;},
                    Err(_)=>{self.output.write_line(b"Invalid web address.");return true;},
                    Ok(None)=>{},
                }
            }
            if crate::storage::object_inspect_path(target).is_ok() {
                self.output
                    .write_line(b"ApplicationAssociation.Resolve -> Application.Launch");
                self.open_text_editor();
            } else {
                self.output
                    .write_line(b"No authorized application association.");
            }
            return true;
        }
        if first == b"navigator" {
            let target = command_word(command, 1).unwrap_or(self.navigation_context.path());
            let target = if target == b"." {
                self.navigation_context.path()
            } else {
                target
            };
            let navigated = crate::runtime::with_runtime(|runtime| {
                runtime
                    .file_navigator
                    .as_mut()
                    .map(|navigator| navigator.navigate(target).is_ok())
                    .unwrap_or(false)
            })
            .unwrap_or(false);
            if navigated {
                self.home_window_visible = true;
                self.enter_desktop();
            } else {
                self.output
                    .write_line(b"Navigator target is not a valid NamespaceRef.");
            }
            return true;
        }
        if first == b"namespace" {
            return self.execute_namespace_resource_command(command);
        }
        if first == b"object" {
            return self.execute_object_resource_command(command);
        }
        if first == b"reference" {
            return self.execute_reference_resource_command(command);
        }
        if first == b"trash" {
            return self.execute_trash_resource_command(command);
        }
        if first == b"shell" {
            return self.execute_shell_profile_command(command);
        }
        if first == b"commands" {
            let group = command_word(command, 1).unwrap_or(b"all");
            if matches!(group, b"all" | b"navigation") {
                self.output.write_line(b"path idir cd list examine resolve references versions relationships find open navigator");
            }
            if matches!(group, b"all" | b"objects") {
                self.output.write_line(b"namespace create/delete/move/list; object create/copy/delete/destroy; reference create/delete/list; trash add/list/restore/delete/empty");
            }
            if matches!(group, b"all" | b"shell") {
                self.output.write_line(b"shell profile list/inspect/create/clone/enable/disable/set-default/delete; shell alias list/add/delete/resolve");
            }
            return true;
        }
        false
    }

    // ------------------------=
    // FUNC: execute_namespace_resource_command
    // DESC: Executes typed Namespace lifecycle commands with safe empty-container deletion.
    // ------------------=
    fn execute_namespace_resource_command(&mut self, command: &[u8]) -> bool {
        let action = command_word(command, 1).unwrap_or(&[]);
        let source = command_word(command, 2).unwrap_or(&[]);
        let result = match action {
            b"create" => crate::storage::namespace_create(source).map(|id| Some(id)),
            b"delete" => crate::storage::namespace_delete(source).map(|id| Some(id)),
            b"move" => {
                let destination = command_word(command, 3).unwrap_or(&[]);
                crate::storage::namespace_move(source, destination)
                    .map(|_| crate::storage::namespace_resolve(destination).ok())
            }
            b"list" => {
                let path = if source.is_empty() {
                    self.navigation_context.path()
                } else {
                    source
                };
                for index in 0..crate::storage::object::PUBLIC_NAMESPACE_CAPACITY {
                    let Ok(Some(entry)) = crate::storage::namespace_list_nth(path, index) else {
                        break;
                    };
                    self.output
                        .write_line(&entry.path[..entry.path_len as usize]);
                }
                return true;
            }
            _ => return false,
        };
        match result {
            Ok(Some(id)) => self.output.write_id(b"ObjectId: ", id),
            Ok(None) => self.output.write_line(b"Namespace operation committed."),
            Err(error) => self.storage_error(error),
        }
        true
    }

    // ------------------------=
    // FUNC: execute_object_resource_command
    // DESC: Executes typed Object create, copy, safe delete, and explicit destroy commands.
    // ------------------=
    fn execute_object_resource_command(&mut self, command: &[u8]) -> bool {
        let action = command_word(command, 1).unwrap_or(&[]);
        let source = command_word(command, 2).unwrap_or(&[]);
        match action {
            b"create" => {
                let name = source.rsplit(|byte| *byte == b'/').next().unwrap_or(source);
                match crate::storage::object_create_note_at(name, b"", source) {
                    Ok(id) => self.output.write_id(b"ObjectId: ", id),
                    Err(error) => self.storage_error(error),
                }
            }
            b"copy" => match crate::storage::object_copy_path(
                source,
                command_word(command, 3).unwrap_or(&[]),
            ) {
                Ok(id) => self.output.write_id(b"New ObjectId: ", id),
                Err(error) => self.storage_error(error),
            },
            b"delete" => match crate::storage::trash_move(source) {
                Ok(id) => self.output.write_id(b"Moved to Trash: ", id),
                Err(error) => self.storage_error(error),
            },
            b"destroy" => {
                let confirmed = command_word(command, 3) == Some(b"confirm=true");
                match crate::storage::object_destroy_explicit(source, confirmed) {
                    Ok(()) => self
                        .output
                        .write_line(b"Object identity permanently destroyed."),
                    Err(error) => self.storage_error(error),
                }
            }
            b"inspect" | b"history" | b"relationships" => {
                let alias = if action == b"history" {
                    b"versions".as_slice()
                } else if action == b"relationships" {
                    b"relationships".as_slice()
                } else {
                    b"examine".as_slice()
                };
                let mut translated = [0u8; COMMAND_CAPACITY];
                translated[..alias.len()].copy_from_slice(alias);
                translated[alias.len()] = b' ';
                translated[alias.len() + 1..alias.len() + 1 + source.len()].copy_from_slice(source);
                return self.execute_native_navigation_command(
                    &translated[..alias.len() + 1 + source.len()],
                );
            }
            _ => return false,
        }
        true
    }

    // ------------------------=
    // FUNC: execute_reference_resource_command
    // DESC: Executes additional-reference creation, selected-reference deletion, and reference enumeration.
    // ------------------=
    fn execute_reference_resource_command(&mut self, command: &[u8]) -> bool {
        let action = command_word(command, 1).unwrap_or(&[]);
        let source = command_word(command, 2).unwrap_or(&[]);
        match action {
            b"create" => match crate::storage::namespace_link(
                source,
                command_word(command, 3).unwrap_or(&[]),
            ) {
                Ok(id) => self.output.write_id(b"Referenced ObjectId: ", id),
                Err(error) => self.storage_error(error),
            },
            b"delete" => match crate::storage::namespace_detach(source) {
                Ok(()) => self
                    .output
                    .write_line(b"Selected Namespace reference removed; ObjectId retained."),
                Err(error) => self.storage_error(error),
            },
            b"list" => {
                let mut translated = [0u8; COMMAND_CAPACITY];
                translated[..11].copy_from_slice(b"references ");
                translated[11..11 + source.len()].copy_from_slice(source);
                return self.execute_native_navigation_command(&translated[..11 + source.len()]);
            }
            _ => return false,
        }
        true
    }

    // ------------------------=
    // FUNC: execute_trash_resource_command
    // DESC: Executes recoverable Trash lifecycle commands against the authoritative Namespace layer.
    // ------------------=
    fn execute_trash_resource_command(&mut self, command: &[u8]) -> bool {
        let action = command_word(command, 1).unwrap_or(&[]);
        let target = command_word(command, 2).unwrap_or(&[]);
        match action {
            b"add" => match crate::storage::trash_move(target) {
                Ok(id) => self.output.write_id(b"Trash ObjectId: ", id),
                Err(error) => self.storage_error(error),
            },
            b"list" => {
                for index in 0..crate::storage::object::PUBLIC_NAMESPACE_CAPACITY {
                    let Ok(Some(entry)) = crate::storage::namespace_list_nth(b"/trash", index)
                    else {
                        break;
                    };
                    self.output
                        .write_line(&entry.path[..entry.path_len as usize]);
                }
            }
            b"restore" => match crate::storage::trash_restore(target) {
                Ok(id) => self.output.write_id(b"Restored ObjectId: ", id),
                Err(error) => self.storage_error(error),
            },
            b"delete" => match crate::storage::trash_delete(target) {
                Ok(id) => self.output.write_id(b"Permanently deleted ObjectId: ", id),
                Err(error) => self.storage_error(error),
            },
            b"empty" => match crate::storage::trash_empty_personal(self.current_user.0) {
                Ok(count) => self
                    .output
                    .write_number(b"Trash entries deleted: ", count as u64),
                Err(error) => self.storage_error(error),
            },
            _ => return false,
        }
        true
    }

    // ------------------------=
    // FUNC: execute_shell_profile_command
    // DESC: Executes persistent capability-aware Shell Profile and alias lifecycle operations.
    // ------------------=
    fn execute_shell_profile_command(&mut self, command: &[u8]) -> bool {
        let resource = command_word(command, 1).unwrap_or(&[]);
        if resource == b"status" {
            crate::runtime::with_runtime(|runtime| {
                if let Some(profiles) = runtime.shell_profiles.as_ref() {
                    for index in 0..profiles.profile_count() {
                        if let Some(profile) = profiles
                            .profile_nth(index)
                            .filter(|profile| profile.enabled)
                        {
                            self.output.write_line(profile.name.as_bytes());
                        }
                    }
                }
            });
            return true;
        }
        let action = command_word(command, 2).unwrap_or(&[]);
        let name = command_word(command, 3).unwrap_or(&[]);
        let actor = self.current_user.short();
        let now = self.desktop_clock.second as u64 + 1;
        if resource == b"profile" && action == b"list" {
            crate::runtime::with_runtime(|runtime| {
                if let Some(profiles) = runtime.shell_profiles.as_ref() {
                    for index in 0..profiles.profile_count() {
                        if let Some(profile) = profiles.profile_nth(index) {
                            self.output.write_segments(&[
                                profile.name.as_bytes(),
                                if profile.enabled {
                                    b" [enabled]"
                                } else {
                                    b" [disabled]"
                                },
                            ]);
                        }
                    }
                }
            });
            return true;
        }
        let result = crate::runtime::with_runtime(|runtime| {
            let profiles = runtime
                .shell_profiles
                .as_mut()
                .ok_or(crate::runtime::object_navigation::ProfileError::CorruptState)?;
            match (resource, action) {
                (b"profile", b"inspect") => profiles
                    .profile(name)
                    .map(|_| ())
                    .ok_or(crate::runtime::object_navigation::ProfileError::NotFound),
                (b"profile", b"create") => profiles.create(actor, name, now).map(|_| ()),
                (b"profile", b"clone") => profiles
                    .clone_profile(actor, name, command_word(command, 4).unwrap_or(&[]), now)
                    .map(|_| ()),
                (b"profile", b"enable") => profiles.enable(actor, name, now),
                (b"profile", b"disable") => profiles.disable(actor, name, now),
                (b"profile", b"set-default") => profiles.set_default(actor, name),
                (b"profile", b"delete") => profiles.delete(actor, name).map(|_| ()),
                (b"alias", b"add") => profiles.alias_add(
                    actor,
                    name,
                    command_word(command, 4).unwrap_or(&[]),
                    unquote_command_tail(command_tail(command, 5).unwrap_or(&[])),
                    now,
                ),
                (b"alias", b"delete") => {
                    profiles.alias_delete(actor, name, command_word(command, 4).unwrap_or(&[]), now)
                }
                (b"alias", b"resolve") => profiles.resolve(name).map(|_| ()),
                (b"alias", b"list") => profiles
                    .profile(name)
                    .map(|_| ())
                    .ok_or(crate::runtime::object_navigation::ProfileError::NotFound),
                _ => return Err(crate::runtime::object_navigation::ProfileError::NotFound),
            }
        })
        .unwrap_or(Err(
            crate::runtime::object_navigation::ProfileError::CorruptState,
        ));
        match result {
            Ok(()) => {
                let _ = crate::runtime::persist_shell_profile_state();
                self.output.write_line(b"Shell Profile operation committed.");
            }
            Err(_) => self.output.write_line(b"Shell Profile operation rejected by validation, ownership, or immutability policy."),
        }
        true
    }

    // ------------------------=
    // FUNC: execute_language_command
    // DESC: Parses schema-registered Console syntax and executes or renders its typed operation graph.
    // ------------------=
    fn execute_language_command(&mut self, command: &[u8]) -> bool {
        use crate::runtime::console_language::{
            self, ConsoleLanguageError, ParseOutcome, SideEffectClass,
        };
        let first = command
            .split(|byte| byte.is_ascii_whitespace())
            .next()
            .unwrap_or(&[]);
        let known_domain = console_language::domain(first).is_some()
            || first == b"help"
            || first == b"plan"
            || command
                .iter()
                .position(|byte| *byte == b'=')
                .map(|at| {
                    console_language::domain(
                        command[at + 1..]
                            .split(|byte| byte.is_ascii_whitespace())
                            .find(|part| !part.is_empty())
                            .unwrap_or(&[]),
                    )
                    .is_some()
                })
                .unwrap_or(false);
        let parsed = match console_language::parse(command) {
            Ok(value) => value,
            Err(ConsoleLanguageError::UnknownOperation) if known_domain => {
                if self.execute_runtime_command(command)
                    || self.execute_ai_command(command)
                    || self.execute_storage_command(command)
                {
                    return true;
                }
                self.output
                    .write_line(language_error_text(ConsoleLanguageError::UnknownOperation));
                self.output
                    .write_line(b"Type the domain name or help <domain> to discover operations.");
                return true;
            }
            Err(error) if known_domain => {
                self.output.write_line(language_error_text(error));
                if matches!(
                    error,
                    ConsoleLanguageError::UnknownOperation | ConsoleLanguageError::MissingArgument
                ) {
                    self.output.write_line(
                        b"Type the domain name or help <domain> to discover operations.",
                    );
                }
                return true;
            }
            Err(_) => return false,
        };
        match parsed {
            ParseOutcome::DomainDiscovery(domain) => {
                self.output
                    .write_segments(&[domain.name, b" - ", domain.description]);
                self.output.write_line(b"Available operations:");
                for operation in console_language::OPERATIONS
                    .iter()
                    .filter(|item| item.domain == domain.name)
                {
                    self.output
                        .write_segments(&[b"  ", operation.domain, b" ", operation.action]);
                }
            }
            ParseOutcome::OperationDiscovery(operation) => {
                self.output.write_segments(&[
                    operation.domain,
                    b" ",
                    operation.action,
                    b" - ",
                    operation.description,
                ]);
                self.output
                    .write_line(b"More information is required. Example:");
                self.output.write_segments(&[b"  ", operation.example]);
            }
            ParseOutcome::Help(domain, operation) => {
                let mut output = crate::runtime::console_execution::Bytes::new();
                crate::runtime::console_execution::render_help(&mut output, domain, operation);
                for line in output.bytes().split(|byte| *byte == b'\n').filter(|line| !line.is_empty()) { self.output.write_line(line); }
            }
            ParseOutcome::Graph(graph) => {
                crate::output_text(b"[console] typed operation graph validated\n");
                let executable_node_mutation = graph.node_count == 1
                    && graph.nodes[0]
                        .map(|node| is_node_console_mutation(node.schema.operation))
                        .unwrap_or(false);
                if graph.plan_only
                    || (graph.maximum_effect != SideEffectClass::Query
                        && !executable_node_mutation && !graph.executable_pool_mutation() && !graph.executable_account_operation())
                {
                    self.output
                        .write_number(b"Operation plan stages: ", graph.node_count as u64);
                    self.output
                        .write_segments(&[b"Result type: ", value_type_text(graph.result_type)]);
                    self.output.write_segments(&[
                        b"Side effect: ",
                        side_effect_text(graph.maximum_effect),
                    ]);
                    self.output
                        .write_line(if graph.maximum_effect == SideEffectClass::Query {
                            b"Plan validated; no operation executed."
                        } else {
                            b"Policy review and capability confirmation required."
                        });
                } else if graph.node_count > 1 {
                    self.output
                        .write_number(b"Typed composition stages: ", graph.node_count as u64);
                    self.output
                        .write_segments(&[b"Result type: ", value_type_text(graph.result_type)]);
                    self.output
                        .write_line(b"Composition validated without rendered-text parsing.");
                } else if let Some(node) = graph.nodes[0] {
                    if let Some(name) = graph.assignment {
                        let _ = self.language_session.assign(name, graph.result_type);
                    }
                    if node.schema.domain == b"object" && node.schema.action == b"inspect" {
                        return self.execute_storage_command(command);
                    }
                    return self.execute_registered_node(&node);
                }
            }
        }
        true
    }

    // ------------------------=
    // FUNC: execute_registered_node
    // DESC: Routes one validated schema node to an existing typed operation implementation.
    // ------------------=
    fn execute_registered_node(
        &mut self,
        node: &crate::runtime::console_language::OperationNode<'_>,
    ) -> bool {
        use crate::runtime::iop::OperationId;
        if node.schema.domain == b"pool" { return self.execute_pool_node(node); }
        if matches!(node.schema.domain, b"user" | b"group" | b"identity") { return self.execute_identity_node(node); }
        match node.schema.operation {
            OperationId::SystemStatus => self.system_status(),
            OperationId::SystemInfo => self.system_info(),
            OperationId::SystemGenerationInspect => self.system_generation(),
            OperationId::SystemBootStatus => self.system_boot(),
            OperationId::DeviceList => self.device_list(),
            OperationId::StorageUsage | OperationId::StorageQuery => {
                if node.schema.action == b"usage" {
                    return self.execute_storage_command(b"storage usage");
                }
                match crate::runtime::storage_client::query(self.current_user, self.current_session) {
                    Ok(resource) => {
                        self.output.write_line(b"Mounted native storage resource");
                        self.output.write_hex(b"Resource ID: ", &resource.data[..16]);
                        self.output.write_hex(b"Device ID: ", &resource.data[16..32]);
                        self.output.write_number(b"Capacity bytes: ", resource.object_version);
                        self.output.write_number(b"Available bytes: ", resource.offset);
                        self.output.write_number(b"Reserved bytes: ", u64::from_le_bytes(resource.data[32..40].try_into().unwrap()));
                        self.output.write_number(b"Resource generation: ", resource.authority_generation);
                        self.output.write_number(b"Observation sequence: ", resource.manifest_generation);
                        self.output.write_line(b"Distributed protection is reported separately from local capacity.");
                    }
                    Err(_) => self.output.write_line(b"Authoritative storage inspection is unavailable or not authorized."),
                }
            }
            OperationId::ObjectQuery => self.render_object_query(node),
            OperationId::NetworkStatus
            | OperationId::NetworkInterfaceList
            | OperationId::NetworkInterfaceInspect
            | OperationId::NetworkAddressList
            | OperationId::NetworkRouteList
            | OperationId::NetworkConnectionList
            | OperationId::NetworkConnectionInspect
            | OperationId::NetworkPolicyList
            | OperationId::NetworkPolicyInspect
            | OperationId::NetworkProfileList
            | OperationId::NetworkProfileInspect
            | OperationId::NetworkDiagnostics
            | OperationId::ServiceDiscoverLocal => return self.execute_network_node(node),
            OperationId::ProjectList => self.render_typed_object_list(
                crate::storage::object::ObjectType::Project,
                b"ProjectSet",
            ),
            OperationId::ProjectInspect => {
                self.inspect_organization(node, crate::storage::object::ObjectType::Project)
            }
            OperationId::ProjectCreate => {
                self.create_organization(node, crate::storage::object::ObjectType::Project)
            }
            OperationId::CollectionList => self.render_typed_object_list(
                crate::storage::object::ObjectType::Collection,
                b"CollectionSet",
            ),
            OperationId::CollectionInspect => {
                self.inspect_organization(node, crate::storage::object::ObjectType::Collection)
            }
            OperationId::CollectionCreate => {
                self.create_organization(node, crate::storage::object::ObjectType::Collection)
            }
            OperationId::IdentityCreate
            | OperationId::IdentityList
            | OperationId::IdentityRead
            | OperationId::IdentityUpdate
            | OperationId::IdentityDelete
            | OperationId::MachineRead
            | OperationId::MachineUpdate
            | OperationId::CredentialCreate
            | OperationId::CredentialList
            | OperationId::CredentialDelete
            | OperationId::SessionList
            | OperationId::SessionRead
            | OperationId::SessionLock
            | OperationId::SessionEnd
            | OperationId::ProfileRead
            | OperationId::ProfileUpdate
            | OperationId::PersonalSpaceRead
            | OperationId::AiProfileRead
            | OperationId::AiProfileUpdate
            | OperationId::VoiceProfileRead
            | OperationId::VoiceProfileUpdate
            | OperationId::SettingsRead
            | OperationId::SettingsUpdate => return self.execute_identity_node(node),
            OperationId::NodeList
            | OperationId::NodeLinkList
            | OperationId::NodeInspect
            | OperationId::NodeDiscoverStatus
            | OperationId::NodeTrustRead
            | OperationId::NodeSessionList
            | OperationId::NodeSessionInspect
            | OperationId::NodeCapabilityList
            | OperationId::NodePolicyRead
            | OperationId::NodeHealth
            | OperationId::NodeDiagnostics
            | OperationId::NodeAuditList
            | OperationId::NodeAuditInspect
            | OperationId::NodeDomainList
            | OperationId::NodeDomainInspect
            | OperationId::MeshStatus
            | OperationId::MeshMemberList
            | OperationId::MeshPolicyRead => return self.execute_node_query(node),
            OperationId::NodePairBegin
            | OperationId::NodeLinkConfigure
            | OperationId::NodeLinkRemove
            | OperationId::NodeSessionOpen
            | OperationId::NodePairConfirm
            | OperationId::NodePairCancel
            | OperationId::NodeTrustUpdate
            | OperationId::NodeRevokeTrust
            | OperationId::NodeBlock
            | OperationId::NodeUnblock
            | OperationId::NodeSessionClose
            | OperationId::NodeCapabilityGrant
            | OperationId::NodeCapabilityRevoke
            | OperationId::NodePolicyUpdate
            | OperationId::MeshPolicyUpdate
            | OperationId::MeshMemberAdd
            | OperationId::MeshMemberRemove
            | OperationId::NodeJoin
            | OperationId::NodeLeave => return self.execute_node_mutation(node),
            _ => {
                // Existing service-specific handlers remain the typed operation adapters
                // until all services accept native IOP payloads directly.
                return self.execute_runtime_command_for_operation(node.schema.operation);
            }
        }
        true
    }

    // ------------------------=
    // FUNC: execute_node_query
    // DESC: Projects typed node, session, authority, audit, and mesh state without parsing Console text.
    // ------------------=
    fn execute_node_query(
        &mut self,
        node: &crate::runtime::console_language::OperationNode<'_>,
    ) -> bool {
        use crate::runtime::iop::OperationId;
        use crate::runtime::node::reconciliation::{collect, request};
        let operation = node.schema.operation;
        if matches!(node.schema.action, b"remote-read" | b"remote-domain" | b"remote-result") {
            return self.execute_remote_node(node);
        }
        let user = self.current_user; let session = self.current_session;
        let mut query = |input| crate::runtime::node_client::query(user, session, input);
        let mut input = request([0; 32], operation);
        if operation == OperationId::NodeSessionInspect {
            let Some(handle) = node.target.and_then(|target| parse_u64_decimal(target.value)) else { self.output.write_line(b"A session handle is required."); return true; };
            let mut sessions = [0; 640];
            let Ok(length) = collect(request([0; 32], OperationId::NodeSessionList), &mut sessions, &mut query) else { self.output.write_line(b"Session inspection unavailable."); return true; };
            let Some(record) = sessions[..length].chunks_exact(40).find(|record| u64::from_le_bytes(record[32..40].try_into().unwrap()) == handle) else { self.output.write_line(b"Session not found."); return true; };
            input.node_id.copy_from_slice(&record[..32]); input.lease_deadline = handle;
        } else if node.target.is_some() {
            let Some(id) = node.target.and_then(|target| parse_node_id(target.value)) else { self.output.write_line(b"A complete 64-digit node or domain identity is required."); return true; };
            input.node_id = id.0;
        }
        if matches!(operation, OperationId::NodeList | OperationId::NodeInspect | OperationId::NodeSessionList | OperationId::NodeSessionInspect | OperationId::NodeDomainList | OperationId::NodeDomainInspect | OperationId::NodeLinkList) {
            let mut bytes = [0; 640];
            let Ok(length) = collect(input, &mut bytes, &mut query) else { self.output.write_line(b"Inspection denied, stale, or unavailable. Retry the query."); return true; };
            match operation {
                OperationId::NodeLinkList => {
                    for (index, row) in bytes[..length].chunks_exact(32).enumerate() {
                        let slot = [b'1' + index as u8];
                        if row[0] == 0 { self.output.write_segments(&[b"Link ", &slot, b": not configured"]); continue; }
                        let (local, llen) = node_endpoint_text(&row[4..8], u16::from_le_bytes(row[12..14].try_into().unwrap()));
                        let (remote, rlen) = node_endpoint_text(&row[8..12], u16::from_le_bytes(row[14..16].try_into().unwrap()));
                        self.output.write_segments(&[b"Link ", &slot, b": ", &local[..llen], b" -> ", &remote[..rlen]]);
                    }
                }
                OperationId::NodeList | OperationId::NodeDomainList => {
                    let mut output = crate::runtime::console_execution::Bytes::new();
                    crate::runtime::console_execution::render_nodes(&mut output, &bytes[..length]);
                    for line in output.bytes().split(|byte| *byte == b'\n').filter(|line| !line.is_empty()) { self.output.write_line(line); }
                }
                OperationId::NodeSessionList => {
                    for row in bytes[..length].chunks_exact(40) { self.output.write_hex(b"Peer: ", &row[..32]); self.output.write_number(b"Session: ", u64::from_le_bytes(row[32..40].try_into().unwrap())); }
                    if length == 0 { self.output.write_line(b"No sessions."); }
                }
                OperationId::NodeInspect if length == 128 => {
                    self.output.write_hex(b"Node: ", &bytes[..32]); self.output.write_hex(b"Public key: ", &bytes[32..64]);
                    self.output.write_number(b"Protocol minimum: ", u16::from_le_bytes(bytes[64..66].try_into().unwrap()) as u64);
                    self.output.write_number(b"Protocol maximum: ", u16::from_le_bytes(bytes[66..68].try_into().unwrap()) as u64);
                    self.output.write_number(b"Advertised services: ", u64::from_le_bytes(bytes[68..76].try_into().unwrap()));
                    self.output.write_number(b"Last observation: ", u64::from_le_bytes(bytes[76..84].try_into().unwrap()));
                    self.output.write_number(b"Reachability: ", bytes[84] as u64); self.output.write_number(b"Trust state: ", bytes[85] as u64);
                    self.output.write_hex(b"Policy categories: ", &bytes[86..98]);
                    self.output.write_number(b"Policy scope: ", u64::from_le_bytes(bytes[98..106].try_into().unwrap()));
                    self.output.write_number(b"Policy expiry: ", u64::from_le_bytes(bytes[106..114].try_into().unwrap()));
                    self.output.write_number(b"Policy version: ", u32::from_le_bytes(bytes[114..118].try_into().unwrap()) as u64);
                    self.output.write_number(b"Checkpoint: ", u64::from_le_bytes(bytes[118..126].try_into().unwrap()));
                }
                OperationId::NodeSessionInspect if length == 96 => {
                    self.output.write_hex(b"Peer: ", &bytes[..32]); self.output.write_number(b"Session: ", u64::from_le_bytes(bytes[32..40].try_into().unwrap()));
                    self.output.write_hex(b"Protocol reference: ", &bytes[40..56]); self.output.write_number(b"State: ", bytes[56] as u64);
                    self.output.write_number(b"Transmit sequence: ", u64::from_le_bytes(bytes[64..72].try_into().unwrap()));
                    self.output.write_number(b"Receive sequence: ", u64::from_le_bytes(bytes[72..80].try_into().unwrap()));
                    self.output.write_number(b"Expiry: ", u64::from_le_bytes(bytes[80..88].try_into().unwrap()));
                    self.output.write_number(b"Checkpoint: ", u64::from_le_bytes(bytes[88..96].try_into().unwrap()));
                }
                OperationId::NodeDomainInspect if length == 104 => {
                    self.output.write_hex(b"Participant: ", &bytes[..32]); self.output.write_hex(b"Participant: ", &bytes[32..64]);
                    self.output.write_number(b"Revision: ", u64::from_le_bytes(bytes[64..72].try_into().unwrap()));
                    self.output.write_number(b"Pending revision: ", u64::from_le_bytes(bytes[72..80].try_into().unwrap()));
                    self.output.write_number(b"Active: ", bytes[80] as u64); self.output.write_number(b"Locally approved: ", bytes[81] as u64);
                    self.output.write_number(b"Desired membership: ", bytes[82] as u64);
                    self.output.write_number(b"Correlation: ", u64::from_le_bytes(bytes[88..96].try_into().unwrap()));
                    self.output.write_number(b"Checkpoint: ", u64::from_le_bytes(bytes[96..104].try_into().unwrap()));
                }
                _ => self.output.write_line(b"Invalid inspection record."),
            }
        } else {
            let Ok(response) = query(input) else { self.output.write_line(b"Query denied or unavailable."); return true; };
            if operation == OperationId::NodePolicyRead {
                for index in 0..12 { self.output.write_number(b"Category: ", index as u64); self.output.write_number(b"Decision: ", ((response.rights >> (index * 2)) & 3) as u64); }
                self.output.write_number(b"Scope: ", response.scope); self.output.write_number(b"Expiry: ", response.lease_deadline);
                self.output.write_number(b"Policy version: ", response.value as u64); self.output.write_number(b"Checkpoint: ", response.handle);
            } else { self.output.write_number(b"Value: ", response.value as u64); self.output.write_number(b"State: ", response.flags as u64); }
        }
        true
    }

    // ------------------------=
    // FUNC: execute_remote_node
    // DESC: Submits native asynchronous peer IOP or retrieves a caller-owned structured completion without parsing transport prose.
    // ------------------=
    fn execute_remote_node(&mut self, node: &crate::runtime::console_language::OperationNode<'_>) -> bool {
        use crate::runtime::{iop::OperationId, node::reconciliation::request, node_operator};
        if node.schema.action == b"remote-result" {
            let Some(id) = node.target.and_then(|target| parse_u64_decimal(target.value)) else {
                self.output.write_line(b"A numeric remote request ID is required."); return true;
            };
            match node_operator::take_result(self.current_user, self.current_session, id) {
                Ok(Some(completion)) => {
                    self.output.write_number(b"Request: ", completion.request_id);
                    self.output.write_number(b"Correlation: ", completion.correlation_id);
                    match completion.result {
                        Ok(value) => {
                            self.output.write_number(b"Operation: ", value.operation as u64);
                            self.output.write_number(b"Value: ", value.value as u64);
                            self.output.write_number(b"State: ", value.flags as u64);
                            self.output.write_hex(b"Typed response: ", &value.encode());
                            if let Some((detail, length)) = crate::runtime::with_runtime(|runtime|
                                (runtime.node_operator.last_detail, runtime.node_operator.last_detail_length)) {
                                if length == crate::runtime::node::inspection::NODE_DETAIL_BYTES {
                                    self.output.write_hex(b"Inspected node: ", &detail[..32]);
                                    self.output.write_number(b"Reachability: ", detail[84] as u64);
                                    self.output.write_number(b"Trust: ", detail[85] as u64);
                                    self.output.write_hex(b"Policy decisions: ", &detail[86..98]);
                                    self.output.write_number(b"Checkpoint: ", u64::from_le_bytes(detail[118..126].try_into().unwrap()));
                                } else if length == crate::runtime::node::inspection::DOMAIN_DETAIL_BYTES {
                                    self.output.write_hex(b"Participant A: ", &detail[..32]);
                                    self.output.write_hex(b"Participant B: ", &detail[32..64]);
                                    self.output.write_number(b"Revision: ", u64::from_le_bytes(detail[64..72].try_into().unwrap()));
                                    self.output.write_number(b"Active: ", detail[80] as u64);
                                    self.output.write_number(b"Checkpoint: ", u64::from_le_bytes(detail[96..104].try_into().unwrap()));
                                }
                            }
                        }
                        Err(error) => self.output.write_number(b"Remote error code: ", error as u64),
                    }
                }
                Ok(None) => self.output.write_line(b"Request pending; collect it again after normal network processing."),
                Err(error) => self.output.write_number(b"Result access error: ", error as u64),
            }
            return true;
        }
        let Some(peer) = node.target.and_then(|target| parse_node_id(target.value)) else {
            self.output.write_line(b"A complete peer NodeId is required."); return true;
        };
        let Some(grant) = node_argument(node, b"grant").and_then(parse_u64_decimal) else {
            self.output.write_line(b"A peer-issued grant handle is required."); return true;
        };
        let mut payload = request([0; 32], node.schema.operation);
        if node.schema.operation == OperationId::NodePolicyUpdate {
            let Some(category) = node_argument(node, b"name").and_then(node_policy_category) else {
                self.output.write_line(b"A valid policy category is required."); return true;
            };
            payload.flags = category as u32;
            payload.value = match node_argument(node, b"value") {
                Some(b"deny") => 0, Some(b"allow") => 1, Some(b"session") => 2,
                _ => { self.output.write_line(b"Choose deny, allow, or session."); return true; }
            };
        }
        match node_operator::submit(self.current_user, self.current_session, peer, grant, payload) {
            Ok(id) => self.output.write_number(b"Queued remote request: ", id),
            Err(error) => self.output.write_number(b"Request admission error: ", error as u64),
        }
        true
    }

    // ------------------------=
    // FUNC: execute_node_mutation
    // DESC: Executes one deterministic Console node mutation through the shared typed node-operation service adapter and reports committed state only.
    // ------------------=
    fn execute_node_mutation(
        &mut self,
        node: &crate::runtime::console_language::OperationNode<'_>,
    ) -> bool {
        use crate::runtime::iop::{NodeOperationV1, OperationId, NODE_OPERATION_HUMAN_APPROVED};
        if node.schema.action == b"remote-policy-update" { return self.execute_remote_node(node); }

        let mut request = NodeOperationV1 {
            node_id: [0; 32],
            handle: 0,
            scope: 0,
            lease_deadline: 0,
            operation: node.schema.operation.machine_id(),
            rights: 0,
            value: 0,
            flags: 0,
            schema_version: 1,
        };
        let target = node.target.map(|reference| reference.value);
        match node.schema.operation {
            OperationId::NodeLinkConfigure | OperationId::NodeLinkRemove => {
                let Some(slot) = target.and_then(parse_u64_decimal).filter(|slot| (1..=4).contains(slot)) else { self.output.write_line(b"Choose link slot 1 through 4."); return true; };
                request.handle = slot;
                if node.schema.operation == OperationId::NodeLinkConfigure {
                    let Some(local) = node_argument(node, b"local").and_then(parse_ipv4) else { self.output.write_line(b"A valid local IPv4 address is required."); return true; };
                    let Some(remote) = node_argument(node, b"remote").and_then(parse_ipv4) else { self.output.write_line(b"A valid remote IPv4 address is required."); return true; };
                    let Some(local_port) = node_argument(node, b"local-port").and_then(parse_u32_decimal) else { self.output.write_line(b"A local port is required."); return true; };
                    let Some(remote_port) = node_argument(node, b"remote-port").and_then(parse_u32_decimal) else { self.output.write_line(b"A remote port is required."); return true; };
                    request.node_id[..4].copy_from_slice(&local); request.node_id[4..8].copy_from_slice(&remote); request.rights = local_port; request.value = remote_port;
                }
            }
            OperationId::NodePairConfirm => {
                let Some(pairing_id) = target.and_then(parse_u64_decimal) else {
                    self.output.write_line(b"Invalid pairing reference.");
                    return true;
                };
                let Some(code_bytes) = node_argument(node, b"code") else {
                    self.output
                        .write_line(b"A six-digit verification code is required.");
                    return true;
                };
                if code_bytes.len() != 6 || code_bytes.iter().any(|byte| !byte.is_ascii_digit()) {
                    self.output
                        .write_line(b"A six-digit verification code is required.");
                    return true;
                }
                let Some(code) = parse_u32_decimal(code_bytes) else {
                    return true;
                };
                request.handle = pairing_id;
                request.value = code;
                request.flags = NODE_OPERATION_HUMAN_APPROVED;
            }
            OperationId::NodePairCancel
            | OperationId::NodeSessionClose
            | OperationId::NodeCapabilityRevoke => {
                let Some(handle) = target.and_then(parse_u64_decimal) else {
                    self.output.write_line(b"Invalid operation handle.");
                    return true;
                };
                request.handle = handle;
            }
            _ => {
                let Some(id) = target.and_then(parse_node_id) else {
                    self.output.write_line(b"A full NodeId is required.");
                    return true;
                };
                request.node_id = id.0;
            }
        }
        if node.schema.operation == OperationId::NodeCapabilityGrant {
            request.value = match node_argument(node, b"name") {
                Some(b"inspect") => OperationId::NodeInspect.machine_id(),
                Some(b"domain-inspect") => OperationId::NodeDomainInspect.machine_id(),
                Some(b"policy-update") => OperationId::NodePolicyUpdate.machine_id(),
                Some(b"resource-inspect") => OperationId::ResourceInspect.machine_id(),
                Some(b"resource-advertise") => OperationId::ResourceAdvertise.machine_id(),
                Some(b"replica-inspect") => OperationId::ReplicaInspect.machine_id(),
                Some(b"replica-delete") => OperationId::ReplicaDelete.machine_id(),
                Some(b"transfer-begin") => OperationId::ReplicaTransferBegin.machine_id(),
                Some(b"transfer-chunk") => OperationId::ReplicaTransferChunk.machine_id(),
                Some(b"transfer-commit") => OperationId::ReplicaTransferCommit.machine_id(),
                Some(b"object-read") => OperationId::ObjectRead.machine_id(),
                Some(b"object-create") => OperationId::ObjectCreate.machine_id(),
                Some(b"object-copy") => OperationId::ObjectCopy.machine_id(),
                Some(b"object-inspect") => OperationId::ObjectInspect.machine_id(),
                Some(b"object-update") => OperationId::ObjectUpdate.machine_id(),
                Some(b"object-policy") => OperationId::ObjectSetPolicy.machine_id(),
                Some(b"pool-inspect") => OperationId::PoolInspect.machine_id(),
                Some(b"pool-metadata") => OperationId::PoolMetadata.machine_id(),
                Some(b"compute-request") => OperationId::ComputeRequest.machine_id(),
                Some(b"compute-cancel") => OperationId::ComputeCancel.machine_id(),
                _ => { self.output.write_line(b"Choose a registered node, resource, or replica operation."); return true; }
            };
            request.scope = match node_argument(node, b"scope") {
                Some(value) => {
                    let Some(scope) = parse_u64_decimal(value) else { self.output.write_line(b"Scope must be an unsigned decimal value."); return true; };
                    scope
                }
                None => 0,
            };
            let durable = node_argument(node,b"durable")==Some(b"true".as_slice());
            if durable && (node_argument(node,b"seconds").is_some() || !crate::runtime::node::durable::allowed(request.value)) {self.output.write_line(b"Durable approval is Pool-only, until revoked; omit seconds.");return true;}
            let seconds = if durable {0} else {let Some(seconds) = node_argument(node, b"seconds").and_then(parse_u64_decimal).filter(|v| (1..=3600).contains(v)) else {
                self.output.write_line(b"Choose a grant duration from 1 to 3600 seconds."); return true;
            };seconds};
            self.output.write_hex(b"Requesting peer: ", &request.node_id);
            self.output.write_number(b"Exact operation: ", request.value as u64);
            if durable {self.output.write_line(b"DURABLE AUTHORITY: survives reboot until explicitly revoked. No automatic expiration.");}else{self.output.write_number(b"Duration in seconds: ", seconds);}
            self.output.write_number(b"Scope: ", request.scope);
            self.output.write_line(b"One operation only; peer policy must separately allow this exact scope.");
            self.output.write_line(b"Policy source: authenticated local operator. Exact peer and operation only.");
            if node_argument(node, b"confirm") != Some(b"true".as_slice()) {
                self.output.write_line(b"No authority changed. Repeat with confirm=true to approve this scope."); return true;
            }
            let Some(now) = crate::runtime::node_client::clock() else { return true; };
            request.lease_deadline = if durable {0}else{now.saturating_add(seconds)};
            request.rights = 1;
            request.flags = NODE_OPERATION_HUMAN_APPROVED | if durable {crate::runtime::iop::NODE_OPERATION_DURABLE}else{0};
        }
        if node.schema.operation == OperationId::NodeTrustUpdate {
            if node_argument(node, b"name") != Some(b"state".as_slice()) {
                self.output.write_line(b"Supported trust field: state");
                return true;
            }
            request.value = match node_argument(node, b"value") {
                Some(b"untrusted") => 1,
                Some(b"trusted") => 3,
                Some(b"restricted") => 4,
                Some(b"revoked") => 5,
                Some(b"blocked") => 6,
                _ => {
                    self.output.write_line(b"Invalid trust state.");
                    return true;
                }
            };
        }
        if matches!(
            node.schema.operation,
            OperationId::NodePolicyUpdate | OperationId::MeshPolicyUpdate
        ) {
            let Some(category) = node_argument(node, b"name").and_then(node_policy_category) else {
                self.output.write_line(b"Invalid policy category.");
                return true;
            };
            request.flags = category as u32;
            request.scope = match node_argument(node, b"scope") {
                Some(value) => {
                    let Some(scope) = parse_u64_decimal(value) else { self.output.write_line(b"Policy scope must be an unsigned decimal value."); return true; };
                    scope
                }
                None => 0,
            };
            request.value = match node_argument(node, b"value") {
                Some(b"deny") => 0,
                Some(b"allow") => 1,
                Some(b"session") | Some(b"session-only") => 2,
                Some(b"leased") => 3,
                _ => {
                    self.output
                        .write_line(b"Policy value must be deny, allow, session, or leased.");
                    return true;
                }
            };
        }
        // This command is an explicit authenticated operator decision, never an
        // agent-generated confirmation. Reserve the same exclusive surface as GUI.
        let lease = if node.schema.operation == OperationId::NodePairConfirm {
            match crate::runtime::node_client::begin_pairing_input(self.current_user, self.current_session) {
                Ok(lease) => Some(lease),
                Err(_) => { self.output.write_line(b"Trusted pairing input is unavailable."); return true; }
            }
        } else if node.schema.operation == OperationId::NodeCapabilityGrant {
            match crate::runtime::node_client::begin_capability_input(self.current_user, self.current_session) {
                Ok(lease) => Some(lease),
                Err(_) => { self.output.write_line(b"Trusted capability consent is unavailable."); return true; }
            }
        } else { None };
        let result = crate::runtime::node_client::submit(self.current_user, self.current_session, node.schema.operation, request);
        if let Some(lease) = lease { crate::runtime::with_runtime(|runtime| { let _ = runtime.ui.trusted.release_secure_input(lease); }); }
        let Ok(response) = result else {
            self.output.write_line(b"Node operation denied, unavailable, or not committed.");
            return true;
        };
        if node.schema.operation == OperationId::NodeCapabilityGrant {
            self.output.write_number(b"Granted capability: ", response.handle);
        } else if node.schema.operation == OperationId::NodePairBegin {
            self.output
                .write_number(b"Pairing transaction: pairing:", response.handle);
            self.output
                .write_line(b"Pairing requested. Compare the authenticated verification view on both nodes before confirming.");
        } else if node.schema.operation == OperationId::NodeSessionOpen {
            self.output.write_line(b"Fresh session requested; authentication is pending.");
        } else {
            self.output.write_line(b"Node operation committed.");
        }
        true
    }

    // ------------------------=
    // FUNC: execute_network_node
    // DESC: Renders authorized typed Network Service results without parsing shell output.
    // ------------------=
    fn execute_network_node(
        &mut self,
        node: &crate::runtime::console_language::OperationNode<'_>,
    ) -> bool {
        use crate::runtime::iop::OperationId;
        use crate::runtime::network::types::ConnectivityClass;
        match node.schema.operation {
            OperationId::NetworkStatus => {
                let status =
                    crate::runtime::with_runtime(|runtime| runtime.network.status()).unwrap();
                let class = match status.connectivity {
                    ConnectivityClass::Offline => b"Offline".as_slice(),
                    ConnectivityClass::LinkOnly => b"LinkOnly".as_slice(),
                    ConnectivityClass::LocalNetwork => b"LocalNetwork".as_slice(),
                    ConnectivityClass::LimitedConnectivity => b"LimitedConnectivity".as_slice(),
                    ConnectivityClass::Routed => b"Routed".as_slice(),
                    ConnectivityClass::InternetReachableOptional => {
                        b"InternetReachableOptional".as_slice()
                    }
                    ConnectivityClass::Degraded => b"Degraded".as_slice(),
                };
                self.output.write_segments(&[b"connectivity: ", class]);
                self.output.write_number(
                    b"active profile: network-profile:",
                    status.active_profile as u64,
                );
                self.output
                    .write_number(b"interfaces: ", status.interfaces as u64);
                self.output
                    .write_number(b"connections: ", status.active_connections as u64);
            }
            OperationId::NetworkInterfaceList | OperationId::NetworkInterfaceInspect => {
                let count = crate::runtime::with_runtime(|runtime| {
                    runtime.network.interfaces.interface_count()
                })
                .unwrap_or(0);
                for index in 0..count {
                    if let Some(interface) = crate::runtime::with_runtime(|runtime| {
                        runtime.network.interfaces.interface_nth(index).copied()
                    })
                    .flatten()
                    {
                        self.output.write_number(b"interface:", interface.id as u64);
                        self.output
                            .write_number(b"  device identity: ", interface.device.device_id);
                        self.output
                            .write_number(b"  rx packets: ", interface.rx_packets);
                        self.output
                            .write_number(b"  tx packets: ", interface.tx_packets);
                    }
                }
            }
            OperationId::NetworkAddressList => {
                let count = crate::runtime::with_runtime(|runtime| {
                    runtime.network.interfaces.address_count()
                })
                .unwrap_or(0);
                for index in 0..count {
                    if let Some(address) = crate::runtime::with_runtime(|runtime| {
                        runtime.network.interfaces.address_nth(index).copied()
                    })
                    .flatten()
                    {
                        self.output.write_number(b"address:", address.id as u64);
                        self.output
                            .write_number(b"  interface: ", address.interface_id as u64);
                        self.output
                            .write_number(b"  prefix: ", address.prefix_length as u64);
                    }
                }
            }
            OperationId::NetworkRouteList => {
                let count = crate::runtime::with_runtime(|runtime| {
                    runtime.network.interfaces.route_count()
                })
                .unwrap_or(0);
                for index in 0..count {
                    if let Some(route) = crate::runtime::with_runtime(|runtime| {
                        runtime.network.interfaces.route_nth(index).copied()
                    })
                    .flatten()
                    {
                        self.output.write_number(b"route:", route.id as u64);
                        self.output
                            .write_number(b"  interface: ", route.interface_id as u64);
                        self.output
                            .write_number(b"  prefix: ", route.prefix_length as u64);
                        self.output.write_number(b"  metric: ", route.metric as u64);
                    }
                }
            }
            OperationId::NetworkConnectionList | OperationId::NetworkConnectionInspect => {
                let count =
                    crate::runtime::with_runtime(|runtime| runtime.network.connections.count())
                        .unwrap_or(0);
                self.output
                    .write_number(b"authorized connections: ", count as u64);
            }
            OperationId::NetworkPolicyList | OperationId::NetworkPolicyInspect => {
                let count = crate::runtime::with_runtime(|runtime| runtime.network.policy.count())
                    .unwrap_or(0);
                self.output
                    .write_number(b"effective policy rules: ", count as u64);
            }
            OperationId::NetworkProfileList | OperationId::NetworkProfileInspect => {
                let count =
                    crate::runtime::with_runtime(|runtime| runtime.network.profiles.count())
                        .unwrap_or(0);
                let active =
                    crate::runtime::with_runtime(|runtime| runtime.network.profiles.active_id())
                        .unwrap_or(0);
                for index in 0..count {
                    if let Some(profile) = crate::runtime::with_runtime(|runtime| {
                        runtime.network.profiles.nth(index).copied()
                    })
                    .flatten()
                    {
                        self.output.write_number(
                            if profile.id == active {
                                b"active network-profile:"
                            } else {
                                b"network-profile:"
                            },
                            profile.id as u64,
                        );
                    }
                }
            }
            OperationId::NetworkDiagnostics => {
                let diagnostics =
                    crate::runtime::with_runtime(|runtime| runtime.network.diagnostics()).unwrap();
                self.output
                    .write_number(b"rx packets: ", diagnostics.rx_packets);
                self.output
                    .write_number(b"tx packets: ", diagnostics.tx_packets);
                self.output.write_number(b"drops: ", diagnostics.drops);
                self.output
                    .write_number(b"queue pressure: ", diagnostics.queue_pressure);
                self.output
                    .write_number(b"policy denials: ", diagnostics.policy_denials);
            }
            OperationId::ServiceDiscoverLocal => {
                let count =
                    crate::runtime::with_runtime(|runtime| runtime.network.discovery.count())
                        .unwrap_or(0);
                self.output
                    .write_number(b"discovered untrusted services: ", count as u64);
            }
            _ => return false,
        }
        true
    }

    // ------------------------=
    // FUNC: execute_identity_node
    // DESC: Executes identity, session, and preference schemas against the shared native services.
    // ------------------=
    fn execute_identity_node(
        &mut self,
        node: &crate::runtime::console_language::OperationNode<'_>,
    ) -> bool {
        if matches!(node.schema.domain, b"user" | b"group" | b"identity") {
            return self.execute_accounts_node(node);
        }
        use crate::runtime::identity::{
            AiProviderPolicy, IdentityError, VoiceActivation, WakeWord,
        };
        use crate::runtime::iop::OperationId;
        let argument = |name: &[u8]| {
            node.arguments
                .iter()
                .flatten()
                .find(|argument| argument.name == name)
                .map(|argument| argument.value)
        };
        let target_number = node
            .target
            .and_then(|target| parse_reference_number(target.value));
        let actor = self.current_user;
        let administrator = crate::runtime::with_runtime(|runtime| {
            runtime
                .identity
                .session_by_short(self.current_session.short())
                .map(|session| {
                    session.capabilities & crate::runtime::identity::SESSION_IDENTITY_MANAGE != 0
                })
                .unwrap_or(false)
        })
        .unwrap_or(false);
        let result: Result<(), IdentityError> = (|| match node.schema.operation {
            OperationId::MachineRead => {
                let machine = crate::runtime::with_runtime(|runtime| runtime.identity.machine())
                    .flatten()
                    .ok_or(IdentityError::NotFound)?;
                self.output
                    .write_number(b"id: machine:", machine.id.short());
                self.output
                    .write_segments(&[b"name: ", machine.display_name.as_bytes()]);
                self.output
                    .write_number(b"system generation: ", machine.system_generation);
                Ok(())
            }
            OperationId::MachineUpdate => {
                let name = argument(b"name").ok_or(IdentityError::InvalidInput)?;
                crate::runtime::with_runtime(|runtime| runtime.identity.update_machine_name(name))
                    .unwrap_or(Err(IdentityError::InvalidState))?;
                if crate::runtime::persist_identity_state() {
                    Ok(())
                } else {
                    Err(IdentityError::InvalidState)
                }
            }
            OperationId::CredentialCreate => {
                self.output
                    .write_line(b"Credential creation requires private masked entry in Settings.");
                Ok(())
            }
            OperationId::CredentialList => {
                let mut index = 0;
                while let Some(credential) =
                    crate::runtime::with_runtime(|runtime| runtime.identity.credential_nth(index))
                        .flatten()
                {
                    self.output
                        .write_number(b"credential:", credential.id.short());
                    self.output
                        .write_number(b"  owner user:", credential.owner.short());
                    index += 1;
                }
                Ok(())
            }
            OperationId::CredentialDelete => {
                let id = target_number.ok_or(IdentityError::InvalidInput)?;
                let credential = crate::runtime::with_runtime(|runtime| {
                    (0..crate::runtime::identity::MAX_CREDENTIALS).find_map(|index| {
                        runtime
                            .identity
                            .credential_nth(index)
                            .filter(|value| value.id.short() == id)
                    })
                })
                .flatten()
                .ok_or(IdentityError::NotFound)?;
                crate::runtime::with_runtime(|runtime| {
                    runtime
                        .identity
                        .revoke_credential(actor, credential.id, administrator)
                })
                .unwrap_or(Err(IdentityError::InvalidState))?;
                if crate::runtime::persist_identity_state() {
                    Ok(())
                } else {
                    Err(IdentityError::InvalidState)
                }
            }
            OperationId::SessionList => {
                let mut index = 0;
                while let Some(session) =
                    crate::runtime::with_runtime(|runtime| runtime.identity.session_nth(index))
                        .flatten()
                {
                    self.output.write_number(b"session:", session.id.short());
                    self.output.write_number(b"  user:", session.user.short());
                    index += 1;
                }
                Ok(())
            }
            OperationId::SessionRead => {
                let session = target_number
                    .and_then(|id| {
                        crate::runtime::with_runtime(|runtime| {
                            runtime.identity.session_by_short(id)
                        })
                        .flatten()
                    })
                    .ok_or(IdentityError::NotFound)?;
                if session.user != actor && !administrator {
                    return Err(IdentityError::AccessDenied);
                }
                self.output.write_number(b"session:", session.id.short());
                self.output
                    .write_number(b"capabilities: ", session.capabilities);
                Ok(())
            }
            OperationId::SessionLock => crate::runtime::with_runtime(|runtime| {
                runtime.identity.lock_session(self.current_session, actor)
            })
            .unwrap_or(Err(IdentityError::InvalidState)),
            OperationId::SessionEnd => {
                let session = target_number
                    .and_then(|id| {
                        crate::runtime::with_runtime(|runtime| {
                            runtime.identity.session_by_short(id)
                        })
                        .flatten()
                    })
                    .ok_or(IdentityError::NotFound)?;
                if session.id == self.current_session {
                    let _ = self.persist_desktop_layout();
                }
                crate::runtime::with_runtime(|runtime| {
                    runtime.identity.end_session(session.id, actor)
                })
                .unwrap_or(Err(IdentityError::InvalidState))
            }
            OperationId::PersonalSpaceRead => {
                let user = target_number
                    .and_then(|id| {
                        crate::runtime::with_runtime(|runtime| runtime.identity.user_by_short(id))
                            .flatten()
                    })
                    .map(|user| user.id)
                    .unwrap_or(actor);
                if user != actor && !administrator {
                    Err(IdentityError::AccessDenied)
                } else {
                    let ownership = crate::runtime::with_runtime(|runtime| {
                        runtime.identity.personal_space(user)
                    })
                    .flatten()
                    .ok_or(IdentityError::NotFound)?;
                    self.output
                        .write_number(b"owner user:", ownership.owner.short());
                    self.output
                        .write_number(b"personal-space:", ownership.space.short());
                    Ok(())
                }
            }
            OperationId::AiProfileRead => {
                let profile =
                    crate::runtime::with_runtime(|runtime| runtime.identity.ai_profile(actor))
                        .flatten()
                        .ok_or(IdentityError::NotFound)?;
                self.output.write_segments(&[
                    b"provider policy: ",
                    ai_policy_text(profile.provider_policy),
                ]);
                Ok(())
            }
            OperationId::AiProfileUpdate => {
                let policy = match argument(b"provider-policy") {
                    Some(b"prefer-local") => AiProviderPolicy::PreferLocal,
                    Some(b"ask-before-remote") => AiProviderPolicy::AskBeforeRemote,
                    Some(b"remote-allowed") => AiProviderPolicy::RemoteAllowed,
                    Some(b"local-only") => AiProviderPolicy::LocalOnly,
                    _ => return Err(IdentityError::InvalidInput),
                };
                crate::runtime::with_runtime(|runtime| {
                    runtime.identity.update_ai_profile(actor, actor, policy)
                })
                .unwrap_or(Err(IdentityError::InvalidState))?;
                if crate::runtime::persist_identity_state() {
                    Ok(())
                } else {
                    Err(IdentityError::InvalidState)
                }
            }
            OperationId::VoiceProfileRead => {
                let profile =
                    crate::runtime::with_runtime(|runtime| runtime.identity.voice_profile(actor))
                        .flatten()
                        .ok_or(IdentityError::NotFound)?;
                self.output.write_segments(&[
                    b"voice: ",
                    if profile.enabled {
                        b"enabled"
                    } else {
                        b"disabled"
                    },
                ]);
                self.output
                    .write_segments(&[b"wake word: ", profile.wake_word.phrase()]);
                Ok(())
            }
            OperationId::VoiceProfileUpdate => {
                let enabled = argument(b"enabled") == Some(b"true");
                let activation = if enabled {
                    VoiceActivation::Continuous
                } else {
                    VoiceActivation::Disabled
                };
                crate::runtime::with_runtime(|runtime| {
                    runtime
                        .identity
                        .update_voice_profile(actor, actor, enabled, activation)
                })
                .unwrap_or(Err(IdentityError::InvalidState))?;
                if let Some(wake_word) = argument(b"wake-word") {
                    let wake_word = if wake_word.eq_ignore_ascii_case(b"infinity") {
                        WakeWord::Infinity
                    } else if wake_word.eq_ignore_ascii_case(b"computer") {
                        WakeWord::Computer
                    } else {
                        return Err(IdentityError::InvalidInput);
                    };
                    if !crate::runtime::ai::with_ai_runtime(|runtime|
                        runtime.save_hermes_field(b"wake_word",wake_word.phrase())){
                        return Err(IdentityError::InvalidState);
                    }
                }
                if crate::runtime::persist_identity_state() {
                    Ok(())
                } else {
                    Err(IdentityError::InvalidState)
                }
            }
            OperationId::SettingsRead | OperationId::ProfileRead => {
                let profile =
                    crate::runtime::with_runtime(|runtime| runtime.identity.user_profile(actor))
                        .flatten()
                        .ok_or(IdentityError::NotFound)?;
                self.output
                    .write_segments(&[b"language: ", profile.language.as_bytes()]);
                self.output
                    .write_segments(&[b"region: ", profile.region.as_bytes()]);
                self.output
                    .write_segments(&[b"appearance.theme: ", profile.theme.as_bytes()]);
                Ok(())
            }
            OperationId::SettingsUpdate | OperationId::ProfileUpdate => {
                if argument(b"name") != Some(b"appearance.theme") {
                    Err(IdentityError::InvalidInput)
                } else {
                    let value = argument(b"value").ok_or(IdentityError::InvalidInput)?;
                    let light = value.eq_ignore_ascii_case(b"light") || value.eq_ignore_ascii_case(b"Diagnostic Light");
                    if !light && !value.eq_ignore_ascii_case(b"dark") && !value.eq_ignore_ascii_case(b"Cosmic Dark") {
                        return Err(IdentityError::InvalidInput);
                    }
                    if self.dispatch_setting(crate::runtime::ai::control::setting_command::Request::Theme(light)) {
                        Ok(())
                    } else {
                        Err(IdentityError::InvalidState)
                    }
                }
            }
            _ => Err(IdentityError::InvalidInput),
        })();
        match result {
            Ok(()) => self.output.write_line(b"Success"),
            Err(error) => return self.identity_error(error),
        }
        true
    }

    // ------------------------=
    // FUNC: identity_error
    // DESC: Renders a typed identity failure without exposing credential details.
    // ------------------=
    fn identity_error(&mut self, error: crate::runtime::identity::IdentityError) -> bool {
        self.output.fail(match error {
            crate::runtime::identity::IdentityError::AccessDenied | crate::runtime::identity::IdentityError::InvalidCredential => crate::runtime::console_execution::Diagnostic::Denied,
            crate::runtime::identity::IdentityError::InvalidInput => crate::runtime::console_execution::Diagnostic::Syntax,
            _ => crate::runtime::console_execution::Diagnostic::Unavailable,
        });
        self.output
            .write_segments(&[b"Identity operation failed: ", identity_error_text(error)]);
        true
    }

    // ------------------------=
    // FUNC: execute_runtime_command_for_operation
    // DESC: Bridges registered query operations to existing service adapters without reparsing output.
    // ------------------=
    fn execute_runtime_command_for_operation(
        &mut self,
        operation: crate::runtime::iop::OperationId,
    ) -> bool {
        use crate::runtime::iop::OperationId;
        let command: &[u8] = match operation {
            OperationId::ServiceList => b"service list",
            OperationId::RuntimeContexts => b"runtime contexts",
            OperationId::CapabilityList => b"capability list",
            OperationId::EventSubscriptions => b"event subscriptions",
            OperationId::IntentResolve => b"ai status",
            OperationId::ModelList => b"model list",
            OperationId::AgentList => b"agent list",
            OperationId::VoiceStatus => b"voice status",
            _ => {
                self.output
                    .write_line(b"Typed operation is registered but has no Console renderer yet.");
                return true;
            }
        };
        self.execute_runtime_command(command) || self.execute_ai_command(command)
    }

    // ------------------------=
    // FUNC: render_object_query
    // DESC: Executes a bounded native Object.Query and binds session references to its ObjectSet.
    // ------------------=
    fn render_object_query(&mut self, node: &crate::runtime::console_language::OperationNode<'_>) {
        let mut kind = None;
        let mut space = None;
        for argument in node.arguments.iter().flatten() {
            if argument.name == b"type" {
                kind = console_object_type(argument.value);
            }
            if argument.name == b"space" {
                space = console_space(argument.value);
            }
        }
        let mut ids = [[0u8; 16]; 16];
        let mut count = 0usize;
        for index in 0..16 {
            match crate::storage::object_query_nth(kind, space, index) {
                Ok(Some(result)) => {
                    ids[count] = result.object.id.0;
                    count += 1;
                    self.output.write_segments(&[
                        b"[",
                        &number_pair(count),
                        b"] ",
                        &result.display_name[..result.display_name_length as usize],
                    ]);
                    self.output.write_id(b"    obj:", result.object.id);
                }
                _ => break,
            }
        }
        self.language_session.bind_references(&ids[..count]);
        self.output.write_number(b"ObjectSet count: ", count as u64);
    }

    // ------------------------=
    // FUNC: render_typed_object_list
    // DESC: Renders first-class Project or Collection objects as a typed set.
    // ------------------=
    fn render_typed_object_list(&mut self, kind: crate::storage::object::ObjectType, label: &[u8]) {
        let mut count = 0;
        for index in 0..16 {
            match crate::storage::object_query_nth(Some(kind), None, index) {
                Ok(Some(result)) => {
                    self.output.write_segments(&[
                        b"- ",
                        &result.display_name[..result.display_name_length as usize],
                    ]);
                    self.output.write_id(b"  obj:", result.object.id);
                    count += 1;
                }
                _ => break,
            }
        }
        self.output.write_segments(&[label, b" result"]);
        self.output.write_number(b"Count: ", count);
    }

    // ------------------------=
    // FUNC: create_organization
    // DESC: Creates a first-class Project or Collection through native object storage.
    // ------------------=
    fn create_organization(
        &mut self,
        node: &crate::runtime::console_language::OperationNode<'_>,
        kind: crate::storage::object::ObjectType,
    ) {
        let Some(name) = node
            .arguments
            .iter()
            .flatten()
            .find(|argument| argument.name == b"name")
            .map(|argument| argument.value)
        else {
            self.output
                .write_line(b"MissingArgument: name is required.");
            return;
        };
        match crate::storage::organization_create(kind, name) {
            Ok(id) => {
                self.output
                    .write_segments(&[object_type_text(kind), b" created as a native object."]);
                self.output.write_id(b"Object ID: obj:", id);
            }
            Err(error) => self.storage_error(error),
        }
    }

    // ------------------------=
    // FUNC: inspect_organization
    // DESC: Resolves and renders Project or Collection metadata without treating its name as authority.
    // ------------------=
    fn inspect_organization(
        &mut self,
        node: &crate::runtime::console_language::OperationNode<'_>,
        kind: crate::storage::object::ObjectType,
    ) {
        let Some(target) = node.target else {
            self.output
                .write_line(b"MissingArgument: target is required.");
            return;
        };
        match crate::storage::organization_inspect(kind, target.value) {
            Ok(metadata) => {
                self.output
                    .write_segments(&[b"Type: ", object_type_text(metadata.kind)]);
                self.output.write_id(b"Object ID: obj:", metadata.object.id);
                self.output
                    .write_line(b"Name is a resolved reference, not authority.");
            }
            Err(error) => self.storage_error(error),
        }
    }

    // ------------------------=
    // FUNC: dispatch
    // DESC: Implements the dispatch operation.
    // ------------------=
    fn dispatch(&mut self, operation: SystemOperation) {
        match operation {
            SystemOperation::Help => self.help(),
            SystemOperation::ClearConsole => {
                self.output.clear();
                self.output.write_line(if self.mode == ConsoleMode::Repair {
                    b"InfinityOS Repair Environment"
                } else {
                    b"Infinity Console"
                });
                crate::output_text(b"[operation] console.clear\n");
            }
            SystemOperation::DeviceList => self.device_list(),
            SystemOperation::SystemStatus => self.system_status(),
            SystemOperation::SystemInfo => self.system_info(),
            SystemOperation::SystemGenerationInspect => self.system_generation(),
            SystemOperation::SystemBootStatus => self.system_boot(),
            SystemOperation::MemoryStatus => self.memory_status(),
            SystemOperation::ExitConsole => {
                if self.output.remote.is_some(){
                    if crate::ui::terminal_edit::inspect(|state|state.active&&!state.document.is_saved()){self.terminal_edit_close();}
                    else{self.remote_exit=true;self.output.write_line(b"Session closed.");}
                    return;
                }
                if self.mode == ConsoleMode::Desktop
                    && self.desktop_app == DesktopAppKind::CommandWindow
                {
                    self.enter_desktop();
                    return;
                }
                if self.system.live_profile {
                    self.show_startup();
                } else {
                    self.output
                        .write_line(b"Installed system console cannot exit to Recovery Node.");
                }
            }
            SystemOperation::Greeting => self.output.write_line(b"Hello there!"),
        }
    }

    // ------------------------=
    // FUNC: help
    // DESC: Implements the help operation.
    // ------------------=
    fn help(&mut self) {
        crate::output_text(b"[operation] help\n");
        self.output.write_line(b"Commands: help | clear | exit");
        self.output.write_line(b"work help | clipboard, history, checksums, backups, support report");
        self.output.write_line(b"device list");
        self.output
            .write_line(b"system status | system info | system generation | system boot");
        self.output.write_line(b"memory status | storage usage");
        self.output
            .write_line(b"object create|inspect|history|write|restore|remove|collect");
        self.output.write_line(b"namespace list|inspect|move|link");
        self.output
            .write_line(b"service list|inspect|restart | runtime contexts|inspect");
        self.output
            .write_line(b"capability list|inspect | event subscriptions|trace | system resources");
        self.output
            .write_line(b"ai status|trace|infer | model list|inspect | provider list | voice status | agent list");
    }

    // ------------------------=
    // FUNC: device_list
    // DESC: Implements the device list operation.
    // ------------------=
    fn device_list(&mut self) {
        crate::output_text(b"[operation] device.list\n");
        self.output
            .write_line(b"DEVICE       TYPE       DRIVER                 STATE");
        for device in self.system.devices {
            self.output.write_segments(&[
                device.name.as_bytes(),
                b"  ",
                device.kind.name(),
                b"  ",
                device.driver.as_bytes(),
                b"  ",
                device.state.name(),
            ]);
        }
    }

    // ------------------------=
    // FUNC: system_status
    // DESC: Implements the system status operation.
    // ------------------=
    fn system_status(&mut self) {
        let mut output = crate::runtime::console_execution::Bytes::new();
        crate::runtime::console_execution::render_system(&mut output, crate::runtime::console_execution::Environment {
            architecture: self.system.architecture, ready_devices: self.system.ready_device_count() as u8 });
        for line in output.bytes().split(|byte| *byte == b'\n').filter(|line| !line.is_empty()) { self.output.write_line(line); }
    }

    // ------------------------=
    // FUNC: system_generation
    // DESC: Implements the system generation operation.
    // ------------------=
    fn system_generation(&mut self) {
        crate::output_text(b"[operation] System.GenerationInspect\n");
        if !self.system.live_profile {
            self.output.write_line(b"Active generation: 1");
            self.output.write_line(b"State: ACTIVE");
            self.output.write_line(b"Build: 1");
            self.output
                .write_segments(&[b"Architecture: ", self.system.architecture]);
            self.output
                .write_line(b"Integrity: valid (verified by Infinity EFI)");
        } else {
            self.output.write_line(
                b"No installed generation is active in recovery/development boot mode.",
            );
        }
    }

    // ------------------------=
    // FUNC: system_boot
    // DESC: Implements the system boot operation.
    // ------------------=
    fn system_boot(&mut self) {
        crate::output_text(b"[operation] System.BootStatus\n");
        if !self.system.live_profile {
            self.output.write_line(b"Boot mode: Installed");
            self.output.write_line(b"Bootloader: Infinity EFI");
            self.output.write_line(b"Boot device: storage0");
            self.output.write_line(b"System Space: online");
            self.output.write_line(b"Generation: 1");
        } else {
            self.output.write_line(if cfg!(target_arch = "x86") {
                b"Boot mode: Development"
            } else {
                b"Boot mode: Recovery"
            });
            self.output.write_line(if cfg!(target_arch = "x86") {
                b"Bootloader: Infinity BIOS bootstrap"
            } else {
                b"Bootloader: Infinity EFI (installation media)"
            });
        }
    }

    // ------------------------=
    // FUNC: system_info
    // DESC: Implements the system info operation.
    // ------------------=
    fn system_info(&mut self) {
        crate::output_text(b"[operation] system.info\n");
        self.output.write_line(b"InfinityOS");
        self.output
            .write_segments(&[b"Architecture: ", self.system.architecture]);
        self.output
            .write_segments(&[b"Boot mode: ", self.system.boot_mode]);
        self.output.write_line(b"Kernel state: online");
        self.output.write_line(b"Build: development");
    }

    // ------------------------=
    // FUNC: memory_status
    // DESC: Implements the memory status operation.
    // ------------------=
    fn memory_status(&mut self) {
        crate::output_text(b"[operation] memory.status\n");
        self.output.write_line(b"Known boot memory state");
        self.output
            .write_number(b"Firmware map bytes: ", self.system.memory_map_size);
        self.output
            .write_number(b"Descriptor bytes: ", self.system.memory_descriptor_size);
        self.output
            .write_number(b"Descriptors: ", self.system.memory_descriptor_count());
        self.output.write_line(b"Kernel heap: not configured");
    }

    // ------------------------=
    // FUNC: execute_runtime_command
    // DESC: Implements the execute runtime command operation.
    // ------------------=
    fn execute_runtime_command(&mut self, command: &[u8]) -> bool {
        if self.automation_command(command) { return true; }
        #[cfg(all(feature="native-compiler",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
        if command==b"camera build" {
            let started=compiler_commands::camera_build(self).is_ok();
            self.output.write_line(if started {b"Building isolated capture client. After compilation: camera allow, then run the reported executable."}
                else {b"Cannot start camera client compilation: authenticate and ensure the compiler is idle and available."});
            return true;
        }
        #[cfg(all(feature="native-compiler",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
        if command==b"camera allow" || command==b"camera stop" {
            let owner=crate::runtime::execution::SecurityIdentity(self.current_session.0);
            if command==b"camera stop" {crate::drivers::camera::cancel(owner);self.output.write_line(b"Camera permission revoked; transport shutdown requested.");}
            else {
                let active=crate::runtime::with_runtime(|runtime|(0..crate::runtime::identity::MAX_SESSIONS)
                    .filter_map(|index|runtime.identity.session_nth(index))
                    .any(|session|session.id==self.current_session && session.user==self.current_user
                        && session.state==crate::runtime::identity::SessionState::Active)).unwrap_or(false);
                let granted=active && crate::drivers::camera::grant(owner);
                self.output.write_line(if granted {b"Camera permission granted for 30 seconds; each capture is limited to five seconds."}else{b"Camera unavailable, busy, or session not authenticated."});
            }
            return true;
        }
        if command == b"audio status" {
            self.output.write_line(if crate::drivers::audio::available() {
                b"HDA output ready: native PCM S16 stereo."
            } else { b"No supported HDA output route initialized." });
            self.output.write_line(if crate::drivers::audio::capture_available() { b"HDA capture route ready." } else { b"No supported HDA capture route." });
            if let Some(status) = crate::drivers::audio::capture_status() {
                use crate::runtime::audio::CaptureState;
                self.output.write_line(match status.state {
                    CaptureState::Idle => b"Capture: idle", CaptureState::Recording => b"Capture: recording",
                    CaptureState::Complete => b"Capture: complete", CaptureState::Cancelled => b"Capture: cancelled",
                    CaptureState::Denied => b"Capture: authority expired or revoked", CaptureState::DeviceLost => b"Capture: hardware failure",
                    CaptureState::Overrun => b"Capture: overrun (samples discarded)",
                });
                self.output.write_number(b"Sample rate: ", status.sample_rate as u64);
                self.output.write_number(b"Captured frames: ", status.frames);
                self.output.write_number(b"Peak sample: ", status.peak as u64);
            }
            return true;
        }
        if command == b"audio stop" {
            let owner = crate::runtime::execution::SecurityIdentity(self.current_session.0);
            self.output.write_line(if crate::drivers::audio::stop_capture(owner) { b"Capture stopped; private samples erased." } else { b"No caller-owned capture active." });
            return true;
        }
        if command == b"audio tone" || command == b"audio capture" {
            let recording = command == b"audio capture";
            use crate::runtime::{capability::CapabilityType, execution::SecurityIdentity};
            let owner = SecurityIdentity(self.current_session.0);
            let Some(now) = crate::ui::performance::monotonic_ns() else { return true; };
            let capability = crate::runtime::with_runtime(|runtime| {
                let active = (0..crate::runtime::identity::MAX_SESSIONS)
                    .filter_map(|i| runtime.identity.session_nth(i))
                    .any(|s| s.id == self.current_session && s.user == self.current_user &&
                        s.state == crate::runtime::identity::SessionState::Active);
                if !active { return None; }
                runtime.capabilities.grant(if recording { CapabilityType::AudioInput } else { CapabilityType::AudioOutput }, 0, 1, 0,
                    owner, owner, Some(now / 1_000_000_000 + 5), 0).ok()
            }).flatten();
            let started = capability.map(|cap| if recording { crate::drivers::audio::capture(owner, cap) } else { crate::drivers::audio::tone(owner, cap) }).unwrap_or(false);
            if !started { if let Some(cap) = capability { crate::runtime::with_runtime(|runtime| { let _ = runtime.capabilities.retire_leaf(cap, owner); }); } }
            self.output.write_line(if started && recording { b"Recording microphone for three seconds. audio stop cancels; audio status shows measurements." }
                else if started { b"Playing 440 Hz for two seconds." }
                else { b"Audio unavailable, busy, or permission denied." });
            return true;
        }
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        if geturl::execute(self, command) { return true; }
        #[cfg(feature="native-browser")]
        if browser_controller::execute(self,command) {return true;}
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        if command == b"https" || command.starts_with(b"https ") {
            use crate::drivers::https;
            let owner = crate::runtime::execution::SecurityIdentity(self.current_session.0);
            let active = crate::runtime::with_runtime(|runtime| {
                (0..crate::runtime::identity::MAX_SESSIONS).filter_map(|i| runtime.identity.session_nth(i)).any(|s| s.id == self.current_session && s.user == self.current_user && s.state == crate::runtime::identity::SessionState::Active)
            }).unwrap_or(false);
            if !active { self.output.write_line(b"HTTPS requires an active authenticated session."); return true; }
            let text = core::str::from_utf8(command).unwrap_or("");
            let mut words = text.split_ascii_whitespace(); let _ = words.next();
            match words.next() {
                Some("authorize") => { let confirmed=words.next()==Some("confirm=true") && words.next().is_none(); geturl::authorize(self,confirmed); }
                Some("get") => {
                    let parsed = (|| {
                        let host = words.next()?; let path = words.next()?;
                        let connect = words.next()?.parse::<u64>().ok()?;
                        let send = words.next()?.parse::<u64>().ok()?;
                        let receive = words.next()?.parse::<u64>().ok()?;
                        let resolve = words.next()?.parse::<u64>().ok()?;
                        if words.next().is_some() { return None; }
                        Some(https::get(owner,connect,send,receive,resolve,host,path))
                    })();
                    match parsed {
                        Some(Ok(())) => self.output.write_line(b"HTTPS request queued. Use https result or https cancel."),
                        Some(Err(_)) => self.output.write_line(b"HTTPS rejected: check session capabilities, policy, route, DNS and UTC clock."),
                        None => self.output.write_line(b"https get HOST /PATH CONNECT_CAP SEND_CAP RECEIVE_CAP RESOLVE_CAP"),
                    }
                }
                Some("result") => match https::take(owner) {
                    Ok(Some(Ok(response))) => { self.output.write_number(b"HTTP status: ",response.status as u64); self.output.write_number(b"Body bytes: ",response.length as u64); self.output.write_hex(b"Body: ",&response.bytes[..response.length]); }
                    Ok(Some(Err(_))) => self.output.write_line(b"HTTPS request failed or was cancelled."),
                    Ok(None) => self.output.write_line(b"HTTPS request is pending."),
                    Err(_) => self.output.write_line(b"No accessible HTTPS result."),
                },
                Some("cancel") => { let _ = https::cancel(owner); self.output.write_line(b"HTTPS cancellation requested for this session."); }
                _ => self.output.write_line(b"https get HOST /PATH CONNECT_CAP SEND_CAP RECEIVE_CAP RESOLVE_CAP | result | cancel"),
            }
            return true;
        }
        if command == b"task" || command == b"help task" {
            self.output
                .write_line(b"task - monitor and control live execution contexts");
            self.output
                .write_line(b"list | inspect HANDLE | launch APP | end HANDLE | relaunch HANDLE");
            self.output.write_line(
                b"pause HANDLE | resume HANDLE | throttle HANDLE cpu=N memory=N queue=N io=N",
            );
            return true;
        }
        if command == b"compute" || command == b"help compute" {
            self.output.write_line(b"compute - authorize, submit, inspect, cancel, and revoke distributed execution");
            self.output.write_line(b"authorize scope=N seconds=N confirm=true | authorize-cancel task=N seconds=N confirm=true");
            self.output.write_line(b"submit scope=N capability=N kind=checksum|counter|accelerator locality=local|remote|prefer-local|prefer-remote durability=pinned|restartable work=N memory=N cpu=N deadline=N [node=ID request-grant=N cancel-grant=N] [fallback=ID fallback-request-grant=N fallback-cancel-grant=N]");
            self.output.write_line(b"list | inspect TASK_ID | cancel TASK_ID COMPUTE_CANCEL_CAP | revoke CAPABILITY");
            return true;
        }
        if let Some(arguments) = command.strip_prefix(b"compute authorize ") {
            crate::output_text(b"[operation] Compute.Authorize\n");
            let scope = command_argument(arguments, b"scope").and_then(parse_u64_decimal).filter(|value| *value != 0);
            let seconds = command_argument(arguments, b"seconds").and_then(parse_u64_decimal).filter(|value| (1..=3600).contains(value));
            if scope.is_none() || seconds.is_none() { self.output.write_line(b"Usage: compute authorize scope=N seconds=1..3600 confirm=true"); return true; }
            if command_argument(arguments, b"confirm") != Some(b"true".as_slice()) { self.output.write_line(b"No authority changed. Repeat with confirm=true to approve this workload scope."); return true; }
            let Ok(lease) = crate::runtime::node_client::begin_capability_input(self.current_user, self.current_session) else { self.output.write_line(b"Trusted capability consent is unavailable."); return true; };
            let Some(now) = crate::runtime::node_client::clock() else { crate::runtime::with_runtime(|runtime| { let _ = runtime.ui.trusted.release_secure_input(lease); }); self.output.write_line(b"Compute authorization unavailable."); return true; };
            let caller = crate::runtime::execution::SecurityIdentity(self.current_session.0);
            let capability = crate::runtime::with_runtime(|runtime| runtime.capabilities.grant(crate::runtime::capability::CapabilityType::ComputeUse, scope.unwrap(), crate::runtime::compute::COMPUTE_RIGHT_EXECUTE, 0, caller, caller, Some(now.saturating_add(seconds.unwrap())), 0));
            crate::runtime::with_runtime(|runtime| { let _ = runtime.ui.trusted.release_secure_input(lease); });
            match capability {
                Some(Ok(capability)) => self.output.write_number(b"Compute capability: ", capability),
                _ => self.output.write_line(b"Compute authorization rejected."),
            }
            return true;
        }
        if let Some(arguments) = command.strip_prefix(b"compute authorize-cancel ") {
            crate::output_text(b"[operation] Compute.AuthorizeCancel\n");
            let task = command_argument(arguments, b"task").and_then(parse_u64_decimal).filter(|value| *value != 0);
            let seconds = command_argument(arguments, b"seconds").and_then(parse_u64_decimal).filter(|value| (1..=3600).contains(value));
            if task.is_none() || seconds.is_none() { self.output.write_line(b"Usage: compute authorize-cancel task=N seconds=1..3600 confirm=true"); return true; }
            if command_argument(arguments, b"confirm") != Some(b"true".as_slice()) { self.output.write_line(b"No authority changed. Repeat with confirm=true to approve cancellation for this task."); return true; }
            let Ok(lease) = crate::runtime::node_client::begin_capability_input(self.current_user, self.current_session) else { self.output.write_line(b"Trusted capability consent is unavailable."); return true; };
            let Some(now) = crate::runtime::node_client::clock() else { crate::runtime::with_runtime(|runtime| { let _ = runtime.ui.trusted.release_secure_input(lease); }); self.output.write_line(b"Compute authorization unavailable."); return true; };
            let caller = crate::runtime::execution::SecurityIdentity(self.current_session.0);
            let capability = crate::runtime::with_runtime(|runtime| runtime.capabilities.grant(crate::runtime::capability::CapabilityType::ComputeCancel, task.unwrap(), 1, 0, caller, caller, Some(now.saturating_add(seconds.unwrap())), 0));
            crate::runtime::with_runtime(|runtime| { let _ = runtime.ui.trusted.release_secure_input(lease); });
            match capability {
                Some(Ok(capability)) => self.output.write_number(b"Cancellation capability: ", capability),
                _ => self.output.write_line(b"Cancellation authorization rejected."),
            }
            return true;
        }
        if let Some(value) = command.strip_prefix(b"compute revoke ") {
            crate::output_text(b"[operation] Compute.Revoke\n");
            let Some(capability) = parse_u64_decimal(value) else { self.output.write_line(b"Usage: compute revoke CAPABILITY"); return true; };
            let caller = crate::runtime::execution::SecurityIdentity(self.current_session.0);
            let revoked = crate::runtime::with_runtime(|runtime| {
                let owned = runtime.capabilities.get(capability).is_some_and(|entry| entry.holder == caller && entry.issuer == caller && matches!(entry.kind, crate::runtime::capability::CapabilityType::ComputeUse | crate::runtime::capability::CapabilityType::ComputeCancel));
                owned && runtime.capabilities.revoke(capability).is_ok()
            });
            self.output.write_line(if revoked == Some(true) { b"Compute capability revoked." } else { b"Compute capability revocation rejected." });
            return true;
        }
        if let Some(arguments) = command.strip_prefix(b"compute submit ") {
            crate::output_text(b"[operation] Compute.Request\n");
            let Some(scope) = command_argument(arguments, b"scope").and_then(parse_u64_decimal).filter(|value| *value != 0) else { self.output.write_line(b"A nonzero workload scope is required."); return true; };
            let Some(capability_ref) = command_argument(arguments, b"capability").and_then(parse_u64_decimal) else { self.output.write_line(b"An explicit Compute.Use capability is required."); return true; };
            let workload_kind = match command_argument(arguments, b"kind") {
                Some(b"checksum") => crate::runtime::compute::WorkloadKind::CpuChecksum,
                Some(b"counter") => crate::runtime::compute::WorkloadKind::CpuBoundedCounter,
                Some(b"accelerator") => crate::runtime::compute::WorkloadKind::AcceleratorInferenceFixture,
                _ => { self.output.write_line(b"Kind must be checksum, counter, or accelerator."); return true; }
            };
            let locality = match command_argument(arguments, b"locality") {
                Some(b"local") => crate::runtime::compute::ComputeLocality::RequireLocal,
                Some(b"remote") => crate::runtime::compute::ComputeLocality::RequireRemote,
                Some(b"prefer-local") => crate::runtime::compute::ComputeLocality::PreferLocal,
                Some(b"prefer-remote") => crate::runtime::compute::ComputeLocality::PreferRemote,
                _ => { self.output.write_line(b"Locality must be local, remote, prefer-local, or prefer-remote."); return true; }
            };
            let durability = match command_argument(arguments, b"durability") {
                Some(b"pinned") => crate::runtime::compute::ComputeDurability::Pinned,
                Some(b"restartable") => crate::runtime::compute::ComputeDurability::Restartable,
                _ => { self.output.write_line(b"Durability must be pinned or restartable."); return true; }
            };
            let Some(work_units) = command_argument(arguments, b"work").and_then(parse_u32_decimal).filter(|value| (1..=1_000_000).contains(value)) else { self.output.write_line(b"Work must be between 1 and 1000000 units."); return true; };
            let Some(memory_bytes) = command_argument(arguments, b"memory").and_then(parse_u64_decimal).filter(|value| (1..=crate::runtime::compute::MAX_COMPUTE_MEMORY).contains(value)) else { self.output.write_line(b"Memory is outside the bounded compute limit."); return true; };
            let Some(cpu_units) = command_argument(arguments, b"cpu").and_then(parse_u64_decimal).and_then(|value| u16::try_from(value).ok()).filter(|value| (1..=64).contains(value)) else { self.output.write_line(b"CPU units must be between 1 and 64."); return true; };
            let Some(deadline_seconds) = command_argument(arguments, b"deadline").and_then(parse_u64_decimal).filter(|value| (1..=3600).contains(value)) else { self.output.write_line(b"Deadline must be between 1 and 3600 seconds."); return true; };
            let primary = command_argument(arguments, b"node").and_then(parse_node_id);
            let fallback = command_argument(arguments, b"fallback").and_then(parse_node_id);
            if fallback.is_some() && primary.is_none() { self.output.write_line(b"A fallback node requires a primary node."); return true; }
            if locality != crate::runtime::compute::ComputeLocality::RequireLocal && primary.is_none() { self.output.write_line(b"Remote-capable placement requires an explicit node and grants."); return true; }
            let primary_authority = if let Some(node) = primary {
                let Some(request_grant) = command_argument(arguments, b"request-grant").and_then(parse_u64_decimal) else { self.output.write_line(b"The primary node requires request-grant."); return true; };
                let Some(cancel_grant) = command_argument(arguments, b"cancel-grant").and_then(parse_u64_decimal) else { self.output.write_line(b"The primary node requires cancel-grant."); return true; };
                Some(crate::runtime::compute_operator::RemoteComputeAuthority { node, request_grant, cancel_grant })
            } else { None };
            let fallback_authority = if let Some(node) = fallback {
                let Some(request_grant) = command_argument(arguments, b"fallback-request-grant").and_then(parse_u64_decimal) else { self.output.write_line(b"The fallback node requires fallback-request-grant."); return true; };
                let Some(cancel_grant) = command_argument(arguments, b"fallback-cancel-grant").and_then(parse_u64_decimal) else { self.output.write_line(b"The fallback node requires fallback-cancel-grant."); return true; };
                Some(crate::runtime::compute_operator::RemoteComputeAuthority { node, request_grant, cancel_grant })
            } else { None };
            let Some(now) = crate::runtime::node_client::clock() else { self.output.write_line(b"Compute clock unavailable."); return true; };
            let mut workload_id = [0u8; 16]; workload_id[..8].copy_from_slice(&scope.to_le_bytes()); workload_id[8..].copy_from_slice(&now.to_le_bytes());
            let nodes = [primary.unwrap_or_default(), fallback.unwrap_or_default()];
            let empty_authority = crate::runtime::compute_operator::RemoteComputeAuthority { node: Default::default(), request_grant: 0, cancel_grant: 0 };
            let authorities = [primary_authority.unwrap_or(empty_authority), fallback_authority.unwrap_or(empty_authority)];
            let node_count = primary.is_some() as u8 + fallback.is_some() as u8;
            let request = crate::runtime::compute::ComputeRequestV1 { schema_version: crate::runtime::compute::COMPUTE_SCHEMA_VERSION, workload_kind, locality, durability, priority: 128, privacy_local_only: locality == crate::runtime::compute::ComputeLocality::RequireLocal, workload_id, input_refs: [[0; 16]; 2], allowed_nodes: nodes, allowed_node_count: node_count, allowed_domains: [0; 2], allowed_domain_count: 0, memory_bytes, deadline: now.saturating_add(deadline_seconds), correlation_id: now ^ scope, capability_ref, affinity: 0, anti_affinity: 0, work_units, cpu_units, restart_eligible: durability == crate::runtime::compute::ComputeDurability::Restartable, result_contract: crate::runtime::compute::COMPUTE_RESULT_CONTRACT_V1 };
            let caller = crate::runtime::execution::SecurityIdentity(self.current_session.0);
            match crate::runtime::submit_compute_request(request, caller, authorities, node_count, now) {
                Ok(task) => self.output.write_number(b"Distributed task: ", task),
                Err(error) => self.output.write_segments(&[b"Compute request rejected: ", compute_error_text(error)]),
            }
            return true;
        }
        if command == b"compute list" {
            crate::output_text(b"[operation] Compute.List\n");
            crate::runtime::with_runtime(|runtime| {
                self.output.write_line(b"DISTRIBUTED TASKS");
                for index in 0..runtime.compute.task_count() {
                    if let Some(task) = runtime.compute.task_nth(index) {
                        self.output.write_number(b"Task id: ", task.task_id);
                        self.output.write_segments(&[b"  State: ", compute_state_text(task.state)]);
                        self.output.write_hex(b"  Node: ", &task.node.0[..8]);
                        self.output.write_segments(&[b"  Policy: ", compute_locality_text(task.locality), b" / ", compute_durability_text(task.durability)]);
                        self.output.write_number(b"  Epoch: ", task.epoch as u64);
                        self.output.write_number(b"  CPU ticks: ", task.accounting.used_cpu_ticks);
                        self.output.write_number(b"  Memory bytes: ", task.accounting.reserved_memory_bytes);
                        self.output.write_number(b"  Restarts: ", task.accounting.restart_count as u64);
                        self.output.write_segments(&[b"  Result: ", compute_result_text(task)]);
                    }
                }
            });
            return true;
        }
        if let Some(value) = command.strip_prefix(b"compute inspect ") {
            crate::output_text(b"[operation] Compute.Inspect\n");
            let Some(task_id) = parse_u64_decimal(value) else { self.output.write_line(b"Usage: compute inspect TASK_ID"); return true; };
            crate::runtime::with_runtime(|runtime| match runtime.compute.inspect(task_id) {
                Ok(task) => {
                    self.output.write_number(b"Task id: ", task.task_id); self.output.write_number(b"Epoch: ", task.epoch as u64); self.output.write_segments(&[b"State: ", compute_state_text(task.state)]); self.output.write_hex(b"Node: ", &task.node.0); self.output.write_hex(b"Resource: ", &task.resource.0); self.output.write_segments(&[b"Placement: ", compute_locality_text(task.locality)]); self.output.write_segments(&[b"Durability: ", compute_durability_text(task.durability)]); self.output.write_number(b"Correlation: ", task.correlation_id); self.output.write_number(b"CPU ticks: ", task.accounting.used_cpu_ticks); self.output.write_number(b"Reserved CPU: ", task.accounting.reserved_cpu_units as u64); self.output.write_number(b"Reserved memory: ", task.accounting.reserved_memory_bytes); self.output.write_number(b"Started: ", task.accounting.started_at); self.output.write_number(b"Finished: ", task.accounting.finished_at); self.output.write_number(b"Restarts: ", task.accounting.restart_count as u64); self.output.write_segments(&[b"Result: ", compute_result_text(task)]); self.output.write_hex(b"Output digest: ", &task.output_digest);
                }
                Err(_) => self.output.write_line(b"Unknown distributed task."),
            });
            return true;
        }
        if let Some(arguments) = command.strip_prefix(b"compute cancel ") {
            crate::output_text(b"[operation] Compute.Cancel\n");
            let parsed = command_word(arguments, 0).and_then(parse_u64_decimal).zip(command_word(arguments, 1).and_then(parse_u64_decimal));
            let Some((task_id, capability)) = parsed else { self.output.write_line(b"Usage: compute cancel TASK_ID COMPUTE_CANCEL_CAP"); return true; };
            let caller = crate::runtime::execution::SecurityIdentity(self.current_session.0);
            let now = crate::runtime::node_client::clock().unwrap_or(0);
            let result = crate::runtime::with_runtime(|runtime| runtime.compute.cancel(task_id, caller, capability, &runtime.capabilities, &mut runtime.execution, &mut runtime.fabric_resources, now));
            self.output.write_line(if matches!(result, Some(Ok(()))) { b"Distributed task cancelled." } else { b"Cancellation rejected." });
            return true;
        }
        if command == b"task list" || command == b"tasks" {
            crate::output_text(b"[operation] Task.List\n");
            crate::runtime::with_runtime(|runtime| {
                self.output
                    .write_line(b"HANDLE  NAME                 STATE      CPU  MEMORY / LIMIT");
                for index in 0..runtime.task_manager.task_count(&runtime.execution) {
                    if let Some(task) = runtime.task_manager.task_nth(&runtime.execution, index) {
                        self.output
                            .write_number(b"Task handle: ", task.handle.0 as u64);
                        self.output.write_segments(&[
                            b"  ",
                            task_name(runtime,&task),
                            b"  ",
                            context_state_text(task.state),
                        ]);
                        self.output
                            .write_number(b"  CPU ticks: ", task.usage.cpu_ticks);
                        self.output
                            .write_number(b"  Memory limit: ", task.budget.memory_limit);
                    }
                }
            });
            return true;
        }
        if let Some(value) = command.strip_prefix(b"task inspect ") {
            crate::output_text(b"[operation] Task.Inspect\n");
            let Some(handle) = parse_u32(value)
                .map(|value| crate::runtime::execution::ContextHandle(value as u16))
            else {
                self.output.write_line(b"Usage: task inspect <handle>");
                return true;
            };
            crate::runtime::with_runtime(|runtime| {
                match runtime.task_manager.inspect(&runtime.execution, handle) {
                    Ok(task) => {
                        self.output.write_segments(&[
                            b"Name: ",
                            task_name(runtime,&task),
                        ]);
                        self.output
                            .write_segments(&[b"State: ", context_state_text(task.state)]);
                        self.output
                            .write_number(b"CPU ticks: ", task.usage.cpu_ticks);
                        self.output
                            .write_number(b"Memory bytes: ", task.usage.memory_bytes);
                        self.output
                            .write_number(b"Memory limit: ", task.budget.memory_limit);
                        self.output
                            .write_number(b"CPU weight: ", task.budget.cpu_weight as u64);
                        self.output
                            .write_number(b"Queue limit: ", task.budget.message_queue_limit as u64);
                        self.output
                            .write_number(b"I/O priority: ", task.budget.io_priority as u64);
                    }
                    Err(_) => self.output.write_line(b"Unknown task handle."),
                }
            });
            return true;
        }
        if let Some(name) = command.strip_prefix(b"task launch ") {
            crate::output_text(b"[operation] Task.Launch\n");
            let Some(image) = task_image_id(name) else {
                self.output.write_line(b"Unknown installed application.");
                return true;
            };
            if image == crate::runtime::task_manager::IMAGE_FILE_NAVIGATOR {
                if let Some(handle) = self.open_file_navigator_window(b"/home/default") {
                    self.output.write_number(b"Launched task: ", handle as u64);
                } else {
                    self.output.write_line(b"Application launch failed.");
                }
                return true;
            }
            let launched = crate::runtime::with_runtime(|runtime| {
                runtime.task_manager.launch(&mut runtime.execution, image)
            });
            match launched {
                Some(Ok(handle)) => {
                    self.output
                        .write_number(b"Launched task: ", handle.0 as u64);
                    match image {
                        crate::runtime::task_manager::IMAGE_TEXT_EDITOR => self.open_text_editor(),
                        crate::runtime::task_manager::IMAGE_TASK_MANAGER => {
                            self.open_task_manager()
                        }
                        _ => {}
                    }
                }
                _ => self.output.write_line(b"Application launch failed."),
            }
            return true;
        }
        for (prefix, action) in [
            (b"task end ".as_slice(), 0u8),
            (b"task relaunch ".as_slice(), 1),
            (b"task pause ".as_slice(), 2),
            (b"task resume ".as_slice(), 3),
        ] {
            if let Some(value) = command.strip_prefix(prefix) {
                let Some(handle) = parse_u32(value)
                    .map(|value| crate::runtime::execution::ContextHandle(value as u16))
                else {
                    self.output
                        .write_line(b"A numeric task handle is required.");
                    return true;
                };
                let task = crate::runtime::with_runtime(|runtime| {
                    runtime
                        .task_manager
                        .inspect(&runtime.execution, handle)
                        .ok()
                })
                .flatten();
                if task.is_some_and(|t|action==1 && (t.image_identity>=crate::runtime::task_manager::IMAGE_PROCESS_BASE || matches!(t.image_identity,crate::runtime::task_manager::IMAGE_NATIVE_C|crate::runtime::task_manager::IMAGE_NATIVE_PYTHON|crate::runtime::task_manager::IMAGE_PREVIEW)||t.image_identity.wrapping_sub(crate::runtime::task_manager::IMAGE_SCENE_BASE)<=32)){
                    self.output.write_line(b"Open this application normally to start a new process.");return true;
                }
                if action==0 && task.is_some_and(|t|t.image_identity==crate::runtime::task_manager::IMAGE_TEXT_EDITOR)&&(!self.editor_document.is_saved() || self.parked_dirty_tab().is_some()){
                    self.open_text_editor();self.request_editor_action(PendingDocumentAction::Close);return true;
                }
                let result = crate::runtime::with_runtime(|runtime| match action {
                    0 => runtime.task_manager.end(&mut runtime.execution, handle),
                    1 => runtime
                        .task_manager
                        .relaunch(&mut runtime.execution, handle),
                    2 => runtime.task_manager.pause(&mut runtime.execution, handle),
                    _ => runtime.task_manager.resume(&mut runtime.execution, handle),
                });
                self.output.write_line(if matches!(result, Some(Ok(()))) {
                    b"Task state updated."
                } else {
                    b"Task operation rejected; inspect state or system-task protection."
                });
                if action == 0 && matches!(result, Some(Ok(()))) {
                    if let Some(task) = task {
                        self.close_task_surface(task);
                    }
                } else if action == 1 && matches!(result, Some(Ok(()))) {
                    if let Some(task) = task {
                        self.reopen_task_surface(task);
                    }
                }
                return true;
            }
        }
        if let Some(arguments) = command.strip_prefix(b"task throttle ") {
            let Some(handle_text) = command_word(arguments, 0) else {
                self.output
                    .write_line(b"Usage: task throttle <handle> cpu=N memory=N queue=N io=N");
                return true;
            };
            let Some(handle_value) = parse_u32(handle_text) else {
                self.output
                    .write_line(b"A numeric task handle is required.");
                return true;
            };
            let handle = crate::runtime::execution::ContextHandle(handle_value as u16);
            let result =
                crate::runtime::with_runtime(|runtime| {
                    let task = runtime.task_manager.inspect(&runtime.execution, handle)?;
                    let mut budget = task.budget;
                    let mut priority = task.priority;
                    for index in 1..7 {
                        let Some(setting) = command_word(arguments, index) else {
                            break;
                        };
                        let Some((name, value)) = split_once(setting, b'=') else {
                            return Err(
                                crate::runtime::task_manager::TaskManagerError::InvalidBudget,
                            );
                        };
                        match name {
                            b"cpu" => budget.cpu_weight = parse_u32(value)
                                .ok_or(
                                    crate::runtime::task_manager::TaskManagerError::InvalidBudget,
                                )?
                                .min(u16::MAX as u32)
                                as u16,
                            b"memory" => {
                                budget.memory_limit = parse_u32(value).ok_or(
                                    crate::runtime::task_manager::TaskManagerError::InvalidBudget,
                                )? as u64
                            }
                            b"queue" => budget.message_queue_limit = parse_u32(value)
                                .ok_or(
                                    crate::runtime::task_manager::TaskManagerError::InvalidBudget,
                                )?
                                .min(u16::MAX as u32)
                                as u16,
                            b"io" => budget.io_priority = parse_u32(value)
                                .ok_or(
                                    crate::runtime::task_manager::TaskManagerError::InvalidBudget,
                                )?
                                .min(u8::MAX as u32)
                                as u8,
                            b"priority" => priority = match value {
                                b"background" => {
                                    crate::runtime::execution::PriorityClass::Background
                                }
                                b"interactive" => crate::runtime::execution::PriorityClass::Normal,
                                b"system" => crate::runtime::execution::PriorityClass::System,
                                b"critical" => crate::runtime::execution::PriorityClass::Critical,
                                _ => return Err(
                                    crate::runtime::task_manager::TaskManagerError::InvalidBudget,
                                ),
                            },
                            _ => {
                                return Err(
                                    crate::runtime::task_manager::TaskManagerError::InvalidBudget,
                                )
                            }
                        }
                    }
                    runtime
                        .task_manager
                        .throttle(&mut runtime.execution, handle, budget, priority)
                });
            self.output.write_line(if matches!(result, Some(Ok(()))) {
                b"Task resource limits and scheduling priority updated."
            } else {
                b"Throttle rejected."
            });
            return true;
        }
        if command == b"service list" || command == b"show me running services" {
            crate::output_text(b"[operation] Service.List\n");
            crate::runtime::with_runtime(|runtime| {
                self.output.write_line(b"SERVICE       VERSION  STATE");
                for index in 0..runtime.services.count() {
                    if let Some(service) = runtime.services.nth(index) {
                        self.output.write_segments(&[
                            service_name(service.manifest.service_id),
                            b"  v1  ",
                            service_state_text(service.state),
                        ]);
                    }
                }
            });
            return true;
        }
        if let Some(name) = command.strip_prefix(b"service inspect ") {
            crate::output_text(b"[operation] Service.Inspect\n");
            let Some(id) = service_id(name) else {
                self.output.write_line(b"Unknown service.");
                return true;
            };
            crate::runtime::with_runtime(|runtime| {
                if let Some(service) = runtime.services.inspect(id) {
                    self.output
                        .write_segments(&[b"Service: ", service_name(id)]);
                    self.output.write_number(
                        b"Manifest version: ",
                        service.manifest.format_version as u64,
                    );
                    self.output
                        .write_number(b"Service version: ", service.manifest.version as u64);
                    self.output
                        .write_segments(&[b"State: ", service_state_text(service.state)]);
                    self.output
                        .write_number(b"Dependencies: ", service.manifest.dependency_count as u64);
                    self.output
                        .write_number(b"Operations: ", service.manifest.operation_count as u64);
                    self.output
                        .write_number(b"Memory budget: ", service.manifest.resources.memory_limit);
                }
            });
            return true;
        }
        if let Some(name) = command.strip_prefix(b"service restart ") {
            crate::output_text(b"[operation] Service.Restart\n");
            let Some(id) = service_id(name) else {
                self.output.write_line(b"Unknown service.");
                return true;
            };
            crate::runtime::with_runtime(|runtime| {
                match runtime.services.restart(id, &mut runtime.execution, 0) {
                    Ok(()) => {
                        runtime.start_all(0);
                        self.output
                            .write_line(b"Restart requested; readiness re-established.")
                    }
                    Err(_) => self.output.write_line(b"Service restart failed."),
                }
            });
            return true;
        }
        if command == b"runtime contexts" {
            crate::output_text(b"[operation] Runtime.Contexts\n");
            crate::runtime::with_runtime(|runtime| {
                self.output
                    .write_number(b"Execution contexts: ", runtime.execution.count() as u64);
                for index in 0..runtime.execution.count() {
                    if let Some(context) = runtime.execution.nth(index) {
                        self.output.write_segments(&[
                            b"ctx ",
                            service_name(context.service_identity),
                            b" isolated-region",
                        ]);
                    }
                }
            });
            return true;
        }
        if let Some(value) = command.strip_prefix(b"runtime inspect ") {
            crate::output_text(b"[operation] Runtime.Inspect\n");
            if let Some(handle) = parse_u32(value) {
                crate::runtime::with_runtime(|runtime| {
                    if let Some(context) = runtime
                        .execution
                        .get(crate::runtime::execution::ContextHandle(handle as u16))
                    {
                        self.output
                            .write_number(b"Context handle: ", context.handle.0 as u64);
                        self.output.write_segments(&[
                            b"Service identity: ",
                            service_name(context.service_identity),
                        ]);
                        self.output
                            .write_number(b"Memory limit: ", context.budget.memory_limit);
                        self.output
                            .write_number(b"CPU ticks: ", context.usage.cpu_ticks);
                        self.output
                            .write_number(b"Queue depth: ", context.usage.queued_messages as u64);
                    } else {
                        self.output.write_line(b"Unknown execution context.")
                    }
                });
            }
            return true;
        }
        if command == b"capability list" {
            crate::output_text(b"[operation] Capability.List\n");
            crate::runtime::with_runtime(|runtime| {
                self.output.write_number(
                    b"Explicit capabilities: ",
                    runtime.capabilities.count() as u64,
                );
                self.output
                    .write_line(b"No ambient administrator authority.");
            });
            return true;
        }
        if let Some(value) = command.strip_prefix(b"capability inspect ") {
            crate::output_text(b"[operation] Capability.Inspect\n");
            if let Some(id) = parse_u32(value) {
                crate::runtime::with_runtime(|runtime| {
                    if let Some(capability) = runtime.capabilities.get(id as u64) {
                        self.output.write_number(b"Capability ID: ", capability.id);
                        self.output.write_number(b"Target: ", capability.target);
                        self.output
                            .write_number(b"Rights mask: ", capability.rights as u64);
                        self.output.write_line(if capability.revoked {
                            b"State: revoked"
                        } else {
                            b"State: active"
                        });
                    } else {
                        self.output.write_line(b"Unknown capability.")
                    }
                });
            }
            return true;
        }
        if command == b"event subscriptions" {
            crate::output_text(b"[operation] Event.Subscriptions\n");
            crate::runtime::with_runtime(|runtime| {
                self.output.write_number(
                    b"Active leased subscriptions: ",
                    runtime.events.subscription_count() as u64,
                )
            });
            return true;
        }
        if command == b"event trace" {
            crate::output_text(b"[operation] Event.Trace\n");
            crate::runtime::with_runtime(|runtime| {
                self.output.write_number(
                    b"Durable security records: ",
                    runtime.events.record_count() as u64,
                );
                self.output
                    .write_line(b"Trace IDs preserve correlation and causation.");
            });
            return true;
        }
        if command == b"system resources" {
            crate::output_text(b"[operation] Runtime.Resources\n");
            crate::runtime::with_runtime(|runtime| {
                let mut memory = 0u64;
                let mut ticks = 0u64;
                let mut queues = 0u64;
                for index in 0..runtime.execution.count() {
                    if let Some(context) = runtime.execution.nth(index) {
                        memory += context.usage.memory_bytes;
                        ticks += context.usage.cpu_ticks;
                        queues += context.usage.queued_messages as u64;
                    }
                }
                self.output
                    .write_number(b"Contexts: ", runtime.execution.count() as u64);
                self.output
                    .write_number(b"Accounted memory bytes: ", memory);
                self.output.write_number(b"CPU dispatch ticks: ", ticks);
                self.output.write_number(b"Queued messages: ", queues);
                self.output.write_line(b"Memory pressure: normal");
            });
            return true;
        }
        false
    }

    // ------------------------=
    // FUNC: execute_ai_command
    // DESC: Projects typed AI, model, provider, voice, and agent state into the human console.
    // ------------------=
    fn execute_ai_command(&mut self, command: &[u8]) -> bool {
        if self.image_command(command) {return true;}
        if self.llm_command(command) { return true; }
        use crate::runtime::ai::{model::LOCAL_INTENT_MODEL_ID, types::DataLocality};
        for (alias, id) in [
            (b"hermes".as_slice(), crate::runtime::ai::chat::HERMES_MODEL_ID),
            (b"bonsai".as_slice(), crate::runtime::ai::chat::BONSAI_MODEL_ID),
        ] {
            for prefix in [b"model inspect ".as_slice(), b"model select ", b"model test ", b"model bench "] {
                if command.strip_prefix(prefix) != Some(alias) { continue; }
                if id == crate::runtime::ai::chat::BONSAI_MODEL_ID && prefix != b"model inspect " {
                    self.output.fail(crate::runtime::console_execution::Diagnostic::Unsupported);
                    self.output.write_line(b"Bonsai is coding-only. Request source generation, updates or repair in the editor; Hermes handles chat and advice.");
                    return true;
                }
                if self.output.remote.is_some() && prefix!=b"model inspect " {
                    if !self.workplace_authorized(false)||!self.ai_chat_allowed(){self.output.fail(crate::runtime::console_execution::Diagnostic::Denied);return true;}
                    if !crate::runtime::ai::with_ai_runtime(|ai|ai.native_ready(id)){
                        self.output.fail(crate::runtime::console_execution::Diagnostic::Unavailable);
                        self.output.write_line(b"This model is not loaded.");return true;
                    }
                    self.remote_model=Some(id);
                    if prefix==b"model select " {self.output.write_line(b"Model selected for this shell.");}
                    else {self.llm_command(b"ai ask hello");}
                    return true;
                }
                crate::runtime::ai::with_ai_runtime(|ai| {
                    let metadata = if id == crate::runtime::ai::chat::BONSAI_MODEL_ID {
                        crate::runtime::ai::chat::BONSAI_MODEL
                    } else {
                        let Some(model) = crate::runtime::ai::chat::CHAT_MODELS.iter().find(|m| m.id == id) else { return; };
                        *model
                    };
                    self.output.write_line(metadata.name);
                    self.output.write_line(metadata.description);
                    self.output.write_line(if ai.native_ready(id) { b"Loaded: local CPU" } else { b"Unloaded / not installed" });
                    if prefix == b"model inspect " {
                        if let Some(model) = ai.models.inspect(id) {
                            self.output.write_number(b"Model bytes: ", model.size);
                            self.output.write_number(b"Reserved bytes: ", model.requirements.memory_bytes);
                            self.output.write_number(b"Capability mask: ", model.capabilities as u64);
                        }
                    } else if ai.chat.generation_state != crate::runtime::ai::chat::GenerationState::Running && ai.native_ready(id) {
                        if (prefix == b"model test " || prefix == b"model bench ") && !ai.chat.input().is_empty() {
                            self.output.write_line(b"Composer is not empty; test not started.");
                        } else {
                            if prefix == b"model bench " && !ai.reset_native_benchmark() { return; }
                            let Some(entry) = crate::runtime::ai::chat::CHAT_MODELS.iter().position(|m| m.id == id) else { return; };
                            let previous = ai.chat.selected_model();
                            ai.chat.select_model_index(entry);
                            if previous != ai.chat.selected_model() { crate::bootstrap::system_ui_settings_changed(); }
                            if prefix == b"model test " || prefix == b"model bench " {
                                for byte in b"hello" { ai.chat.push_input(*byte); }
                                self.output.write_line(if ai.submit_chat() { b"Native test queued: hello" } else { b"Native test unavailable" });
                            }
                        }
                    }
                });
                return true;
            }
        }
        if command == b"ai compute" {
            crate::runtime::ai::with_ai_runtime(|ai| {
                if let Some((_, workers, bytes)) = ai.native_profile() {
                    self.output.write_number(b"Request Q4 worker us: ", workers[0] / 1000);
                    self.output.write_number(b"Request Q6 worker us: ", workers[1] / 1000);
                    self.output.write_number(b"Request completed-job wait us: ", workers[2] / 1000);
                    self.output.write_number(b"Inference allocated bytes (fixed high-water): ", bytes as u64);
                    self.output.write_number(b"Online workers: ", crate::runtime::ai::qwen::workers::online() as u64);
                }
            });
            return true;
        }
        if command == b"ai profile" {
            crate::runtime::ai::with_ai_runtime(|ai| {
                if let Some((profile, _, _)) = ai.native_profile() {
                    let mut times = profile.phase_ns;
                    for _ in 0..5 {
                        let mut largest = 0;
                        for i in 1..times.len() { if times[i] > times[largest] { largest = i; } }
                        self.output.write_number(match largest {
                            0 => b"RMSNorm us: ", 1 => b"Q projection/poll us: ",
                            2 => b"K projection/poll us: ", 3 => b"V projection/poll us: ",
                            4 => b"RoPE/KV write us: ", 5 => b"Attention us: ",
                            6 => b"Attention output/poll us: ", 7 => b"Residual/RMS us: ",
                            8 => b"MLP gate/poll us: ", 9 => b"MLP up/poll us: ",
                            10 => b"SiLU us: ", 11 => b"MLP down/poll us: ",
                            12 => b"Residual/final RMS us: ", 13 => b"Vocabulary/poll/sample us: ",
                            _ => b"Other phase us: ",
                        }, times[largest] / 1000);
                        times[largest] = 0;
                    }
                }
            });
            return true;
        }
        if command == b"ai bench timing" {
            crate::runtime::ai::with_ai_runtime(|ai| {
                self.output.write_number(b"Output tokens: ", ai.qwen_tokens);
                self.output.write_number(b"Decode us: ", ai.qwen_decode_ns / 1000);
                self.output.write_number(b"TTFT us: ", ai.qwen_metrics.first_token_ns / 1000);
                self.output.write_number(b"Widget visible us: ", ai.qwen_metrics.first_visible_response_ns / 1000);
                self.output.write_number(b"Total us: ", ai.qwen_metrics.total_response_ns / 1000);
                self.output.write_number(b"BSP compute us: ", (ai.qwen_metrics.prefill_work_ns + ai.qwen_metrics.decode_work_ns) / 1000);
            });
            return true;
        }
        if command == b"ai workers" {
            let (compute, idle) = crate::runtime::ai::qwen::workers::profile_ms();
            self.output.write_number(b"Online workers: ", crate::runtime::ai::qwen::workers::online() as u64);
            self.output.write_number(b"Completed jobs: ", crate::runtime::ai::qwen::workers::completed() as u64);
            self.output.write_number(b"Summed worker compute milliseconds: ", compute);
            self.output.write_number(b"Summed completed-job idle milliseconds: ", idle);
            return true;
        }
        if command == b"ai timing" {
            crate::runtime::ai::with_ai_runtime(|ai| {
                self.output.write_number(b"Output tokens: ", ai.qwen_tokens);
                self.output.write_number(b"Decode milliseconds: ", ai.qwen_decode_ns / 1_000_000);
                self.output.write_number(b"First token milliseconds: ", ai.qwen_metrics.first_token_ns / 1_000_000);
                self.output.write_number(b"Widget visible milliseconds: ", ai.qwen_metrics.first_visible_response_ns / 1_000_000);
                self.output.write_number(b"BSP prefill milliseconds: ", ai.qwen_metrics.prefill_work_ns / 1_000_000);
                self.output.write_number(b"BSP decode milliseconds: ", ai.qwen_metrics.decode_work_ns / 1_000_000);
                self.output.write_number(b"Maximum pump microseconds: ", ai.qwen_metrics.max_pump_ns / 1_000);
                self.output.write_number(b"Total response milliseconds: ", ai.qwen_metrics.total_response_ns / 1_000_000);
            });
            return true;
        }
        if command == b"ai status" {
            let mut output = crate::runtime::console_execution::Bytes::new();
            crate::runtime::console_execution::render_ai(&mut output);
            for line in output.bytes().split(|byte| *byte == b'\n').filter(|line| !line.is_empty()) { self.output.write_line(line); }
            return true;
        }
        if command == b"model list" {
            crate::output_text(b"[operation] Model.List\n");
            crate::runtime::ai::with_ai_runtime(|ai| {
                self.output
                    .write_number(b"Registered native models: ", ai.models.count() as u64);
                for index in 0..ai.models.count() {
                    if let Some(model) = ai.models.nth(index) {
                        self.output.write_segments(&[
                            if model.id == crate::runtime::ai::chat::BONSAI_MODEL_ID {
                                b"PrismML Ternary Bonsai 2 27B (coding only)"
                            } else {crate::runtime::ai::chat::CHAT_MODELS.iter().find(|entry| entry.id == model.id).map_or(b"Local model".as_slice(), |entry| entry.name)},
                            b"  provider=local  state=",
                            if model.install_state
                                == crate::runtime::ai::types::InstallState::Loaded
                            {
                                b"loaded"
                            } else {
                                b"unloaded"
                            },
                        ]);
                    }
                }
            });
            return true;
        }
        if command == b"model inspect local-intent-v1" {
            crate::output_text(b"[operation] Model.Inspect\n");
            crate::runtime::ai::with_ai_runtime(|ai| {
                if let Some(model) = ai.models.inspect(LOCAL_INTENT_MODEL_ID) {
                    self.output
                        .write_number(b"Model identity: ", model.id as u64);
                    self.output.write_number(b"Version: ", model.version as u64);
                    self.output
                        .write_line(b"Adapter: Infinity native quantized linear");
                    self.output
                        .write_line(b"Capabilities: intent-resolution, classification");
                    self.output
                        .write_line(b"Install class: SYSTEM OPTIONAL (bundled development model)");
                    self.output
                        .write_number(b"Model checksum: ", model.checksum as u64);
                    self.output.write_line(if model.object_ref == [0; 16] {
                        b"Object binding: immutable live-media payload"
                    } else {
                        b"Object binding: native System object"
                    });
                    self.output.write_line(b"Processing: LOCAL");
                }
            });
            return true;
        }
        if command == b"provider list" {
            crate::output_text(b"[operation] AI.ProviderList\n");
            self.output
                .write_line(b"local-cpu  ready  LOCAL  offline-capable");
            self.output
                .write_line(b"remote       SCAFFOLDED  disabled by policy");
            return true;
        }
        #[cfg(target_os = "none")]
        if command == b"voice conversation start" || command == b"voice listen" {
            self.set_voice_microphone_enabled(true);
            let started = crate::runtime::ai::voice_conversation::start(crate::runtime::execution::SecurityIdentity(self.current_session.0));
            self.output.write_line(if started { b"Local voice enabled. Microphone listens between replies. voice stop mutes." }
                else { b"Voice unavailable: requires an idle local-model chat, active login, and native microphone." });
            return true;
        }
        #[cfg(target_os = "none")]
        if command.starts_with(b"voice say ") {
            use crate::runtime::{capability::CapabilityType, execution::SecurityIdentity};
            let owner = SecurityIdentity(self.current_session.0);
            let now = crate::runtime::ai::qwen::workers::clock_ns() / 1_000_000_000;
            let capability = crate::runtime::with_runtime(|runtime| {
                let active = (0..crate::runtime::identity::MAX_SESSIONS)
                    .filter_map(|i| runtime.identity.session_nth(i))
                    .any(|s| s.id == self.current_session && s.user == self.current_user &&
                        s.state == crate::runtime::identity::SessionState::Active);
                if !active { return None; }
                runtime.capabilities.grant(CapabilityType::AudioOutput, 0, 1, 0,
                    owner, owner, Some(now + crate::runtime::ai::voice_output::OUTPUT_LEASE_SECONDS), 0).ok()
            }).flatten();
            let started = capability.map(|cap| crate::runtime::ai::voice_output::submit(owner, cap, &command[10..]).is_ok()).unwrap_or(false);
            if !started { if let Some(cap) = capability { crate::runtime::with_runtime(|r| { let _ = r.capabilities.retire_leaf(cap, owner); }); } }
            self.output.write_line(if started { b"Native speech queued. voice stop cancels; voice status shows progress." }
                else { b"Speech rejected: requires an active session, a free worker, and 1-160 printable English characters." });
            return true;
        }
        #[cfg(target_os = "none")]
        if command == b"voice stop" || command == b"voice conversation stop" {
            self.set_voice_microphone_enabled(false);
            crate::runtime::ai::voice_conversation::stop(crate::runtime::execution::SecurityIdentity(self.current_session.0));
            crate::runtime::ai::voice_output::stop(crate::runtime::execution::SecurityIdentity(self.current_session.0));
            self.output.write_line(b"Voice output cancellation requested.");
            return true;
        }
        if command == b"voice devices" {
            self.output.write_line(if crate::drivers::audio::available() { b"Native HDA playback ready." } else { b"No native playback route." });
            self.output.write_line(if crate::drivers::audio::capture_available() { b"Native HDA microphone ready." } else { b"No native capture route." });
            return true;
        }
        if command == b"voice status" {
            crate::output_text(b"[operation] Voice.Status\n");
            #[cfg(not(target_os="none"))]
            crate::runtime::ai::with_ai_runtime(|ai| {
                self.output.write_segments(&[
                    b"Voice session: ",
                    if ai.voice.state() == crate::runtime::ai::voice::VoiceState::Idle {
                        b"idle"
                    } else {
                        b"active"
                    },
                ]);
            });
            #[cfg(target_os = "none")]
            {
                let status = crate::runtime::ai::voice_output::status();
                let selected = crate::runtime::with_runtime(|r| r.identity.voice_profile(self.current_user)).flatten().map(|p| p.output_voice as usize).unwrap_or(0).min(4);
                self.output.write_segments(&[b"Speech provider: native Kokoro / ", crate::runtime::identity::OUTPUT_VOICE_NAMES[selected], b" / 24 kHz"]);
                self.output.write_number(b"Native speech state: ", status.state as u64);
                self.output.write_number(b"Speech source frames: ", status.frames as u64);
                self.output.write_number(b"Synthesis milliseconds: ", status.synthesis_ns / 1_000_000);
                self.output.write_number(b"Synthesis arena peak bytes: ", status.peak_bytes as u64);
                self.output.write_number(b"Speech error: ", status.error as u64);
            }
            #[cfg(target_os = "none")]
            {
                let (state, level) = crate::runtime::ai::voice_conversation::state();
                use crate::runtime::ai::voice_conversation::State;
                self.output.write_line(match state {
                    State::Off=>b"Voice: off", State::Starting=>b"Voice: preparing local models",
                    State::Listening=>b"Voice: listening (voice stop mutes)",
                    State::Recognizing=>b"Voice: recognizing locally",State::Submitting=>b"Voice: waiting for local model",
                    State::Thinking=>b"Voice: Hermes responding",
                    State::Speaking=>b"Voice: speaking",State::Stopping=>b"Voice: stopping",State::Failed=>b"Voice: unavailable",
                });
                let recognition = crate::runtime::ai::voice_input::status();
                self.output.write_number(b"Conversation state: ", state as u64);
                self.output.write_number(b"Microphone level: ", level as u64);
                if let Some(threshold) = crate::runtime::ai::voice_conversation::microphone_threshold() {
                    self.output.write_number(b"Microphone speech threshold: ", threshold as u64);
                }
                if let Some(capture)=crate::drivers::audio::capture_status() {
                    self.output.write_number(b"Microphone capture state: ",capture.state as u64);
                    self.output.write_number(b"Microphone captured frames: ",capture.frames);
                }
                self.output.write_number(b"Recognition milliseconds: ", recognition.elapsed_ns / 1_000_000);
                self.output.write_number(b"Recognition heap bytes: ", recognition.heap_bytes as u64);
                self.output.write_number(b"Recognition error: ", recognition.error as u64);
                let log = crate::runtime::ai::pipeline_log::status();
                self.output.write_line(b"AI audio logs: /Logs/ai.audiopipeline/");
                self.output.write_number(b"Durable log batches: ", log[0]);
                self.output.write_number(b"Log write failures: ", log[1]);
                self.output.write_number(b"Log records dropped: ", log[2]);
                self.output.write_number(b"Last log write microseconds: ", log[3] / 1000);
            }
            return true;
        }
        if command == b"agent list" {
            crate::output_text(b"[operation] Agent.List\n");
            crate::runtime::ai::with_ai_runtime(|ai| {
                self.output
                    .write_number(b"Defined constrained agents: ", ai.agents.count() as u64);
                self.output
                    .write_number(b"Queued agent tasks: ", ai.agents.queue_depth() as u64);
            });
            self.output
                .write_line(b"Agents receive no inherited user authority.");
            return true;
        }
        if command == b"ai trace" {
            crate::output_text(b"[operation] AI.Trace\n");
            crate::runtime::ai::with_ai_runtime(|ai| {
                if let Some(result) = ai.last_result() {
                    self.output
                        .write_number(b"Correlation: ", result.correlation_id);
                    self.output.write_number(b"Model: ", result.model as u64);
                    self.output
                        .write_line(if result.locality == DataLocality::Local {
                            b"Processing: LOCAL; data left device: no"
                        } else {
                            b"Processing: REMOTE; data left device: yes"
                        });
                    self.output
                        .write_number(b"Confidence: ", result.confidence_milli as u64);
                    self.output
                        .write_number(b"Context classes: ", result.context_classes as u64);
                    if let Some(plan) = ai.last_plan() {
                        if let Some(operation) = plan.operations[0] {
                            self.output.write_number(
                                b"Result operation ID: ",
                                operation.operation.machine_id() as u64,
                            );
                        }
                    }
                } else {
                    self.output.write_line(b"No completed inference to trace.");
                }
            });
            return true;
        }
        if let Some(input) = command.strip_prefix(b"ai infer ") {
            crate::output_text(b"[operation] Intent.Resolve\n");
            let correlation = command_correlation(input);
            let plan = crate::runtime::with_runtime(|runtime| {
                runtime.resolve_console_intent(input, 0, correlation)
            })
            .and_then(Result::ok);
            if let Some(plan) = plan {
                self.output
                    .write_line(b"Typed IntentPlan proposed; not executed.");
                self.output
                    .write_number(b"Confidence: ", plan.confidence_milli as u64);
                self.output
                    .write_number(b"Correlation: ", plan.correlation_id);
                self.output
                    .write_line(b"Processing: LOCAL; data left device: no");
                self.output.write_line(if plan.ambiguous {
                    b"Plan state: needs clarification"
                } else {
                    b"Plan state: validated"
                });
            } else {
                self.output
                    .write_line(b"Local model could not form a confident typed plan.");
            }
            return true;
        }
        false
    }

    // ------------------------=
    // FUNC: execute_storage_command
    // DESC: Implements the execute storage command operation.
    // ------------------=
    fn execute_storage_command(&mut self, command: &[u8]) -> bool {
        use crate::storage;
        if command == b"storage usage" {
            crate::output_text(b"[operation] storage.usage\n");
            match storage::storage_usage() {
                Ok((used, total, generation)) => {
                    self.output
                        .write_line(b"Infinity Pool Object Allocation (4 KiB blocks)");
                    self.output.write_number(b"Total blocks: ", total as u64);
                    self.output.write_number(b"Allocated blocks: ", used as u64);
                    self.output
                        .write_number(b"Available blocks: ", total.saturating_sub(used) as u64);
                    if let Ok(by_space) = storage::storage_usage_by_space() {
                        self.output.write_number(b"System: ", by_space[0] as u64);
                        self.output.write_number(b"Personal: ", by_space[1] as u64);
                        self.output
                            .write_number(b"Applications: ", by_space[2] as u64);
                        self.output.write_number(b"Recovery: ", by_space[3] as u64);
                    }
                    self.output
                        .write_number(b"Committed generation: ", generation);
                }
                Err(e) => self.storage_error(e),
            }
            return true;
        }
        if command == b"namespace list"
            || command.starts_with(b"namespace list ")
            || command == b"show my files"
        {
            crate::output_text(b"[operation] namespace.list\n");
            let prefix = if command == b"show my files" {
                b"/home/default".as_slice()
            } else {
                command.strip_prefix(b"namespace list ").unwrap_or(b"/")
            };
            let mut path = [0u8; 95];
            let mut shown = 0;
            for index in 0..crate::storage::object::PUBLIC_NAMESPACE_CAPACITY {
                if let Some((n, _)) = storage::namespace_entry(index, &mut path) {
                    if path[..n].starts_with(prefix) {
                        self.output.write_line(&path[..n]);
                        shown += 1;
                    }
                }
            }
            if shown == 0 {
                self.output.write_line(b"No namespace entries found.");
            }
            return true;
        }
        if let Some(path) = command.strip_prefix(b"namespace inspect ") {
            crate::output_text(b"[operation] namespace.inspect\n");
            let mut data = [0u8; 4096];
            match storage::object_read_path(path, None, &mut data) {
                Ok((id, size)) => {
                    self.output.write_id(b"Object ID: obj:", id);
                    self.output.write_number(b"Content bytes: ", size as u64);
                }
                Err(e) => self.storage_error(e),
            }
            return true;
        }
        if let Some(args) = command.strip_prefix(b"namespace move ") {
            if let Some((from, to)) = split_once(args, b' ') {
                crate::output_text(b"[operation] namespace.move\n");
                match storage::namespace_move(from, to) {
                    Ok(()) => self
                        .output
                        .write_line(b"Namespace relationship moved; object identity unchanged."),
                    Err(e) => self.storage_error(e),
                }
            } else {
                self.output
                    .write_line(b"Usage: namespace move <old-path> <new-path>");
            }
            return true;
        }
        if let Some(args) = command.strip_prefix(b"namespace link ") {
            if let Some((from, to)) = split_once(args, b' ') {
                crate::output_text(b"[operation] namespace.attach\n");
                match storage::namespace_link(from, to) {
                    Ok(id) => self
                        .output
                        .write_id(b"Attached direct reference to obj:", id),
                    Err(e) => self.storage_error(e),
                }
            } else {
                self.output
                    .write_line(b"Usage: namespace link <existing-path> <new-path>");
            }
            return true;
        }
        let create_name = command
            .strip_prefix(b"object create ")
            .or_else(|| command.strip_prefix(b"create a note called "));
        if let Some(name) = create_name {
            let mut path = [0u8; 95];
            let base = b"/home/default/documents/";
            if base.len() + name.len() > path.len() {
                self.output.write_line(b"Object name is too long.");
                return true;
            }
            path[..base.len()].copy_from_slice(base);
            path[base.len()..base.len() + name.len()].copy_from_slice(name);
            crate::output_text(b"[operation] object.create\n");
            match storage::object_create_note_at(name, b"", &path[..base.len() + name.len()]) {
                Ok(id) => {
                    self.output.write_id(b"Created obj:", id);
                    self.output
                        .write_segments(&[b"Attached: ", &path[..base.len() + name.len()]]);
                }
                Err(e) => self.storage_error(e),
            }
            return true;
        }
        if command.starts_with(b"move ") && command.ends_with(b" into archive") {
            let name = &command[5..command.len() - 13];
            let mut from = [0u8; 95];
            let mut to = [0u8; 95];
            let fb = b"/home/default/documents/";
            let tb = b"/home/default/archive/";
            if fb.len() + name.len() <= 95 && tb.len() + name.len() <= 95 {
                from[..fb.len()].copy_from_slice(fb);
                from[fb.len()..fb.len() + name.len()].copy_from_slice(name);
                to[..tb.len()].copy_from_slice(tb);
                to[tb.len()..tb.len() + name.len()].copy_from_slice(name);
                match storage::namespace_move(
                    &from[..fb.len() + name.len()],
                    &to[..tb.len() + name.len()],
                ) {
                    Ok(()) => self
                        .output
                        .write_line(b"Moved to archive; object identity unchanged."),
                    Err(e) => self.storage_error(e),
                }
            } else {
                self.output.write_line(b"Object name is too long.");
            }
            return true;
        }
        if let Some(args) = command.strip_prefix(b"object write ") {
            if let Some((path, content)) = split_once(args, b' ') {
                crate::output_text(b"[operation] object.update\n");
                match storage::object_write_path(path, content) {
                    Ok(v) => self.output.write_number(b"Committed version: ", v as u64),
                    Err(e) => self.storage_error(e),
                }
            } else {
                self.output
                    .write_line(b"Usage: object write <path> <content>");
            }
            return true;
        }
        if let Some(path) = command.strip_prefix(b"object inspect ") {
            crate::output_text(b"[operation] object.inspect\n");
            match storage::object_inspect_path(path) {
                Ok((m, refs)) => {
                    self.output.write_id(b"Object ID: obj:", m.object.id);
                    self.output
                        .write_segments(&[b"Type: ", object_type_text(m.kind)]);
                    self.output
                        .write_segments(&[b"Space: ", space_text(m.space)]);
                    self.output
                        .write_number(b"Current version: ", m.current_version as u64);
                    self.output.write_number(b"Size: ", m.logical_size as u64);
                    self.output.write_number(b"Created generation: ", m.created);
                    self.output
                        .write_number(b"Modified generation: ", m.modified);
                    self.output.write_number(b"Namespace refs: ", refs as u64);
                    self.output.write_line(b"Integrity: valid");
                }
                Err(e) => self.storage_error(e),
            }
            return true;
        }
        if let Some(path) = command.strip_prefix(b"object read ") {
            crate::output_text(b"[operation] object.read\n");
            let mut data = [0u8; 4096];
            match storage::object_read_path(path, None, &mut data) {
                Ok((id, n)) => {
                    self.output.write_id(b"Object ID: obj:", id);
                    self.output
                        .write_segments(&[b"Content: ", &data[..n.min(80)]]);
                }
                Err(e) => self.storage_error(e),
            }
            return true;
        }
        if let Some(path) = command.strip_prefix(b"object history ") {
            crate::output_text(b"[operation] object.history\n");
            match storage::object_history(path) {
                Ok((id, count, current)) => {
                    self.output.write_id(b"Object ID: obj:", id);
                    self.output
                        .write_number(b"Versions retained: ", count as u64);
                    self.output
                        .write_number(b"Current version: ", current as u64);
                    for i in 0..count {
                        if let Ok((version, is_current)) = storage::object_history_version(path, i)
                        {
                            self.output.write_number(
                                if is_current {
                                    b"Version (current): "
                                } else {
                                    b"Version: "
                                },
                                version as u64,
                            );
                        }
                    }
                }
                Err(e) => self.storage_error(e),
            }
            return true;
        }
        if let Some(name) = command.strip_prefix(b"show the previous versions of ") {
            let base = b"/home/default/documents/";
            let mut path = [0u8; 95];
            if base.len() + name.len() <= 95 {
                path[..base.len()].copy_from_slice(base);
                path[base.len()..base.len() + name.len()].copy_from_slice(name);
                match storage::object_history(&path[..base.len() + name.len()]) {
                    Ok((id, count, current)) => {
                        self.output.write_id(b"Object ID: obj:", id);
                        self.output
                            .write_number(b"Versions retained: ", count as u64);
                        self.output
                            .write_number(b"Current version: ", current as u64);
                    }
                    Err(e) => self.storage_error(e),
                }
            } else {
                self.output.write_line(b"Object name is too long.");
            }
            return true;
        }
        if let Some(args) = command.strip_prefix(b"object restore ") {
            if let Some((path, version)) = split_once(args, b' ') {
                if let Some(v) = parse_u32(version) {
                    crate::output_text(b"[operation] object.restore\n");
                    match storage::object_restore(path, v) {
                        Ok(new) => self
                            .output
                            .write_number(b"Restored as new version: ", new as u64),
                        Err(e) => self.storage_error(e),
                    }
                } else {
                    self.output.write_line(b"Invalid version number.");
                }
            } else {
                self.output
                    .write_line(b"Usage: object restore <path> <version>");
            }
            return true;
        }
        if let Some(path) = command.strip_prefix(b"object remove ") {
            crate::output_text(b"[operation] object.remove\n");
            match storage::object_remove_path(path) {
                Ok(id) => self.output.write_id(
                    b"Namespace detached / object tombstoned if unreferenced: obj:",
                    id,
                ),
                Err(e) => self.storage_error(e),
            }
            return true;
        }
        if command == b"object collect" {
            crate::output_text(b"[operation] object.collect\n");
            match storage::object_collect() {
                Ok(blocks) => self
                    .output
                    .write_number(b"Reclaimed 4 KiB blocks: ", blocks as u64),
                Err(e) => self.storage_error(e),
            }
            return true;
        }
        false
    }

    // ------------------------=
    // FUNC: storage_error
    // DESC: Implements the storage error operation.
    // ------------------=
    fn storage_error(&mut self, error: crate::storage::object::ObjectError) {
        self.output
            .write_segments(&[b"Storage error: ", object_error_text(error)]);
    }
}

impl ConsoleOutput {
    // ------------------------=
    // FUNC: write_id
    // DESC: Writes or updates write id data.
    // ------------------=
    fn write_id(&mut self, label: &[u8], id: crate::storage::object::ObjectId) {
        let hex = b"0123456789ABCDEF";
        let mut text = [0u8; 32];
        for i in 0..16 {
            text[i * 2] = hex[(id.0[i] >> 4) as usize];
            text[i * 2 + 1] = hex[(id.0[i] & 15) as usize];
        }
        self.write_segments(&[label, &text]);
    }
}

// ------------------------=
// FUNC: split_once
// DESC: Implements the split once operation.
// ------------------=
fn split_once(bytes: &[u8], separator: u8) -> Option<(&[u8], &[u8])> {
    let at = bytes.iter().position(|x| *x == separator)?;
    if at == 0 || at + 1 >= bytes.len() {
        None
    } else {
        Some((&bytes[..at], &bytes[at + 1..]))
    }
}

// ------------------------=
// FUNC: command_word
// DESC: Returns one whitespace-delimited command word without allocating or evaluating text.
// ------------------=
fn command_word(command: &[u8], index: usize) -> Option<&[u8]> {
    command
        .split(|byte| byte.is_ascii_whitespace())
        .filter(|word| !word.is_empty())
        .nth(index)
}

// ------------------------=
// FUNC: command_argument
// DESC: Returns one exact name=value argument from a bounded raw Console command without allocating.
// ------------------=
fn command_argument<'a>(arguments: &'a [u8], name: &[u8]) -> Option<&'a [u8]> {
    arguments
        .split(|byte| byte.is_ascii_whitespace())
        .filter_map(|word| split_once(word, b'='))
        .find(|(candidate, _)| *candidate == name)
        .map(|(_, value)| value)
}

// ------------------------=
// FUNC: node_argument
// DESC: Returns one validated typed argument from a parsed node operation without reparsing command text.
// ------------------=
fn node_argument<'a>(
    node: &'a crate::runtime::console_language::OperationNode<'a>,
    name: &[u8],
) -> Option<&'a [u8]> {
    node.arguments
        .iter()
        .flatten()
        .find(|argument| argument.name == name)
        .map(|argument| argument.value)
}

// ------------------------=
// FUNC: parse_u64_decimal
// DESC: Parses a bounded unsigned decimal Console reference without allocation.
// ------------------=
fn parse_u64_decimal(value: &[u8]) -> Option<u64> {
    if value.is_empty() || value.iter().any(|byte| !byte.is_ascii_digit()) {
        return None;
    }
    value.iter().try_fold(0u64, |number, byte| {
        number.checked_mul(10)?.checked_add((byte - b'0') as u64)
    })
}

// ------------------------=
// FUNC: parse_u32_decimal
// DESC: Parses a bounded unsigned 32-bit Console value without allocation.
// ------------------=
fn parse_u32_decimal(value: &[u8]) -> Option<u32> {
    u32::try_from(parse_u64_decimal(value)?).ok()
}

// ------------------------=
// FUNC: parse_node_id
// DESC: Decodes a complete 256-bit hexadecimal NodeId so mutable list position never becomes authority identity.
// ------------------=
fn parse_node_id(value: &[u8]) -> Option<crate::runtime::node::types::NodeId> {
    if value.len() != 64 {
        return None;
    }
    let mut bytes = [0u8; 32];
    for index in 0..32 {
        let high = hex_nibble(value[index * 2])?;
        let low = hex_nibble(value[index * 2 + 1])?;
        bytes[index] = high << 4 | low;
    }
    Some(crate::runtime::node::types::NodeId(bytes))
}

// ------------------------=
// FUNC: node_endpoint_text
// DESC: Formats a validated public IPv4 endpoint into bounded human-readable dotted decimal without allocating.
// ------------------=
fn node_endpoint_text(address: &[u8], port: u16) -> ([u8; 24], usize) {
    let mut out = [0; 24]; let mut length = 0;
    for (index, byte) in address.iter().take(4).enumerate() {
        if index != 0 { out[length] = b'.'; length += 1; }
        length += write_decimal(&mut out[length..], *byte as usize);
    }
    out[length] = b':'; length += 1; length += write_decimal(&mut out[length..], port as usize);
    (out, length)
}

// ------------------------=
// FUNC: hex_nibble
// DESC: Converts one ASCII hexadecimal digit into its four-bit value.
// ------------------=
fn hex_nibble(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        b'A'..=b'F' => Some(value - b'A' + 10),
        _ => None,
    }
}

// ------------------------=
// FUNC: node_policy_category
// DESC: Resolves the stable twelve-category node policy index from its deterministic human name.
// ------------------=
fn node_policy_category(value: &[u8]) -> Option<usize> {
    [
        b"object".as_slice(),
        b"namespace",
        b"compute",
        b"ai",
        b"service",
        b"event",
        b"storage",
        b"clipboard",
        b"device",
        b"diagnostics",
        b"mesh",
        b"administrative",
    ]
    .iter()
    .position(|candidate| *candidate == value)
}

// ------------------------=
// FUNC: is_node_console_mutation
// DESC: Identifies the explicitly implemented Milestone 9 mutations that may execute after deterministic parsing.
// ------------------=
fn is_node_console_mutation(operation: crate::runtime::iop::OperationId) -> bool {
    use crate::runtime::iop::OperationId;
    matches!(
        operation,
        OperationId::NodePairBegin
            | OperationId::NodeLinkConfigure
            | OperationId::NodeLinkRemove
            | OperationId::NodeSessionOpen
            | OperationId::NodePairConfirm
            | OperationId::NodePairCancel
            | OperationId::NodeTrustUpdate
            | OperationId::NodeRevokeTrust
            | OperationId::NodeBlock
            | OperationId::NodeUnblock
            | OperationId::NodeSessionClose
            | OperationId::NodeCapabilityGrant
            | OperationId::NodeCapabilityRevoke
            | OperationId::NodePolicyUpdate
            | OperationId::MeshPolicyUpdate
            | OperationId::MeshMemberAdd
            | OperationId::MeshMemberRemove
            | OperationId::NodeJoin
            | OperationId::NodeLeave
    )
}

// ------------------------=
// FUNC: node_event_for_operation
// DESC: Maps a committed node mutation to its bounded post-commit IEF notification type.
// ------------------=
fn node_event_for_operation(operation: crate::runtime::iop::OperationId) -> u32 {
    use crate::runtime::iop::OperationId;
    match operation {
        OperationId::NodePairBegin => crate::runtime::EVENT_NODE_PAIRING_REQUESTED,
        OperationId::NodePairConfirm => crate::runtime::EVENT_NODE_PAIRED,
        OperationId::NodePairCancel => crate::runtime::EVENT_NODE_PAIRING_REJECTED,
        OperationId::NodeTrustUpdate => crate::runtime::EVENT_NODE_TRUST_CHANGED,
        OperationId::NodeRevokeTrust => crate::runtime::EVENT_NODE_TRUST_REVOKED,
        OperationId::NodeBlock => crate::runtime::EVENT_NODE_BLOCKED,
        OperationId::NodeUnblock => crate::runtime::EVENT_NODE_UNBLOCKED,
        OperationId::NodeSessionClose => crate::runtime::EVENT_NODE_SESSION_CLOSED,
        OperationId::NodeJoin | OperationId::MeshMemberAdd => crate::runtime::EVENT_NODE_JOINED,
        OperationId::NodeLeave | OperationId::MeshMemberRemove => crate::runtime::EVENT_NODE_LEFT,
        OperationId::NodePolicyUpdate | OperationId::MeshPolicyUpdate => {
            crate::runtime::EVENT_NODE_TRUST_CHANGED
        }
        _ => 0,
    }
}

// ------------------------=
// FUNC: command_tail
// DESC: Returns the trimmed command remainder after a fixed number of words.
// ------------------=
fn command_tail(command: &[u8], words: usize) -> Option<&[u8]> {
    let mut at = 0usize;
    let mut consumed = 0usize;
    while at < command.len() && consumed < words {
        while at < command.len() && command[at].is_ascii_whitespace() {
            at += 1;
        }
        if at == command.len() {
            return None;
        }
        while at < command.len() && !command[at].is_ascii_whitespace() {
            at += 1;
        }
        consumed += 1;
    }
    while at < command.len() && command[at].is_ascii_whitespace() {
        at += 1;
    }
    (at < command.len()).then_some(&command[at..])
}

// ------------------------=
// FUNC: unquote_command_tail
// DESC: Removes one matching quote pair from a validated declarative alias template.
// ------------------=
fn unquote_command_tail(value: &[u8]) -> &[u8] {
    if value.len() >= 2
        && matches!(
            (value.first(), value.last()),
            (Some(b'"'), Some(b'"')) | (Some(b'\''), Some(b'\''))
        )
    {
        &value[1..value.len() - 1]
    } else {
        value
    }
}

// ------------------------=
// FUNC: immediate_namespace_child
// DESC: Distinguishes direct children from deeper bounded tree projections.
// ------------------=
fn immediate_namespace_child(parent: &[u8], candidate: &[u8]) -> bool {
    if !candidate.starts_with(parent) || candidate.len() <= parent.len() {
        return false;
    }
    let suffix = if parent == b"/" {
        &candidate[1..]
    } else if candidate.get(parent.len()) == Some(&b'/') {
        &candidate[parent.len() + 1..]
    } else {
        return false;
    };
    !suffix.is_empty() && !suffix.contains(&b'/')
}

// ------------------------=
// FUNC: navigator_child_nth
// DESC: Resolves one direct child from the active namespace without exposing descendants as rows.
// ------------------=
fn navigator_child_nth(
    parent: &[u8],
    requested: usize,
) -> Option<crate::storage::object::NamespaceListResult> {
    let requested = requested
        .checked_sub(crate::runtime::object_navigation::FILE_NAVIGATOR_NAVIGATION_ENTRY_COUNT)?;
    let descending = crate::runtime::with_runtime(|runtime| {
        runtime
            .file_navigator
            .map(|navigator| navigator.sort_descending)
    })
    .flatten()
    .unwrap_or(false);
    crate::storage::namespace_child_nth_sorted(parent, requested, descending)
        .ok()
        .flatten()
}

// ------------------------=
// FUNC: navigator_child_count
// DESC: Counts direct children for File Navigator status and bounded keyboard selection.
// ------------------=
fn navigator_child_count(parent: &[u8]) -> usize {
    crate::storage::namespace_child_count(parent)
        .unwrap_or(0)
        .saturating_add(crate::runtime::object_navigation::FILE_NAVIGATOR_NAVIGATION_ENTRY_COUNT)
}

// ------------------------=
// FUNC: write_decimal
// DESC: Writes a positive decimal suffix into a bounded File Navigator name buffer.
// ------------------=
fn write_decimal(destination: &mut [u8], mut value: usize) -> usize {
    let mut reversed = [0u8; 20];
    let mut length = 0usize;
    loop {
        reversed[length] = b'0' + (value % 10) as u8;
        length += 1;
        value /= 10;
        if value == 0 || length == reversed.len() {
            break;
        }
    }
    let written = length.min(destination.len());
    for index in 0..written {
        destination[index] = reversed[length - index - 1];
    }
    written
}

// ------------------------=
// FUNC: ascii_contains_case_insensitive
// DESC: Performs bounded capability-safe ASCII search matching without locale ambiguity.
// ------------------=
fn ascii_contains_case_insensitive(value: &[u8], query: &[u8]) -> bool {
    query.is_empty()
        || value.windows(query.len()).any(|window| {
            window
                .iter()
                .zip(query.iter())
                .all(|(left, right)| left.eq_ignore_ascii_case(right))
        })
}

// ------------------------=
// FUNC: profile_id_text
// DESC: Formats a stable Shell Profile ID for transparent alias diagnostics.
// ------------------=
fn profile_id_text(value: u32) -> [u8; 10] {
    let mut output = *b"0000000000";
    let mut remaining = value;
    for index in (0..output.len()).rev() {
        output[index] = b'0' + (remaining % 10) as u8;
        remaining /= 10;
    }
    output
}

// ------------------------=
// FUNC: home_location_path
// DESC: Maps File Navigator sidebar rows to configured native Namespace references.
// ------------------=
fn home_location_path(location: usize) -> &'static [u8] {
    if location == 11 { return b"/"; }
    [
        b"/home/default".as_slice(),
        b"/home/default",
        crate::storage::object::DOCUMENTS_PATH,
        b"/home/default/downloads",
        b"/home/default/pictures",
        b"/home/default/music",
        b"/home/default/videos",
        b"/home/default/projects",
        b"/trash",
    ][location.min(8)]
}

// ------------------------=
// FUNC: number_pair
// DESC: Formats a bounded Console result index as two decimal bytes.
// ------------------=
fn number_pair(value: usize) -> [u8; 2] {
    [b'0' + ((value / 10) % 10) as u8, b'0' + (value % 10) as u8]
}
// ------------------------=
// FUNC: parse_u32
// DESC: Implements the parse u32 operation.
// ------------------=
fn parse_u32(bytes: &[u8]) -> Option<u32> {
    let mut value = 0u32;
    if bytes.is_empty() {
        return None;
    }
    for b in bytes {
        if !b.is_ascii_digit() {
            return None;
        }
        value = value.checked_mul(10)?.checked_add((b - b'0') as u32)?;
    }
    Some(value)
}

// ------------------------=
// FUNC: command_correlation
// DESC: Derives a stable non-secret correlation identifier for one console request.
// ------------------=
fn command_correlation(bytes: &[u8]) -> u64 {
    let mut value = 0xcbf2_9ce4_8422_2325u64;
    for byte in bytes {
        value = (value ^ *byte as u64).wrapping_mul(0x100_0000_01b3);
    }
    value
}

// ------------------------=
// FUNC: system_operation_from_iop
// DESC: Converts the local model's closed IOP proposal into an executable console operation.
// ------------------=
fn system_operation_from_iop(
    operation: crate::runtime::iop::OperationId,
) -> Option<SystemOperation> {
    use crate::runtime::iop::OperationId;
    match operation {
        OperationId::SystemStatus => Some(SystemOperation::SystemStatus),
        OperationId::DeviceList => Some(SystemOperation::DeviceList),
        OperationId::SystemInfo => Some(SystemOperation::SystemInfo),
        OperationId::SystemBootStatus => Some(SystemOperation::SystemBootStatus),
        OperationId::MemoryStatus => Some(SystemOperation::MemoryStatus),
        _ => None,
    }
}
// ------------------------=
// FUNC: service_id
// DESC: Implements the service id operation.
// ------------------=
fn service_id(name: &[u8]) -> Option<u32> {
    if name==b"ai" { return Some(crate::runtime::service::SERVICE_AI); }
    (1..=crate::runtime::service::MAX_SERVICES as u32).find(|id|service_name(*id)==name)
}
// ------------------------=
// FUNC: service_name
// DESC: Implements the service name operation.
// ------------------=
fn service_name(id: u32) -> &'static [u8] {
    use crate::runtime::service::*;
    match id {
        SERVICE_RUNTIME => b"runtime",
        SERVICE_DEVICE => b"device",
        SERVICE_STORAGE => b"storage",
        SERVICE_OBJECT => b"object",
        SERVICE_NAMESPACE => b"namespace",
        SERVICE_EVENT => b"event",
        SERVICE_CONSOLE => b"console",
        SERVICE_INSTALLER => b"installer",
        SERVICE_LOCAL_ML => b"local-ml",
        SERVICE_AI => b"infinity-ai",
        SERVICE_VOICE => b"voice",
        SERVICE_AGENT => b"agent",
        SERVICE_ORGANIZATION => b"organization",
        SERVICE_IDENTITY => b"identity",
        SERVICE_AUTHENTICATION => b"authentication",
        SERVICE_SESSION => b"session",
        SERVICE_SETTINGS => b"settings",
        SERVICE_ONBOARDING => b"onboarding",
        SERVICE_SHELL => b"shell",
        SERVICE_FONT => b"font",
        SERVICE_INFINITY_UI => b"infinity-ui",
        SERVICE_SKIN_REGISTRY => b"skin-registry",
        SERVICE_WINDOW_SERVER => b"window-server",
        SERVICE_CLIPBOARD => b"clipboard",
        SERVICE_NETWORK => b"network",
        SERVICE_NETWORK_POLICY => b"network-policy",
        SERVICE_NETWORK_TRANSPORT => b"network-transport",
        SERVICE_NETWORK_DISCOVERY => b"network-discovery",
        SERVICE_CRYPTO => b"crypto",
        SERVICE_NODE_IDENTITY => b"node-identity",
        SERVICE_NODE_DISCOVERY => b"node-discovery",
        SERVICE_NODE_TRUST => b"node-trust",
        SERVICE_MESH => b"mesh",
        SERVICE_NODE_AUDIT => b"node-audit",
        SERVICE_REPLICA_STORAGE => b"replica-storage",
        _ => b"unknown",
    }
}
// ------------------------=
// FUNC: service_state_text
// DESC: Implements the service state text operation.
// ------------------=
fn service_state_text(state: crate::runtime::service::ServiceState) -> &'static [u8] {
    use crate::runtime::service::ServiceState::*;
    match state {
        Defined => b"Defined",
        Starting => b"Starting",
        Ready => b"Ready",
        Degraded => b"Degraded",
        Stopping => b"Stopping",
        Stopped => b"Stopped",
        Failed => b"Failed",
        Restarting => b"Restarting",
    }
}

// ------------------------=
// FUNC: task_image_id
// DESC: Resolves an installed application name to its typed executable image identity.
// ------------------=
fn task_image_id(name: &[u8]) -> Option<u32> {
    use crate::runtime::task_manager::*;
    match name {
        b"file-navigator" | b"files" => Some(IMAGE_FILE_NAVIGATOR),
        b"text-editor" | b"editor" => Some(IMAGE_TEXT_EDITOR),
        b"command-window" | b"console" => Some(IMAGE_COMMAND_WINDOW),
        b"task-manager" | b"tasks" => Some(IMAGE_TASK_MANAGER),
        _ => None,
    }
}

// ------------------------=
// FUNC: task_name
// DESC: Maps typed service or application identities to a stable presentation label.
// ------------------=
pub(crate) fn task_name<'a>(runtime:&'a crate::runtime::InfinityRuntime, task:&crate::runtime::task_manager::TaskSnapshot)->&'a [u8] {
    if task.service_identity!=0 {return service_name(task.service_identity);}
    let scene=task.image_identity.wrapping_sub(crate::runtime::task_manager::IMAGE_SCENE_BASE);
    if (1..=32).contains(&scene) {
        if let Some(name)=crate::ui::desktop_template::template().and_then(|t|t.screen_title(scene as u8)){return name;}
    }
    runtime.task_manager.application_name(task.image_identity)
}

// ------------------------=
// FUNC: context_state_text
// DESC: Projects typed execution state into Task Manager and console presentation.
// ------------------=
pub(crate) fn context_state_text(state: crate::runtime::execution::ContextState) -> &'static [u8] {
    use crate::runtime::execution::ContextState::*;
    match state {
        Defined => b"Defined",
        Runnable => b"Runnable",
        Running => b"Running",
        Waiting => b"Paused",
        Stopped => b"Stopped",
        Failed => b"Failed",
    }
}

// ------------------------=
// FUNC: compute_state_text
// DESC: Projects authoritative distributed lifecycle state into shared Task Manager and Console presentation.
// ------------------=
fn compute_state_text(state: crate::runtime::compute::ComputeState) -> &'static [u8] {
    use crate::runtime::compute::ComputeState::*;
    match state {
        Queued => b"Queued",
        Placed => b"Placed",
        Running => b"Running",
        Completed => b"Completed",
        Failed => b"Failed",
        Cancelled => b"Cancelled",
        NodeLost => b"Node Lost",
    }
}

// ------------------------=
// FUNC: compute_locality_text
// DESC: Projects typed placement locality into both graphical Task Manager and Console inspection.
// ------------------=
fn compute_locality_text(locality: crate::runtime::compute::ComputeLocality) -> &'static [u8] {
    use crate::runtime::compute::ComputeLocality::*;
    match locality { RequireLocal => b"Require local", PreferLocal => b"Prefer local", PreferRemote => b"Prefer remote", RequireRemote => b"Require remote" }
}

// ------------------------=
// FUNC: compute_durability_text
// DESC: Projects the declared recovery contract without claiming scaffolded migration or checkpoint support.
// ------------------=
fn compute_durability_text(durability: crate::runtime::compute::ComputeDurability) -> &'static [u8] {
    use crate::runtime::compute::ComputeDurability::*;
    match durability { Pinned => b"Pinned", Restartable => b"Restartable", CheckpointableScaffold => b"Checkpoint scaffold", MigratableScaffold => b"Migration scaffold" }
}

// ------------------------=
// FUNC: compute_result_text
// DESC: Summarizes authoritative terminal result or typed failure state for both inspection surfaces.
// ------------------=
fn compute_result_text(task: crate::runtime::compute::ComputeSnapshot) -> &'static [u8] {
    use crate::runtime::compute::{ComputeError::*, ComputeState};
    if task.state == ComputeState::Completed { return b"Completed"; }
    match task.error {
        Some(AccessDenied) => b"Access denied", Some(DeadlineExceeded) => b"Deadline exceeded",
        Some(NodeLost) => b"Node lost", Some(Cancelled) => b"Cancelled",
        Some(NoPlacement) => b"No placement", Some(ResourceUnavailable) => b"Resource unavailable",
        Some(UnsupportedDurability) => b"Unsupported durability", Some(StaleResult) => b"Stale result",
        Some(InvalidRequest) => b"Invalid request", Some(InvalidState) => b"Invalid state",
        Some(UnknownTask) => b"Unknown task", Some(Full) => b"Capacity full", Some(Context) => b"Execution context failure",
        None => b"Pending",
    }
}

// ------------------------=
// FUNC: compute_error_text
// DESC: Projects a typed compute admission or lifecycle error without relying on diagnostic strings as protocol state.
// ------------------=
fn compute_error_text(error: crate::runtime::compute::ComputeError) -> &'static [u8] {
    use crate::runtime::compute::ComputeError::*;
    match error {
        AccessDenied => b"Access denied", InvalidRequest => b"Invalid request",
        DeadlineExceeded => b"Deadline exceeded", NoPlacement => b"No placement",
        Full => b"Capacity full", UnknownTask => b"Unknown task", InvalidState => b"Invalid state",
        Cancelled => b"Cancelled", NodeLost => b"Node lost", UnsupportedDurability => b"Unsupported durability",
        StaleResult => b"Stale result", ResourceUnavailable => b"Resource unavailable", Context => b"Execution context failure",
    }
}
// ------------------------=
// FUNC: object_type_text
// DESC: Implements the object type text operation.
// ------------------=
fn object_type_text(kind: crate::storage::object::ObjectType) -> &'static [u8] {
    use crate::storage::object::ObjectType::*;
    match kind {
        Blob => b"Blob",
        Text => b"Text",
        NamespaceNode => b"Namespace Node",
        SystemComponent => b"System Component",
        ApplicationData => b"Application Data",
        Metadata => b"Metadata",
        Collection => b"Collection",
        Project => b"Project",
        Model => b"Model",
        IdentityData => b"Identity Data",
        DeviceData => b"Device Data",
    }
}

// ------------------------=
// FUNC: console_object_type
// DESC: Resolves canonical human object-type names to stable native storage types.
// ------------------=
fn console_object_type(value: &[u8]) -> Option<crate::storage::object::ObjectType> {
    use crate::storage::object::ObjectType;
    match value {
        b"content" | b"blob" => Some(ObjectType::Blob),
        b"document" | b"note" | b"text" => Some(ObjectType::Text),
        b"project" => Some(ObjectType::Project),
        b"collection" => Some(ObjectType::Collection),
        b"model" => Some(ObjectType::Model),
        b"application-data" => Some(ObjectType::ApplicationData),
        b"system-object" => Some(ObjectType::SystemComponent),
        b"identity-data" => Some(ObjectType::IdentityData),
        b"device-data" => Some(ObjectType::DeviceData),
        _ => None,
    }
}

// ------------------------=
// FUNC: console_space
// DESC: Resolves a Console space predicate to the native Infinity Pool space identity.
// ------------------=
fn console_space(value: &[u8]) -> Option<crate::storage::object::Space> {
    use crate::storage::object::Space;
    match value {
        b"system" => Some(Space::System),
        b"personal" => Some(Space::Personal),
        b"applications" => Some(Space::Applications),
        b"recovery" => Some(Space::Recovery),
        _ => None,
    }
}

// ------------------------=
// FUNC: language_error_text
// DESC: Maps typed Console language failures to discoverable human guidance.
// ------------------=
fn language_error_text(
    error: crate::runtime::console_language::ConsoleLanguageError,
) -> &'static [u8] {
    use crate::runtime::console_language::ConsoleLanguageError::*;
    match error {
        Empty => b"No operation was entered.",
        UnknownDomain => b"UnknownDomain: type help to list domains.",
        UnknownOperation => b"UnknownOperation: that domain does not provide this action.",
        MissingArgument => b"MissingArgument: this operation needs more information.",
        InvalidArgument => b"InvalidArgument: use readable key=value arguments.",
        InvalidArgumentType => b"InvalidArgumentType: the value does not match its schema.",
        DuplicateArgument => b"DuplicateArgument: provide each key once.",
        UnterminatedQuote => b"InvalidArgument: quoted value was not closed.",
        TooManyStages => b"Operation plan exceeds the bounded stage limit.",
        TooManyArguments => b"Operation exceeds the bounded argument limit.",
        TypeMismatch => b"TypeMismatch: operation result and input types are incompatible.",
        InvalidAssignment => {
            b"InvalidAssignment: variable names use letters, digits, or underscore."
        }
        ReferenceNotFound => b"ReferenceNotFound: contextual reference is not in this session.",
    }
}

// ------------------------=
// FUNC: value_type_text
// DESC: Returns the human projection of a typed operation result identity.
// ------------------=
fn value_type_text(value: crate::runtime::console_language::ValueType) -> &'static [u8] {
    crate::runtime::console_execution::value_type_text(value)
}

// ------------------------=
// FUNC: side_effect_text
// DESC: Returns the human policy projection of an operation side-effect class.
// ------------------=
fn side_effect_text(value: crate::runtime::console_language::SideEffectClass) -> &'static [u8] {
    use crate::runtime::console_language::SideEffectClass::*;
    match value {
        Query => b"QUERY",
        ReversibleChange => b"REVERSIBLE_CHANGE",
        DestructiveChange => b"DESTRUCTIVE_CHANGE",
        SecurityChange => b"SECURITY_CHANGE",
        ExternalEffect => b"EXTERNAL_EFFECT",
    }
}

// ------------------------=
// FUNC: parse_reference_number
// DESC: Parses the compact numeric projection from a typed human reference.
// ------------------=
fn parse_reference_number(value: &[u8]) -> Option<u64> {
    let digits = value
        .iter()
        .position(|byte| *byte == b':')
        .map(|index| &value[index + 1..])
        .unwrap_or(value);
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some(digits.iter().fold(0u64, |number, digit| {
        number
            .saturating_mul(10)
            .saturating_add((digit - b'0') as u64)
    }))
}

// ------------------------=
// FUNC: ai_policy_text
// DESC: Projects a typed AI provider policy without changing its machine identity.
// ------------------=
fn ai_policy_text(policy: crate::runtime::identity::AiProviderPolicy) -> &'static [u8] {
    use crate::runtime::identity::AiProviderPolicy::*;
    match policy {
        LocalOnly => b"local-only",
        PreferLocal => b"prefer-local",
        AskBeforeRemote => b"ask-before-remote",
        RemoteAllowed => b"remote-allowed",
    }
}

// ------------------------=
// FUNC: identity_error_text
// DESC: Projects typed identity errors without revealing credential existence or verifier data.
// ------------------=
fn identity_error_text(error: crate::runtime::identity::IdentityError) -> &'static [u8] {
    use crate::runtime::identity::IdentityError::*;
    match error {
        InvalidInput => b"INVALID INPUT",
        Full => b"RESOURCE LIMIT",
        NotFound => b"NOT FOUND",
        Conflict => b"CONFLICT",
        AccessDenied => b"ACCESS DENIED",
        InvalidCredential => b"AUTHENTICATION FAILED",
        RateLimited => b"TRY AGAIN LATER",
        InvalidState => b"INVALID STATE",
        CorruptState => b"CORRUPT STATE",
        PersonalSpaceUnavailable => b"PERSONAL SPACE UNAVAILABLE",
        CommitUncertain => b"STORAGE COMMIT UNCERTAIN - RESTART REQUIRED",
    }
}
// ------------------------=
// FUNC: space_text
// DESC: Implements the space text operation.
// ------------------=
fn space_text(space: crate::storage::object::Space) -> &'static [u8] {
    use crate::storage::object::Space::*;
    match space {
        System => b"System",
        Personal => b"Personal",
        Applications => b"Applications",
        Recovery => b"Recovery",
    }
}
// ------------------------=
// FUNC: object_error_text
// DESC: Implements the object error text operation.
// ------------------=
fn object_error_text(error: crate::storage::object::ObjectError) -> &'static [u8] {
    use crate::storage::object::ObjectError::*;
    match error {
        NotFound => b"ObjectNotFound",
        NamespaceNotFound => b"NamespaceNotFound",
        NameConflict => b"NameConflict",
        InvalidObject => b"InvalidObject",
        InvalidPath => b"InvalidPath",
        InsufficientCapacity => b"InsufficientCapacity",
        CorruptMetadata => b"CorruptMetadata",
        CorruptContent => b"CorruptContent",
        UnsupportedFormat => b"UnsupportedFormat",
        TransactionFailed => b"TransactionFailed",
        CommitUncertain => b"StorageCommitUncertainRestartRequired",
        ChecksumMismatch => b"ChecksumMismatch",
        InvalidVersion => b"InvalidVersion",
        SpaceUnavailable => b"SpaceUnavailable",
        Busy => b"TransactionBusy",
        Unauthorized => b"Unauthorized",
    }
}

static mut RUNTIME: Option<ConsoleRuntime> = None;
static mut BROWSER_WINDOW:DesktopAppWindowState=DesktopAppWindowState::new(100,120,800,740);

// ------------------------=
// FUNC: browser_window
// DESC: Returns the BSP-published browser geometry without borrowing the active console during painting.
// ------------------=
pub fn browser_window()->DesktopAppWindowState {unsafe {BROWSER_WINDOW}}

// ------------------------=
// FUNC: reduced_motion
// DESC: Reads the existing UI preference for bounded pre-session animation without modifying authentication or user state.
// ------------------=
pub fn reduced_motion() -> bool {
    unsafe { (&*(&raw const RUNTIME)).as_ref().map(|runtime| runtime.spatial.state.reduced_motion).unwrap_or(false) }
}

// ------------------------=
// FUNC: poll_native_ai
// DESC: Advances every service pass but coalesces background scene damage to 60 Hz without delaying the separate input drain.
// ------------------=
#[inline(never)]
pub fn poll_native_ai() {
    let service_started = crate::runtime::ai::qwen::workers::clock_ns();
    let owner = unsafe { (&mut *(&raw mut INPUT_PRESENTATION)).enter() };
    poll_native_ai_inner();
    crate::bootstrap::animation_tick();
    let render_started = crate::runtime::ai::qwen::workers::clock_ns();
    crate::runtime::ai::voice_conversation::performance_work(0, service_started, render_started);
    let presentation = unsafe { (&mut *(&raw mut INPUT_PRESENTATION)).leave(owner) };
    let mut presented = false;
    // Software painting competes with decode as well as prefill. Keep the
    // source consumer running every poll, but budget background frames for
    // the entire application generation lease. Input is independently painted.
    let inference_work=crate::runtime::ai::with_ai_runtime(|ai|
        ai.prefilling() || ai.app_turn_owner().is_some()
            || ai.chat.generation_state == crate::runtime::ai::chat::GenerationState::Running);
    if owner && crate::ui::app_assistant::take_editor_draft_damage() {
        unsafe { (&mut *(&raw mut SERVICE_FRAMES)).queue_draft(); }
    }
    if owner && unsafe { (&mut *(&raw mut SERVICE_FRAMES)).ready_for_work(
        presentation == crate::ui::input_batch::Presentation::Scene,
        crate::ui::performance::monotonic_ns(), inference_work) } {
        unsafe { if let Some(runtime) = (&mut *(&raw mut RUNTIME)).as_mut() {
            runtime.redraw(); diagnostics::publish(runtime); presented = true;
        } }
        unsafe { (&mut *(&raw mut SERVICE_FRAMES)).presented(crate::ui::performance::monotonic_ns()); }
    } else if let crate::ui::input_batch::Presentation::Cursor { x, y } = presentation {
        crate::bootstrap::system_ui_cursor(x, y);
    }
    // The first-visible metric must be recorded after the deferred frame, not
    // while speech/inference are still mutating its presentation snapshot.
    let desktop = unsafe { (&*(&raw const RUNTIME)).as_ref().is_some_and(|runtime|
        runtime.ai_chat_allowed() && matches!(runtime.mode,
            ConsoleMode::Desktop | ConsoleMode::Settings | ConsoleMode::SystemMenu | ConsoleMode::AppLauncher)) };
    if desktop && presented {
        let reply_visible = crate::runtime::ai::with_ai_runtime(|ai| {
            let visible = ai.app_turn_owner().is_none() && ai.chat.enabled() && !ai.chat.minimized();
            if visible { ai.record_first_visible_response(); }
            visible
        });
        if reply_visible { crate::runtime::ai::voice_conversation::response_presented(); }
    }
    if presented {
        crate::runtime::ai::voice_conversation::performance_work(1, render_started,
            crate::runtime::ai::qwen::workers::clock_ns());
    }
    if owner { crate::runtime::ai::pipeline_log::poll(); }
}

// ------------------------=
// FUNC: poll_native_ai_inner
// DESC: Advances bounded native service work without blocking each state transition on its own framebuffer repaint.
// ------------------=
fn poll_native_ai_inner() {
    #[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
    {
        let now = crate::runtime::ai::qwen::workers::clock_ns();
        let utc = crate::runtime::ai::clock::SYSTEM.utc_nanoseconds(now).map_or(0, |time| time / 1_000_000_000);
        if crate::runtime::automation_worker::poll(now, utc, now / 1_000_000_000) {
            unsafe { if let Some(console) = (&mut *(&raw mut RUNTIME)).as_mut() {
                console.refresh_task_automation();
                if console.task_manager_window.visible { console.redraw(); }
            } }
        }
    }
    #[cfg(target_os="none")]
    unsafe { if let Some(runtime) = (&mut *(&raw mut RUNTIME)).as_mut() { runtime.ssh_terminal_poll(); runtime.poll_log_reader(); } }
    #[cfg(all(target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
    unsafe {if let Some(c)=(&mut *(&raw mut RUNTIME)).as_mut(){
        let visible=matches!(c.mode,ConsoleMode::Authentication|ConsoleMode::Locked)&&!c.authentication_success.active();
        let selected=if !visible{None}else if c.mode==ConsoleMode::Locked{Some(c.current_user)}else{
            crate::runtime::with_runtime(|r|r.identity.user_nth(c.system_step).map(|u|u.id)).flatten()};
        #[cfg(feature="native-face")]
        let available=selected.is_some_and(|id|crate::runtime::with_runtime(|r|
            r.identity.user_profile(id).is_some_and(|p|p.face_login_enabled)
            &&r.identity.voice_profile(id).is_some_and(|p|p.enabled)).unwrap_or(false));
        #[cfg(not(feature="native-face"))] let available=false;
        crate::ui::login_voice_feedback::set_biometrics_available(available);
        #[cfg(feature="native-face")]
        let reserved=crate::runtime::voice_identity_host::login_feedback().is_some_and(|(stage,_)|
            stage.processing()||stage==crate::ui::login_voice_feedback::Stage::Listening);
        #[cfg(not(feature="native-face"))] let reserved=false;
        crate::runtime::login_microphone::poll(if reserved{None}else{selected});
    }}

    #[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
    unsafe {if let Some(runtime)=(&mut *(&raw mut RUNTIME)).as_mut() {
        let visible=runtime.mode==ConsoleMode::Onboarding && runtime.system_step==7;
        let login_page=matches!(runtime.mode,ConsoleMode::Authentication|ConsoleMode::Locked)
            && !runtime.authentication_success.active();
        let selected=if !login_page {None}else if runtime.mode==ConsoleMode::Locked {Some(runtime.current_user)}else{
            crate::runtime::with_runtime(|r|r.identity.user_nth(runtime.system_step).map(|u|u.id)).flatten()};
        static mut AUTO_BIOMETRICS: crate::runtime::biometric_autostart::Gate = crate::runtime::biometric_autostart::Gate::new();
        let enabled=selected.is_some_and(|account| crate::runtime::with_runtime(|r|
            r.identity.user_profile(account).is_some_and(|p|p.auto_biometrics_enabled&&p.face_login_enabled)).unwrap_or(false));
        if crate::runtime::voice_identity_host::retryable_login() {
            (&mut *core::ptr::addr_of_mut!(AUTO_BIOMETRICS)).retry(crate::ui::performance::monotonic_ns().unwrap_or(0)/1_000_000);
        }
        if (&mut *core::ptr::addr_of_mut!(AUTO_BIOMETRICS)).poll(selected,enabled,runtime.command_length>0,crate::ui::performance::monotonic_ns().unwrap_or(0)/1_000_000) {
            if let Some(account)=selected.filter(|account|crate::storage::biometric_enrollments_present(account.0)) {
                crate::runtime::login_microphone::stop();
                if !crate::runtime::voice_identity_host::start_login(account)
                    && crate::runtime::voice_identity_host::login_admission_busy() {
                    (&mut *core::ptr::addr_of_mut!(AUTO_BIOMETRICS)).admission_deferred(account,
                        crate::ui::performance::monotonic_ns().unwrap_or(0)/1_000_000);
                }
                runtime.redraw();
            }
        }
        let was_busy=crate::runtime::face_setup_host::login_busy();
        crate::runtime::ai::voice_conversation::sync_login_listener(None);
        if let Some(proof)=crate::runtime::face_setup_host::poll_login(if crate::runtime::voice_identity_host::waiting_for_face(){selected}else{None}) {
            if let Some(account)=selected {crate::runtime::voice_identity_host::accept_face(account,proof);runtime.redraw();}
        }
        let enrolling=(runtime.mode==ConsoleMode::Onboarding&&runtime.system_step==9).then_some(runtime.current_user);
        if crate::runtime::voice_identity_host::poll(enrolling,selected){runtime.redraw();}
        if let Some(proof)=crate::runtime::voice_identity_host::take_proof(){
            if let Some(account)=selected{
                let locked=(runtime.mode==ConsoleMode::Locked).then_some(runtime.current_session);
                let now=crate::runtime::ai::qwen::workers::clock_ns()/1_000_000;
                if let Some(Ok(session))=crate::runtime::with_runtime(|r|r.identity.complete_voice_login(account,locked,proof,now)){
                    runtime.current_user=account;runtime.current_session=session.id;runtime.reset_input();
                    runtime.begin_authentication_success(locked.is_some());
                }else{
                    crate::runtime::voice_identity_host::session_rejected();
                    runtime.redraw();
                }
            }else{
                crate::runtime::voice_identity_host::cancel();
                runtime.redraw();
            }
        }
        if was_busy!=crate::runtime::face_setup_host::login_busy() {
            crate::bootstrap::system_ui_settings_changed();runtime.redraw();
        }
        if visible && runtime.command_length==0 {
            runtime.command[..8].copy_from_slice(b"Everyday");runtime.command_length=8;
        }
        let name=core::str::from_utf8(&runtime.command[..runtime.command_length]).unwrap_or("Everyday");
        if crate::runtime::face_setup_host::sync_page(visible,runtime.current_user,
            &runtime.onboarding_secret[..runtime.onboarding_secret_length],name) {
            runtime.onboarding_validation_error=true;runtime.redraw();
        }
        let before=crate::runtime::face_setup_host::view(|s|(s.stage(),s.pending(),s.rejection(),s.checking_photo()));
        if crate::runtime::face_setup_host::poll(visible) {
            let after=crate::runtime::face_setup_host::view(|s|(s.stage(),s.pending(),s.rejection(),s.checking_photo()));
            if visible && crate::runtime::face_setup_host::view(|s|s.saved()) {
                runtime.system_focus=1;runtime.redraw();
            }
            else if visible && before==after {if !crate::bootstrap::face_preview_present(){runtime.redraw();}}
            else {runtime.redraw();}
        }
    }}
    unsafe {if let Some(runtime)=(&mut *(&raw mut RUNTIME)).as_mut(){runtime.preserve_editor_execution();}}
    #[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
    unsafe {if let Some(runtime)=(&mut *(&raw mut RUNTIME)).as_mut(){python_commands::poll(runtime);}}
    #[cfg(all(feature="native-compiler",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
    unsafe {if let Some(runtime)=(&mut *(&raw mut RUNTIME)).as_mut(){compiler_commands::poll(runtime);}}
    unsafe {if let Some(runtime)=(&mut *(&raw mut RUNTIME)).as_mut(){runtime.poll_editor_terminal();}}
    #[cfg(target_os = "none")]
    unsafe { if let Some(runtime) = (&mut *(&raw mut RUNTIME)).as_mut() {
        let now = crate::runtime::ai::qwen::workers::clock_ns();
        let welcome_busy=runtime.poll_login_welcome(now);
        if !welcome_busy && matches!(runtime.mode, ConsoleMode::Desktop | ConsoleMode::Settings) && now >= runtime.voice_autostart_after_ns {
            let auto = crate::runtime::with_runtime(|r| r.identity.voice_profile(runtime.current_user)
                .is_some_and(|p| p.enabled && p.activation != crate::runtime::identity::VoiceActivation::Disabled))
                .unwrap_or(false);
            if auto && crate::runtime::ai::with_ai_runtime(|ai| ai.chat.enabled()) {
                if let Some(started) = crate::runtime::ai::voice_conversation::autostart(
                    crate::runtime::execution::SecurityIdentity(runtime.current_session.0),
                    &mut runtime.voice_autostart_after_ns, now) {
                    // Starting is published before conversation::poll snapshots
                    // its prior state; invalidate it here, not only on completion.
                    runtime.redraw();
                    crate::output_text(if started {
                        b"[voice] desktop autostart listening\n"
                    } else {
                        b"[voice] desktop autostart deferred\n"
                    });
                }
            } else { runtime.voice_autostart_after_ns = now.saturating_add(5_000_000_000); }
        }
    } }
    #[cfg(feature="native-browser")]
    unsafe {if let Some(runtime)=(&mut *(&raw mut RUNTIME)).as_mut() {browser_controller::poll(runtime);}}
    #[cfg(feature="native-browser")]
    if crate::runtime::browser::poll_presentation() {
        unsafe { if let Some(runtime)=(&mut *(&raw mut RUNTIME)).as_mut() {
            if matches!(runtime.mode,ConsoleMode::Desktop|ConsoleMode::Settings) && runtime.browser_window_state().visible {runtime.redraw();}
        } }
    }
    #[cfg(target_os = "none")]
    if crate::runtime::ai::voice_conversation::poll() {
        unsafe { if let Some(runtime)=(&mut *(&raw mut RUNTIME)).as_mut() { runtime.redraw(); } }
    }
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    unsafe { if let Some(runtime)=(&mut *(&raw mut RUNTIME)).as_mut() { geturl::poll(runtime); } }
    unsafe { if let Some(runtime)=(&mut *(&raw mut RUNTIME)).as_mut() {
        runtime.publish_assistant_source_context(false);
    } }
    unsafe { if let Some(runtime) = (&mut *(&raw mut RUNTIME)).as_mut() {
        let desktop = matches!(runtime.mode, ConsoleMode::Desktop | ConsoleMode::Settings | ConsoleMode::SystemMenu | ConsoleMode::AppLauncher);
        if crate::runtime::ai::with_ai_runtime(|ai| ai.poll_paired_widget(runtime.current_user, runtime.current_session, desktop)) {
            runtime.redraw();
        }
    }}
    let app_turn = crate::runtime::ai::with_ai_runtime(|ai| ai.app_turn_owner());
    if let Some(id) = app_turn {
        let allowed = if id == crate::runtime::ai::remote_advice::OWNER {
            crate::runtime::ai::with_ai_runtime(|ai| ai.remote_advice_authorized())
        } else { unsafe { (&*(&raw const RUNTIME)).as_ref().is_some_and(|runtime|
            runtime.ai_chat_allowed() && runtime.assistant_owner_alive(id)
                && crate::ui::app_assistant::expanded(id)) } };
        if !allowed { crate::runtime::ai::with_ai_runtime(|ai| ai.cancel_app_turn()); }
    }
    let desktop_allowed = unsafe { (&*(&raw const RUNTIME)).as_ref().is_some_and(|runtime|
        runtime.ai_chat_allowed() && matches!(runtime.mode,
            ConsoleMode::Desktop | ConsoleMode::Settings | ConsoleMode::SystemMenu | ConsoleMode::AppLauncher)) };
    unsafe { if let Some(runtime)=(&mut *(&raw mut RUNTIME)).as_mut() {
        let now=crate::ui::performance::monotonic_ns().unwrap_or(0);
        let (changed, action)=crate::runtime::ai::with_ai_runtime(|ai|
            ai.poll_children(runtime.current_user.0,runtime.current_session.0,desktop_allowed,now));
        if let Some((slot,id,command))=action {
            if command==crate::runtime::ai::control::Command::ImageGenerate {
                let request=crate::runtime::ai::with_ai_runtime(|ai|ai.take_child_image(slot,id));
                let outcome=request.ok_or(crate::runtime::ai::image_service::Error::Denied)
                    .and_then(|request|runtime.submit_admitted_image_result(request));
                crate::runtime::ai::with_ai_runtime(|ai|ai.child_image_result(slot,id,outcome,now));
            } else {
                let outcome=runtime.dispatch_ai_control(command);
                crate::runtime::ai::with_ai_runtime(|ai|ai.child_action_result(slot,id,command,outcome,now));
            }
        }
        if changed||action.is_some(){runtime.redraw();}
    } }
    let mut ai_changed = crate::runtime::ai::with_ai_runtime(|ai| {
        if app_turn.is_none() && !desktop_allowed { ai.cancel_chat() } else { ai.poll_qwen() }
    });
    unsafe { if let Some(runtime) = (&mut *(&raw mut RUNTIME)).as_mut() {
        ai_changed |= runtime.apply_completed_editor_compile();
        ai_changed |= crate::runtime::ai::with_ai_runtime(|ai| ai.control_pending());
        let origin = crate::runtime::ai::with_ai_runtime(|ai| ai.pending_control_origin());
        let origin_allowed = match origin {
            Some(crate::runtime::ai::kit::RequestOrigin::Application(id)) =>
                runtime.assistant_owner().map(|owner| owner.0) == Some(id) && runtime.assistant_owner_alive(id),
            _ => true,
        };
        let command = crate::runtime::ai::with_ai_runtime(|ai| ai.take_control(runtime.current_user.0, desktop_allowed && origin_allowed));
        if let Some(command) = command {
            let success = runtime.dispatch_ai_control(command);
            if success == Some(true) && matches!(command, crate::runtime::ai::control::Command::Shell(crate::runtime::ai::control::ShellAction::Logout)) {
                // The session is revoked: do not enqueue a reply under an empty identity.
                crate::runtime::ai::with_ai_runtime(|ai| { ai.cancel_chat(); });
                runtime.redraw();
                return;
            }
            crate::runtime::ai::with_ai_runtime(|ai| {
                if let Some(success) = success { ai.finish_control(command, success); }
                else {
                    ai.defer_control(command);
                    ai.chat.publish_native_completion(b"Please choose Save, Discard, or Cancel in the editor. The app is still open.", true);
                }
            });
            if matches!(command, crate::runtime::ai::control::Command::Clock(_)) { runtime.publish_clock_receipt(origin); }
            if let Some(crate::runtime::ai::kit::RequestOrigin::Application(id)) = origin {
                // Context actions already publish their detailed result through their original panel.
                if !matches!(command, crate::runtime::ai::control::Command::Context(_) | crate::runtime::ai::control::Command::Clock(_)) {
                    let mut panel = crate::ui::app_assistant::read(id);
                    panel.reply(command.result(success == Some(true)));
                    crate::ui::app_assistant::write(id, panel);
                }
            }
            ai_changed = true;
        }
    } }
    ai_changed |= crate::runtime::ai::image_service::poll();
    unsafe { if let Some(runtime) = (&mut *(&raw mut RUNTIME)).as_mut() {
        ai_changed |= runtime.poll_llm_response();
        ai_changed |= runtime.poll_image_result();
    } }
    if ai_changed {
        let checkpoint=crate::runtime::ai::with_ai_runtime(|ai|ai.take_intelligence_checkpoint_request());
        if let Some(goal)=checkpoint { unsafe { if let Some(runtime)=(&*(&raw const RUNTIME)).as_ref() {
            let mut bytes=[0u8;crate::runtime::ai::intelligence::MAX_STATE_BYTES];
            if let Ok(length)=crate::runtime::ai::with_ai_runtime(|ai|ai.checkpoint_intelligence(goal,runtime.current_user.0,&mut bytes)) {
                let _=crate::storage::intelligence_state_commit(runtime.current_user.0,runtime.current_session.0,&bytes[..length]);
            }
        } } }
        unsafe { if let Some(runtime)=(&mut *(&raw mut RUNTIME)).as_mut() { runtime.redraw(); } }
        // Software workflows narrate their own plan and build milestones.
        if app_turn.is_some() || !desktop_allowed
            || crate::runtime::ai::with_ai_runtime(|ai| ai.software_execution_id().is_some()) { return; }
        #[cfg(target_os = "none")]
        unsafe { if let Some(runtime)=(&mut *(&raw mut RUNTIME)).as_mut() {
            let enabled = crate::runtime::with_runtime(|r| r.identity.ai_profile(runtime.current_user)
                .map(|p| p.speech_output_enabled).unwrap_or(false)).unwrap_or(false);
            let turn = crate::runtime::ai::with_ai_runtime(|ai| ai.chat.turn_id());
            if enabled {
                crate::runtime::ai::voice_conversation::speak_visible_reply(
                    crate::runtime::execution::SecurityIdentity(runtime.current_session.0), turn);
            }
        } }
    }
}

// ------------------------=
// FUNC: native_gui_frames
// DESC: Presents committed native surfaces without exposing retained kernel pointers to applications.
// ------------------=
pub fn native_gui_frames(render:impl FnMut(crate::ui::window::Window,crate::ui::compositor::SurfaceFrame<'_>,bool,usize)) {
    #[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
    {python_commands::gui_frames(render);}
    #[cfg(not(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64"))))]
    {let _=render;}
}
static mut INPUT_PRESENTATION: crate::ui::input_batch::PresentationBatch = crate::ui::input_batch::PresentationBatch::new();
static mut SERVICE_FRAMES: crate::ui::input_batch::ServiceFrames = crate::ui::input_batch::ServiceFrames::new();

// ------------------------=
// FUNC: input_batch
// DESC: Dispatches bounded device actions in order and presents their final cursor or scene once before background services.
// ------------------=
pub fn input_batch(action: impl FnOnce()) {
    let owner = unsafe { (&mut *(&raw mut INPUT_PRESENTATION)).enter() };
    action();
    match unsafe { (&mut *(&raw mut INPUT_PRESENTATION)).leave(owner) } {
        crate::ui::input_batch::Presentation::Scene => {
            unsafe { if let Some(runtime) = (&mut *(&raw mut RUNTIME)).as_mut() {
                runtime.redraw(); diagnostics::publish(runtime);
            } }
        }
        crate::ui::input_batch::Presentation::Cursor { x, y } => {
            crate::bootstrap::system_ui_cursor(x, y);
            unsafe { if let Some(runtime) = (&*(&raw const RUNTIME)).as_ref() {
                diagnostics::publish_pointer(runtime);
            } }
        }
        crate::ui::input_batch::Presentation::None => {}
    }
}

// ------------------------=
// FUNC: input_cursor_presentation
// DESC: Shares the device-drain presentation gate with the cursor fast path without delaying input state or button edges.
// ------------------=
pub fn input_cursor_presentation(x: i32, y: i32) -> bool {
    unsafe { (&mut *(&raw mut INPUT_PRESENTATION)).request_cursor(x, y) }
}

// ------------------------=
// FUNC: initialize
// DESC: Initializes initialize state.
// ------------------=
#[inline(never)]
pub fn initialize(system: SystemSnapshot) {
    let mut runtime = ConsoleRuntime::new(system);
    crate::output_text(b"[console] subsystem online\n");
    crate::output_text(b"[intent] runtime online\n");
    if runtime.system.live_profile {
        runtime.show_startup();
    } else {
        crate::output_text(b"InfinityOS Native Boot\nBoot source: installed system\n");
        let setup = crate::runtime::with_runtime(|r| r.identity.permits_onboarding()).unwrap_or(false);
        if !setup {
            runtime.mode = ConsoleMode::Authentication;
            runtime.system_focus = 1;
            runtime.system_step = crate::runtime::with_runtime(|r| r.identity.preferred_login_index()).unwrap_or(0);
            runtime.reset_input();
            crate::output_text(b"[authentication] login ready\n");
        } else {
            runtime.enter_onboarding();
        }
    }
    runtime.redraw();
    unsafe {
        RUNTIME = Some(runtime);
    }
}

// ------------------------=
// FUNC: input
// DESC: Implements the input operation.
// ------------------=
pub fn input(key: ConsoleKey) {
    unsafe {
        let slot = &raw mut RUNTIME;
        if let Some(runtime) = (*slot).as_mut() {
            if runtime.installer_work.busy() {
                #[cfg(feature="installer")]
                if matches!(key,ConsoleKey::Enter|ConsoleKey::Character(b' ')){
                    crate::bootstrap::installer_disclosure(None);
                }
                return;
            }
            runtime.input(key);
            runtime.accounts_focus_guard();
            // Publish after input and its presentation, not only on the coarse
            // firmware clock. Debugger latency then observes completed input
            // rather than time spent waiting for the next clock snapshot.
            if !(&*(&raw const INPUT_PRESENTATION)).active() { diagnostics::publish(runtime); }
        }
    }
}

// ------------------------=
// FUNC: pointer
// DESC: Implements the pointer operation.
// ------------------=
pub fn pointer(delta_x: i16, delta_y: i16, left_button: bool) {
    pointer_buttons(delta_x, delta_y, u8::from(left_button));
}

// ------------------------=
// FUNC: pointer_buttons
// DESC: Routes complete relative pointer button state, including native secondary clicks.
// ------------------=
pub fn pointer_buttons(delta_x: i16, delta_y: i16, buttons: u8) {
    unsafe {
        let slot = &raw mut RUNTIME;
        if let Some(runtime) = (*slot).as_mut() {
            runtime.pointer(delta_x, delta_y, buttons);
            runtime.accounts_focus_guard();
            if !(&*(&raw const INPUT_PRESENTATION)).active() { diagnostics::publish_pointer(runtime); }
        }
    }
}

// ------------------------=
// FUNC: pointer_scroll
// DESC: Routes vertical wheel input to a scrollable native surface and reports whether it consumed the gesture.
// ------------------=
pub fn pointer_scroll(vertical: i8) -> bool {
    unsafe {
        let slot = &raw mut RUNTIME;
        (*slot)
            .as_mut()
            .map(|runtime| runtime.installer_work.busy() || runtime.pointer_scroll(vertical))
            .unwrap_or(false)
    }
}

// ------------------------=
// FUNC: pointer_absolute
// DESC: Handles pointer absolute input or state transitions.
// ------------------=
pub fn pointer_absolute(x: i32, y: i32, left_button: bool) {
    pointer_absolute_buttons(x, y, u8::from(left_button));
}

// ------------------------=
// FUNC: pointer_absolute_buttons
// DESC: Routes complete absolute pointer button state, including native secondary clicks.
// ------------------=
pub fn pointer_absolute_buttons(x: i32, y: i32, buttons: u8) {
    unsafe {
        let slot = &raw mut RUNTIME;
        if let Some(runtime) = (*slot).as_mut() {
            runtime.pointer_absolute(x, y, buttons);
            runtime.accounts_focus_guard();
            if !(&*(&raw const INPUT_PRESENTATION)).active() { diagnostics::publish_pointer(runtime); }
        }
    }
}

// ------------------------=
// FUNC: ui_animation_tick
// DESC: Advances launcher transitions and eased Settings scrolling on the display refresh clock.
// ------------------=
pub fn ui_animation_tick(defer_decoration: bool) -> bool {
    unsafe {
        let slot = &raw mut RUNTIME;
        let Some(runtime) = (*slot).as_mut() else {
            return false;
        };
        if let Some(now)=crate::ui::performance::monotonic_ns() {
            if matches!(runtime.mode, ConsoleMode::Locked|ConsoleMode::Authentication){runtime.bluetooth.end_session();}
            if runtime.bluetooth.poll(now/1_000_000) && runtime.mode==ConsoleMode::SystemMenu && runtime.shell_menu==10 {runtime.redraw();}
        }
        #[cfg(all(feature="installer",target_os="none"))]
        if runtime.mode==ConsoleMode::Installer && runtime.installer_screen()!=8 && !defer_decoration {
            if let Some(now)=crate::ui::performance::monotonic_ns() {crate::bootstrap::installer_highlight_tick(now);}
        }
        let interactive = matches!(runtime.mode, ConsoleMode::Desktop | ConsoleMode::Settings
            | ConsoleMode::AppLauncher | ConsoleMode::SystemMenu);
        if !crate::ui::platform::present_interactive_tick(interactive, defer_decoration) {
            return false;
        }
        #[cfg(target_os="none")]
        let circuits_changed=crate::bootstrap::configuration_animation_tick(
            runtime.mode==ConsoleMode::Onboarding,runtime.spatial.state.reduced_motion);
        #[cfg(not(target_os="none"))]
        let circuits_changed=false;
        #[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
        if crate::bootstrap::face_scan_animation_tick(
            runtime.mode==ConsoleMode::Onboarding && runtime.system_step==7,
            runtime.spatial.state.reduced_motion) {return true;}
        #[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
        if crate::bootstrap::voice_setup_animation_tick(runtime.mode==ConsoleMode::Onboarding && runtime.system_step==9){return true;}
        // These pages own bounded animation damage. Do not repaint their full
        // photographic scene for generic hover decoration between scan frames.
        #[cfg(all(feature="native-face",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
        if runtime.mode==ConsoleMode::Onboarding && matches!(runtime.system_step,7|9){return true;}
        if runtime.authentication_success.active() {
            let now = crate::ui::performance::monotonic_ns();
            let elapsed_ms = now
                .zip(runtime.authentication_tick_ns)
                .map(|(current, previous)| current.saturating_sub(previous) / 1_000_000)
                .unwrap_or(16)
                .clamp(1, crate::ui::authentication_motion::DURATION_MS as u64)
                as u16;
            runtime.authentication_tick_ns = now;
            match runtime.authentication_success.advance(elapsed_ms) {
                crate::ui::authentication_motion::Advance::Frame(presentation) => {
                    crate::bootstrap::system_ui_authentication_opacity(runtime.authentication_success.opacity(), false);
                    crate::bootstrap::system_ui_authentication_success(presentation);
                }
                crate::ui::authentication_motion::Advance::CommitDesktop => {
                    crate::bootstrap::system_ui_authentication_opacity(0, true);
                    runtime.finish_authentication_success();
                    runtime.redraw();
                    runtime.authentication_tick_ns = crate::ui::performance::monotonic_ns();
                }
                crate::ui::authentication_motion::Advance::DesktopFade(opacity) => {
                    crate::bootstrap::system_ui_authentication_opacity(opacity, true);
                }
                crate::ui::authentication_motion::Advance::Finished => {
                    crate::bootstrap::system_ui_authentication_opacity(255, true);
                    runtime.authentication_tick_ns = None;
                }
                crate::ui::authentication_motion::Advance::Idle => {}
            }
            return true;
        }
        if matches!(runtime.mode, ConsoleMode::Onboarding | ConsoleMode::Authentication | ConsoleMode::Locked) {
            let time = crate::ui::performance::monotonic_ns();
            let key = (runtime.mode as u32)*65536 + (runtime.system_step as u32)*256 + runtime.system_focus as u32;
            let animate=if runtime.mode==ConsoleMode::Onboarding && (1..=4).contains(&runtime.system_step) {
                crate::bootstrap::form_animation_tick
            } else if runtime.mode!=ConsoleMode::Onboarding && !crate::ui::installer_layout::login_uses_legacy_animation(crate::ui::installer_layout::LOGIN_TEMPLATE_BYTES) {
                crate::bootstrap::login_access_animation_tick
            } else {crate::bootstrap::access_animation_tick};
            if animate(key, time.unwrap_or(0)/1_000_000,
                runtime.access_control_pressed(), runtime.spatial.state.reduced_motion || time.is_none()) {
                runtime.redraw();
                return true;
            }
        }
        let motion_frame = runtime.continuous_motion_frames.take_for_tick();
        #[cfg(feature="native-browser")]
        {
            let view=crate::runtime::browser::presentation();
            let loading=runtime.mode==ConsoleMode::Desktop && runtime.browser_window_state().visible
                && view.error==0 && view.load_feedback.waiting(
                    crate::runtime::ai::qwen::workers::clock_ns(),view.frame_revision,view.loading,view.input_busy);
            if crate::ui::cursor::animate_busy(loading,crate::ui::performance::monotonic_ns().unwrap_or(0)/1_000_000) {
                crate::bootstrap::system_ui_cursor(runtime.pointer_x,runtime.pointer_y);
            }
        }
        if runtime.spatial.arriving { return runtime.spatial_arrival_tick(); }
        if runtime.spatial.open { return runtime.spatial_tick(); }
        let thinking_changed = !defer_decoration && crate::bootstrap::thinking_animation_tick(matches!(runtime.mode, ConsoleMode::Desktop | ConsoleMode::Settings));
        let assistant_changed = !defer_decoration && matches!(runtime.mode, ConsoleMode::Desktop | ConsoleMode::Settings)
            && crate::ui::app_assistant::animation_tick();
        if thinking_changed && !motion_frame && !assistant_changed {
            runtime.redraw();
        }
        let drag_changed = crate::ui::desktop_drag::advance(
            crate::ui::performance::monotonic_ns().unwrap_or(0) / 1_000_000);
        let mut compass=crate::ui::drop_compass::current();
        if runtime.mode!=ConsoleMode::Desktop {compass.dismiss();}
        let compass_changed=compass.pending.is_some() && compass.advance(crate::ui::geometry::Point{x:runtime.pointer_x*runtime.system.framebuffer_width as i32/1000,y:runtime.pointer_y*runtime.system.framebuffer_height as i32/1000},runtime.pointer_pressed,
            crate::ui::performance::monotonic_ns().unwrap_or(0)/1_000_000,runtime.system.framebuffer_width,runtime.system.framebuffer_height);
        crate::ui::drop_compass::publish(compass);
        if compass_changed {runtime.redraw();}
        let pin_changed=crate::ui::desktop_polish::advance_pin(crate::ui::performance::monotonic_ns().unwrap_or(0)/1_000_000);
        let dock_changed=crate::ui::desktop_polish::advance_dock(crate::ui::performance::monotonic_ns().unwrap_or(0)/1_000_000,runtime.spatial.state.reduced_motion);
        let effects_changed=runtime.advance_desktop_effects() || drag_changed || pin_changed || dock_changed;
        let mut widget_changed=false;
        #[cfg(any(target_arch="x86_64",target_arch="aarch64"))]
        if runtime.mode==ConsoleMode::Desktop && !defer_decoration {
            use crate::ui::{desktop_widgets,widget_keyframes as keys,app_launcher::minimized_shelf};
            let now=crate::ui::performance::monotonic_ns().unwrap_or(0)/1_000_000;
            let reduced=runtime.spatial.state.reduced_motion;
            let state=desktop_widgets::current();
            if state.shown(0,crate::ui::desktop_stack::current().visible[crate::ui::desktop_stack::BROWSER]){
                if let Some(m)=crate::runtime::with_runtime(|r|r.task_manager.system){
                    widget_changed|=keys::advance(0,m.cpu_percent,now,reduced);
                    widget_changed|=keys::advance(1,(u128::from(m.ram_used)*100/u128::from(m.ram_total.max(1))).min(100) as u8,now,reduced);
                }
            }
            if state.visible&4!=0 {widget_changed|=keys::weather_phase(now,reduced);}
            widget_changed|=keys::advance(2,if state.visible&4!=0{255}else{0},now,reduced);
            widget_changed|=keys::advance(3,if minimized_shelf::current().hover.is_some(){255}else{0},now,reduced);

        }
        // Pointer-owned tray motion must not be deferred with decorative effects.
        if matches!(runtime.mode,ConsoleMode::Desktop|ConsoleMode::Settings) {
            widget_changed|=crate::ui::app_launcher::minimized_shelf::animate(crate::ui::performance::monotonic_ns().unwrap_or(0)/1_000_000,runtime.spatial.state.reduced_motion);
        }
        let mut frame_changed = widget_changed || motion_frame || assistant_changed || effects_changed;
        let pool_revision = crate::runtime::storage_view::visibility(runtime.current_user, runtime.current_session,
            runtime.mode == ConsoleMode::Settings && runtime.system_focus == 8);
        if pool_revision != runtime.pool_view_revision {
            runtime.pool_view_revision = pool_revision;
            frame_changed |= runtime.mode == ConsoleMode::Settings && runtime.system_focus == 8;
        }
        if runtime.mode == ConsoleMode::Settings {
            let layout = SystemLayout::new(
                runtime.system.framebuffer_width,
                runtime.system.framebuffer_height,
            );
            if runtime.system_focus==0 {
                let point=layout.point(runtime.pointer_x,runtime.pointer_y);
                let hover=layout.settings_window_geometry_for_section(runtime.settings_window,0).viewport.contains(point)
                    && layout.settings_field_bounds(runtime.settings_window,0,0).contains(point);
                let changed=crate::ui::text_input::SETTINGS_FIELD_HOVERED.swap(hover,core::sync::atomic::Ordering::Relaxed)!=hover;
                let focus=hover || runtime.settings_window.control_focus==crate::ui::controls::SETTINGS_ROW_FOCUS;
                let time=crate::ui::performance::monotonic_ns();
                let moving=crate::bootstrap::login_access_animation_tick(0x77000000|u32::from(focus), time.unwrap_or(0)/1_000_000,
                    runtime.pointer_pressed,runtime.spatial.state.reduced_motion||time.is_none());
                if changed || (moving && focus) {crate::bootstrap::system_ui_settings_changed();frame_changed=true;}
            }
            let maximum = layout
                .settings_window_geometry_for_section(runtime.settings_window, runtime.system_focus)
                .maximum_scroll;
            runtime.settings_scroll_target = runtime.settings_scroll_target.min(maximum);
            let next = crate::ui::system_layout::eased_scroll_offset(
                runtime.settings_window.scroll_offset,
                runtime.settings_scroll_target,
                maximum,
            );
            if next != runtime.settings_window.scroll_offset {
                runtime.settings_window.scroll_offset = next;
                frame_changed = true;
            }
            if frame_changed {
                runtime.presenting_fast_motion_frame = motion_frame || effects_changed;
                runtime.redraw();
                runtime.presenting_fast_motion_frame = false;
            }
            return frame_changed;
        }
        if runtime.mode != ConsoleMode::AppLauncher {
            if frame_changed {
                runtime.presenting_fast_motion_frame = motion_frame || effects_changed;
                runtime.redraw();
                runtime.presenting_fast_motion_frame = false;
            }
            return frame_changed || circuits_changed;
        }
        let layout = SystemLayout::new(
            runtime.system.framebuffer_width,
            runtime.system.framebuffer_height,
        );
        let visible = launcher_visible_count(&runtime.command[..runtime.command_length]);
        let maximum = layout.app_launcher_scroll_geometry(visible).maximum_scroll;
        let now = crate::ui::performance::monotonic_ns();
        let elapsed_ms = now
            .zip(runtime.launcher_tick_ns)
            .map(|(now, previous)| now.saturating_sub(previous) / 1_000_000)
            .unwrap_or(16)
            .max(1)
            .min(160) as usize;
        runtime.launcher_tick_ns = now;
        let tick = crate::ui::app_launcher::launcher_animation_advance(maximum, elapsed_ms);
        if tick.closed {
            // Closing an overlay is not a new login. Keep active windows and launched tasks intact.
            runtime.mode=ConsoleMode::Desktop;runtime.system_focus=0;runtime.reset_input();
            runtime.redraw();
            return true;
        }
        if crate::ui::app_launcher::animate_highlight(runtime.system_focus,elapsed_ms,runtime.spatial.state.reduced_motion) || tick.changed {
            frame_changed = true;
        }
        if frame_changed {
            runtime.presenting_fast_motion_frame = true;
            runtime.redraw();
            runtime.presenting_fast_motion_frame = false;
        }
        frame_changed
    }
}

// ------------------------=
// FUNC: clock_tick
// DESC: Refreshes the installed desktop clock from the live firmware wall clock.
// ------------------=
pub fn clock_tick() {
    unsafe {
        let slot = &raw mut RUNTIME;
        if let Some(runtime) = (*slot).as_mut() {
            #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
            weather::tick(runtime);
            if runtime.accounts_focus_guard() { return; }
            diagnostics::publish(runtime);
            runtime.synchronize_workplace();
            if !matches!(
                runtime.mode,
                ConsoleMode::Onboarding
                    | ConsoleMode::Authentication
                    | ConsoleMode::Locked
                    | ConsoleMode::Desktop
                    | ConsoleMode::AppLauncher
                    | ConsoleMode::SystemMenu
                    | ConsoleMode::Settings
            ) && !(runtime.mode==ConsoleMode::Console && crate::ui::command_terminal::inspect(|s|s.monitor)) {
                return;
            }
            if runtime.text_input_focused() {
                runtime.caret_visible = !runtime.caret_visible;
            }
            let timeout_seconds = u32::from(runtime.user_no_activity_timeout_minutes()) * 60;
            let generation_active = crate::runtime::ai::with_ai_runtime(|ai|
                ai.generation_inhibits_idle(runtime.current_user.0, runtime.current_session.0,
                    crate::ui::performance::monotonic_ns()));
            if generation_active { runtime.session_idle.note_activity(); }
            if matches!(
                runtime.mode,
                ConsoleMode::Desktop
                    | ConsoleMode::AppLauncher
                    | ConsoleMode::SystemMenu
                    | ConsoleMode::Settings
            ) && !generation_active && runtime
                .session_idle
                .tick(!runtime.current_session.is_zero(), timeout_seconds)
            {
                if runtime.lock_session_preserving_desktop(true) {
                    runtime.redraw();
                }
                return;
            }
            let next = firmware_date_time(runtime.system.firmware_runtime_services);
            if runtime.mode == ConsoleMode::Desktop
                && !runtime.task_manager_window.visible && !crate::ui::command_terminal::inspect(|s|s.monitor)
                && !runtime.spatial.open && !runtime.spatial.arriving
                && runtime.desktop_app == DesktopAppKind::TextEditor
                && runtime.editor_dialog == EditorDialog::None
                && runtime.editor_tools.field == crate::ui::editor_tools::Field::None
                && runtime.editor_tools.menu == crate::ui::editor_chrome::Menu::None
                && runtime.ai_chat_focus == 0
                && !crate::ui::app_assistant::read(2).focused
                && !crate::ui::file_preview::current().open
            {
                runtime.desktop_clock = next;
                runtime.publish_text_input_presentation();
                crate::bootstrap::system_ui_editor_blink(runtime.editor_layout(),
                    runtime.editor_document.bytes(), runtime.editor_scroll_row, next);
                return;
            }
            use crate::runtime::task_manager as tm;
            if runtime.mode!=ConsoleMode::AppLauncher {runtime.end_surface_task(tm::IMAGE_LAUNCHER);}
            let task_manager_live = runtime.mode == ConsoleMode::Desktop
                && runtime.task_manager_window.visible;
            let top_live=runtime.command_terminal_visible() && crate::ui::command_terminal::inspect(|s|s.monitor);
            let sample_now=crate::ui::performance::monotonic_ns().unwrap_or(0);
            let overview_live=runtime.mode==ConsoleMode::Desktop && crate::ui::desktop_widgets::current().shown(0,crate::ui::desktop_stack::current().visible[crate::ui::desktop_stack::BROWSER]);
            let metrics_due=(task_manager_live||top_live||overview_live) && crate::runtime::with_runtime(|r|
                sample_now.saturating_sub(r.task_manager.system.timestamp_ns)>=500_000_000).unwrap_or(false);
            if metrics_due {
                crate::runtime::with_runtime(|r|{
                    for index in 0..r.execution.count(){
                        let Some(c)=r.execution.nth(index)else{continue;};let h=c.handle;
                        if c.state==crate::runtime::execution::ContextState::Stopped{continue;}
                        let slot=match c.image_identity{
                            tm::IMAGE_COMMAND_WINDOW=>1,tm::IMAGE_TEXT_EDITOR=>2,tm::IMAGE_TASK_MANAGER=>3,
                            tm::IMAGE_SETTINGS=>4,tm::IMAGE_LAUNCHER=>5,tm::IMAGE_BROWSER=>12,
                            tm::IMAGE_FILE_NAVIGATOR=>{let Some(i)=(0..6).find(|i|r.file_navigators.window(*i).is_some_and(|w|w.task_handle==h.0))else{continue;};6+i},
                            _=>continue};
                        let bytes=crate::bootstrap::surface_bytes(slot);
                        if let Some(c)=r.execution.get_mut(h){c.usage.memory_bytes=bytes;c.usage.timed=true;c.usage.busy_ns=crate::bootstrap::surface_busy_ns(slot);}
                    }
                    r.task_manager.sample_live_cpu(&r.execution,sample_now);
                    let cores=1+crate::runtime::ai::qwen::workers::online();
                    // The BSP runs the native service polling loop continuously; APs publish
                    // only active jobs. Native pages come from an already reserved boot arena.
                    let busy=sample_now.saturating_add(crate::runtime::ai::qwen::workers::occupied_ns());
                    let unused=crate::runtime::native_memory::memory_mut().available_pages()as u64*4096;
                    r.task_manager.sample_system(sample_now,busy,cores,runtime.system.ram_total,
                        runtime.system.ram_reserved.saturating_sub(unused));
                });
                if top_live {crate::ui::command_terminal::mutate(|s|s.changed());}
            }
            if metrics_due && task_manager_live {
                if runtime.desktop_app==DesktopAppKind::TaskManager {
                    runtime.refresh_task_manager_output();
                } else {
                    runtime.refresh_task_automation();
                }
            }
            if next != runtime.desktop_clock || runtime.text_input_focused() || metrics_due {
                runtime.desktop_clock = next;
                runtime.redraw();
            }
        }
    }
}

// ------------------------=
// FUNC: write_minutes_label
// DESC: Formats a bounded minute preference for direct use in the Settings summary row.
// ------------------=
fn write_minutes_label(output: &mut [u8; 48], minutes: u8) -> usize {
    let mut reverse = [0u8; 3];
    let mut value = minutes;
    let mut digits = 0usize;
    while value > 0 {
        reverse[digits] = b'0' + value % 10;
        value /= 10;
        digits += 1;
    }
    for index in 0..digits {
        output[index] = reverse[digits - index - 1];
    }
    let unit = if minutes == 1 {
        b" minute".as_slice()
    } else {
        b" minutes".as_slice()
    };
    output[digits..digits + unit.len()].copy_from_slice(unit);
    digits + unit.len()
}

// ------------------------=
// FUNC: firmware_date_time
// DESC: Reads the UEFI wall clock for installer defaults and falls back to a valid UTC value.
// ------------------=
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
fn firmware_date_time(firmware_runtime_services: u64) -> DateTimeConfiguration {
    console_clock::local_configuration(firmware_runtime_services)
        .filter(DateTimeConfiguration::is_valid).unwrap_or_else(DateTimeConfiguration::utc_default)
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
// ------------------------=
// FUNC: certificate_time
// DESC: Reads certificate-validation time from firmware and fails closed instead of using installer fallback dates.
// ------------------=
pub(crate) fn certificate_time(services: u64) -> Option<u64> {
    console_clock::current_utc(services)
}

// ------------------------=
// FUNC: firmware_date_time
// DESC: Supplies a safe UTC installer default on the legacy BIOS architecture.
// ------------------=
#[cfg(target_arch = "x86")]
fn firmware_date_time(_firmware_runtime_services: u64) -> DateTimeConfiguration {
    DateTimeConfiguration::utc_default()
}

#[cfg(target_arch = "x86_64")]
// ------------------------=
// FUNC: reboot
// DESC: Implements the reboot operation.
// ------------------=
fn reboot(_firmware_runtime_services: u64) -> ! {
    unsafe {
        core::arch::asm!("out dx, ax", in("dx") 0x604u16, in("ax") 0x2000u16, options(nomem, nostack));
    }
    for _ in 0..100_000 {
        core::hint::spin_loop();
    }
    unsafe {
        core::arch::asm!("out dx, al", in("dx") 0x64u16, in("al") 0xfeu8, options(nomem, nostack));
    }
    loop {
        core::hint::spin_loop();
    }
}

#[cfg(target_arch = "aarch64")]
// ------------------------=
// FUNC: reboot
// DESC: Implements the reboot operation.
// ------------------=
fn reboot(firmware_runtime_services: u64) -> ! {
    if firmware_runtime_services != 0 {
        let services = firmware_runtime_services as usize as *const EfiRuntimeServices;
        unsafe {
            ((*services).reset_system)(0, 0, 0, core::ptr::null());
        }
    }
    crate::output_text(b"ERROR: firmware reset returned unexpectedly\n");
    crate::output::idle()
}

#[cfg(target_arch = "x86")]
// ------------------------=
// FUNC: reboot
// DESC: Leaves legacy x86 in a safe idle state because native reset is not yet available.
// ------------------=
fn reboot(_firmware_runtime_services: u64) -> ! {
    crate::output::idle()
}

#[cfg(target_arch = "x86_64")]
// ------------------------=
// FUNC: shutdown
// DESC: Requests ACPI power-off from x86_64 virtual-machine firmware and safely idles if it returns.
// ------------------=
fn shutdown(_firmware_runtime_services: u64) -> ! {
    unsafe {
        core::arch::asm!("out dx, ax", in("dx") 0x604u16, in("ax") 0x2000u16, options(nomem, nostack));
    }
    crate::output::idle()
}

#[cfg(target_arch = "aarch64")]
// ------------------------=
// FUNC: shutdown
// DESC: Requests the UEFI shutdown reset type on AArch64 and safely idles if firmware returns.
// ------------------=
fn shutdown(firmware_runtime_services: u64) -> ! {
    if firmware_runtime_services != 0 {
        let services = firmware_runtime_services as usize as *const EfiRuntimeServices;
        unsafe {
            ((*services).reset_system)(2, 0, 0, core::ptr::null());
        }
    }
    crate::output_text(b"ERROR: firmware shutdown returned unexpectedly\n");
    crate::output::idle()
}

#[cfg(target_arch = "x86")]
// ------------------------=
// FUNC: shutdown
// DESC: Leaves legacy x86 in a safe idle state because native power-off is not yet available.
// ------------------=
fn shutdown(_firmware_runtime_services: u64) -> ! {
    crate::output::idle()
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[repr(C)]
struct EfiTableHeader {
    signature: u64,
    revision: u32,
    header_size: u32,
    crc32: u32,
    reserved: u32,
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[repr(C)]
struct EfiTime {
    year: u16,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
    pad1: u8,
    nanosecond: u32,
    time_zone: i16,
    daylight: u8,
    pad2: u8,
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
impl EfiTime {
    // ------------------------=
    // FUNC: zero
    // DESC: Creates a zeroed UEFI time record for a firmware GetTime call.
    // ------------------=
    const fn zero() -> Self {
        Self {
            year: 0,
            month: 0,
            day: 0,
            hour: 0,
            minute: 0,
            second: 0,
            pad1: 0,
            nanosecond: 0,
            time_zone: 0,
            daylight: 0,
            pad2: 0,
        }
    }
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[repr(C)]
struct EfiRuntimeServices {
    header: EfiTableHeader,
    get_time: unsafe extern "efiapi" fn(*mut EfiTime, *mut u8) -> u64,
    services_after_get_time: [usize; 9],
    reset_system: unsafe extern "efiapi" fn(u32, u64, usize, *const u16),
}

// ------------------------=
// FUNC: report_storage_error
// DESC: Implements the report storage error operation.
// ------------------=
fn report_storage_error(error: StorageError) {
    crate::output_text(b"ERROR: ");
    crate::output_text(storage_error_text(error));
    crate::output_text(b"\n");
}

// ------------------------=
// FUNC: storage_error_text
// DESC: Implements the storage error text operation.
// ------------------=
fn storage_error_text(error: StorageError) -> &'static [u8] {
    match error {
        StorageError::NoDevice => b"no supported storage device",
        StorageError::InvalidPlan => b"provisioning plan validation failed",
        StorageError::InstallationEntropyUnavailable => b"firmware randomness unavailable; enable TPM 2.0 and restart",
        StorageError::InsufficientCapacity => b"insufficient capacity",
        StorageError::Arithmetic => b"storage plan arithmetic overflow",
        StorageError::WriteGpt => b"unable to write GPT header or entries",
        StorageError::WriteBootRegion => b"bootloader installation failed",
        StorageError::WriteContainer => b"unable to write Infinity metadata",
        StorageError::WriteKernel => b"installed kernel write failed",
        StorageError::VerifyGpt => b"GPT verification failed",
        StorageError::VerifyBootEnvironment => b"bootloader verification failed",
        StorageError::VerifyContainer => b"Infinity container checksum mismatch",
        StorageError::VerifyPool => b"Infinity pool verification failed",
        StorageError::VerifySpaces => b"Infinity Spaces verification failed",
        StorageError::VerifyKernel => b"installed kernel verification failed",
        StorageError::WriteSystemGeneration => b"system generation write failed",
        StorageError::VerifySystemGeneration => b"system generation verification failed",
        StorageError::VerifySystemManifest => b"system manifest checksum mismatch",
        StorageError::VerifySystemComponents => b"required CORE component missing or invalid",
        StorageError::ActivateGeneration => b"generation activation failed",
    }
}

// ------------------------=
// FUNC: auto_biometrics_enabled
// DESC: Supplies the enrolled account's saved toggle state to shared setup renderers.
// ------------------=
pub fn auto_biometrics_enabled() -> bool {
    unsafe { (&*core::ptr::addr_of!(RUNTIME)).as_ref().and_then(|c|
        crate::runtime::with_runtime(|r|r.identity.user_profile(c.current_user).map(|p|p.auto_biometrics_enabled)).flatten()).unwrap_or(true) }
}
