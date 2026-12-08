pub mod ai;
pub use ai::clock as system_clock;
pub mod audio;
pub mod camera;
pub mod camera_uvc;
pub mod face_setup;
pub mod face_login;
pub mod face_vault;
pub mod voice_identity_vault;
pub mod voice_identity_login;
pub mod biometric_autostart;
#[cfg(all(target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
pub mod login_microphone;
#[cfg(all(feature="native-face",target_os="none", any(target_arch="aarch64",target_arch="x86_64")))]
pub mod voice_identity_host;
pub mod face_setup_dispatch;
#[cfg(all(target_os="none", any(target_arch="aarch64",target_arch="x86_64")))]
pub mod native_face_job;
#[cfg(all(feature="native-face",target_os="none", any(target_arch="aarch64",target_arch="x86_64")))]
pub mod face_setup_host;
#[cfg(feature = "native-browser")]
pub mod browser;
pub mod capability;
pub mod compute;
pub mod compute_operator;
pub mod console_language;
pub mod console_execution;
pub mod console_help;
pub mod console_help_paint;
pub mod console_terminal;
pub mod console_remote;
pub mod event;
pub mod execution;
#[cfg(all(
    target_os = "none",
    any(target_arch = "aarch64", target_arch = "x86_64")
))]
pub mod native_app_task;
pub mod native_c_image;
pub mod native_arguments;
pub mod native_python_scope;
pub mod native_python_packages;
pub mod native_extensions;
#[cfg(all(feature="native-python", target_os="none", any(target_arch="aarch64", target_arch="x86_64")))]
pub mod native_python_package;
#[cfg(all(feature="native-python", target_os="none", any(target_arch="aarch64", target_arch="x86_64")))]
pub mod native_python_validation;
#[cfg(all(feature="native-python", target_os="none", any(target_arch="aarch64", target_arch="x86_64")))]
pub mod native_python_entropy;
pub mod native_python_exception;
#[cfg(all(
    feature = "native-compiler",
    target_os = "none",
    any(target_arch = "aarch64", target_arch = "x86_64")
))]
pub mod native_compile_job;
pub mod native_compiler_launch;
#[cfg(all(
    feature = "native-compiler",
    target_os = "none",
    any(target_arch = "aarch64", target_arch = "x86_64")
))]
pub mod native_compiler_package;
#[cfg(all(
    target_os = "none",
    any(target_arch = "aarch64", target_arch = "x86_64")
))]
pub mod native_compiler_task;
pub mod native_job_files;
pub mod native_job_directories;
pub mod native_process;
pub mod native_stdio;
pub mod native_console_input;
// ObjectStore-backed compiler sessions are exercised by the dedicated native
// storage harness; the storage-free runtime harness does not link a disk stack.
pub mod application_association;
pub mod generated_apps;
pub mod crypto;
pub mod fabric;
pub mod font;
pub mod font_faces;
pub mod native_font;
pub mod native_font_syscall;
pub mod font_preferences;
pub mod identity;
pub mod iop;
#[cfg(target_os = "none")]
pub mod native_c_io;
#[cfg(target_os = "none")]
pub mod native_c_service;
#[cfg(target_os = "none")]
pub mod native_c_syscall;
#[cfg(all(
    target_os = "none",
    any(target_arch = "aarch64", target_arch = "x86_64")
))]
pub mod native_cpu;
pub mod native_event;
pub mod native_input;
pub mod native_mappings;
pub mod native_memory;
pub mod native_memory_arm;
pub mod native_surface;
pub mod native_gui;
#[cfg(all(target_os = "none", target_arch = "aarch64"))]
pub mod native_task_arm;
#[cfg(all(target_os = "none", target_arch = "x86_64"))]
pub mod native_task_x86;
pub mod native_window;
pub mod network;
pub mod node;
pub mod node_client;
pub mod node_links;
pub mod node_operator;
pub mod object_navigation;
pub mod resource_policy;
pub mod scheduler;
pub mod service;
pub mod automation;
#[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
pub mod automation_worker;
pub mod storage_advertiser;
pub mod storage_client;
pub mod storage_coordinator;
pub mod storage_fixture;
pub mod storage_metadata;
pub mod storage_metadata_auto;
pub mod storage_metadata_repair;
pub mod storage_operator;
pub mod storage_view;
pub mod system_sound_policy;
pub mod task_manager;

use capability::{CapabilityManager, CapabilityType};
use core::sync::atomic::{AtomicU32, Ordering};
use event::{EventClass, EventFabric, RoutingDomain};
#[cfg(not(target_os = "none"))]
use event::{EventFilter, OverflowPolicy};
use execution::ExecutionManager;
#[cfg(not(target_os = "none"))]
use iop::IopMessage;
use iop::{IopRouter, OperationId};
use scheduler::Scheduler;
use service::*;

pub const EVENT_SERVICE_STATE_CHANGED: u32 = 0x10001;
pub const EVENT_INSTALLER_PLAN_CONFIRMED: u32 = 0x80001;
pub const EVENT_INSTALLER_COMPLETED: u32 = 0x80002;
pub const EVENT_AI_PROVIDER_CHANGED: u32 = 0x90001;
pub const EVENT_AI_MODEL_LOADED: u32 = 0x90002;
pub const EVENT_AI_MODEL_UNLOADED: u32 = 0x90003;
pub const EVENT_AI_REMOTE_PROCESSING_REQUESTED: u32 = 0x90004;
pub const EVENT_AI_INFERENCE_STARTED: u32 = 0x90003;
pub const EVENT_AI_INFERENCE_COMPLETED: u32 = 0x90004;
pub const EVENT_AI_INFERENCE_FAILED: u32 = 0x90005;
pub const EVENT_VOICE_LISTENING_STARTED: u32 = 0x94001;
pub const EVENT_VOICE_LISTENING_STOPPED: u32 = 0x94002;
pub const EVENT_VOICE_TRANSCRIPT_READY: u32 = 0x94003;
pub const EVENT_AGENT_STARTED: u32 = 0x95001;
pub const EVENT_AGENT_STOPPED: u32 = 0x95002;
pub const EVENT_AGENT_FAILED: u32 = 0x95003;
pub const EVENT_IDENTITY_STATE_CHANGED: u32 = 0x96001;
pub const EVENT_APPEARANCE_CHANGED: u32 = 0x97001;
pub const EVENT_WINDOW_CREATED: u32 = 0x98001;
pub const EVENT_WINDOW_DESTROYED: u32 = 0x98002;
pub const EVENT_WINDOW_FOCUSED: u32 = 0x98003;
pub const EVENT_WINDOW_STATE_CHANGED: u32 = 0x98004;
pub const EVENT_DISPLAY_CONFIGURATION_CHANGED: u32 = 0x98005;
pub const EVENT_WINDOW_MOVED: u32 = 0x98006;
pub const EVENT_WINDOW_RESIZED: u32 = 0x98007;
pub const EVENT_SURFACE_COMMITTED: u32 = 0x98008;
pub const EVENT_COMPOSITOR_DEGRADED: u32 = 0x98009;
pub const EVENT_COMPOSITOR_RECOVERED: u32 = 0x9800a;
pub const EVENT_SECURE_INPUT_STARTED: u32 = 0x9800b;
pub const EVENT_SECURE_INPUT_STOPPED: u32 = 0x9800c;
pub const EVENT_NATIVE_INPUT: u32 = 0x9800d;
pub const EVENT_WINDOW_CLOSE_REQUESTED: u32 = 0x9800e;
pub const EVENT_NETWORK_INTERFACE_STATE_CHANGED: u32 = 0x99001;
pub const EVENT_NETWORK_ADDRESS_CHANGED: u32 = 0x99002;
pub const EVENT_NETWORK_ROUTE_CHANGED: u32 = 0x99003;
pub const EVENT_NETWORK_CONNECTIVITY_CHANGED: u32 = 0x99004;
pub const EVENT_NETWORK_CONNECTION_OPENED: u32 = 0x99005;
pub const EVENT_NETWORK_CONNECTION_CLOSED: u32 = 0x99006;
pub const EVENT_NETWORK_CONNECTION_FAILED: u32 = 0x99007;
pub const EVENT_NETWORK_POLICY_CHANGED: u32 = 0x99008;
pub const EVENT_NETWORK_PROFILE_ACTIVATED: u32 = 0x99009;
pub const EVENT_NETWORK_PROFILE_CHANGED: u32 = 0x9900a;
pub const EVENT_NETWORK_RESOLVER_STATE_CHANGED: u32 = 0x9900b;
pub const EVENT_NETWORK_SERVICE_DISCOVERED: u32 = 0x9900c;
pub const EVENT_NETWORK_SERVICE_LOST: u32 = 0x9900d;
pub const EVENT_NETWORK_DEGRADED: u32 = 0x9900e;
pub const EVENT_NETWORK_RECOVERED: u32 = 0x9900f;
pub const EVENT_SHELL_PROFILE_CREATED: u32 = 0x9a001;
pub const EVENT_SHELL_PROFILE_UPDATED: u32 = 0x9a002;
pub const EVENT_SHELL_PROFILE_ENABLED: u32 = 0x9a003;
pub const EVENT_SHELL_PROFILE_DISABLED: u32 = 0x9a004;
pub const EVENT_SHELL_PROFILE_DELETED: u32 = 0x9a005;
pub const EVENT_SHELL_ALIAS_DELETED: u32 = 0x9a006;
pub const EVENT_SHELL_ACTIVE_SET_CHANGED: u32 = 0x9a007;
pub const EVENT_NAMESPACE_REFERENCE_CREATED: u32 = 0x9b001;
pub const EVENT_NAMESPACE_REFERENCE_REMOVED: u32 = 0x9b002;
pub const EVENT_NAMESPACE_REFERENCE_MOVED: u32 = 0x9b003;
pub const EVENT_OBJECT_CREATED: u32 = 0x9c001;
pub const EVENT_OBJECT_DESTROYED: u32 = 0x9c002;
pub const EVENT_TRASH_ITEM_ADDED: u32 = 0x9d001;
pub const EVENT_TRASH_ITEM_RESTORED: u32 = 0x9d002;
pub const EVENT_TRASH_ITEM_DESTROYED: u32 = 0x9d003;
pub const EVENT_NODE_DISCOVERED: u32 = 0x9e001;
pub const EVENT_NODE_PAIRING_REQUESTED: u32 = 0x9e002;
pub const EVENT_NODE_PAIRED: u32 = 0x9e003;
pub const EVENT_NODE_PAIRING_REJECTED: u32 = 0x9e004;
pub const EVENT_NODE_TRUST_CHANGED: u32 = 0x9e005;
pub const EVENT_NODE_TRUST_REVOKED: u32 = 0x9e006;
pub const EVENT_NODE_BLOCKED: u32 = 0x9e007;
pub const EVENT_NODE_UNBLOCKED: u32 = 0x9e008;
pub const EVENT_NODE_SESSION_ESTABLISHED: u32 = 0x9e009;
pub const EVENT_NODE_SESSION_CLOSED: u32 = 0x9e00a;
pub const EVENT_NODE_JOINED: u32 = 0x9e00b;
pub const EVENT_NODE_LEFT: u32 = 0x9e00c;
pub const EVENT_NODE_DEGRADED: u32 = 0x9e00d;
pub const EVENT_NODE_RECOVERED: u32 = 0x9e00e;
pub const EVENT_NODE_OFFLINE: u32 = 0x9e00f;
pub const EVENT_NODE_COMPATIBILITY_CHANGED: u32 = 0x9e010;
pub const EVENT_NODE_POLICY_CHANGED: u32 = 0x9e011;
pub const EVENT_NODE_DOMAIN_CHANGED: u32 = 0x9e012;
pub const EVENT_NODE_CHECKPOINT_CHANGED: u32 = 0x9e013;
pub const EVENT_COMPUTE_QUEUED: u32 = 0x9f001;
pub const EVENT_COMPUTE_PLACED: u32 = 0x9f002;
pub const EVENT_COMPUTE_STARTED: u32 = 0x9f003;
pub const EVENT_COMPUTE_COMPLETED: u32 = 0x9f004;
pub const EVENT_COMPUTE_FAILED: u32 = 0x9f005;
pub const EVENT_COMPUTE_CANCELLED: u32 = 0x9f006;
pub const EVENT_COMPUTE_RESTARTED: u32 = 0x9f007;
pub const EVENT_COMPUTE_NODE_LOST: u32 = 0x9f008;

const NETWORK_EVENT_TYPES: [u32; 15] = [
    EVENT_NETWORK_INTERFACE_STATE_CHANGED,
    EVENT_NETWORK_ADDRESS_CHANGED,
    EVENT_NETWORK_ROUTE_CHANGED,
    EVENT_NETWORK_CONNECTIVITY_CHANGED,
    EVENT_NETWORK_CONNECTION_OPENED,
    EVENT_NETWORK_CONNECTION_CLOSED,
    EVENT_NETWORK_CONNECTION_FAILED,
    EVENT_NETWORK_POLICY_CHANGED,
    EVENT_NETWORK_PROFILE_ACTIVATED,
    EVENT_NETWORK_PROFILE_CHANGED,
    EVENT_NETWORK_RESOLVER_STATE_CHANGED,
    EVENT_NETWORK_SERVICE_DISCOVERED,
    EVENT_NETWORK_SERVICE_LOST,
    EVENT_NETWORK_DEGRADED,
    EVENT_NETWORK_RECOVERED,
];

const NODE_EVENT_TYPES: [u32; 19] = [
    EVENT_NODE_DISCOVERED,
    EVENT_NODE_PAIRING_REQUESTED,
    EVENT_NODE_PAIRED,
    EVENT_NODE_PAIRING_REJECTED,
    EVENT_NODE_TRUST_CHANGED,
    EVENT_NODE_TRUST_REVOKED,
    EVENT_NODE_BLOCKED,
    EVENT_NODE_UNBLOCKED,
    EVENT_NODE_SESSION_ESTABLISHED,
    EVENT_NODE_SESSION_CLOSED,
    EVENT_NODE_JOINED,
    EVENT_NODE_LEFT,
    EVENT_NODE_DEGRADED,
    EVENT_NODE_RECOVERED,
    EVENT_NODE_OFFLINE,
    EVENT_NODE_COMPATIBILITY_CHANGED,
    EVENT_NODE_POLICY_CHANGED,
    EVENT_NODE_DOMAIN_CHANGED,
    EVENT_NODE_CHECKPOINT_CHANGED,
];

const COMPUTE_EVENT_TYPES: [u32; 8] = [
    EVENT_COMPUTE_QUEUED,
    EVENT_COMPUTE_PLACED,
    EVENT_COMPUTE_STARTED,
    EVENT_COMPUTE_COMPLETED,
    EVENT_COMPUTE_FAILED,
    EVENT_COMPUTE_CANCELLED,
    EVENT_COMPUTE_RESTARTED,
    EVENT_COMPUTE_NODE_LOST,
];

const UI_EVENT_TYPES: [u32; 14] = [
    EVENT_WINDOW_CREATED,
    EVENT_WINDOW_DESTROYED,
    EVENT_WINDOW_FOCUSED,
    EVENT_WINDOW_STATE_CHANGED,
    EVENT_DISPLAY_CONFIGURATION_CHANGED,
    EVENT_WINDOW_MOVED,
    EVENT_WINDOW_RESIZED,
    EVENT_SURFACE_COMMITTED,
    EVENT_COMPOSITOR_DEGRADED,
    EVENT_COMPOSITOR_RECOVERED,
    EVENT_SECURE_INPUT_STARTED,
    EVENT_SECURE_INPUT_STOPPED,
    EVENT_NATIVE_INPUT,
    EVENT_WINDOW_CLOSE_REQUESTED,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UiOperationError {
    AccessDenied,
    Surface(crate::ui::surface::SurfaceError),
    Window(crate::ui::window::WindowError),
}
pub struct InfinityRuntime {
    pub console_environment: console_execution::Environment,
    pub storage_last_observation: Option<iop::storage_protocol::StorageOperationV1>,
    storage_handler: Option<iop::storage_protocol::StorageHandler>,
    storage_event_cap: [Option<u64>; 4],
    pub fabric_resources: fabric::resources::Directory,
    pub compute: compute::ComputeService,
    pub compute_coordinator: compute_operator::ComputeCoordinator,
    pub remote_compute: compute::RemoteComputeExecutor,
    pub execution: ExecutionManager,
    pub scheduler: Scheduler,
    pub capabilities: CapabilityManager,
    pub iop: IopRouter,
    pub events: EventFabric,
    pub services: ServiceManager,
    pub automation: automation::Catalog,
    pub automation_ready: bool,
    pub identity: identity::IdentitySystem,
    pub fonts: font::FontCatalog,
    pub ui: crate::ui::InfinityUiRuntime,
    pub network: network::NetworkRuntime,
    pub nodes: node::NodeRuntime,
    pub node_transport: node::transport::NodeTransport,
    pub node_links: node_links::NodeLinks,
    pub resources: resource_policy::ApplicationResourceManager,
    pub task_manager: task_manager::TaskManager,
    pub associations: application_association::Registry,
    pub shell_profiles: Option<object_navigation::ShellProfileService>,
    pub file_navigator: Option<object_navigation::FileNavigatorState>,
    pub file_navigators: object_navigation::FileNavigatorWorkspace,
    pub live_profile: bool,
    service_event_cap: Option<u64>,
    identity_event_cap: Option<u64>,
    installer_event_caps: [Option<u64>; 2],
    installer_authority: [Option<u64>; 4],
    ai_console_capability: Option<u64>,
    ai_event_capabilities: [Option<u64>; 3],
    ui_event_capabilities: [Option<u64>; UI_EVENT_TYPES.len()],
    network_event_capabilities: [Option<u64>; NETWORK_EVENT_TYPES.len()],
    node_event_capabilities: [Option<u64>; NODE_EVENT_TYPES.len()],
    compute_event_capabilities: [Option<u64>; COMPUTE_EVENT_TYPES.len()],
    pub fabric_journal: fabric::journal::Journal,
    compute_notice_logged: u64,
    compute_notice_published: u64,
    pub node_projection: node::reconciliation::Projection,
    pub node_selection: Option<node::types::NodeId>,
    pub node_policy_offset: usize,
    pub node_operator: node_operator::OperatorRequests,
    pub storage_operator: storage_operator::StorageRequests,
    pub storage_advertiser: storage_advertiser::Publisher,
    pub storage_coordinator: storage_coordinator::Coordinator,
    pub storage_view: storage_view::View,
    pub storage_fixture: storage_fixture::Producer,
    pub storage_metadata: storage_metadata::Service,
    pub storage_metadata_repair: storage_metadata_repair::Service,
    pub storage_metadata_auto: storage_metadata_auto::Service,
    node_clock: Option<u64>,
    node_projection_tick: Option<u64>,
    node_checkpoint_notified: u64,
    node_projection_subscription: Option<u64>,
    node_projection_capability: Option<u64>,
    settings_network_profile_capability: Option<u64>,
    settings_network_address_capability: Option<u64>,
    settings_network_route_capability: Option<u64>,
    settings_network_policy_capability: Option<u64>,
    onboarding_network_profile_capability: Option<u64>,
}

impl InfinityRuntime {
    // ------------------------=
    // FUNC: install_application_handler
    // DESC: Exposes one installed custom image to task launch and file-association discovery without allowing built-in identity aliasing.
    // ------------------=
    pub fn install_application_handler(
        &mut self,
        handler: application_association::ApplicationHandler,
    ) -> Result<(), application_association::AssociationError> {
        if let application_association::LaunchAdapter::InstalledApplication(image) = handler.launch
        {
            if task_manager::is_application_image(image) {
                return Err(application_association::AssociationError::InvalidManifest);
            }
            let mut tasks = self.task_manager;
            tasks
                .register_named_image(image,handler.display_name.bytes())
                .map_err(|_| application_association::AssociationError::ApplicationUnavailable)?;
            self.associations.install(handler)?;
            self.task_manager = tasks;
            return Ok(());
        }
        self.associations.install(handler)
    }

    // ------------------------=
    // FUNC: install_application_manifest
    // DESC: Registers one bounded custom application manifest with task launch and file-opening services.
    // ------------------=
    pub fn install_application_manifest(
        &mut self,
        manifest: &[u8],
    ) -> Result<(), application_association::AssociationError> {
        let handler = application_association::ApplicationHandler::from_manifest(manifest)?;
        self.install_application_handler(handler)
    }
}

#[cfg(test)]
mod node_reconciliation_tests;
impl InfinityRuntime {
    // ------------------------=
    // FUNC: restore_desktop_tasks
    // DESC: Recreates saved visible application tasks on login without launching an unsolicited Navigator or duplicating unlock state.
    // ------------------=
    pub fn restore_desktop_tasks(
        &mut self,
        layout: crate::ui::session_state::DesktopSessionLayout,
    ) {
        for (visible, image) in [
            (layout.home.visible, task_manager::IMAGE_FILE_NAVIGATOR),
            (layout.editor.visible, task_manager::IMAGE_TEXT_EDITOR),
            (layout.command.visible, task_manager::IMAGE_COMMAND_WINDOW),
            (
                layout.task_manager.visible,
                task_manager::IMAGE_TASK_MANAGER,
            ),
        ] {
            if !visible {
                continue;
            }
            let existing = (0..self.execution.count())
                .filter_map(|index| self.execution.nth(index))
                .find(|context| {
                    context.image_identity == image
                        && !matches!(
                            context.state,
                            execution::ContextState::Stopped | execution::ContextState::Failed
                        )
                })
                .map(|context| context.handle);
            let handle =
                existing.or_else(|| self.task_manager.launch(&mut self.execution, image).ok());
            if image == task_manager::IMAGE_FILE_NAVIGATOR
                && self.file_navigators.active_index().is_none()
            {
                if let Some(handle) = handle {
                    let _ = self.file_navigators.launch(b"/home/default", handle.0);
                }
            }
        }
    }

    // ------------------------=
    // FUNC: new
    // DESC: Creates and initializes a new instance.
    // ------------------=
    pub const fn new(live_profile: bool) -> Self {
        Self {
            console_environment: console_execution::Environment::new(),
            storage_last_observation: None,
            storage_handler: None,
            storage_event_cap: [None; 4],
            fabric_resources: fabric::resources::Directory::new(),
            compute: compute::ComputeService::new(),
            compute_coordinator: compute_operator::ComputeCoordinator::new(),
            remote_compute: compute::RemoteComputeExecutor::new(),
            execution: ExecutionManager::new(),
            scheduler: Scheduler::new(),
            capabilities: CapabilityManager::new(),
            iop: IopRouter::new(),
            events: EventFabric::new(),
            services: ServiceManager::new(),
            automation: automation::Catalog::new(),
            automation_ready: false,
            identity: identity::IdentitySystem::new(),
            fonts: font::FontCatalog::new(),
            ui: crate::ui::InfinityUiRuntime::new(),
            network: network::NetworkRuntime::new(),
            nodes: node::NodeRuntime::new(),
            node_transport: node::transport::NodeTransport::new(),
            resources: resource_policy::ApplicationResourceManager::new(),
            task_manager: task_manager::TaskManager::new(),
            associations: application_association::Registry::new(),
            shell_profiles: None,
            file_navigator: None,
            file_navigators: object_navigation::FileNavigatorWorkspace::new(),
            live_profile,
            service_event_cap: None,
            identity_event_cap: None,
            installer_event_caps: [None; 2],
            installer_authority: [None; 4],
            ai_console_capability: None,
            ai_event_capabilities: [None; 3],
            ui_event_capabilities: [None; UI_EVENT_TYPES.len()],
            network_event_capabilities: [None; NETWORK_EVENT_TYPES.len()],
            node_event_capabilities: [None; NODE_EVENT_TYPES.len()],
            compute_event_capabilities: [None; COMPUTE_EVENT_TYPES.len()],
            fabric_journal: fabric::journal::Journal::new(),
            compute_notice_logged: 0,
            compute_notice_published: 0,
            node_projection: node::reconciliation::Projection::new(),
            node_selection: None,
            node_policy_offset: 0,
            node_operator: node_operator::OperatorRequests::new(),
            storage_operator: storage_operator::StorageRequests::new(),
            storage_advertiser: storage_advertiser::Publisher::new(),
            storage_coordinator: storage_coordinator::Coordinator::new(),
            storage_view: storage_view::View::new(),
            storage_fixture: storage_fixture::Producer::new(),
            storage_metadata: storage_metadata::Service::new(),
            storage_metadata_repair: storage_metadata_repair::Service::new(),
            storage_metadata_auto: storage_metadata_auto::Service::new(),
            node_links: node_links::NodeLinks::new(),
            node_clock: None,
            node_projection_tick: None,
            node_checkpoint_notified: 0,
            node_projection_subscription: None,
            node_projection_capability: None,
            settings_network_profile_capability: None,
            settings_network_address_capability: None,
            settings_network_route_capability: None,
            settings_network_policy_capability: None,
            onboarding_network_profile_capability: None,
        }
    }

    // ------------------------=
    // FUNC: create_surface
    // DESC: Creates an ordinary retained surface only after validating explicit caller authority.
    // ------------------=
    pub fn create_surface(
        &mut self,
        caller: execution::SecurityIdentity,
        context: crate::ui::window::ContextId,
        capability: capability::CapabilityId,
        size: crate::ui::geometry::Size,
        format: crate::ui::surface::PixelFormat,
        security_class: crate::ui::surface::SurfaceSecurityClass,
        now: u64,
    ) -> Result<crate::ui::window::SurfaceId, UiOperationError> {
        self.capabilities
            .validate(
                capability,
                caller,
                CapabilityType::SurfaceCreate,
                SERVICE_WINDOW_SERVER as u64,
                1,
                0,
                now,
            )
            .map_err(|_| UiOperationError::AccessDenied)?;
        self.ui
            .surfaces
            .create(context, size, format, security_class, false)
            .map_err(UiOperationError::Surface)
    }

    // ------------------------=
    // FUNC: publish_surface
    // DESC: Publishes a newer owned surface generation through an independently revocable capability.
    // ------------------=
    pub fn publish_surface(
        &mut self,
        caller: execution::SecurityIdentity,
        context: crate::ui::window::ContextId,
        capability: capability::CapabilityId,
        surface: crate::ui::window::SurfaceId,
        generation: u64,
        now: u64,
    ) -> Result<(), UiOperationError> {
        self.capabilities
            .validate(
                capability,
                caller,
                CapabilityType::SurfacePublish,
                surface.0 as u64,
                1,
                0,
                now,
            )
            .map_err(|_| UiOperationError::AccessDenied)?;
        self.ui
            .surfaces
            .publish(context, surface, generation)
            .map_err(UiOperationError::Surface)?;
        let mut payload = [0u8; 24];
        payload[0] = 1;
        payload[4..8].copy_from_slice(&surface.0.to_le_bytes());
        payload[8..12].copy_from_slice(&context.0.to_le_bytes());
        payload[16..24].copy_from_slice(&generation.to_le_bytes());
        let _ = self.publish_ui_event(
            EVENT_SURFACE_COMMITTED,
            surface.0 as u64,
            &payload,
            140,
            now,
            generation,
            generation,
        );
        Ok(())
    }

    // ------------------------=
    // FUNC: resize_surface
    // DESC: Reallocates owned retained-surface metadata only under a surface-scoped resize capability.
    // ------------------=
    pub fn resize_surface(
        &mut self,
        caller: execution::SecurityIdentity,
        context: crate::ui::window::ContextId,
        capability: capability::CapabilityId,
        surface: crate::ui::window::SurfaceId,
        size: crate::ui::geometry::Size,
        now: u64,
    ) -> Result<crate::ui::surface::SurfaceDescriptor, UiOperationError> {
        self.capabilities
            .validate(
                capability,
                caller,
                CapabilityType::SurfaceResize,
                surface.0 as u64,
                1,
                0,
                now,
            )
            .map_err(|_| UiOperationError::AccessDenied)?;
        self.ui
            .surfaces
            .resize(context, surface, size)
            .map_err(UiOperationError::Surface)
    }

    // ------------------------=
    // FUNC: destroy_surface
    // DESC: Reclaims an owned surface only after scoped authorization and after all windows release it.
    // ------------------=
    pub fn destroy_surface(
        &mut self,
        caller: execution::SecurityIdentity,
        context: crate::ui::window::ContextId,
        capability: capability::CapabilityId,
        surface: crate::ui::window::SurfaceId,
        now: u64,
    ) -> Result<(), UiOperationError> {
        self.capabilities
            .validate(
                capability,
                caller,
                CapabilityType::SurfaceDestroy,
                surface.0 as u64,
                1,
                0,
                now,
            )
            .map_err(|_| UiOperationError::AccessDenied)?;
        if self.ui.windows.uses_surface(surface) {
            return Err(UiOperationError::Surface(
                crate::ui::surface::SurfaceError::InUse,
            ));
        }
        self.ui
            .surfaces
            .destroy(context, surface)
            .map_err(UiOperationError::Surface)
    }

    // ------------------------=
    // FUNC: inspect_surface
    // DESC: Returns pixel-free surface metadata only under an explicitly scoped inspection capability.
    // ------------------=
    pub fn inspect_surface(
        &self,
        caller: execution::SecurityIdentity,
        capability: capability::CapabilityId,
        surface: crate::ui::window::SurfaceId,
        now: u64,
    ) -> Result<crate::ui::surface::SurfaceDescriptor, UiOperationError> {
        self.capabilities
            .validate(
                capability,
                caller,
                CapabilityType::SurfaceInspectMetadata,
                surface.0 as u64,
                1,
                0,
                now,
            )
            .map_err(|_| UiOperationError::AccessDenied)?;
        self.ui
            .surfaces
            .inspect(surface)
            .copied()
            .ok_or(UiOperationError::Surface(
                crate::ui::surface::SurfaceError::Unknown,
            ))
    }

    // ------------------------=
    // FUNC: create_window
    // DESC: Registers an owned window only when the surface owner and explicit window capability agree.
    // ------------------=
    pub fn create_window(
        &mut self,
        caller: execution::SecurityIdentity,
        context: crate::ui::window::ContextId,
        capability: capability::CapabilityId,
        surface: crate::ui::window::SurfaceId,
        bounds: crate::ui::geometry::Rect,
        z_class: crate::ui::window::ZOrderClass,
        now: u64,
    ) -> Result<crate::ui::window::WindowId, UiOperationError> {
        self.capabilities
            .validate(
                capability,
                caller,
                CapabilityType::WindowCreate,
                SERVICE_WINDOW_SERVER as u64,
                1,
                0,
                now,
            )
            .map_err(|_| UiOperationError::AccessDenied)?;
        if self.ui.surfaces.inspect(surface).map(|entry| entry.owner) != Some(context) {
            return Err(UiOperationError::AccessDenied);
        }
        if self.ui.windows.uses_surface(surface)
            || self
                .ui
                .surfaces
                .inspect(surface)
                .is_some_and(|entry| entry.associated_window.is_some())
        {
            return Err(UiOperationError::Surface(
                crate::ui::surface::SurfaceError::InUse,
            ));
        }
        let window = self
            .ui
            .windows
            .create(context, surface, bounds, z_class)
            .map_err(UiOperationError::Window)?;
        self.ui
            .surfaces
            .associate_window(context, surface, Some(window))
            .map_err(UiOperationError::Surface)?;
        self.flush_window_events(now, window.0 as u64, window.0 as u64);
        Ok(window)
    }

    // ------------------------=
    // FUNC: move_window
    // DESC: Moves an owned window only while its scoped management capability remains valid.
    // ------------------=
    pub fn move_window(
        &mut self,
        caller: execution::SecurityIdentity,
        context: crate::ui::window::ContextId,
        capability: capability::CapabilityId,
        window: crate::ui::window::WindowId,
        point: crate::ui::geometry::Point,
        work_area: crate::ui::geometry::Rect,
        now: u64,
    ) -> Result<crate::ui::geometry::Rect, UiOperationError> {
        self.capabilities
            .validate(
                capability,
                caller,
                CapabilityType::WindowManageOwn,
                window.0 as u64,
                1,
                0,
                now,
            )
            .map_err(|_| UiOperationError::AccessDenied)?;
        let moved = self
            .ui
            .windows
            .move_window(context, window, point, work_area)
            .map_err(UiOperationError::Window)?;
        self.flush_window_events(now, window.0 as u64, window.0 as u64);
        Ok(moved)
    }

    // ------------------------=
    // FUNC: inspect_window
    // DESC: Returns semantic window geometry and state without granting access to content pixels.
    // ------------------=
    pub fn inspect_window(
        &self,
        caller: execution::SecurityIdentity,
        capability: capability::CapabilityId,
        window: crate::ui::window::WindowId,
        now: u64,
    ) -> Result<crate::ui::window::Window, UiOperationError> {
        self.capabilities
            .validate(
                capability,
                caller,
                CapabilityType::WindowInspectMetadata,
                window.0 as u64,
                1,
                0,
                now,
            )
            .map_err(|_| UiOperationError::AccessDenied)?;
        self.ui
            .windows
            .inspect(window)
            .copied()
            .ok_or(UiOperationError::Window(
                crate::ui::window::WindowError::Unknown,
            ))
    }

    // ------------------------=
    // FUNC: flush_window_events
    // DESC: Announces committed bounded Window Server transitions through capability-checked typed IEF events.
    // ------------------=
    pub fn flush_window_events(
        &mut self,
        now: u64,
        correlation_id: u64,
        causation_id: u64,
    ) -> usize {
        let mut published = 0;
        while let Some(event) = self.ui.windows.next_event() {
            let type_id = match event.kind {
                crate::ui::window::WindowEventKind::Created => EVENT_WINDOW_CREATED,
                crate::ui::window::WindowEventKind::Destroyed
                | crate::ui::window::WindowEventKind::ContextFailed => EVENT_WINDOW_DESTROYED,
                crate::ui::window::WindowEventKind::Focused => EVENT_WINDOW_FOCUSED,
                crate::ui::window::WindowEventKind::Moved => EVENT_WINDOW_MOVED,
                crate::ui::window::WindowEventKind::Resized => EVENT_WINDOW_RESIZED,
                crate::ui::window::WindowEventKind::CloseRequested => EVENT_WINDOW_CLOSE_REQUESTED,
                crate::ui::window::WindowEventKind::StateChanged
                | crate::ui::window::WindowEventKind::TitleChanged
                | crate::ui::window::WindowEventKind::CaptureChanged => EVENT_WINDOW_STATE_CHANGED,
            };
            let mut payload = [0u8; crate::ui::window::WindowEvent::ENCODED_BYTES];
            event.encode_v1(&mut payload);
            if self.publish_ui_event(
                type_id,
                event.window.0 as u64,
                &payload,
                180,
                now,
                correlation_id,
                causation_id,
            ) {
                published += 1;
            }
        }
        published
    }

    // ------------------------=
    // FUNC: publish_ui_event
    // DESC: Uses the Window Server's non-ambient event capability to publish one post-commit UI transition.
    // ------------------=
    fn publish_ui_event(
        &mut self,
        type_id: u32,
        scope: u64,
        payload: &[u8],
        priority: u8,
        now: u64,
        correlation_id: u64,
        causation_id: u64,
    ) -> bool {
        let Some(index) = UI_EVENT_TYPES
            .iter()
            .position(|candidate| *candidate == type_id)
        else {
            return false;
        };
        let Some(capability) = self.ui_event_capabilities[index] else {
            return false;
        };
        let Some(source) = self.service_identity(SERVICE_WINDOW_SERVER) else {
            return false;
        };
        self.events
            .publish(
                EventClass::StateChange,
                RoutingDomain::System,
                type_id,
                source,
                scope,
                correlation_id,
                causation_id,
                payload,
                priority,
                now,
                &self.capabilities,
                capability,
            )
            .is_ok()
    }
    // ------------------------=
    // FUNC: define_bootstrap
    // DESC: Implements the define bootstrap operation.
    // ------------------=
    pub fn define_bootstrap(&mut self) -> Result<(), ServiceError> {
        let none = [0; MAX_DEPENDENCIES];
        let noops = [0; MAX_OPERATIONS];
        self.services.define(manifest(
            SERVICE_RUNTIME,
            none,
            0,
            [
                OperationId::RuntimeContexts as u32,
                OperationId::RuntimeResources as u32,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            2,
            RestartPolicy::BoundedRetry { maximum: 3 },
            Criticality::Critical,
        ))?;
        self.services.define(manifest(
            SERVICE_DEVICE,
            [SERVICE_RUNTIME, 0, 0, 0],
            1,
            noops,
            0,
            RestartPolicy::OnFailure,
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_STORAGE,
            [SERVICE_DEVICE, 0, 0, 0],
            1,
            [
                OperationId::StorageQuery as u32,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            1,
            RestartPolicy::BoundedRetry { maximum: 3 },
            Criticality::Critical,
        ))?;
        self.services.define(manifest(
            SERVICE_OBJECT,
            [SERVICE_STORAGE, 0, 0, 0],
            1,
            [
                OperationId::ObjectCreate as u32,
                OperationId::ObjectRead as u32,
                OperationId::ObjectUpdate as u32,
                OperationId::ObjectQuery as u32,
                OperationId::ObjectHistory as u32,
                OperationId::ObjectFilter as u32,
                OperationId::ObjectDestroy as u32,
                0,
                0,
                0,
                0,
                0,
            ],
            7,
            RestartPolicy::BoundedRetry { maximum: 3 },
            Criticality::Critical,
        ))?;
        self.services.define(manifest(
            SERVICE_NAMESPACE,
            [SERVICE_OBJECT, 0, 0, 0],
            1,
            [
                OperationId::NamespaceResolve as u32,
                OperationId::NamespaceMove as u32,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            2,
            RestartPolicy::OnFailure,
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_ORGANIZATION,
            [SERVICE_OBJECT, SERVICE_NAMESPACE, 0, 0],
            2,
            [
                OperationId::ProjectList as u32,
                OperationId::ProjectInspect as u32,
                OperationId::ProjectCreate as u32,
                OperationId::CollectionList as u32,
                OperationId::CollectionInspect as u32,
                OperationId::CollectionCreate as u32,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            6,
            RestartPolicy::OnFailure,
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_EVENT,
            [SERVICE_RUNTIME, 0, 0, 0],
            1,
            [
                OperationId::EventSubscribe as u32,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            1,
            RestartPolicy::OnFailure,
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_CONSOLE,
            [SERVICE_NAMESPACE, SERVICE_ORGANIZATION, SERVICE_EVENT, 0],
            3,
            [
                OperationId::ServiceList as u32,
                OperationId::ServiceInspect as u32,
                OperationId::ServiceRestart as u32,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            3,
            RestartPolicy::OnFailure,
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_LOCAL_ML,
            [SERVICE_RUNTIME, SERVICE_OBJECT, 0, 0],
            2,
            [
                OperationId::ModelList as u32,
                OperationId::ModelInspect as u32,
                OperationId::ModelLoad as u32,
                OperationId::ModelUnload as u32,
                OperationId::ModelCapabilities as u32,
                OperationId::ModelInfer as u32,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            6,
            RestartPolicy::BoundedRetry { maximum: 3 },
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_AI,
            [SERVICE_LOCAL_ML, SERVICE_NAMESPACE, SERVICE_EVENT, 0],
            3,
            [
                OperationId::IntentResolve as u32,
                OperationId::ContextRequest as u32,
                OperationId::ToolInvoke as u32,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            3,
            RestartPolicy::BoundedRetry { maximum: 3 },
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_VOICE,
            [SERVICE_AI, SERVICE_DEVICE, SERVICE_EVENT, 0],
            3,
            [
                OperationId::VoiceSessionStart as u32,
                OperationId::VoiceSessionStop as u32,
                OperationId::SpeechRecognize as u32,
                OperationId::SpeechSynthesize as u32,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            4,
            RestartPolicy::OnFailure,
            Criticality::NonCritical,
        ))?;
        self.services.define(manifest(
            SERVICE_AGENT,
            [SERVICE_AI, SERVICE_EVENT, 0, 0],
            2,
            [
                OperationId::AgentList as u32,
                OperationId::AgentInspect as u32,
                OperationId::AgentRequestTask as u32,
                OperationId::AgentTaskResult as u32,
                OperationId::AgentCancelTask as u32,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            5,
            RestartPolicy::OnFailure,
            Criticality::NonCritical,
        ))?;
        self.services.define(manifest(
            SERVICE_IDENTITY,
            [SERVICE_OBJECT, SERVICE_NAMESPACE, SERVICE_EVENT, 0],
            3,
            [
                OperationId::IdentityCreate as u32,
                OperationId::IdentityRead as u32,
                OperationId::IdentityList as u32,
                OperationId::IdentityUpdate as u32,
                OperationId::IdentityDelete as u32,
                OperationId::MachineRead as u32,
                OperationId::MachineUpdate as u32,
                OperationId::ProfileRead as u32,
                OperationId::ProfileUpdate as u32,
                OperationId::PersonalSpaceRead as u32,
                OperationId::IdentitySetEnabled as u32,
                OperationId::IdentityResetPassword as u32,
                OperationId::GroupCreate as u32,
                OperationId::GroupRead as u32,
                OperationId::GroupList as u32,
                OperationId::GroupUpdate as u32,
                OperationId::GroupDelete as u32,
                OperationId::GroupAddMember as u32,
                OperationId::GroupRemoveMember as u32,
            ],
            19,
            RestartPolicy::BoundedRetry { maximum: 3 },
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_AUTHENTICATION,
            [SERVICE_IDENTITY, SERVICE_EVENT, 0, 0],
            2,
            [
                OperationId::CredentialCreate as u32,
                OperationId::CredentialList as u32,
                OperationId::CredentialDelete as u32,
                OperationId::AuthenticationVerify as u32,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            4,
            RestartPolicy::BoundedRetry { maximum: 3 },
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_SESSION,
            [SERVICE_AUTHENTICATION, SERVICE_IDENTITY, SERVICE_EVENT, 0],
            3,
            [
                OperationId::SessionCreate as u32,
                OperationId::SessionRead as u32,
                OperationId::SessionList as u32,
                OperationId::SessionLock as u32,
                OperationId::SessionUnlock as u32,
                OperationId::SessionEnd as u32,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            6,
            RestartPolicy::BoundedRetry { maximum: 3 },
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_SETTINGS,
            [SERVICE_IDENTITY, SERVICE_SESSION, SERVICE_AI, SERVICE_VOICE],
            4,
            [
                OperationId::SettingsRead as u32,
                OperationId::SettingsUpdate as u32,
                OperationId::AiProfileRead as u32,
                OperationId::AiProfileUpdate as u32,
                OperationId::VoiceProfileRead as u32,
                OperationId::VoiceProfileUpdate as u32,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            6,
            RestartPolicy::OnFailure,
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_ONBOARDING,
            [SERVICE_SETTINGS, SERVICE_SESSION, SERVICE_OBJECT, 0],
            3,
            [
                OperationId::OnboardingRead as u32,
                OperationId::OnboardingAdvance as u32,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            2,
            RestartPolicy::OnFailure,
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_SHELL,
            [SERVICE_SESSION, SERVICE_SETTINGS, SERVICE_CONSOLE, 0],
            3,
            [
                OperationId::ShellOpen as u32,
                OperationId::SystemPowerOff as u32,
                OperationId::SystemRestart as u32,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            3,
            RestartPolicy::OnFailure,
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_FONT,
            [SERVICE_OBJECT, SERVICE_SETTINGS, 0, 0],
            2,
            [
                OperationId::FontList as u32,
                OperationId::FontOpen as u32,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            2,
            RestartPolicy::OnFailure,
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_SKIN_REGISTRY,
            [SERVICE_OBJECT, SERVICE_SETTINGS, 0, 0],
            2,
            [
                OperationId::SkinList as u32,
                OperationId::SkinInspect as u32,
                OperationId::SkinValidate as u32,
                OperationId::AppearanceRead as u32,
                OperationId::AppearanceSetSkin as u32,
                OperationId::AppearanceSetScale as u32,
                OperationId::AppearanceSetAccent as u32,
                OperationId::AppearanceSetWallpaper as u32,
                0,
                0,
                0,
                0,
            ],
            8,
            RestartPolicy::BoundedRetry { maximum: 3 },
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_WINDOW_SERVER,
            [SERVICE_RUNTIME, SERVICE_DEVICE, 0, 0],
            2,
            [
                OperationId::WindowList as u32,
                OperationId::SurfaceCreate as u32,
                OperationId::SurfaceDestroy as u32,
                OperationId::SurfacePresent as u32,
                OperationId::WindowCreate as u32,
                OperationId::WindowClose as u32,
                OperationId::WindowMove as u32,
                OperationId::WindowResize as u32,
                OperationId::WindowSetState as u32,
                OperationId::WindowFocus as u32,
                OperationId::WindowCapturePointer as u32,
                OperationId::WindowReleasePointer as u32,
            ],
            12,
            RestartPolicy::BoundedRetry { maximum: 3 },
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_INFINITY_UI,
            [
                SERVICE_WINDOW_SERVER,
                SERVICE_SKIN_REGISTRY,
                SERVICE_FONT,
                SERVICE_SESSION,
            ],
            4,
            [
                OperationId::UiInspectTree as u32,
                OperationId::UiInspectFocus as u32,
                OperationId::UiInspectDamage as u32,
                OperationId::WindowInspect as u32,
                OperationId::SurfaceList as u32,
                OperationId::SurfaceInspect as u32,
                OperationId::SurfaceResize as u32,
                OperationId::SurfaceCommit as u32,
                OperationId::CompositorStatus as u32,
                OperationId::CompositorDiagnostics as u32,
                OperationId::DisplayQuery as u32,
                OperationId::SecureInputStatus as u32,
            ],
            12,
            RestartPolicy::BoundedRetry { maximum: 3 },
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_CLIPBOARD,
            [SERVICE_INFINITY_UI, SERVICE_SESSION, 0, 0],
            2,
            [
                OperationId::ClipboardRead as u32,
                OperationId::ClipboardWrite as u32,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            2,
            RestartPolicy::OnFailure,
            Criticality::NonCritical,
        ))?;
        self.services.define(manifest(
            SERVICE_NETWORK,
            [SERVICE_DEVICE, SERVICE_EVENT, 0, 0],
            2,
            [
                OperationId::NetworkInterfaceList as u32,
                OperationId::NetworkInterfaceInspect as u32,
                OperationId::NetworkInterfaceSetState as u32,
                OperationId::NetworkAddressList as u32,
                OperationId::NetworkAddressConfigure as u32,
                OperationId::NetworkAddressRemove as u32,
                OperationId::NetworkRouteList as u32,
                OperationId::NetworkRouteInspect as u32,
                OperationId::NetworkRouteAdd as u32,
                OperationId::NetworkRouteRemove as u32,
                OperationId::NetworkStatus as u32,
                OperationId::NetworkDiagnostics as u32,
            ],
            12,
            RestartPolicy::BoundedRetry { maximum: 3 },
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_NETWORK_POLICY,
            [SERVICE_NETWORK, SERVICE_EVENT, 0, 0],
            2,
            [
                OperationId::NetworkPolicyList as u32,
                OperationId::NetworkPolicyInspect as u32,
                OperationId::NetworkPolicyCreate as u32,
                OperationId::NetworkPolicyUpdate as u32,
                OperationId::NetworkPolicyDelete as u32,
                OperationId::NetworkProfileList as u32,
                OperationId::NetworkProfileInspect as u32,
                OperationId::NetworkProfileActivate as u32,
                OperationId::NetworkProfileCreate as u32,
                OperationId::NetworkProfileUpdate as u32,
                OperationId::NetworkProfileDelete as u32,
                0,
            ],
            11,
            RestartPolicy::BoundedRetry { maximum: 3 },
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_NETWORK_TRANSPORT,
            [SERVICE_NETWORK, SERVICE_NETWORK_POLICY, SERVICE_EVENT, 0],
            3,
            [
                OperationId::NetworkResolve as u32,
                OperationId::NetworkConnect as u32,
                OperationId::NetworkListen as u32,
                OperationId::NetworkAccept as u32,
                OperationId::NetworkSend as u32,
                OperationId::NetworkReceive as u32,
                OperationId::NetworkClose as u32,
                OperationId::NetworkConnectionInspect as u32,
                OperationId::NetworkConnectionList as u32,
                0,
                0,
                0,
            ],
            9,
            RestartPolicy::BoundedRetry { maximum: 3 },
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_NETWORK_DISCOVERY,
            [SERVICE_NETWORK_TRANSPORT, SERVICE_EVENT, 0, 0],
            2,
            [
                OperationId::ServiceDiscoverLocal as u32,
                OperationId::ServiceAdvertiseLocal as u32,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            2,
            RestartPolicy::OnFailure,
            Criticality::NonCritical,
        ))?;
        self.services.define(manifest(
            SERVICE_CRYPTO,
            [SERVICE_RUNTIME, SERVICE_EVENT, 0, 0],
            2,
            [0; 12],
            0,
            RestartPolicy::BoundedRetry { maximum: 3 },
            Criticality::Critical,
        ))?;
        self.services.define(manifest(
            SERVICE_NODE_IDENTITY,
            [SERVICE_CRYPTO, SERVICE_OBJECT, SERVICE_EVENT, 0],
            3,
            [
                OperationId::NodeInspect as u32,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            1,
            RestartPolicy::BoundedRetry { maximum: 3 },
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_NODE_DISCOVERY,
            [
                SERVICE_NODE_IDENTITY,
                SERVICE_NETWORK_DISCOVERY,
                SERVICE_EVENT,
                0,
            ],
            3,
            [
                OperationId::NodeList as u32,
                OperationId::NodeInspect as u32,
                OperationId::NodeLinkConfigure as u32,
                OperationId::NodeLinkList as u32,
                OperationId::NodeLinkRemove as u32,
                OperationId::NodeDiscoverStatus as u32,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            6,
            RestartPolicy::OnFailure,
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_NODE_TRUST,
            [
                SERVICE_NODE_IDENTITY,
                SERVICE_NODE_DISCOVERY,
                SERVICE_OBJECT,
                SERVICE_EVENT,
            ],
            4,
            [
                OperationId::NodePairBegin as u32,
                OperationId::NodePairConfirm as u32,
                OperationId::NodePairCancel as u32,
                OperationId::NodeTrustUpdate as u32,
                OperationId::NodeRevokeTrust as u32,
                OperationId::NodeSessionList as u32,
                OperationId::NodeSessionOpen as u32,
                OperationId::NodeSessionClose as u32,
                OperationId::NodeCapabilityList as u32,
                OperationId::NodeCapabilityGrant as u32,
                OperationId::NodeCapabilityRevoke as u32,
                0,
            ],
            11,
            RestartPolicy::BoundedRetry { maximum: 3 },
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_MESH,
            [
                SERVICE_NODE_TRUST,
                SERVICE_NETWORK_TRANSPORT,
                SERVICE_EVENT,
                0,
            ],
            3,
            [
                OperationId::MeshStatus as u32,
                OperationId::MeshMemberList as u32,
                OperationId::MeshMemberAdd as u32,
                OperationId::MeshMemberRemove as u32,
                OperationId::MeshPolicyRead as u32,
                OperationId::MeshPolicyUpdate as u32,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            6,
            RestartPolicy::OnFailure,
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_NODE_AUDIT,
            [SERVICE_NODE_TRUST, SERVICE_OBJECT, SERVICE_EVENT, 0],
            3,
            [
                OperationId::NodeAuditList as u32,
                OperationId::NodeAuditInspect as u32,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            2,
            RestartPolicy::OnFailure,
            Criticality::Important,
        ))?;
        self.services.define(manifest(
            SERVICE_REPLICA_STORAGE,
            [SERVICE_OBJECT, SERVICE_NODE_TRUST, SERVICE_EVENT, 0],
            3,
            [
                OperationId::ReplicaInspect as u32,
                OperationId::ReplicaTransferBegin as u32,
                OperationId::ReplicaTransferChunk as u32,
                OperationId::ReplicaTransferCommit as u32,
                OperationId::ResourceInspect as u32,
                OperationId::ResourceAdvertise as u32,
                OperationId::ObjectRead as u32,
                OperationId::ObjectCreate as u32,
                OperationId::ObjectInspect as u32,
                OperationId::ObjectUpdate as u32,
                OperationId::ObjectSetPolicy as u32,
                OperationId::PoolInspect as u32,
                OperationId::ObjectCopy as u32,
                OperationId::ObjectDelete as u32,
                OperationId::PoolUploadBegin as u32,
                OperationId::PoolUploadAppend as u32,
                OperationId::PoolUploadCommit as u32,
                OperationId::PoolUploadAbort as u32,
                OperationId::PoolHeal as u32,
                OperationId::ReplicaDelete as u32,
                OperationId::PoolMetadata as u32,
            ],
            21,
            RestartPolicy::OnFailure,
            Criticality::Important,
        ))?;
        if self.live_profile {
            self.services.define(manifest(
                SERVICE_INSTALLER,
                [SERVICE_STORAGE, SERVICE_OBJECT, SERVICE_EVENT, 0],
                3,
                noops,
                0,
                RestartPolicy::Never,
                Criticality::Important,
            ))?;
        }
        Ok(())
    }
    // ------------------------=
    // FUNC: start_all
    // DESC: Initializes start all state.
    // ------------------=
    pub fn start_all(&mut self, now: u64) {
        for _ in 0..MAX_SERVICES {
            self.services.start_ready(&mut self.execution, now);
            for id in 1..=SERVICE_REPLICA_STORAGE {
                if id == SERVICE_REPLICA_STORAGE && self.storage_handler.is_none() {
                    continue;
                }
                if self
                    .services
                    .inspect(id)
                    .map(|s| s.state == ServiceState::Starting)
                    .unwrap_or(false)
                {
                    let _ = self.services.announce_ready(id);
                }
            }
        }
        self.ensure_runtime_capabilities(now);
    }
    // ------------------------=
    // FUNC: service_identity
    // DESC: Implements the service identity operation.
    // ------------------=
    fn service_identity(&self, id: u32) -> Option<execution::SecurityIdentity> {
        self.services
            .inspect(id)
            .and_then(|s| s.context)
            .and_then(|h| self.execution.get(h))
            .map(|c| c.security_identity)
    }
    // ------------------------=
    // FUNC: ensure_runtime_capabilities
    // DESC: Implements the ensure runtime capabilities operation.
    // ------------------=
    fn ensure_runtime_capabilities(&mut self, now: u64) {
        let Some(runtime) = self.service_identity(SERVICE_RUNTIME) else {
            return;
        };
        if self.service_event_cap.is_none() {
            self.service_event_cap = self
                .capabilities
                .grant(
                    CapabilityType::EventPublish,
                    EVENT_SERVICE_STATE_CHANGED as u64,
                    1,
                    0,
                    runtime,
                    runtime,
                    None,
                    0,
                )
                .ok();
        }
        if self.identity_event_cap.is_none() {
            if let Some(identity) = self.service_identity(SERVICE_IDENTITY) {
                self.identity_event_cap = self
                    .capabilities
                    .grant(
                        CapabilityType::EventPublish,
                        EVENT_IDENTITY_STATE_CHANGED as u64,
                        1,
                        0,
                        runtime,
                        identity,
                        None,
                        0,
                    )
                    .ok();
            }
        }
        if self.ui_event_capabilities[0].is_none() {
            if let Some(window_server) = self.service_identity(SERVICE_WINDOW_SERVER) {
                for (index, event_type) in UI_EVENT_TYPES.iter().copied().enumerate() {
                    self.ui_event_capabilities[index] = self
                        .capabilities
                        .grant(
                            CapabilityType::EventPublish,
                            event_type as u64,
                            1,
                            0,
                            runtime,
                            window_server,
                            None,
                            0,
                        )
                        .ok();
                }
            }
        }
        if self.network_event_capabilities[0].is_none() {
            if let Some(network) = self.service_identity(SERVICE_NETWORK) {
                for (index, event_type) in NETWORK_EVENT_TYPES.iter().copied().enumerate() {
                    self.network_event_capabilities[index] = self
                        .capabilities
                        .grant(
                            CapabilityType::EventPublish,
                            event_type as u64,
                            1,
                            0,
                            runtime,
                            network,
                            None,
                            0,
                        )
                        .ok();
                }
            }
        }
        if self.node_event_capabilities[0].is_none() {
            if let Some(node_trust) = self.service_identity(SERVICE_NODE_TRUST) {
                for (index, event_type) in NODE_EVENT_TYPES.iter().copied().enumerate() {
                    self.node_event_capabilities[index] = self
                        .capabilities
                        .grant(
                            CapabilityType::EventPublish,
                            event_type as u64,
                            1,
                            0,
                            runtime,
                            node_trust,
                            None,
                            0,
                        )
                        .ok();
                }
            }
        }
        if self.compute_event_capabilities[0].is_none() {
            for (index, event_type) in COMPUTE_EVENT_TYPES.iter().copied().enumerate() {
                self.compute_event_capabilities[index] = self
                    .capabilities
                    .grant(
                        CapabilityType::EventPublish,
                        event_type as u64,
                        1,
                        0,
                        runtime,
                        runtime,
                        None,
                        0,
                    )
                    .ok();
            }
        }
        if self.settings_network_profile_capability.is_none() {
            if let Some(settings) = self.service_identity(SERVICE_SETTINGS) {
                self.settings_network_profile_capability = self
                    .capabilities
                    .grant(
                        CapabilityType::NetworkProfileActivate,
                        0,
                        1,
                        0,
                        runtime,
                        settings,
                        None,
                        0,
                    )
                    .ok();
            }
        }
        if self.settings_network_address_capability.is_none() {
            if let Some(settings) = self.service_identity(SERVICE_SETTINGS) {
                self.settings_network_address_capability = self
                    .capabilities
                    .grant(
                        CapabilityType::NetworkAddressConfigure,
                        2,
                        1,
                        0,
                        runtime,
                        settings,
                        None,
                        0,
                    )
                    .ok();
            }
        }
        if self.settings_network_route_capability.is_none() {
            if let Some(settings) = self.service_identity(SERVICE_SETTINGS) {
                self.settings_network_route_capability = self
                    .capabilities
                    .grant(
                        CapabilityType::NetworkRouteModify,
                        2,
                        1,
                        0,
                        runtime,
                        settings,
                        None,
                        0,
                    )
                    .ok();
            }
        }
        if self.settings_network_policy_capability.is_none() {
            if let Some(settings) = self.service_identity(SERVICE_SETTINGS) {
                self.settings_network_policy_capability = self
                    .capabilities
                    .grant(
                        CapabilityType::NetworkPolicyModify,
                        0,
                        1,
                        0,
                        runtime,
                        settings,
                        None,
                        0,
                    )
                    .ok();
            }
        }
        if self.onboarding_network_profile_capability.is_none() {
            if let Some(onboarding) = self.service_identity(SERVICE_ONBOARDING) {
                self.onboarding_network_profile_capability = self
                    .capabilities
                    .grant(
                        CapabilityType::NetworkProfileActivate,
                        0,
                        1,
                        0,
                        runtime,
                        onboarding,
                        None,
                        0,
                    )
                    .ok();
            }
        }
        if self.live_profile && self.installer_authority[0].is_none() {
            let Some(installer) = self.service_identity(SERVICE_INSTALLER) else {
                return;
            };
            let expiry = Some(now.saturating_add(300_000));
            self.installer_authority[0] = self
                .capabilities
                .grant(
                    CapabilityType::StorageDiscover,
                    0,
                    1,
                    0,
                    runtime,
                    installer,
                    expiry,
                    0,
                )
                .ok();
            self.installer_authority[1] = self
                .capabilities
                .grant(
                    CapabilityType::StorageProvision,
                    0,
                    1,
                    0,
                    runtime,
                    installer,
                    expiry,
                    0,
                )
                .ok();
            self.installer_authority[2] = self
                .capabilities
                .grant(
                    CapabilityType::BootInstall,
                    0,
                    1,
                    0,
                    runtime,
                    installer,
                    expiry,
                    0,
                )
                .ok();
            self.installer_authority[3] = self
                .capabilities
                .grant(
                    CapabilityType::SystemInstall,
                    0,
                    1,
                    0,
                    runtime,
                    installer,
                    expiry,
                    0,
                )
                .ok();
            self.installer_event_caps[0] = self
                .capabilities
                .grant(
                    CapabilityType::EventPublish,
                    EVENT_INSTALLER_PLAN_CONFIRMED as u64,
                    1,
                    0,
                    runtime,
                    installer,
                    expiry,
                    0,
                )
                .ok();
            self.installer_event_caps[1] = self
                .capabilities
                .grant(
                    CapabilityType::EventPublish,
                    EVENT_INSTALLER_COMPLETED as u64,
                    1,
                    0,
                    runtime,
                    installer,
                    expiry,
                    0,
                )
                .ok();
        }
        if self.ai_console_capability.is_none() {
            let Some(ai_service) = self.service_identity(SERVICE_AI) else {
                return;
            };
            let Some(console) = self.service_identity(SERVICE_CONSOLE) else {
                return;
            };
            self.ai_console_capability = self
                .capabilities
                .grant(
                    CapabilityType::AiInfer,
                    ai::model::LOCAL_INTENT_MODEL_ID as u64,
                    1,
                    0,
                    ai_service,
                    console,
                    None,
                    0,
                )
                .ok();
        }
        if self.ai_event_capabilities[0].is_none() {
            let Some(ai_service) = self.service_identity(SERVICE_AI) else {
                return;
            };
            let Some(runtime) = self.service_identity(SERVICE_RUNTIME) else {
                return;
            };
            for (index, event) in [
                EVENT_AI_INFERENCE_STARTED,
                EVENT_AI_INFERENCE_COMPLETED,
                EVENT_AI_INFERENCE_FAILED,
            ]
            .iter()
            .copied()
            .enumerate()
            {
                self.ai_event_capabilities[index] = self
                    .capabilities
                    .grant(
                        CapabilityType::EventPublish,
                        event as u64,
                        1,
                        0,
                        runtime,
                        ai_service,
                        None,
                        0,
                    )
                    .ok();
            }
        }
    }

    // ------------------------=
    // FUNC: resolve_console_intent
    // DESC: Validates console AI authority and returns a typed plan without executing it.
    // ------------------=
    pub fn resolve_console_intent(
        &mut self,
        input: &[u8],
        now: u64,
        correlation_id: u64,
    ) -> Result<ai::intent::IntentPlan, ai::types::AiError> {
        let caller = self
            .service_identity(SERVICE_CONSOLE)
            .ok_or(ai::types::AiError::AccessDenied)?;
        let capability = self
            .ai_console_capability
            .ok_or(ai::types::AiError::AccessDenied)?;
        self.capabilities
            .validate(
                capability,
                caller,
                CapabilityType::AiInfer,
                ai::model::LOCAL_INTENT_MODEL_ID as u64,
                1,
                0,
                now,
            )
            .map_err(|_| ai::types::AiError::AccessDenied)?;
        let source = self
            .service_identity(SERVICE_AI)
            .ok_or(ai::types::AiError::AccessDenied)?;
        if let Some(event_capability) = self.ai_event_capabilities[0] {
            let _ = self.events.publish(
                EventClass::StateChange,
                RoutingDomain::System,
                EVENT_AI_INFERENCE_STARTED,
                source,
                0,
                correlation_id,
                correlation_id,
                &ai::model::LOCAL_INTENT_MODEL_ID.to_le_bytes(),
                160,
                now,
                &self.capabilities,
                event_capability,
            );
        }
        let result = ai::with_ai_runtime(|runtime| {
            runtime.resolve_intent(input, caller, capability, now, correlation_id)
        });
        let (event_type, event_capability, payload) = match result {
            Ok(_) => (
                EVENT_AI_INFERENCE_COMPLETED,
                self.ai_event_capabilities[1],
                b"local-success".as_slice(),
            ),
            Err(_) => (
                EVENT_AI_INFERENCE_FAILED,
                self.ai_event_capabilities[2],
                b"local-failure".as_slice(),
            ),
        };
        if let Some(event_capability) = event_capability {
            let _ = self.events.publish(
                EventClass::StateChange,
                RoutingDomain::System,
                event_type,
                source,
                0,
                correlation_id,
                correlation_id,
                payload,
                160,
                now,
                &self.capabilities,
                event_capability,
            );
        }
        result
    }
    // ------------------------=
    // FUNC: installer_authorized
    // DESC: Handles installer authorized input or state transitions.
    // ------------------=
    pub fn installer_authorized(&self, now: u64) -> bool {
        let Some(holder) = self.service_identity(SERVICE_INSTALLER) else {
            return false;
        };
        let kinds = [
            CapabilityType::StorageDiscover,
            CapabilityType::StorageProvision,
            CapabilityType::BootInstall,
            CapabilityType::SystemInstall,
        ];
        self.installer_authority
            .iter()
            .zip(kinds)
            .all(|(id, kind)| {
                id.map(|id| {
                    self.capabilities
                        .validate(id, holder, kind, 0, 1, 0, now)
                        .is_ok()
                })
                .unwrap_or(false)
            })
    }
    // ------------------------=
    // FUNC: installer_record
    // DESC: Handles installer record input or state transitions.
    // ------------------=
    pub fn installer_record(&mut self, event_type: u32, now: u64) -> bool {
        let Some(holder) = self.service_identity(SERVICE_INSTALLER) else {
            return false;
        };
        let cap = if event_type == EVENT_INSTALLER_PLAN_CONFIRMED {
            self.installer_event_caps[0]
        } else {
            self.installer_event_caps[1]
        };
        cap.and_then(|cap| {
            self.events
                .publish(
                    EventClass::Record,
                    RoutingDomain::System,
                    event_type,
                    holder,
                    0,
                    event_type as u64,
                    event_type as u64,
                    b"installer security record",
                    255,
                    now,
                    &self.capabilities,
                    cap,
                )
                .ok()
        })
        .is_some()
    }
    // ------------------------=
    // FUNC: revoke_installer_authority
    // DESC: Removes or invalidates revoke installer authority state.
    // ------------------=
    pub fn revoke_installer_authority(&mut self) {
        for id in self
            .installer_authority
            .iter()
            .chain(self.installer_event_caps.iter())
            .flatten()
        {
            let _ = self.capabilities.revoke(*id);
        }
    }
    // ------------------------=
    // FUNC: revoke_ai_authority
    // DESC: Revokes capabilities tied to a failed AI service identity before restart.
    // ------------------=
    fn revoke_ai_authority(&mut self) {
        if let Some(capability) = self.ai_console_capability.take() {
            let _ = self.capabilities.revoke(capability);
        }
        for capability in &mut self.ai_event_capabilities {
            if let Some(id) = capability.take() {
                let _ = self.capabilities.revoke(id);
            }
        }
    }
    // ------------------------=
    // FUNC: fail_service
    // DESC: Implements the fail service operation.
    // ------------------=
    pub fn fail_service(&mut self, id: u32, now: u64) -> Result<(), ServiceError> {
        if id == SERVICE_AI {
            self.revoke_ai_authority();
        }
        let result = self.services.fail(id, &mut self.execution, now);
        let Some(source) = self.service_identity(SERVICE_RUNTIME) else {
            return result;
        };
        if let Some(cap) = self.service_event_cap {
            let payload = id.to_le_bytes();
            let _ = self.events.publish(
                EventClass::StateChange,
                RoutingDomain::System,
                EVENT_SERVICE_STATE_CHANGED,
                source,
                0,
                id as u64,
                id as u64,
                &payload,
                220,
                now,
                &self.capabilities,
                cap,
            );
        }
        result
    }
}

#[no_mangle]
pub static INFINITY_NETWORK_SETTINGS_COMMIT: AtomicU32 = AtomicU32::new(0);
static mut RUNTIME: InfinityRuntime = InfinityRuntime::new(cfg!(feature = "installer"));
// ------------------------=
// FUNC: runtime_mut
// DESC: Implements the runtime mut operation.
// ------------------=
fn runtime_mut() -> &'static mut InfinityRuntime {
    unsafe { &mut *(&raw mut RUNTIME) }
}
// ------------------------=
// FUNC: runtime_ref
// DESC: Implements the runtime ref operation.
// ------------------=
fn runtime_ref() -> &'static InfinityRuntime {
    unsafe { &*(&raw const RUNTIME) }
}
#[inline(never)]
// ------------------------=
// FUNC: initialize
// DESC: Initializes initialize state.
// ------------------=
pub fn initialize(live_profile: bool) {
    let runtime = runtime_mut();
    runtime.live_profile = live_profile;
    runtime.shell_profiles = Some(object_navigation::ShellProfileService::new());
    runtime.file_navigator = object_navigation::FileNavigatorState::new(b"/home/default").ok();
    let _ = runtime.define_bootstrap();
    // Bootstrap only the dependency roots. Storage/object/namespace readiness
    // is completed after the storage subsystem has initialized.
    runtime.services.start_ready(&mut runtime.execution, 0);
    let _ = runtime.services.announce_ready(SERVICE_RUNTIME);
    runtime.services.start_ready(&mut runtime.execution, 0);
    let _ = runtime.services.announce_ready(SERVICE_DEVICE);
    let _ = runtime.services.announce_ready(SERVICE_EVENT);
    runtime.services.start_ready(&mut runtime.execution, 0);
    if runtime.network.initialize().is_err() {
        crate::output_text(b"[network] degraded: native network bootstrap failed\n");
    }
    crate::output_text(b"[runtime] execution manager online\n[runtime] capability manager online\n[iop] router online\n[event] fabric online\n");
}

// ------------------------=
// FUNC: initialize_node_identity
// DESC: Initializes cryptographic node identity from boot-scoped firmware entropy.
// ------------------=
pub fn initialize_node_identity(entropy: &[u8; 32], valid: bool) -> bool {
    let runtime = runtime_mut();
    runtime.node_transport.trust.persist_pairing = persist_control_state;
    runtime.node_transport.persist_discovery = persist_control_state;
    runtime.node_transport.initialize(entropy, valid).is_ok()
        && runtime.nodes.initialize(entropy, valid).is_ok()
}

// ------------------------=
// FUNC: register_local_compute_resources
// DESC: Publishes actual bounded execution slots and boot-reserved native memory as local Resource Fabric capacity.
// ------------------=
pub fn register_local_compute_resources(memory_bytes: u64, now: u64) -> bool {
    let runtime = runtime_mut();
    register_local_compute_resources_from(runtime, memory_bytes, now)
}

// ------------------------=
// FUNC: register_local_compute_resources_from
// DESC: Publishes measured local execution and memory capacity against the runtime's current durable node identity.
// ------------------=
fn register_local_compute_resources_from(
    runtime: &mut InfinityRuntime,
    memory_bytes: u64,
    now: u64,
) -> bool {
    if memory_bytes == 0 {
        return false;
    }
    let Some(owner) = runtime.nodes.local_id() else {
        return false;
    };
    let mut compute_id = [0; 16];
    compute_id.copy_from_slice(&owner.0[..16]);
    compute_id[0] ^= 0xc1;
    let mut memory_id = [0; 16];
    memory_id.copy_from_slice(&owner.0[..16]);
    memory_id[0] ^= 0xa3;
    let mut compute_device = [0; 16];
    compute_device.copy_from_slice(&owner.0[16..]);
    compute_device[0] ^= 0xc1;
    let mut memory_device = [0; 16];
    memory_device.copy_from_slice(&owner.0[16..]);
    memory_device[0] ^= 0xa3;
    let compute = fabric::resources::Resource {
        id: fabric::resources::ResourceId(compute_id),
        owner,
        kind: fabric::resources::ResourceKind::Compute,
        device: compute_device,
        capacity: execution::MAX_CONTEXTS as u64,
        available: execution::MAX_CONTEXTS.saturating_sub(runtime.execution.count()) as u64,
        reserved: 0,
        health: fabric::resources::Health::Healthy,
        online: true,
        capabilities: 1,
        generation: 1,
        sequence: now.max(1),
        expires: u64::MAX,
    };
    let memory = fabric::resources::Resource {
        id: fabric::resources::ResourceId(memory_id),
        owner,
        kind: fabric::resources::ResourceKind::Memory,
        device: memory_device,
        capacity: memory_bytes,
        available: memory_bytes,
        reserved: 0,
        health: fabric::resources::Health::Healthy,
        online: true,
        capabilities: 1,
        generation: 1,
        sequence: now.max(1),
        expires: u64::MAX,
    };
    if runtime
        .fabric_resources
        .observe_local(compute, owner, now)
        .is_err()
        || runtime
            .fabric_resources
            .observe_local(memory, owner, now)
            .is_err()
    {
        return false;
    }
    runtime
        .compute
        .observe_node(
            &runtime.fabric_resources,
            compute::NodeComputeObservation {
                node: owner,
                trust_domain: 0,
                latency_us: 0,
                latency_known: true,
                load_percent: 0,
                generation: now.max(1),
            },
        )
        .is_ok()
}

// ------------------------=
// FUNC: submit_compute_request
// DESC: Creates one authoritative task and binds it to explicit remote transport authority for native coordinator execution.
// ------------------=
pub fn submit_compute_request(
    request: compute::ComputeRequestV1,
    caller: execution::SecurityIdentity,
    authorities: [compute_operator::RemoteComputeAuthority; 2],
    authority_count: u8,
    now: u64,
) -> Result<u64, compute::ComputeError> {
    let runtime = runtime_mut();
    let local = runtime
        .nodes
        .local_id()
        .ok_or(compute::ComputeError::ResourceUnavailable)?;
    if !runtime.compute_coordinator.available() {
        return Err(compute::ComputeError::Full);
    }
    let task = runtime.compute.request(
        request,
        caller,
        &runtime.capabilities,
        &mut runtime.fabric_resources,
        local,
        now,
    ).inspect_err(|&error| runtime.fabric_journal.push(now, fabric::journal::Event::Rejected {
        correlation: request.correlation_id, error,
    }))?;
    if let Err(error) =
        runtime
            .compute_coordinator
            .track(task, caller, authorities, authority_count)
    {
        let _ = runtime.compute.remote_transport_failed(
            task,
            1,
            error,
            &mut runtime.fabric_resources,
            local,
            now,
        );
        return Err(error);
    }
    Ok(task)
}

// ------------------------=
// FUNC: poll_node_transport
// DESC: Pumps one explicitly registered native node link and publishes discovery only after commit.
// ------------------=
pub fn poll_node_transport(now: u64) {
    with_runtime(|runtime| runtime.node_clock = Some(runtime.node_clock.unwrap_or(now).max(now)));
    with_runtime(|runtime| {
        if let Some(owner) = runtime.service_identity(SERVICE_NODE_DISCOVERY) {
            runtime.node_links.reconcile(
                &mut runtime.fabric_journal,
                &mut runtime.nodes,
                &mut runtime.node_transport,
                &mut runtime.network,
                &mut runtime.capabilities,
                owner,
                now,
            );
        }
    });
    let change = with_runtime(|runtime| {
        runtime.node_transport.poll(
            &mut runtime.nodes,
            &mut runtime.network,
            &runtime.capabilities,
            now,
        )
    })
    .flatten();
    let committed = with_runtime(|runtime| {
        node_operator::prune(runtime, now);
        storage_operator::prune(runtime, now);
        storage_advertiser::poll(runtime, now);
        storage_coordinator::poll(runtime, now);
        storage_view::poll(runtime, now);
        storage_fixture::poll(runtime, now);
        storage_metadata::poll(runtime, now);
        storage_metadata_repair::poll(runtime, now);
        storage_metadata_auto::poll(runtime, now);
        runtime.iop.poll_remote_node(
            &runtime.capabilities,
            &mut runtime.nodes,
            &mut runtime.node_transport.trust,
            now,
        );
        runtime
            .iop
            .execute_remote_node_durable(&mut runtime.nodes, now, &mut persist_control_state)
    })
    .flatten();
    if let Some(committed) = committed {
        let _ = publish_committed_node_control(committed, now);
    }
    with_runtime(|runtime| {
        let iop = &mut runtime.iop;
        let nodes = &mut runtime.nodes;
        let execution = &mut runtime.execution;
        runtime.remote_compute.expire(execution, now);
        runtime.remote_compute.reconcile_authority(nodes, execution, now);
        let remote_compute = &mut runtime.remote_compute;
        iop.execute_remote_compute(nodes, now, |request| {
            let result = remote_compute.execute_authenticated(request, execution, now, native_memory::free_native_bytes(), &mut persist_provider_state);
            if request.payload.used_ticks == 0 || result.as_ref().map_or(true, |reply| reply.state != compute::ComputeState::Running as u8) {
                runtime.fabric_journal.push(now, fabric::journal::Event::Provider {
                    peer: request.peer, task: request.payload.task_id, epoch: request.payload.epoch,
                    requested_cpu: request.payload.cpu_units, requested_bytes: request.payload.memory_bytes,
                    used_ticks: result.as_ref().map_or(0, |reply| reply.used_ticks),
                    state: result.as_ref().map_or(compute::ComputeState::Failed as u8, |reply| reply.state),
                    error: result.as_ref().err().copied(),
                });
            }
            result.map_err(|error| match error {
                    compute::ComputeError::AccessDenied => iop::remote::RemoteError::AccessDenied,
                    compute::ComputeError::DeadlineExceeded => {
                        iop::remote::RemoteError::DeadlineExceeded
                    }
                    compute::ComputeError::Context | compute::ComputeError::ResourceUnavailable => {
                        iop::remote::RemoteError::ServiceUnavailable
                    }
                    _ => iop::remote::RemoteError::InvalidState,
                })
        });
    });
    let storage_commit = with_runtime(|runtime| {
        runtime.fabric_resources.expire(now);
        let handler = runtime.storage_handler;
        let metadata_handler = runtime.storage_metadata.handler;
        let directory = &mut runtime.fabric_resources;
        let compute_service = &mut runtime.compute;
        runtime
            .iop
            .execute_remote_storage(&mut runtime.nodes, now, |request| {
                use iop::storage_protocol::{Operation, StorageCommit, EVENT_RESOURCE_CHANGED};
                if request.payload.operation == Operation::PoolMetadata {
                    let handler =
                        metadata_handler.ok_or(iop::remote::RemoteError::ServiceUnavailable)?;
                    return match handler(storage_metadata::NativeRequest::Wire { request, now })? {
                        storage_metadata::NativeReply::Wire(response) => Ok((response, None)),
                        _ => Err(iop::remote::RemoteError::InvalidState),
                    };
                }
                let handler = handler.ok_or(iop::remote::RemoteError::ServiceUnavailable)?;
                if request.payload.operation == Operation::ResourceAdvertise {
                    let advertised =
                        fabric::resource_protocol::decode(request.payload, request.peer, now)
                            .map_err(|_| iop::remote::RemoteError::MalformedRequest)?;
                    let changed = directory
                        .accept_storage_advertisement(request, now)
                        .map_err(|error| {
                            use fabric::resources::ResourceError;
                            match error {
                                ResourceError::AccessDenied => {
                                    iop::remote::RemoteError::AccessDenied
                                }
                                ResourceError::Stale | ResourceError::Conflict => {
                                    iop::remote::RemoteError::Conflict
                                }
                                ResourceError::Full => iop::remote::RemoteError::QueueFull,
                                _ => iop::remote::RemoteError::MalformedRequest,
                            }
                        })?;
                    if matches!(
                        advertised.kind,
                        fabric::resources::ResourceKind::Compute
                            | fabric::resources::ResourceKind::Memory
                            | fabric::resources::ResourceKind::Accelerator
                    ) {
                        let compute_resource = directory
                            .entries()
                            .iter()
                            .flatten()
                            .filter(|resource| {
                                resource.owner == request.peer
                                    && matches!(
                                        resource.kind,
                                        fabric::resources::ResourceKind::Compute
                                            | fabric::resources::ResourceKind::Accelerator
                                    )
                                    && resource.online
                            })
                            .max_by_key(|resource| resource.sequence)
                            .copied();
                        let memory_resource = directory
                            .entries()
                            .iter()
                            .flatten()
                            .filter(|resource| {
                                resource.owner == request.peer
                                    && resource.kind == fabric::resources::ResourceKind::Memory
                                    && resource.online
                            })
                            .max_by_key(|resource| resource.sequence)
                            .copied();
                        if let (Some(compute_resource), Some(memory_resource)) =
                            (compute_resource, memory_resource)
                        {
                            let used = compute_resource
                                .capacity
                                .saturating_sub(compute_resource.available);
                            let load_percent = used
                                .saturating_mul(100)
                                .checked_div(compute_resource.capacity)
                                .unwrap_or(100)
                                .min(100) as u8;
                            let _ = compute_service.observe_node(
                                directory,
                                compute::NodeComputeObservation {
                                    node: request.peer,
                                    trust_domain: 0,
                                    latency_us: 0,
                                    latency_known: false,
                                    load_percent,
                                    generation: compute_resource
                                        .sequence
                                        .max(memory_resource.sequence),
                                },
                            );
                        }
                    }
                    return Ok((
                        request.payload,
                        changed.then_some(StorageCommit {
                            event: EVENT_RESOURCE_CHANGED,
                            object: request.payload.object,
                            generation: request.payload.manifest_generation,
                            copied: request.payload.offset,
                            state: request.payload.data[44],
                            correlation: request.correlation,
                            causation: request.request_id,
                            transitions: if request.payload.data[44] != 0 {
                                iop::storage_protocol::transition::RESOURCE_AVAILABLE
                            } else {
                                iop::storage_protocol::transition::RESOURCE_OFFLINE
                            },
                        }),
                    ));
                }
                handler(request)
            })
    })
    .flatten()
    .flatten();
    if let Some(notice) = storage_commit {
        let _ = publish_storage_commit(notice, now);
    }
    let membership = with_runtime(|runtime| {
        runtime.iop.poll_membership(
            &mut runtime.nodes,
            &mut runtime.node_transport.trust,
            now,
            persist_control_state,
        )
    })
    .flatten();
    if let Some(notice) = membership {
        let _ = publish_committed_node_control(notice, now);
    }
    if let Some(observation) = change {
        with_runtime(|runtime| runtime.fabric_journal.push(now, fabric::journal::Event::Peer(observation)));
    }
    let event = match change {
        Some(node::transport::DiscoveryChange::Discovered(peer)) => {
            Some((EVENT_NODE_DISCOVERED, peer))
        }
        Some(node::transport::DiscoveryChange::Recovered(peer)) => {
            Some((EVENT_NODE_RECOVERED, peer))
        }
        Some(node::transport::DiscoveryChange::Offline(peer)) => {
            with_runtime(|runtime| {
                runtime.fabric_resources.mark_peer_offline(peer);
                runtime.remote_compute.disconnect(peer, &mut runtime.execution);
                if let Some(local) = runtime.nodes.local_id() {
                    runtime
                        .compute
                        .node_lost(peer, &mut runtime.fabric_resources, local, now);
                }
            });
            Some((EVENT_NODE_OFFLINE, peer))
        }
        None => None,
    };
    if let Some((kind, peer)) = event {
        let _ = publish_node_state_event(kind, peer, now, now);
    }
    // Publish at most one retained resource-loss observation per iteration.
    // Inventory is already offline; IEF delivery never determines availability.
    if let Some(resource) =
        with_runtime(|runtime| runtime.fabric_resources.offline_notice()).flatten()
    {
        // An advertisement lease controls admission to new work. A storage
        // advertisement may expire while the same peer is executing a CPU job.
        // Peer disconnects and failed execution RPCs handle in-flight jobs.
        let notice = iop::storage_protocol::StorageCommit {
            event: iop::storage_protocol::EVENT_RESOURCE_CHANGED,
            object: resource.id.0,
            generation: resource.sequence,
            copied: resource.available,
            state: 0,
            correlation: now,
            causation: now,
            transitions: iop::storage_protocol::transition::RESOURCE_OFFLINE,
        };
        if publish_storage_commit(notice, now) {
            with_runtime(|runtime| runtime.fabric_resources.acknowledge_offline(resource));
        }
    }
    with_runtime(|runtime| {
        let checkpoint = runtime.nodes.control_version();
        if checkpoint != runtime.node_checkpoint_notified {
            publish_node_checkpoint(runtime, checkpoint, 0, 0, now);
        }
        refresh_node_projection(runtime, now);
    });
    with_runtime(|runtime| {
        let Some(local) = runtime.nodes.local_id() else {
            return;
        };
        let Some(service) = runtime.service_identity(SERVICE_RUNTIME) else {
            return;
        };
        runtime.compute_coordinator.poll(
            &mut runtime.compute,
            &mut runtime.iop,
            &mut runtime.capabilities,
            &runtime.nodes,
            &mut runtime.execution,
            &mut runtime.fabric_resources,
            local,
            service,
            now,
        );
    });
    if persist_compute_state() {
        publish_committed_compute_notices(now);
    }
}

// ------------------------=
// FUNC: publish_committed_compute_notices
// DESC: Delivers retained compute lifecycle notifications only after authoritative task state has committed, advancing independently of task recovery.
// ------------------=
fn publish_committed_compute_notices(now: u64) {
    with_runtime(|runtime| {
        for index in 0..runtime.compute.notice_count() {
            if let Some(notice) = runtime.compute.notice_nth(index) {
                if notice.sequence > runtime.compute_notice_logged {
                    runtime.fabric_journal.push(now, fabric::journal::Event::Compute(notice));
                    runtime.compute_notice_logged = notice.sequence;
                }
            }
        }
        let Some(source) = runtime.service_identity(SERVICE_RUNTIME) else {
            return;
        };
        for index in 0..runtime.compute.notice_count() {
            let Some(notice) = runtime.compute.notice_nth(index) else {
                continue;
            };
            if notice.sequence <= runtime.compute_notice_published {
                continue;
            }
            let Some(kind) = COMPUTE_EVENT_TYPES
                .iter()
                .position(|event_type| *event_type == notice.event_type())
            else {
                continue;
            };
            let Some(capability) = runtime.compute_event_capabilities[kind] else {
                return;
            };
            if compute::publish_notice(
                notice,
                source,
                capability,
                &mut runtime.events,
                &runtime.capabilities,
                now,
            )
            .is_err()
            {
                return;
            }
            runtime.compute_notice_published = notice.sequence;
        }
    });
}

// ------------------------=
// FUNC: register_storage_backend
// DESC: Registers the mounted native recipient backend; remote callers still pass through live IOP capability, session and policy checks.
// ------------------=
pub fn register_storage_backend(handler: iop::storage_protocol::StorageHandler) {
    runtime_mut().storage_handler = Some(handler);
}

// ------------------------=
// FUNC: publish_storage_commit
// DESC: Publishes bounded typed replica state only after the native transaction committed, retaining full ObjectId and causation.
// ------------------=
fn publish_storage_commit(notice: iop::storage_protocol::StorageCommit, now: u64) -> bool {
    with_runtime(|runtime| publish_storage_commit_from(runtime, notice, now)).unwrap_or(false)
}

// ------------------------=
// FUNC: publish_storage_commit_from
// DESC: Publishes a committed typed storage mutation while the caller already owns the runtime; avoids recursive runtime borrowing in local IOP.
// ------------------=
fn publish_storage_commit_from(
    runtime: &mut InfinityRuntime,
    notice: iop::storage_protocol::StorageCommit,
    now: u64,
) -> bool {
    use iop::storage_protocol::{
        EVENT_OBJECT_CHANGED, EVENT_POLICY_CHANGED, EVENT_REPLICA_CHANGED, EVENT_RESOURCE_CHANGED,
    };
    let index = match notice.event {
        EVENT_REPLICA_CHANGED => 0,
        EVENT_RESOURCE_CHANGED => 1,
        EVENT_OBJECT_CHANGED => 2,
        EVENT_POLICY_CHANGED => 3,
        _ => return false,
    };
    let Some(source) = runtime.service_identity(SERVICE_REPLICA_STORAGE) else {
        return false;
    };
    let Some(issuer) = runtime.service_identity(SERVICE_RUNTIME) else {
        return false;
    };
    if runtime.storage_event_cap[index].is_none() {
        runtime.storage_event_cap[index] = runtime
            .capabilities
            .grant(
                CapabilityType::EventPublish,
                notice.event as u64,
                1,
                0,
                issuer,
                source,
                None,
                0,
            )
            .ok();
    }
    let Some(capability) = runtime.storage_event_cap[index] else {
        return false;
    };
    if runtime
        .capabilities
        .validate(
            capability,
            source,
            CapabilityType::EventPublish,
            notice.event as u64,
            1,
            0,
            now,
        )
        .is_err()
    {
        runtime.storage_event_cap[index] = None;
        return false;
    }
    let payload = notice.payload();
    runtime
        .events
        .publish(
            EventClass::StateChange,
            RoutingDomain::Mesh,
            notice.event,
            source,
            0,
            notice.correlation,
            notice.causation,
            &payload,
            140,
            now,
            &runtime.capabilities,
            capability,
        )
        .is_ok()
}

// ------------------------=
// FUNC: publish_node_checkpoint
// DESC: Publishes a coalescible postcommit hint independently of durable event-ring pressure; dropped final hints are recovered by periodic IOP reads.
// ------------------=
fn publish_node_checkpoint(
    runtime: &mut InfinityRuntime,
    checkpoint: u64,
    correlation: u64,
    causation: u64,
    now: u64,
) {
    runtime.node_checkpoint_notified = checkpoint;
    let Some(index) = NODE_EVENT_TYPES
        .iter()
        .position(|kind| *kind == EVENT_NODE_CHECKPOINT_CHANGED)
    else {
        return;
    };
    let Some(cap) = runtime.node_event_capabilities[index] else {
        return;
    };
    let Some(source) = runtime.service_identity(SERVICE_NODE_TRUST) else {
        return;
    };
    let _ = runtime.events.publish(
        EventClass::StateChange,
        RoutingDomain::Mesh,
        EVENT_NODE_CHECKPOINT_CHANGED,
        source,
        0,
        correlation,
        causation,
        &checkpoint.to_le_bytes(),
        180,
        now,
        &runtime.capabilities,
        cap,
    );
}

// ------------------------=
// FUNC: refresh_node_projection
// DESC: Performs one bounded inspector refresh per second through authorized typed IOP, including recovery after lost events; never triggers a full redraw.
// ------------------=
fn refresh_node_projection(runtime: &mut InfinityRuntime, now: u64) {
    use event::{EventFilter, OverflowPolicy};
    use iop::OperationId;
    if runtime.node_projection_tick == Some(now) {
        return;
    }
    runtime.node_projection_tick = Some(now);
    let Some(holder) = runtime.service_identity(SERVICE_SETTINGS) else {
        return;
    };
    let Some(service) = runtime.service_identity(SERVICE_NODE_TRUST) else {
        return;
    };
    if runtime.node_projection_capability.is_none() {
        runtime.node_projection_capability = runtime
            .capabilities
            .grant(
                CapabilityType::EventSubscribe,
                EVENT_NODE_CHECKPOINT_CHANGED as u64,
                1,
                0,
                service,
                holder,
                None,
                0,
            )
            .ok();
    }
    if runtime.node_projection_subscription.is_none() {
        if let Some(cap) = runtime.node_projection_capability {
            runtime.node_projection_subscription = runtime
                .events
                .subscribe(
                    holder,
                    cap,
                    EventFilter {
                        type_id: EVENT_NODE_CHECKPOINT_CHANGED,
                        scope: None,
                    },
                    u64::MAX,
                    OverflowPolicy::LatestOnly,
                    1,
                    &runtime.capabilities,
                    now,
                )
                .ok();
        }
    }
    if let Some(lease) = runtime.node_projection_subscription {
        if let Ok(event) = runtime.events.receive(lease, now) {
            if event.source == service && event.payload_len == 8 {
                runtime
                    .node_projection
                    .observe(u64::from_le_bytes(event.payload[..8].try_into().unwrap()));
            }
        }
    }
    match node_client::read(
        runtime,
        node::reconciliation::request([0; 32], OperationId::NodeDiscoverStatus),
        now,
    ) {
        Ok(status) => runtime.node_projection.observe(status.scope),
        Err(_) => {
            runtime.node_projection.stale = true;
            return;
        }
    }
    if runtime.node_projection.stale {
        let mut candidate = runtime.node_projection.clone();
        if candidate
            .reconcile(|request| node_client::read(runtime, request, now))
            .is_ok()
        {
            runtime.node_projection = candidate;
        }
    }
}

// ------------------------=
// FUNC: persist_control_state
// DESC: Uses the native transactional object writer; non-kernel hosts cannot pretend that a durable installed commit succeeded.
// ------------------=
fn persist_control_state(bytes: &[u8; node::types::NODE_STATE_BYTES]) -> bool {
    #[cfg(target_os = "none")]
    {
        crate::storage::node_state_commit(bytes).is_ok()
    }
    #[cfg(not(target_os = "none"))]
    {
        let _ = bytes;
        false
    }
}

// ------------------------=
// FUNC: persist_provider_state
// DESC: Requires a native transactional checkpoint before acknowledging provider admission or policy changes.
// ------------------=
fn persist_provider_state(bytes: &[u8]) -> bool {
    #[cfg(target_os = "none")]
    { crate::storage::fabric_provider_state_commit(bytes).is_ok() }
    #[cfg(not(target_os = "none"))]
    { let _ = bytes; false }
}

// ------------------------=
// FUNC: persist_compute_state
// DESC: Transactionally checkpoints dirty distributed task and audit state in installed System Space.
// ------------------=
pub fn persist_compute_state() -> bool {
    if !runtime_ref().compute.needs_persistence() {
        return true;
    }
    #[cfg(target_os = "none")]
    {
        let encoded = runtime_ref().compute.encode_state();
        if crate::storage::compute_state_commit(&encoded).is_err() {
            return false;
        }
        runtime_mut().compute.mark_persisted();
        true
    }
    #[cfg(not(target_os = "none"))]
    {
        runtime_mut().compute.mark_persisted();
        true
    }
}

// ------------------------=
// FUNC: publish_committed_node_control
// DESC: Publishes only after durable replacement, carrying the control-service checkpoint for gap recovery; event failure never undoes a commit.
// ------------------=
fn publish_committed_node_control(notice: node::control::CommittedControl, now: u64) -> bool {
    use iop::OperationId;
    let kind = match notice.operation {
        OperationId::NodePolicyUpdate => EVENT_NODE_POLICY_CHANGED,
        OperationId::NodeRevokeTrust => EVENT_NODE_TRUST_REVOKED,
        OperationId::NodeBlock => EVENT_NODE_BLOCKED,
        OperationId::NodeUnblock => EVENT_NODE_UNBLOCKED,
        OperationId::NodeSessionClose => EVENT_NODE_SESSION_CLOSED,
        OperationId::NodeJoin if notice.value == 1 => EVENT_NODE_JOINED,
        OperationId::NodeLeave if notice.value == 0 => EVENT_NODE_LEFT,
        OperationId::NodeJoin | OperationId::NodeLeave => EVENT_NODE_DOMAIN_CHANGED,
        OperationId::NodePairBegin | OperationId::NodePairConfirm => EVENT_NODE_PAIRING_REQUESTED,
        OperationId::NodePairCancel => EVENT_NODE_PAIRING_REJECTED,
        OperationId::NodeTrustUpdate if notice.value == 5 => EVENT_NODE_TRUST_REVOKED,
        OperationId::NodeTrustUpdate if notice.value == 6 => EVENT_NODE_BLOCKED,
        OperationId::NodeTrustUpdate if notice.value == 1 => EVENT_NODE_UNBLOCKED,
        _ => EVENT_NODE_TRUST_CHANGED,
    };
    let mut payload = [0; 44];
    payload[..32].copy_from_slice(&notice.subject.0);
    payload[32..40].copy_from_slice(&notice.version.to_le_bytes());
    payload[40..44].copy_from_slice(&notice.operation.machine_id().to_le_bytes());
    with_runtime(|runtime| {
        publish_node_checkpoint(
            runtime,
            notice.version,
            notice.correlation,
            notice.causation,
            now,
        );
        let Some(index) = NODE_EVENT_TYPES.iter().position(|t| *t == kind) else {
            return false;
        };
        let Some(capability) = runtime.node_event_capabilities[index] else {
            return false;
        };
        let Some(source) = runtime.service_identity(SERVICE_NODE_TRUST) else {
            return false;
        };
        runtime
            .events
            .publish(
                EventClass::Record,
                RoutingDomain::Mesh,
                kind,
                source,
                u64::from_le_bytes(notice.subject.0[..8].try_into().unwrap()),
                notice.correlation,
                notice.causation,
                &payload,
                180,
                now,
                &runtime.capabilities,
                capability,
            )
            .is_ok()
    })
    .unwrap_or(false)
}

// ------------------------=
// FUNC: register_firmware_network_device
// DESC: Adds one firmware-discovered network adapter to the authoritative runtime before user setup begins.
// ------------------=
pub fn register_firmware_network_device(device: network::types::FirmwareNetworkDevice) -> bool {
    runtime_mut()
        .network
        .register_firmware_device(device)
        .is_ok()
}
#[inline(never)]
// ------------------------=
// FUNC: storage_initialized
// DESC: Implements the storage initialized operation.
// ------------------=
pub fn storage_initialized() {
    #[cfg(target_os = "none")]
    {
        let mut bytes = [0u8; automation::STATE_BYTES];
        let restored = match crate::storage::automation_state_load(&mut bytes) {
            Ok(length) => automation::Catalog::decode(&bytes[..length]).ok(),
            Err(crate::storage::object::ObjectError::NotFound | crate::storage::object::ObjectError::NamespaceNotFound) => {
                let catalog = automation::Catalog::new();
                catalog.encode(&mut bytes).ok().and_then(|length|
                    crate::storage::automation_state_commit(&bytes[..length]).ok().map(|_| catalog))
            }
            Err(_) => None,
        };
        with_runtime(|runtime| {
            runtime.automation_ready = restored.is_some();
            if let Some(catalog) = restored { runtime.automation = catalog; }
        });
    }
    with_runtime(|runtime| {
        let _ = runtime.services.announce_ready(SERVICE_STORAGE);
        for _ in 0..MAX_SERVICES {
            runtime.services.start_ready(&mut runtime.execution, 0);
            for id in [
                SERVICE_OBJECT,
                SERVICE_NAMESPACE,
                SERVICE_CONSOLE,
                SERVICE_INSTALLER,
                SERVICE_LOCAL_ML,
                SERVICE_AI,
                SERVICE_VOICE,
                SERVICE_AGENT,
                SERVICE_ORGANIZATION,
                SERVICE_IDENTITY,
                SERVICE_AUTHENTICATION,
                SERVICE_SESSION,
                SERVICE_SETTINGS,
                SERVICE_ONBOARDING,
                SERVICE_SHELL,
                SERVICE_FONT,
                SERVICE_SKIN_REGISTRY,
                SERVICE_WINDOW_SERVER,
                SERVICE_INFINITY_UI,
                SERVICE_CLIPBOARD,
                SERVICE_NETWORK,
                SERVICE_NETWORK_POLICY,
                SERVICE_NETWORK_TRANSPORT,
                SERVICE_NETWORK_DISCOVERY,
                SERVICE_CRYPTO,
                SERVICE_NODE_IDENTITY,
                SERVICE_NODE_DISCOVERY,
                SERVICE_NODE_TRUST,
                SERVICE_MESH,
                SERVICE_NODE_AUDIT,
                SERVICE_REPLICA_STORAGE,
            ] {
                if id == SERVICE_REPLICA_STORAGE && runtime.storage_handler.is_none() {
                    continue;
                }
                if runtime
                    .services
                    .inspect(id)
                    .map(|s| s.state == ServiceState::Starting)
                    .unwrap_or(false)
                {
                    let _ = runtime.services.announce_ready(id);
                }
            }
        }
        runtime.ensure_runtime_capabilities(0);
        #[cfg(target_os = "none")]
        {
            let mut persisted = [0u8; network::NETWORK_STATE_BYTES];
            if let Ok(length) = crate::storage::network_state_load(&mut persisted) {
                if length >= 32 {
                    let _ = runtime.network.restore_state(&persisted[..length]);
                }
            }
        }
        #[cfg(target_os = "none")]
        {
            let boot_node = runtime.nodes.local_id();
            let boot_memory = boot_node.and_then(|owner| {
                runtime
                    .fabric_resources
                    .entries()
                    .iter()
                    .flatten()
                    .find(|resource| {
                        resource.owner == owner
                            && resource.kind == fabric::resources::ResourceKind::Memory
                    })
                    .map(|resource| resource.capacity)
            });
            let mut persisted = zeroize::Zeroizing::new([0u8; node::types::NODE_STATE_BYTES]);
            match crate::storage::node_state_load(&mut persisted[..]) {
                Ok(length)
                    if &persisted[..length] == b"INFNOD01\x01\0FIRST-BOOT-KEY-GENERATION" =>
                {
                    let committed = runtime
                        .nodes
                        .encode_state()
                        .map(|state| {
                            let state = zeroize::Zeroizing::new(state);
                            crate::storage::node_state_commit(&state[..]).is_ok()
                        })
                        .unwrap_or(false);
                    if !committed {
                        runtime.nodes = node::NodeRuntime::new();
                    }
                }
                Ok(length) => {
                    if runtime.nodes.restore_state(&persisted[..length]).is_err() {
                        // Fail closed: preserve the damaged object for recovery.
                        // Never silently replace a persisted node identity.
                        runtime.nodes = node::NodeRuntime::new();
                    }
                }
                Err(_) => {
                    runtime.nodes = node::NodeRuntime::new();
                }
            }
            if runtime.nodes.local_id() != boot_node {
                if let Some(owner) = boot_node {
                    let _ = runtime
                        .fabric_resources
                        .retire_local_compute_identity(owner);
                }
                if let Some(memory_bytes) = boot_memory {
                    let _ = register_local_compute_resources_from(runtime, memory_bytes, 1);
                }
            }
        }
        #[cfg(target_os = "none")]
        {
            let mut persisted = [0u8; compute::COMPUTE_STATE_BYTES];
            if let Ok(length) = crate::storage::compute_state_load(&mut persisted) {
                if runtime.compute.restore_state(&persisted[..length]).is_err() {
                    runtime.compute = compute::ComputeService::new();
                }
            }
        }
        #[cfg(target_os = "none")]
        {
            let mut persisted = [0u8; compute::PROVIDER_STATE_BYTES];
            let restored = match crate::storage::fabric_provider_state_load(&mut persisted) {
                Ok(length) => runtime.remote_compute.restore_provider_state(&persisted[..length]).is_ok(),
                Err(crate::storage::object::ObjectError::NotFound | crate::storage::object::ObjectError::NamespaceNotFound) => {
                    persist_provider_state(&runtime.remote_compute.encode_provider_state())
                },
                Err(_) => false,
            };
            if !restored {
                // Preserve failed storage for repair; never grant default sharing after a corrupt checkpoint.
                runtime.remote_compute.disable_unavailable();
            }
        }
        if ai::initialize_global() {
            crate::output_text(b"[ai] local CPU inference online\n[ai] model registry verified\n");
        } else {
            crate::output_text(b"[ai] degraded: no verified local model\n");
        }
        #[cfg(target_os = "none")]
        {
            let mut persisted = [0u8; object_navigation::PROFILE_STATE_BYTES];
            if crate::storage::shell_profile_state_load(&mut persisted)
                .ok()
                .filter(|length| *length == object_navigation::PROFILE_STATE_BYTES)
                .is_some()
            {
                if let Ok(state) = object_navigation::ShellProfileService::decode(&persisted) {
                    runtime.shell_profiles = Some(state);
                }
            }
        }
        #[cfg(target_os = "none")]
        {
            let mut persisted = [0u8; identity::IDENTITY_STATE_BYTES];
            let checkpoint = crate::storage::identity_state_load(&mut persisted).ok()
                .and_then(|length| persisted.get(..length));
            runtime.identity.restore_boot_identity(checkpoint);
            if runtime.identity.account_storage_uncertain() {
                crate::output_text(b"[identity] cannot restore saved account; first boot disabled, existing storage preserved\n");
            }
        }
    });
}

// ------------------------=
// FUNC: publish_node_state_event
// DESC: Announces an already-committed node state change through capability-filtered IEF delivery.
// ------------------=
pub fn publish_node_state_event(
    event_type: u32,
    node_id: node::types::NodeId,
    correlation_id: u64,
    now: u64,
) -> bool {
    with_runtime(|runtime| {
        let Some(index) = NODE_EVENT_TYPES
            .iter()
            .position(|candidate| *candidate == event_type)
        else {
            return false;
        };
        let Some(capability) = runtime.node_event_capabilities[index] else {
            return false;
        };
        let Some(source) = runtime.service_identity(SERVICE_NODE_TRUST) else {
            return false;
        };
        let class = if matches!(
            event_type,
            EVENT_NODE_PAIRED
                | EVENT_NODE_TRUST_CHANGED
                | EVENT_NODE_TRUST_REVOKED
                | EVENT_NODE_BLOCKED
                | EVENT_NODE_UNBLOCKED
        ) {
            EventClass::Record
        } else {
            EventClass::StateChange
        };
        runtime
            .events
            .publish(
                class,
                RoutingDomain::Mesh,
                event_type,
                source,
                u64::from_le_bytes(node_id.0[..8].try_into().unwrap_or([0; 8])),
                correlation_id,
                correlation_id,
                &node_id.0,
                180,
                now,
                &runtime.capabilities,
                capability,
            )
            .is_ok()
    })
    .unwrap_or(false)
}

// ------------------------=
// FUNC: persist_shell_profile_state
// DESC: Commits declarative Shell Profile objects before any observable profile event.
// ------------------=
pub fn persist_shell_profile_state() -> bool {
    #[cfg(target_os = "none")]
    {
        let Some(service) = runtime_ref().shell_profiles.as_ref() else {
            return false;
        };
        crate::storage::shell_profile_state_commit(&service.encode()).is_ok()
    }
    #[cfg(not(target_os = "none"))]
    {
        true
    }
}

// ------------------------=
// FUNC: complete_onboarding_durable
// DESC: Commits completed setup before desktop entry; restores retryable state on a failed durable write.
// ------------------=
pub fn complete_onboarding_durable(user:identity::StableId, secret:&[u8], now:u64) -> Option<identity::Session> {
    let before = with_runtime(|r| r.identity.account_checkpoint())?;
    let session = with_runtime(|r| {
        let session = r.identity.create_session(user, secret, now)?;
        r.identity.complete_onboarding()?;
        r.identity.remember_desktop_user(user, session.id);
        Ok::<_, identity::IdentityError>(session)
    })?;
    if let Ok(session) = session {
        if persist_identity_state() {
            #[cfg(target_os = "none")]
            {
                let expected = runtime_ref().identity.encode();
                let mut saved = [0u8; identity::IDENTITY_STATE_BYTES];
                if crate::storage::identity_state_load(&mut saved) == Ok(saved.len()) && saved == expected {
                    return Some(session);
                }
                runtime_mut().identity.latch_account_storage_uncertain();
            }
            #[cfg(not(target_os = "none"))]
            return Some(session);
        }
    }
    with_runtime(|r| r.identity.restore_account_checkpoint(before));
    None
}

// ------------------------=
// FUNC: persist_identity_state
// DESC: Commits authoritative identity state as a versioned native object.
// ------------------=
pub fn persist_identity_state() -> bool {
    if runtime_ref().identity.account_storage_uncertain() { return false; }
    #[cfg(target_os = "none")]
    {
        let encoded = runtime_ref().identity.encode();
        if let Err(error) = crate::storage::identity_state_commit(&encoded) {
            if error == crate::storage::object::ObjectError::CommitUncertain {
                runtime_mut().identity.latch_account_storage_uncertain();
            }
            return false;
        }
        publish_identity_commit(runtime_mut());
        return true;
    }
    #[cfg(not(target_os = "none"))]
    {
        true
    }
}

// ------------------------=
// FUNC: manage_accounts
// DESC: Shares one authenticated, atomic account mutation boundary between native Settings and Console.
// ------------------=
pub fn manage_accounts(
    session: identity::StableId,
    request: identity::AccountRequest<'_>,
) -> Result<identity::AccountResult, identity::IdentityError> {
    let creating_user = matches!(&request, identity::AccountRequest::CreateUser { .. });
    #[cfg(target_os = "none")]
    let keys = if creating_user {
        Some(crate::drivers::ssh::generate_user_key().map_err(|_| identity::IdentityError::InvalidCredential)?)
    } else { None };
    #[cfg(target_os = "none")]
    let public_key = keys.as_ref().map(|keys| keys.public_key());
    #[cfg(not(target_os = "none"))]
    let public_key = None;
    with_runtime(|runtime| {
        let result = runtime.identity.manage_accounts_enrolled_durable(session, request, public_key, |encoded, result| {
            #[cfg(target_os = "none")]
            {
                let home = match result {
                    identity::AccountResult::User(ref user) if creating_user =>
                        Some((user.id.0, user.display_name.as_bytes())),
                    _ => None,
                };
                crate::storage::account_state_commit_enrolled(encoded, home,
                    keys.as_ref().map(|keys| (keys.private_file(), keys.public_file()))).map(|_| ()).map_err(|error| {
                    use crate::storage::object::ObjectError;
                    match error {
                        ObjectError::NameConflict => identity::IdentityError::Conflict,
                        ObjectError::InsufficientCapacity => identity::IdentityError::Full,
                        ObjectError::InvalidObject => identity::IdentityError::InvalidInput,
                        ObjectError::CommitUncertain => identity::IdentityError::CommitUncertain,
                        _ => identity::IdentityError::InvalidState,
                    }
                })
            }
            #[cfg(not(target_os = "none"))]
            {
                let _ = (encoded, result, creating_user);
                Ok(())
            }
        })?;
        publish_identity_commit(runtime);
        Ok(result)
    }).unwrap_or(Err(identity::IdentityError::InvalidState))
}

// ------------------------=
// FUNC: create_onboarding_user
// DESC: Provisions the initial user's identity, registered SSH key and owner-private key files through one durable transaction.
// ------------------=
pub fn create_onboarding_user(handle: &[u8], name: &[u8], now: u64) -> Result<identity::UserIdentity, identity::IdentityError> {
    #[cfg(target_os = "none")]
    {
        let keys = crate::drivers::ssh::generate_user_key().map_err(|_| identity::IdentityError::InvalidCredential)?;
        with_runtime(|runtime| {
            let user = runtime.identity.create_onboarding_user_durable(handle, name, now, keys.public_key(), |encoded, user| {
                crate::storage::account_state_commit_enrolled(encoded, Some((user.id.0, user.display_name.as_bytes())),
                    Some((keys.private_file(), keys.public_file()))).map(|_| ()).map_err(|error| match error {
                        crate::storage::object::ObjectError::CommitUncertain => identity::IdentityError::CommitUncertain,
                        _ => identity::IdentityError::InvalidState,
                    })
            })?;
            publish_identity_commit(runtime);
            Ok(user)
        }).unwrap_or(Err(identity::IdentityError::InvalidState))
    }
    #[cfg(not(target_os = "none"))]
    { let _ = (handle, name, now); Err(identity::IdentityError::InvalidState) }
}

// ------------------------=
// FUNC: publish_identity_commit
// DESC: Announces only committed identity generations; readers can recover a missed event by rereading state.
// ------------------=
fn publish_identity_commit(runtime: &mut InfinityRuntime) {
    if let (Some(source), Some(capability)) = (
        runtime.service_identity(SERVICE_IDENTITY), runtime.identity_event_cap,
    ) {
        let generation = runtime.identity.generation();
        let _ = runtime.events.publish(
            EventClass::Record, RoutingDomain::Session, EVENT_IDENTITY_STATE_CHANGED,
            source, 0, generation, generation, &generation.to_le_bytes(),
            220, generation, &runtime.capabilities, capability,
        );
    }
}

// ------------------------=
// FUNC: activate_network_profile_from_settings
// DESC: Performs trusted Settings profile activation, durable commit, and post-commit event publication.
// ------------------=
pub fn activate_network_profile_from_settings(
    profile_id: u32,
    now: u64,
    correlation_id: u64,
) -> bool {
    let runtime = runtime_mut();
    let Some(settings) = runtime.service_identity(SERVICE_SETTINGS) else {
        return false;
    };
    let Some(authority) = runtime.settings_network_profile_capability else {
        return false;
    };
    let _previous = runtime.network.profiles.active_id();
    let Ok(generation) = runtime.network.activate_profile_authorized(
        profile_id,
        settings,
        authority,
        now,
        &runtime.capabilities,
    ) else {
        return false;
    };
    #[cfg(target_os = "none")]
    if crate::storage::network_state_commit(&runtime.network.encode_state()).is_err() {
        let _ = runtime.network.activate_profile(_previous);
        return false;
    }
    if let Some(index) = NETWORK_EVENT_TYPES
        .iter()
        .position(|event| *event == EVENT_NETWORK_PROFILE_ACTIVATED)
    {
        if let (Some(capability), Some(source)) = (
            runtime.network_event_capabilities[index],
            runtime.service_identity(SERVICE_NETWORK),
        ) {
            let mut payload = [0u8; 16];
            payload[..4].copy_from_slice(&profile_id.to_le_bytes());
            payload[8..16].copy_from_slice(&generation.to_le_bytes());
            let _ = runtime.events.publish(
                EventClass::Record,
                RoutingDomain::Network,
                EVENT_NETWORK_PROFILE_ACTIVATED,
                source,
                profile_id as u64,
                correlation_id,
                correlation_id,
                &payload,
                220,
                now,
                &runtime.capabilities,
                capability,
            );
        }
    }
    true
}

// ------------------------=
// FUNC: reconfigure_network_from_settings
// DESC: Applies and durably commits an explicit post-install connection mode from trusted System Settings.
// ------------------=
pub fn reconfigure_network_from_settings(
    mode: network::types::NetworkSetupMode,
    now: u64,
    correlation_id: u64,
) -> bool {
    let runtime = runtime_mut();
    let Some(settings) = runtime.service_identity(SERVICE_SETTINGS) else {
        return false;
    };
    let Some(authority) = runtime.settings_network_profile_capability else {
        return false;
    };
    let _previous = runtime.network.encode_state();
    if runtime
        .network
        .reconfigure_authorized(mode, settings, authority, now, &runtime.capabilities)
        .is_err()
    {
        return false;
    }
    #[cfg(target_os = "none")]
    if crate::storage::network_state_commit(&runtime.network.encode_state()).is_err() {
        let _ = runtime.network.restore_state(&_previous);
        return false;
    }
    if let Some(index) = NETWORK_EVENT_TYPES
        .iter()
        .position(|event| *event == EVENT_NETWORK_PROFILE_ACTIVATED)
    {
        if let (Some(capability), Some(source)) = (
            runtime.network_event_capabilities[index],
            runtime.service_identity(SERVICE_NETWORK),
        ) {
            let state = runtime.network.encode_state();
            let _ = runtime.events.publish(
                EventClass::Record,
                RoutingDomain::Network,
                EVENT_NETWORK_PROFILE_ACTIVATED,
                source,
                runtime.network.profiles.active_id() as u64,
                correlation_id,
                correlation_id,
                &state[..24],
                220,
                now,
                &runtime.capabilities,
                capability,
            );
        }
    }
    true
}

// ------------------------=
// FUNC: configure_static_ipv4_from_settings
// DESC: Applies and persists an atomic static IPv4 address, prefix, gateway, and route metric transaction.
// ------------------=
pub fn configure_static_ipv4_from_settings(
    address: [u8; 4],
    prefix: u8,
    gateway: Option<[u8; 4]>,
    metric: u32,
    now: u64,
) -> bool {
    INFINITY_NETWORK_SETTINGS_COMMIT.store(1, Ordering::Release);
    let runtime = runtime_mut();
    let _previous = runtime.network.encode_state();
    let Some(settings) = runtime.service_identity(SERVICE_SETTINGS) else {
        INFINITY_NETWORK_SETTINGS_COMMIT.store(2, Ordering::Release);
        return false;
    };
    let (Some(address_capability), Some(route_capability)) = (
        runtime.settings_network_address_capability,
        runtime.settings_network_route_capability,
    ) else {
        INFINITY_NETWORK_SETTINGS_COMMIT.store(3, Ordering::Release);
        return false;
    };
    if runtime
        .capabilities
        .validate(
            address_capability,
            settings,
            CapabilityType::NetworkAddressConfigure,
            2,
            1,
            0,
            now,
        )
        .is_err()
        || runtime
            .capabilities
            .validate(
                route_capability,
                settings,
                CapabilityType::NetworkRouteModify,
                2,
                1,
                0,
                now,
            )
            .is_err()
    {
        INFINITY_NETWORK_SETTINGS_COMMIT.store(4, Ordering::Release);
        return false;
    }
    if let Err(error) = runtime.network.interfaces.replace_static_ipv4(
        2,
        network::types::IpAddress::V4(address),
        prefix,
        gateway.map(network::types::IpAddress::V4),
        metric,
    ) {
        INFINITY_NETWORK_SETTINGS_COMMIT.store(0x100 + error as u32, Ordering::Release);
        return false;
    }
    #[cfg(target_os = "none")]
    if let Err(error) = crate::storage::network_state_commit(&runtime.network.encode_state()) {
        let _ = runtime.network.restore_state(&_previous);
        INFINITY_NETWORK_SETTINGS_COMMIT.store(0x200 + error as u32, Ordering::Release);
        return false;
    }
    INFINITY_NETWORK_SETTINGS_COMMIT.store(0, Ordering::Release);
    true
}

// ------------------------=
// FUNC: configure_dynamic_ipv4_from_settings
// DESC: Clears persistent static IPv4 state and returns the adapter to automatic address configuration.
// ------------------=
pub fn configure_dynamic_ipv4_from_settings(now: u64) -> bool {
    let runtime = runtime_mut();
    let Some(settings) = runtime.service_identity(SERVICE_SETTINGS) else {
        return false;
    };
    let (Some(address_capability), Some(route_capability)) = (
        runtime.settings_network_address_capability,
        runtime.settings_network_route_capability,
    ) else {
        return false;
    };
    if runtime
        .capabilities
        .validate(
            address_capability,
            settings,
            CapabilityType::NetworkAddressConfigure,
            2,
            1,
            0,
            now,
        )
        .is_err()
        || runtime
            .capabilities
            .validate(
                route_capability,
                settings,
                CapabilityType::NetworkRouteModify,
                2,
                1,
                0,
                now,
            )
            .is_err()
    {
        return false;
    }
    let _previous = runtime.network.encode_state();
    runtime.network.interfaces.remove_static_addresses(2);
    runtime.network.interfaces.remove_static_default_routes(2);
    runtime
        .network
        .select_setup_mode(network::types::NetworkSetupMode::Automatic);
    #[cfg(target_os = "none")]
    if crate::storage::network_state_commit(&runtime.network.encode_state()).is_err() {
        let _ = runtime.network.restore_state(&_previous);
        return false;
    }
    true
}

// ------------------------=
// FUNC: remove_default_network_route_from_settings
// DESC: Removes the configured static default route through scoped Settings authority and persists the change.
// ------------------=
pub fn remove_default_network_route_from_settings(now: u64) -> bool {
    let runtime = runtime_mut();
    let Some(settings) = runtime.service_identity(SERVICE_SETTINGS) else {
        return false;
    };
    let Some(capability) = runtime.settings_network_route_capability else {
        return false;
    };
    if runtime
        .capabilities
        .validate(
            capability,
            settings,
            CapabilityType::NetworkRouteModify,
            2,
            1,
            0,
            now,
        )
        .is_err()
    {
        return false;
    }
    let _previous = runtime.network.encode_state();
    runtime.network.interfaces.remove_static_default_routes(2);
    #[cfg(target_os = "none")]
    if crate::storage::network_state_commit(&runtime.network.encode_state()).is_err() {
        let _ = runtime.network.restore_state(&_previous);
        return false;
    }
    true
}

// ------------------------=
// FUNC: configure_resolver_from_settings
// DESC: Applies and persists enabled state and two bounded typed IPv4 resolver endpoints.
// ------------------=
pub fn configure_resolver_from_settings(
    enabled: bool,
    primary: Option<[u8; 4]>,
    secondary: Option<[u8; 4]>,
    now: u64,
) -> bool {
    let runtime = runtime_mut();
    let _previous = runtime.network.encode_state();
    let Some(settings) = runtime.service_identity(SERVICE_SETTINGS) else {
        return false;
    };
    let Some(capability) = runtime.settings_network_policy_capability else {
        return false;
    };
    if runtime
        .capabilities
        .validate(
            capability,
            settings,
            CapabilityType::NetworkPolicyModify,
            0,
            1,
            0,
            now,
        )
        .is_err()
    {
        return false;
    }
    runtime.network.resolver.set_enabled(enabled);
    if runtime
        .network
        .resolver
        .set_server(0, primary.map(network::types::IpAddress::V4))
        .is_err()
        || runtime
            .network
            .resolver
            .set_server(1, secondary.map(network::types::IpAddress::V4))
            .is_err()
    {
        return false;
    }
    #[cfg(target_os = "none")]
    if crate::storage::network_state_commit(&runtime.network.encode_state()).is_err() {
        let _ = runtime.network.restore_state(&_previous);
        return false;
    }
    true
}

// ------------------------=
// FUNC: set_network_interface_from_settings
// DESC: Enables or disables the discovered adapter through Settings authority and persists the result.
// ------------------=
pub fn set_network_interface_from_settings(enabled: bool, now: u64) -> bool {
    let runtime = runtime_mut();
    let _previous = runtime.network.encode_state();
    let Some(settings) = runtime.service_identity(SERVICE_SETTINGS) else {
        return false;
    };
    let Some(capability) = runtime.settings_network_profile_capability else {
        return false;
    };
    if runtime
        .capabilities
        .validate(
            capability,
            settings,
            CapabilityType::NetworkProfileActivate,
            0,
            1,
            0,
            now,
        )
        .is_err()
        || runtime.network.interfaces.set_state(2, enabled).is_err()
    {
        return false;
    }
    #[cfg(target_os = "none")]
    if crate::storage::network_state_commit(&runtime.network.encode_state()).is_err() {
        let _ = runtime.network.restore_state(&_previous);
        return false;
    }
    true
}

// ------------------------=
// FUNC: set_network_default_policy_from_settings
// DESC: Applies and persists the explicit unmatched-connection policy through scoped Settings authority.
// ------------------=
pub fn set_network_default_policy_from_settings(
    action: network::types::PolicyAction,
    now: u64,
) -> bool {
    let runtime = runtime_mut();
    let _previous = runtime.network.encode_state();
    let Some(settings) = runtime.service_identity(SERVICE_SETTINGS) else {
        return false;
    };
    let Some(capability) = runtime.settings_network_policy_capability else {
        return false;
    };
    if runtime
        .capabilities
        .validate(
            capability,
            settings,
            CapabilityType::NetworkPolicyModify,
            0,
            1,
            0,
            now,
        )
        .is_err()
    {
        return false;
    }
    runtime.network.policy.set_default_action(action);
    #[cfg(target_os = "none")]
    if crate::storage::network_state_commit(&runtime.network.encode_state()).is_err() {
        let _ = runtime.network.restore_state(&_previous);
        return false;
    }
    true
}

// ------------------------=
// FUNC: select_network_mode_from_onboarding
// DESC: Stages one explicit first-boot connectivity choice for shared GUI and keyboard interaction.
// ------------------=
pub fn select_network_mode_from_onboarding(mode: network::types::NetworkSetupMode) -> bool {
    let runtime = runtime_mut();
    if runtime.service_identity(SERVICE_ONBOARDING).is_none() {
        return false;
    }
    runtime.network.select_setup_mode(mode);
    true
}

// ------------------------=
// FUNC: apply_network_mode_from_onboarding
// DESC: Applies and durably commits first-boot connectivity through the onboarding service's scoped authority.
// ------------------=
pub fn apply_network_mode_from_onboarding(now: u64, correlation_id: u64) -> bool {
    let runtime = runtime_mut();
    let Some(onboarding) = runtime.service_identity(SERVICE_ONBOARDING) else {
        return false;
    };
    let Some(authority) = runtime.onboarding_network_profile_capability else {
        return false;
    };
    if runtime
        .capabilities
        .validate(
            authority,
            onboarding,
            CapabilityType::NetworkProfileActivate,
            0,
            1,
            0,
            now,
        )
        .is_err()
    {
        return false;
    }
    let _previous = runtime.network.encode_state();
    let profile_id: u32 =
        if runtime.network.setup_snapshot().selected == network::types::NetworkSetupMode::Offline {
            3
        } else {
            1
        };
    if runtime.network.apply_setup_mode().is_err() {
        return false;
    }
    #[cfg(target_os = "none")]
    if crate::storage::network_state_commit(&runtime.network.encode_state()).is_err() {
        let _ = runtime.network.restore_state(&_previous);
        return false;
    }
    if let Some(index) = NETWORK_EVENT_TYPES
        .iter()
        .position(|event| *event == EVENT_NETWORK_PROFILE_ACTIVATED)
    {
        if let (Some(capability), Some(source)) = (
            runtime.network_event_capabilities[index],
            runtime.service_identity(SERVICE_NETWORK),
        ) {
            let generation = runtime.network.profiles.generation();
            let mut payload = [0u8; 16];
            payload[..4].copy_from_slice(&profile_id.to_le_bytes());
            payload[8..16].copy_from_slice(&generation.to_le_bytes());
            let _ = runtime.events.publish(
                EventClass::Record,
                RoutingDomain::Network,
                EVENT_NETWORK_PROFILE_ACTIVATED,
                source,
                profile_id as u64,
                correlation_id,
                correlation_id,
                &payload,
                220,
                now,
                &runtime.capabilities,
                capability,
            );
        }
    }
    true
}
// ------------------------=
// FUNC: announce_services
// DESC: Implements the announce services operation.
// ------------------=
pub fn announce_services() {
    let runtime = runtime_ref();
    for (id, name) in [
        (SERVICE_STORAGE, b"storage".as_slice()),
        (SERVICE_OBJECT, b"object".as_slice()),
        (SERVICE_NAMESPACE, b"namespace".as_slice()),
        (SERVICE_CONSOLE, b"console".as_slice()),
        (SERVICE_LOCAL_ML, b"local-ml".as_slice()),
        (SERVICE_AI, b"infinity-ai".as_slice()),
        (SERVICE_VOICE, b"voice".as_slice()),
        (SERVICE_AGENT, b"agent".as_slice()),
        (SERVICE_ORGANIZATION, b"organization".as_slice()),
        (SERVICE_IDENTITY, b"identity".as_slice()),
        (SERVICE_AUTHENTICATION, b"authentication".as_slice()),
        (SERVICE_SESSION, b"session".as_slice()),
        (SERVICE_SETTINGS, b"settings".as_slice()),
        (SERVICE_ONBOARDING, b"onboarding".as_slice()),
        (SERVICE_SHELL, b"shell".as_slice()),
        (SERVICE_FONT, b"font".as_slice()),
        (SERVICE_SKIN_REGISTRY, b"skin-registry".as_slice()),
        (SERVICE_WINDOW_SERVER, b"window-server".as_slice()),
        (SERVICE_INFINITY_UI, b"infinity-ui".as_slice()),
        (SERVICE_CLIPBOARD, b"clipboard".as_slice()),
        (SERVICE_NETWORK, b"network".as_slice()),
        (SERVICE_NETWORK_POLICY, b"network-policy".as_slice()),
        (SERVICE_NETWORK_TRANSPORT, b"network-transport".as_slice()),
        (SERVICE_NETWORK_DISCOVERY, b"network-discovery".as_slice()),
        (SERVICE_CRYPTO, b"crypto".as_slice()),
        (SERVICE_NODE_IDENTITY, b"node-identity".as_slice()),
        (SERVICE_NODE_DISCOVERY, b"node-discovery".as_slice()),
        (SERVICE_NODE_TRUST, b"node-trust".as_slice()),
        (SERVICE_MESH, b"mesh".as_slice()),
        (SERVICE_NODE_AUDIT, b"node-audit".as_slice()),
        (SERVICE_REPLICA_STORAGE, b"replica-storage".as_slice()),
    ] {
        if runtime
            .services
            .inspect(id)
            .map(|s| s.state == ServiceState::Ready)
            .unwrap_or(false)
        {
            crate::output_text(b"[service] ");
            crate::output_text(name);
            crate::output_text(b" ready\n")
        }
    }
    crate::output_text(b"Infinity Runtime online.\n")
}
// ------------------------=
// FUNC: with_runtime
// DESC: Implements the with runtime operation.
// ------------------=
pub fn with_runtime<T>(f: impl FnOnce(&mut InfinityRuntime) -> T) -> Option<T> {
    Some(f(runtime_mut()))
}

#[cfg(not(target_os = "none"))]
// ------------------------=
// FUNC: acceptance_self_test
// DESC: Verifies acceptance self test behavior.
// ------------------=
pub fn acceptance_self_test() -> bool {
    let mut r = InfinityRuntime::new(true);
    if r.define_bootstrap().is_err() {
        return false;
    }
    r.start_all(0);
    let Some(a) = r.execution.nth(0).map(|c| c.security_identity) else {
        return false;
    };
    let Some(b) = r.execution.nth(1).map(|c| c.security_identity) else {
        return false;
    };
    if r.iop.register_endpoint(41, a).is_err() || r.iop.register_endpoint(42, b).is_err() {
        return false;
    }
    let call = match r.capabilities.grant(
        CapabilityType::ServiceCall,
        OperationId::TestEcho as u64,
        1,
        0,
        b,
        a,
        Some(100),
        0,
    ) {
        Ok(v) => v,
        Err(_) => return false,
    };
    let message =
        match IopMessage::request(OperationId::TestEcho, 0xa81f, a, call, 50, 0xa81f, b"hello") {
            Ok(v) => v,
            Err(_) => return false,
        };
    if r.iop.send(42, message, &r.capabilities, 1).is_err() {
        return false;
    }
    let Ok(received) = r.iop.receive(42, 1) else {
        return false;
    };
    if received.bytes() != b"hello"
        || r.iop.respond(41, &received, b, b"hello", 1).is_err()
        || r.iop
            .receive(41, 1)
            .map(|m| m.header.message_type != iop::MessageType::Response || m.bytes() != b"hello")
            .unwrap_or(true)
    {
        return false;
    }
    if r.capabilities.revoke(call).is_err() {
        return false;
    }
    let denied = IopMessage::request(OperationId::TestEcho, 2, a, call, 50, 2, b"hello")
        .ok()
        .and_then(|m| r.iop.send(42, m, &r.capabilities, 2).err())
        .is_some();
    let pubcap = r
        .capabilities
        .grant(CapabilityType::EventPublish, 77, 1, 9, b, b, Some(100), 0)
        .ok();
    let subcap = r
        .capabilities
        .grant(CapabilityType::EventSubscribe, 77, 1, 9, b, a, Some(100), 0)
        .ok();
    let (Some(pubcap), Some(subcap)) = (pubcap, subcap) else {
        return false;
    };
    let lease = match r.events.subscribe(
        a,
        subcap,
        EventFilter {
            type_id: 77,
            scope: Some(9),
        },
        100,
        OverflowPolicy::DropOldest,
        2,
        &r.capabilities,
        1,
    ) {
        Ok(v) => v,
        Err(_) => return false,
    };
    if r.events
        .publish(
            EventClass::StateChange,
            RoutingDomain::System,
            77,
            b,
            9,
            2,
            2,
            b"changed",
            10,
            2,
            &r.capabilities,
            pubcap,
        )
        .is_err()
        || r.events.receive(lease, 2).is_err()
    {
        return false;
    }
    if r.capabilities.revoke(subcap).is_err() {
        return false;
    }
    let _ = r.events.publish(
        EventClass::StateChange,
        RoutingDomain::System,
        77,
        b,
        9,
        3,
        3,
        b"again",
        10,
        3,
        &r.capabilities,
        pubcap,
    );
    let suppressed = r.events.receive(lease, 3).is_err();
    denied && suppressed
}
