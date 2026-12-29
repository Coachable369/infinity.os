//! Native identity, authentication, session, preference, and first-boot state.
//! Persistent data is encoded explicitly; Rust layout is never a disk ABI.

use crate::runtime::ai::memory::{AiMemory, AI_MEMORY_SLOT_BYTES, AI_MEMORY_STATE_BYTES};
use crate::ui::session_state::{
    DesktopSessionLayout, PersistentDesktopLayoutStore, DESKTOP_LAYOUT_STATE_BYTES,
};

#[path = "identity/accounts.rs"]
mod accounts;
pub use accounts::*;
#[path = "identity/ssh_keys.rs"]
mod ssh_keys;
mod ssh_password;

pub const MAX_USERS: usize = 8;
const LEGACY_MAX_CREDENTIALS: usize = 12;
pub const MAX_CREDENTIALS: usize = 24;
pub const MAX_SESSIONS: usize = 8;
pub const LEGACY_IDENTITY_STATE_BYTES: usize = 4096;
pub const V2_IDENTITY_STATE_BYTES: usize = LEGACY_IDENTITY_STATE_BYTES + DESKTOP_LAYOUT_STATE_BYTES;
pub const USER_AI_MEMORY_OFFSET: usize = V2_IDENTITY_STATE_BYTES - 4;
pub const V3_IDENTITY_STATE_BYTES: usize = USER_AI_MEMORY_OFFSET + AI_MEMORY_STATE_BYTES + 4;
pub const ACCOUNTS_STATE_OFFSET: usize = V3_IDENTITY_STATE_BYTES - 4;
pub const V5_IDENTITY_STATE_BYTES: usize = ACCOUNTS_STATE_OFFSET + ACCOUNTS_STATE_BYTES + 4;
const EXTRA_CREDENTIALS_OFFSET: usize = V5_IDENTITY_STATE_BYTES - 4;
pub const IDENTITY_STATE_BYTES: usize = EXTRA_CREDENTIALS_OFFSET + (MAX_CREDENTIALS - LEGACY_MAX_CREDENTIALS) * 120 + 4;
pub const IDENTITY_FORMAT_VERSION: u16 = 6;
pub const PASSWORD_ITERATIONS: u32 = 4096;
pub const USER_ICON_THEME_OFFSET: usize = 4056;
pub const USER_ACCENT_OFFSET: usize = 4064;
pub const SYSTEM_PRIMARY_OFFSET: usize = 4088;
pub const SYSTEM_BACKGROUND_EFFECTS_OFFSET: usize = 4091;
pub const USER_DESKTOP_LAYOUTS_OFFSET: usize = 4092;
pub const DEFAULT_ACCENT_RGB: u32 = crate::ui::skin::kit_tokens::colors()[6] & 0xffffff;
pub const DEFAULT_PRIMARY_RGB: u32 = crate::ui::skin::kit_tokens::primary_rgb();
pub const DEFAULT_BACKGROUND_OPACITY: u8 = 88;
pub const DEFAULT_BACKGROUND_BLUR: u8 = 4;
pub const DEFAULT_NO_ACTIVITY_TIMEOUT_MINUTES: u8 = 5;
pub const MIN_NO_ACTIVITY_TIMEOUT_MINUTES: u8 = 1;
pub const MAX_NO_ACTIVITY_TIMEOUT_MINUTES: u8 = 120;
const LEGACY_DEFAULT_ACCENT_RGB: u32 = 0x20bfff;

pub const SESSION_PERSONAL_READ: u64 = 1 << 0;
pub const SESSION_PERSONAL_WRITE: u64 = 1 << 1;
pub const SESSION_PROFILE_READ_SELF: u64 = 1 << 2;
pub const SESSION_PROFILE_UPDATE_SELF: u64 = 1 << 3;
pub const SESSION_SETTINGS_READ: u64 = 1 << 4;
pub const SESSION_SETTINGS_UPDATE_ALLOWED: u64 = 1 << 5;
pub const SESSION_AI_USE: u64 = 1 << 6;
pub const SESSION_VOICE_USE: u64 = 1 << 7;
pub const SESSION_DISPLAY_INPUT: u64 = 1 << 8;
pub const SESSION_MANAGE_SELF: u64 = 1 << 9;
pub const SESSION_IDENTITY_MANAGE: u64 = 1 << 10;
pub const ORDINARY_SESSION_CAPABILITIES: u64 = SESSION_PERSONAL_READ
    | SESSION_PERSONAL_WRITE
    | SESSION_PROFILE_READ_SELF
    | SESSION_PROFILE_UPDATE_SELF
    | SESSION_SETTINGS_READ
    | SESSION_SETTINGS_UPDATE_ALLOWED
    | SESSION_AI_USE
    | SESSION_VOICE_USE
    | SESSION_DISPLAY_INPUT
    | SESSION_MANAGE_SELF;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct StableId(pub [u8; 16]);

impl StableId {
    // ------------------------=
    // FUNC: zero
    // DESC: Returns the reserved empty stable identity.
    // ------------------=
    pub const fn zero() -> Self {
        Self([0; 16])
    }

    // ------------------------=
    // FUNC: is_zero
    // DESC: Reports whether this identity is the reserved empty value.
    // ------------------=
    pub fn is_zero(self) -> bool {
        self.0 == [0; 16]
    }

    // ------------------------=
    // FUNC: short
    // DESC: Returns the compact runtime projection while preserving the full stable identity internally.
    // ------------------=
    pub fn short(self) -> u64 {
        u64::from_le_bytes(self.0[..8].try_into().unwrap())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ShortText {
    bytes: [u8; 48],
    length: u8,
}

impl ShortText {
    // ------------------------=
    // FUNC: empty
    // DESC: Creates an empty bounded UTF-8-compatible text value.
    // ------------------=
    pub const fn empty() -> Self {
        Self {
            bytes: [0; 48],
            length: 0,
        }
    }

    // ------------------------=
    // FUNC: new
    // DESC: Validates and copies a bounded text value without allocation.
    // ------------------=
    pub fn new(value: &[u8]) -> Result<Self, IdentityError> {
        if value.is_empty() || value.len() > 48 || value.iter().any(|b| *b < 0x20) {
            return Err(IdentityError::InvalidInput);
        }
        let mut result = Self::empty();
        result.bytes[..value.len()].copy_from_slice(value);
        result.length = value.len() as u8;
        Ok(result)
    }

    // ------------------------=
    // FUNC: as_bytes
    // DESC: Returns the initialized bytes of this bounded text value.
    // ------------------=
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.length as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UserState {
    Active = 1,
    Deactivated = 2,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CredentialType {
    Password = 1,
    Pin = 2,
    Hardware = 3,
    Biometric = 4,
    Passkey = 5,
    Recovery = 6,
    SshEd25519 = 7,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CredentialState {
    Active = 1,
    Revoked = 2,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SessionState {
    Created = 1,
    Authenticating = 2,
    Active = 3,
    Locked = 4,
    Closing = 5,
    Closed = 6,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OnboardingState {
    Required = 1,
    InProgress = 2,
    Complete = 3,
    RecoveryRequired = 4,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AiProviderPolicy {
    LocalOnly = 1,
    PreferLocal = 2,
    AskBeforeRemote = 3,
    RemoteAllowed = 4,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VoiceActivation {
    Disabled = 1,
    PushToTalk = 2,
    Continuous = 3,
}

#[path = "voice_words.rs"]
mod voice_words;
pub use voice_words::{WakeWord, SpokenPhrase};
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingScope {
    System = 1,
    Machine = 2,
    User = 3,
    Session = 4,
    Application = 5,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MachineIdentity {
    pub id: StableId,
    pub display_name: ShortText,
    pub architecture: u32,
    pub installation_id: StableId,
    pub system_generation: u64,
    pub created: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct UserIdentity {
    pub id: StableId,
    pub display_name: ShortText,
    pub handle: ShortText,
    pub created: u64,
    pub state: UserState,
    pub profile_ref: StableId,
    pub personal_space_ref: StableId,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CredentialDescriptor {
    pub id: StableId,
    pub owner: StableId,
    pub kind: CredentialType,
    pub state: CredentialState,
    pub created: u64,
    pub last_used: u64,
}

#[derive(Clone, Copy)]
struct Credential {
    descriptor: CredentialDescriptor,
    salt: [u8; 16],
    verifier: [u8; 32],
    iterations: u32,
    failures: u8,
    retry_after: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct UserProfile {
    pub face_login_enabled: bool,
    pub auto_biometrics_enabled: bool,
    pub user: StableId,
    pub language: ShortText,
    pub region: ShortText,
    pub theme: ShortText,
    pub icon_theme: u8,
    pub accent_rgb: u32,
    pub no_activity_timeout_minutes: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AiProfile {
    pub user: StableId,
    pub provider_policy: AiProviderPolicy,
    pub remote_processing: bool,
    pub chat_enabled: bool,
    pub chat_model_index: u8,
    pub speech_output_enabled: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct VoiceProfile {
    pub user: StableId,
    pub enabled: bool,
    pub activation: VoiceActivation,
    pub wake_word: WakeWord,
    pub interrupt_word: Option<SpokenPhrase>,
    pub output_voice: u8,
}

pub const OUTPUT_VOICE_NAMES: [&[u8]; 5] = [b"Heart (female)", b"Bella (female)", b"Nicole (female)", b"Adam (male)", b"Michael (male)"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PersonalSpaceOwnership {
    pub owner: StableId,
    pub space: StableId,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SessionOrigin { Local, Ssh }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Session {
    pub origin: SessionOrigin,
    pub(crate) remote_key: Option<[u8; 32]>,
    pub(crate) remote_password: Option<StableId>,
    pub id: StableId,
    pub user: StableId,
    pub machine: StableId,
    pub created: u64,
    pub state: SessionState,
    pub capabilities: u64,
    pub personal_space: StableId,
    pub ai_context: StableId,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IdentityError {
    InvalidInput,
    Full,
    NotFound,
    Conflict,
    AccessDenied,
    InvalidCredential,
    RateLimited,
    InvalidState,
    CorruptState,
    PersonalSpaceUnavailable,
    CommitUncertain,
}

#[derive(Clone)]
pub struct IdentitySystem {
    storage_uncertain: bool,
    last_desktop_user: StableId,
    machine: Option<MachineIdentity>,
    users: [Option<UserIdentity>; MAX_USERS],
    ssh_password_throttle: [(u8, u64); MAX_USERS],
    credentials: [Option<Credential>; MAX_CREDENTIALS],
    profiles: [Option<UserProfile>; MAX_USERS],
    ai_profiles: [Option<AiProfile>; MAX_USERS],
    voice_profiles: [Option<VoiceProfile>; MAX_USERS],
    ownership: [Option<PersonalSpaceOwnership>; MAX_USERS],
    sessions: [Option<Session>; MAX_SESSIONS],
    onboarding: OnboardingState,
    next_id: u64,
    generation: u64,
    primary_rgb: u32,
    background_opacity: u8,
    background_blur: u8,
    desktop_layouts: PersistentDesktopLayoutStore,
    ai_memories: [AiMemory; MAX_USERS],
    groups: [Option<GroupIdentity>; MAX_GROUPS],
    memberships: [u8; MAX_GROUPS],
}

impl IdentitySystem {
    // ------------------------=
    // FUNC: new
    // DESC: Creates an empty machine whose durable onboarding state is Required.
    // ------------------=
    pub const fn new() -> Self {
        Self {
            storage_uncertain: false,
            last_desktop_user: StableId([0; 16]),
            machine: None,
            users: [None; MAX_USERS],
            ssh_password_throttle: [(0, 0); MAX_USERS],
            credentials: [None; MAX_CREDENTIALS],
            profiles: [None; MAX_USERS],
            ai_profiles: [None; MAX_USERS],
            voice_profiles: [None; MAX_USERS],
            ownership: [None; MAX_USERS],
            sessions: [None; MAX_SESSIONS],
            onboarding: OnboardingState::Required,
            next_id: 1,
            generation: 0,
            primary_rgb: DEFAULT_PRIMARY_RGB,
            background_opacity: DEFAULT_BACKGROUND_OPACITY,
            background_blur: DEFAULT_BACKGROUND_BLUR,
            desktop_layouts: PersistentDesktopLayoutStore::new(),
            ai_memories: [AiMemory::new(); MAX_USERS],
            groups: initial_groups(),
            memberships: [0; MAX_GROUPS],
        }
    }

    // ------------------------=
    // FUNC: onboarding_state
    // DESC: Returns the authoritative first-boot lifecycle state.
    // ------------------=
    pub fn onboarding_state(&self) -> OnboardingState {
        self.onboarding
    }

    // ------------------------=
    // FUNC: restore_boot_identity
    // DESC: Accepts only the installer seed or a validated checkpoint; a failed read never grants first-boot authority.
    // ------------------=
    pub fn restore_boot_identity(&mut self, bytes: Option<&[u8]>) {
        if bytes == Some(b"INFIDN1\0FIRST-BOOT-REQUIRED") { return; }
        if let Some(mut state) = bytes.and_then(|data| Self::decode(data).ok()) {
            // A remembered desktop account is written only after successful local
            // authentication. Older checkpoints can still carry an unfinished flag.
            if matches!(state.onboarding, OnboardingState::Required | OnboardingState::InProgress)
                && state.machine.is_some()
                && state.user_profile(state.last_desktop_user).is_some()
                && state.user(state.last_desktop_user).is_some_and(|user| user.state == UserState::Active)
                && state.has_password_credential(state.last_desktop_user)
            {
                state.onboarding = OnboardingState::Complete;
            }
            *self = state;
        } else {
            self.onboarding = OnboardingState::RecoveryRequired;
            self.latch_account_storage_uncertain();
        }
    }

    // ------------------------=
    // FUNC: permits_onboarding
    // DESC: Allows setup only for a trusted, unfinished identity checkpoint.
    // ------------------=
    pub fn permits_onboarding(&self) -> bool {
        !self.account_storage_uncertain() && self.onboarding != OnboardingState::Complete
    }

    // ------------------------=
    // FUNC: begin_onboarding
    // DESC: Marks first-boot setup in progress so interruption is recoverable.
    // ------------------=
    pub fn begin_onboarding(&mut self) -> Result<(), IdentityError> {
        if !self.permits_onboarding() {
            return Err(IdentityError::InvalidState);
        }
        self.onboarding = OnboardingState::InProgress;
        self.commit();
        Ok(())
    }

    // ------------------------=
    // FUNC: create_machine
    // DESC: Establishes stable machine identity independently from its editable display name.
    // ------------------=
    pub fn create_machine(
        &mut self,
        name: &[u8],
        architecture: u32,
        generation: u64,
        now: u64,
    ) -> Result<MachineIdentity, IdentityError> {
        if self.machine.is_some() {
            return Err(IdentityError::Conflict);
        }
        let machine = MachineIdentity {
            id: self.allocate_id(0x4d),
            display_name: ShortText::new(name)?,
            architecture,
            installation_id: self.allocate_id(0x49),
            system_generation: generation,
            created: now,
        };
        self.machine = Some(machine);
        self.commit();
        Ok(machine)
    }

    // ------------------------=
    // FUNC: machine
    // DESC: Reads the stable machine identity and mutable presentation metadata.
    // ------------------=
    pub fn machine(&self) -> Option<MachineIdentity> {
        self.machine
    }

    // ------------------------=
    // FUNC: update_machine_name
    // DESC: Renames the machine without changing its stable identity.
    // ------------------=
    pub fn update_machine_name(&mut self, name: &[u8]) -> Result<MachineIdentity, IdentityError> {
        let text = ShortText::new(name)?;
        let machine = self.machine.as_mut().ok_or(IdentityError::NotFound)?;
        machine.display_name = text;
        let result = *machine;
        self.commit();
        Ok(result)
    }

    // ------------------------=
    // FUNC: primary_rgb
    // DESC: Returns the durable machine-wide primary theme color.
    // ------------------=
    pub const fn primary_rgb(&self) -> u32 {
        self.primary_rgb
    }

    // ------------------------=
    // FUNC: update_primary
    // DESC: Persists a validated primary theme color for OS-wide glass surfaces.
    // ------------------=
    pub fn update_primary(
        &mut self,
        actor: StableId,
        primary_rgb: u32,
    ) -> Result<u32, IdentityError> {
        if !self
            .users
            .iter()
            .flatten()
            .any(|user| user.id == actor && user.state == UserState::Active)
        {
            return Err(IdentityError::AccessDenied);
        }
        if primary_rgb == 0 || primary_rgb > 0x00ff_ffff {
            return Err(IdentityError::InvalidInput);
        }
        self.primary_rgb = primary_rgb;
        self.commit();
        Ok(primary_rgb)
    }

    // ------------------------=
    // FUNC: background_effects
    // DESC: Returns the durable machine-wide background opacity percentage and blur radius.
    // ------------------=
    pub const fn background_effects(&self) -> (u8, u8) {
        (self.background_opacity, self.background_blur)
    }

    // ------------------------=
    // FUNC: update_background_effects
    // DESC: Persists validated background-only glass opacity and blur values for the active machine.
    // ------------------=
    pub fn update_background_effects(
        &mut self,
        actor: StableId,
        opacity: u8,
        blur: u8,
    ) -> Result<(u8, u8), IdentityError> {
        if !self
            .users
            .iter()
            .flatten()
            .any(|user| user.id == actor && user.state == UserState::Active)
        {
            return Err(IdentityError::AccessDenied);
        }
        if !(40..=100).contains(&opacity) || (opacity - 40) % 4 != 0 || blur > 8 {
            return Err(IdentityError::InvalidInput);
        }
        self.background_opacity = opacity;
        self.background_blur = blur;
        self.commit();
        Ok((opacity, blur))
    }

    // ------------------------=
    // FUNC: create_user
    // DESC: Atomically creates a native user, profiles, and isolated Personal Space ownership.
    // ------------------=
    pub fn create_user(
        &mut self,
        handle: &[u8],
        display_name: &[u8],
        now: u64,
    ) -> Result<UserIdentity, IdentityError> {
        validate_handle(handle)?;
        let display_name = ShortText::new(display_name)?;
        if self
            .users
            .iter()
            .flatten()
            .any(|u| eq_ascii(u.handle.as_bytes(), handle))
        {
            return Err(IdentityError::Conflict);
        }
        let slot = self
            .users
            .iter()
            .position(Option::is_none)
            .ok_or(IdentityError::Full)?;
        let user_id = self.allocate_id(0x55);
        let profile = self.allocate_id(0x50);
        let personal = self.allocate_id(0x53);
        let user = UserIdentity {
            id: user_id,
            display_name,
            handle: ShortText::new(handle)?,
            created: now,
            state: UserState::Active,
            profile_ref: profile,
            personal_space_ref: personal,
        };
        self.users[slot] = Some(user);
        self.profiles[slot] = Some(UserProfile {
            face_login_enabled: true,
            auto_biometrics_enabled: true,
            user: user_id,
            language: ShortText::new(b"English (US)")?,
            region: ShortText::new(b"United States")?,
            theme: ShortText::new(b"Cosmic Dark")?,
            icon_theme: 0,
            accent_rgb: DEFAULT_ACCENT_RGB,
            no_activity_timeout_minutes: DEFAULT_NO_ACTIVITY_TIMEOUT_MINUTES,
        });
        self.ai_profiles[slot] = Some(AiProfile {
            user: user_id,
            #[cfg(target_os="none")]
            provider_policy: if crate::runtime::ai::paired_widget::MODEL_FREE.load(core::sync::atomic::Ordering::Acquire) {
                AiProviderPolicy::PreferLocal
            } else { AiProviderPolicy::LocalOnly },
            #[cfg(not(target_os="none"))]
            provider_policy: AiProviderPolicy::LocalOnly,
            remote_processing: false,
            chat_enabled: true,
            chat_model_index: 3,
            speech_output_enabled: true,
        });
        self.ai_memories[slot] = AiMemory::new();
        self.voice_profiles[slot] = Some(VoiceProfile {
            user: user_id,
            enabled: true,
            activation: VoiceActivation::Continuous,
            wake_word: WakeWord::Infinity,
            interrupt_word: None,
            output_voice: 0,
        });
        self.ownership[slot] = Some(PersonalSpaceOwnership {
            owner: user_id,
            space: personal,
        });
        if self.user_count() == 1 {
            self.memberships[0] |= 1 << slot;
        }
        self.commit();
        Ok(user)
    }

    // ------------------------=
    // FUNC: user_count
    // DESC: Counts configured user identities, including deactivated audit identities.
    // ------------------=
    pub fn user_count(&self) -> usize {
        self.users.iter().flatten().count()
    }

    // ------------------------=
    // FUNC: user_nth
    // DESC: Returns one user for typed Identity.List results.
    // ------------------=
    pub fn user_nth(&self, index: usize) -> Option<UserIdentity> {
        self.users.iter().flatten().nth(index).copied()
    }

    // ------------------------=
    // FUNC: user
    // DESC: Reads a user by stable identity.
    // ------------------=
    pub fn user(&self, id: StableId) -> Option<UserIdentity> {
        self.users.iter().flatten().find(|u| u.id == id).copied()
    }

    // ------------------------=
    // FUNC: user_by_short
    // DESC: Resolves a human console ID projection to its full stable user identity.
    // ------------------=
    pub fn user_by_short(&self, value: u64) -> Option<UserIdentity> {
        self.users
            .iter()
            .flatten()
            .find(|user| user.id.short() == value)
            .copied()
    }

    // ------------------------=
    // FUNC: update_user_name
    // DESC: Updates allowed profile presentation data after self-or-admin authority validation.
    // ------------------=
    pub fn update_user_name(
        &mut self,
        actor: StableId,
        id: StableId,
        display_name: &[u8],
        administrator: bool,
    ) -> Result<UserIdentity, IdentityError> {
        if actor != id && !(administrator && self.is_administrator(actor)) {
            return Err(IdentityError::AccessDenied);
        }
        let text = ShortText::new(display_name)?;
        let user = self
            .users
            .iter_mut()
            .flatten()
            .find(|u| u.id == id)
            .ok_or(IdentityError::NotFound)?;
        user.display_name = text;
        let result = *user;
        self.commit();
        Ok(result)
    }

    // ------------------------=
    // FUNC: deactivate_user
    // DESC: Deactivates an identity without deleting its persistent audit identity or Personal Space.
    // ------------------=
    pub fn deactivate_user(
        &mut self,
        actor: StableId,
        id: StableId,
        administrator: bool,
    ) -> Result<(), IdentityError> {
        if actor == id || !administrator || !self.is_administrator(actor) {
            return Err(IdentityError::AccessDenied);
        }
        self.ensure_removable_administrator(id)?;
        let user = self
            .users
            .iter_mut()
            .flatten()
            .find(|u| u.id == id)
            .ok_or(IdentityError::NotFound)?;
        user.state = UserState::Deactivated;
        for session in self.sessions.iter_mut().flatten().filter(|s| s.user == id) {
            session.state = SessionState::Closed;
            session.capabilities = 0;
        }
        self.commit();
        Ok(())
    }

    // ------------------------=
    // FUNC: create_password
    // DESC: Derives and stores a salted PBKDF2-HMAC-SHA256 verifier without retaining plaintext.
    // ------------------=
    pub fn create_password(
        &mut self,
        owner: StableId,
        password: &[u8],
        now: u64,
    ) -> Result<CredentialDescriptor, IdentityError> {
        if password.len() < 8 || password.len() > 72 || self.user(owner).is_none() {
            return Err(IdentityError::InvalidInput);
        }
        let slot = self
            .credentials
            .iter()
            .position(Option::is_none)
            .ok_or(IdentityError::Full)?;
        let id = self.allocate_id(0x43);
        let mut salt = id.0;
        for (index, byte) in owner.0.iter().enumerate() {
            salt[index] ^= *byte;
        }
        let descriptor = CredentialDescriptor {
            id,
            owner,
            kind: CredentialType::Password,
            state: CredentialState::Active,
            created: now,
            last_used: 0,
        };
        self.credentials[slot] = Some(Credential {
            descriptor,
            salt,
            verifier: pbkdf2_hmac_sha256(password, &salt, PASSWORD_ITERATIONS),
            iterations: PASSWORD_ITERATIONS,
            failures: 0,
            retry_after: 0,
        });
        self.commit();
        Ok(descriptor)
    }

    // ------------------------=
    // FUNC: credential_descriptor
    // DESC: Returns safe credential metadata and never exposes verifier or salt bytes.
    // ------------------=
    pub fn credential_descriptor(&self, id: StableId) -> Option<CredentialDescriptor> {
        self.credentials
            .iter()
            .flatten()
            .find(|c| c.descriptor.id == id)
            .map(|c| c.descriptor)
    }

    // ------------------------=
    // FUNC: credential_nth
    // DESC: Returns safe credential metadata without exposing verifier material.
    // ------------------=
    pub fn credential_nth(&self, index: usize) -> Option<CredentialDescriptor> {
        self.credentials
            .iter()
            .flatten()
            .nth(index)
            .map(|value| value.descriptor)
    }

    // ------------------------=
    // FUNC: has_active_credential
    // DESC: Reports whether a user already owns an active credential without exposing secret material.
    // ------------------=
    pub fn has_active_credential(&self, owner: StableId) -> bool {
        self.credentials.iter().flatten().any(|credential| {
            credential.descriptor.owner == owner
                && credential.descriptor.state == CredentialState::Active
        })
    }

    // ------------------------=
    // FUNC: has_password_credential
    // DESC: Distinguishes password enrollment from SSH keys during first-run setup.
    // ------------------=
    pub fn has_password_credential(&self, owner: StableId) -> bool {
        self.credentials.iter().flatten().any(|c| c.descriptor.owner == owner
            && c.descriptor.state == CredentialState::Active && c.descriptor.kind == CredentialType::Password)
    }

    // ------------------------=
    // FUNC: revoke_credential
    // DESC: Revokes credential authority while retaining its non-secret audit descriptor.
    // ------------------=
    pub fn revoke_credential(
        &mut self,
        actor: StableId,
        id: StableId,
        administrator: bool,
    ) -> Result<(), IdentityError> {
        let administrator = administrator && self.is_administrator(actor);
        let credential = self
            .credentials
            .iter_mut()
            .flatten()
            .find(|credential| credential.descriptor.id == id)
            .ok_or(IdentityError::NotFound)?;
        if credential.descriptor.owner != actor && !administrator {
            return Err(IdentityError::AccessDenied);
        }
        credential.descriptor.state = CredentialState::Revoked;
        credential.verifier.fill(0);
        self.commit();
        Ok(())
    }

    // ------------------------=
    // FUNC: authenticate
    // DESC: Verifies a credential in constant time and rate-limits repeated failures.
    // ------------------=
    pub fn authenticate(
        &mut self,
        user: StableId,
        secret: &[u8],
        now: u64,
    ) -> Result<(), IdentityError> {
        if self.storage_uncertain {
            return Err(IdentityError::CommitUncertain);
        }
        if !self.user(user).is_some_and(|user| user.state == UserState::Active) {
            return Err(IdentityError::InvalidCredential);
        }
        let credential = self
            .credentials
            .iter_mut()
            .flatten()
            .find(|c| c.descriptor.owner == user && c.descriptor.state == CredentialState::Active
                && matches!(c.descriptor.kind, CredentialType::Password | CredentialType::Pin))
            .ok_or(IdentityError::InvalidCredential)?;
        if now < credential.retry_after {
            return Err(IdentityError::RateLimited);
        }
        let candidate = pbkdf2_hmac_sha256(secret, &credential.salt, credential.iterations);
        if !constant_time_eq(&candidate, &credential.verifier) {
            credential.failures = credential.failures.saturating_add(1);
            if credential.failures >= 3 {
                credential.retry_after =
                    now.saturating_add(2000u64 << (credential.failures - 3).min(5));
            }
            return Err(IdentityError::InvalidCredential);
        }
        credential.failures = 0;
        credential.retry_after = 0;
        credential.descriptor.last_used = now;
        self.commit();
        Ok(())
    }

    // ------------------------=
    // FUNC: create_session
    // DESC: Creates an authenticated user session with least-authority user capabilities.
    // ------------------=
    pub fn create_session(
        &mut self,
        user: StableId,
        secret: &[u8],
        now: u64,
    ) -> Result<Session, IdentityError> {
        self.authenticate(user, secret, now)?;
        self.create_verified_session(user,now)
    }
    // ------------------------=
    // FUNC: remember_desktop_user
    // DESC: Remembers only a successfully authenticated local desktop identity, never a remote login or failed attempt.
    // ------------------=
    pub fn remember_desktop_user(&mut self, user: StableId, session: StableId) -> bool {
        if !self.sessions.iter().flatten().any(|s| s.id == session && s.user == user
            && s.origin == SessionOrigin::Local && s.state == SessionState::Active) { return false; }
        if self.last_desktop_user == user { return false; }
        self.last_desktop_user = user;
        true
    }
    // ------------------------=
    // FUNC: preferred_login_index
    // DESC: Resolves the last local desktop account after reboot, falling back safely if removed or disabled.
    // ------------------=
    pub fn preferred_login_index(&self) -> usize {
        (0..self.user_count()).find(|index| self.user_nth(*index).is_some_and(|u|
            u.id == self.last_desktop_user && u.state == UserState::Active))
            .or_else(|| (0..self.user_count()).find(|index| self.user_nth(*index).is_some_and(|u| u.state == UserState::Active))).unwrap_or(0)
    }

    // ------------------------=
    // FUNC: create_verified_session
    // DESC: Creates the ordinary least-authority session only after a credential verifier has succeeded.
    // ------------------=
    fn create_verified_session(&mut self,user:StableId,now:u64)->Result<Session,IdentityError> {
        if self.storage_uncertain { return Err(IdentityError::CommitUncertain); }
        let machine = self.machine.ok_or(IdentityError::InvalidState)?;
        let identity = self
            .user(user)
            .filter(|u| u.state == UserState::Active)
            .ok_or(IdentityError::NotFound)?;
        let slot = self
            .sessions
            .iter()
            .position(|session| session.is_none_or(|session| session.state == SessionState::Closed))
            .ok_or(IdentityError::Full)?;
        let session = Session {
            origin: SessionOrigin::Local,
            remote_key: None, remote_password: None,
            id: self.allocate_id(0x4e),
            user,
            machine: machine.id,
            created: now,
            state: SessionState::Active,
            capabilities: self.console_capabilities(user),
            personal_space: identity.personal_space_ref,
            ai_context: self.allocate_id(0x41),
        };
        self.sessions[slot] = Some(session);
        Ok(session)
    }

    // ------------------------=
    // FUNC: session_nth
    // DESC: Returns one session, retaining closed entries for bounded audit history.
    // ------------------=
    pub fn session_nth(&self, index: usize) -> Option<Session> {
        self.sessions.iter().flatten().nth(index).copied()
    }

    // ------------------------=
    // FUNC: complete_face_login
    // DESC: Consumes a fresh account-bound proof; disabled accounts or preferences and wrong locked sessions fail closed.
    // ------------------=
    pub(crate) fn complete_face_login(&mut self,user:StableId,locked:Option<StableId>,proof:super::face_login::Proof,now:u64)->Result<Session,IdentityError> {
        if !proof.consume(user,now) || !self.user_profile(user).is_some_and(|p|p.face_login_enabled)
            || !self.user(user).is_some_and(|u|u.state==UserState::Active) {return Err(IdentityError::AccessDenied);}
        if let Some(id)=locked {
            let session=self.sessions.iter_mut().flatten().find(|s|s.id==id && s.user==user && s.state==SessionState::Locked)
                .ok_or(IdentityError::AccessDenied)?;
            session.state=SessionState::Active;return Ok(*session);
        }
        self.create_verified_session(user,now)
    }
    // ------------------------=
    // FUNC: complete_voice_login
    // DESC: Creates or unlocks a session only after a fresh combined face-and-speaker proof; inactive users fail closed.
    // ------------------=
    #[cfg(all(feature="native-face",target_os="none"))]
    pub(crate) fn complete_voice_login(&mut self,user:StableId,locked:Option<StableId>,proof:super::voice_identity_login::Proof,now:u64)->Result<Session,IdentityError>{
        if !proof.consume(user,now)||!self.user_profile(user).is_some_and(|p|p.face_login_enabled)
            ||!self.user(user).is_some_and(|u|u.state==UserState::Active){return Err(IdentityError::AccessDenied);}
        if let Some(id)=locked{
            let session=self.sessions.iter_mut().flatten().find(|s|s.id==id&&s.user==user&&s.state==SessionState::Locked).ok_or(IdentityError::AccessDenied)?;
            session.state=SessionState::Active;return Ok(*session);
        }
        self.create_verified_session(user,now)
    }
    // ------------------------=
    // FUNC: set_face_login
    // DESC: Persists the owning user's opt-out while leaving password authentication and enrollment intact.
    // ------------------=
    pub fn set_face_login(&mut self,actor:StableId,user:StableId,enabled:bool)->Result<(),IdentityError> {
        if actor!=user {return Err(IdentityError::AccessDenied);}
        let profile=self.profiles.iter_mut().flatten().find(|p|p.user==user).ok_or(IdentityError::NotFound)?;
        profile.face_login_enabled=enabled;self.commit();Ok(())
    }

    // ------------------------=
    // FUNC: set_auto_biometrics
    // DESC: Saves the account owner's automatic two-factor sign-in preference independently of manual sign-in.
    // ------------------=
    pub fn set_auto_biometrics(&mut self, actor: StableId, user: StableId, enabled: bool) -> Result<(), IdentityError> {
        if actor != user { return Err(IdentityError::AccessDenied); }
        let profile = self.profiles.iter_mut().flatten().find(|p| p.user == user).ok_or(IdentityError::NotFound)?;
        profile.auto_biometrics_enabled = enabled;
        self.commit();
        Ok(())
    }

    // ------------------------=
    // FUNC: session_by_short
    // DESC: Resolves a human session ID projection without using it as security authority.
    // ------------------=
    pub fn session_by_short(&self, value: u64) -> Option<Session> {
        self.sessions
            .iter()
            .flatten()
            .find(|session| session.id.short() == value)
            .copied()
    }

    // ------------------------=
    // FUNC: personal_space
    // DESC: Reads one user's explicit Personal Space ownership relationship.
    // ------------------=
    pub fn personal_space(&self, user: StableId) -> Option<PersonalSpaceOwnership> {
        self.ownership
            .iter()
            .flatten()
            .find(|ownership| ownership.owner == user)
            .copied()
    }

    // ------------------------=
    // FUNC: user_profile
    // DESC: Reads one user's authoritative typed preference profile.
    // ------------------=
    pub fn user_profile(&self, user: StableId) -> Option<UserProfile> {
        self.profiles
            .iter()
            .flatten()
            .find(|profile| profile.user == user)
            .copied()
    }

    // ------------------------=
    // FUNC: user_desktop_layout
    // DESC: Reads one user's last durable desktop window and object placement state.
    // ------------------=
    pub fn user_desktop_layout(&self, user: StableId) -> Option<DesktopSessionLayout> {
        self.desktop_layouts.layout(user.0)
    }

    // ------------------------=
    // FUNC: update_user_desktop_layout
    // DESC: Updates desktop placement state only for the authenticated owning user.
    // ------------------=
    pub fn update_user_desktop_layout(
        &mut self,
        actor: StableId,
        user: StableId,
        layout: DesktopSessionLayout,
    ) -> Result<(), IdentityError> {
        if actor != user {
            return Err(IdentityError::AccessDenied);
        }
        if !self
            .users
            .iter()
            .flatten()
            .any(|candidate| candidate.id == user)
        {
            return Err(IdentityError::NotFound);
        }
        if !self.desktop_layouts.save(user.0, layout) {
            return Err(IdentityError::Full);
        }
        self.commit();
        Ok(())
    }

    // ------------------------=
    // FUNC: update_user_theme
    // DESC: Updates the user-scoped appearance preference without changing system policy.
    // ------------------=
    pub fn update_user_theme(
        &mut self,
        actor: StableId,
        user: StableId,
        theme: &[u8],
    ) -> Result<UserProfile, IdentityError> {
        if actor != user {
            return Err(IdentityError::AccessDenied);
        }
        let value = ShortText::new(theme)?;
        let profile = self
            .profiles
            .iter_mut()
            .flatten()
            .find(|profile| profile.user == user)
            .ok_or(IdentityError::NotFound)?;
        profile.theme = value;
        let result = *profile;
        self.commit();
        Ok(result)
    }

    // ------------------------=
    // FUNC: update_user_icon_theme
    // DESC: Persists one validated user-scoped desktop icon family selection.
    // ------------------=
    pub fn update_user_icon_theme(
        &mut self,
        actor: StableId,
        user: StableId,
        icon_theme: u8,
    ) -> Result<UserProfile, IdentityError> {
        if actor != user {
            return Err(IdentityError::AccessDenied);
        }
        if icon_theme >= crate::ui::icon_theme::ICON_THEME_COUNT {
            return Err(IdentityError::InvalidInput);
        }
        let profile = self
            .profiles
            .iter_mut()
            .flatten()
            .find(|profile| profile.user == user)
            .ok_or(IdentityError::NotFound)?;
        profile.icon_theme = icon_theme;
        let result = *profile;
        self.commit();
        Ok(result)
    }

    // ------------------------=
    // FUNC: update_user_accent
    // DESC: Persists one validated user-scoped RGB accent for every semantic UI surface.
    // ------------------=
    pub fn update_user_accent(
        &mut self,
        actor: StableId,
        user: StableId,
        accent_rgb: u32,
    ) -> Result<UserProfile, IdentityError> {
        if actor != user {
            return Err(IdentityError::AccessDenied);
        }
        if accent_rgb == 0 || accent_rgb > 0x00ff_ffff {
            return Err(IdentityError::InvalidInput);
        }
        let profile = self
            .profiles
            .iter_mut()
            .flatten()
            .find(|profile| profile.user == user)
            .ok_or(IdentityError::NotFound)?;
        profile.accent_rgb = accent_rgb;
        let result = *profile;
        self.commit();
        Ok(result)
    }

    // ------------------------=
    // FUNC: update_user_no_activity_timeout
    // DESC: Persists the owning user's bounded inactivity-lock deadline in whole minutes.
    // ------------------=
    pub fn update_user_no_activity_timeout(
        &mut self,
        actor: StableId,
        user: StableId,
        minutes: u8,
    ) -> Result<UserProfile, IdentityError> {
        if actor != user {
            return Err(IdentityError::AccessDenied);
        }
        if !(MIN_NO_ACTIVITY_TIMEOUT_MINUTES..=MAX_NO_ACTIVITY_TIMEOUT_MINUTES).contains(&minutes) {
            return Err(IdentityError::InvalidInput);
        }
        let profile = self
            .profiles
            .iter_mut()
            .flatten()
            .find(|profile| profile.user == user)
            .ok_or(IdentityError::NotFound)?;
        profile.no_activity_timeout_minutes = minutes;
        let result = *profile;
        self.commit();
        Ok(result)
    }

    // ------------------------=
    // FUNC: lock_session
    // DESC: Locks an active session and makes its UI inaccessible without ending it.
    // ------------------=
    pub fn lock_session(&mut self, id: StableId, actor: StableId) -> Result<(), IdentityError> {
        let session = self
            .sessions
            .iter_mut()
            .flatten()
            .find(|s| s.id == id)
            .ok_or(IdentityError::NotFound)?;
        if session.user != actor || session.state != SessionState::Active {
            return Err(IdentityError::AccessDenied);
        }
        session.state = SessionState::Locked;
        Ok(())
    }

    // ------------------------=
    // FUNC: unlock_session
    // DESC: Reauthenticates and resumes the same locked session.
    // ------------------=
    pub fn unlock_session(
        &mut self,
        id: StableId,
        secret: &[u8],
        now: u64,
    ) -> Result<(), IdentityError> {
        let user = self
            .sessions
            .iter()
            .flatten()
            .find(|s| s.id == id && s.state == SessionState::Locked)
            .map(|s| s.user)
            .ok_or(IdentityError::InvalidState)?;
        self.authenticate(user, secret, now)?;
        self.sessions
            .iter_mut()
            .flatten()
            .find(|s| s.id == id)
            .unwrap()
            .state = SessionState::Active;
        Ok(())
    }

    // ------------------------=
    // FUNC: end_session
    // DESC: Terminates a session and revokes all user-scoped capabilities while preserving its audit entry.
    // ------------------=
    pub fn end_session(&mut self, id: StableId, actor: StableId) -> Result<(), IdentityError> {
        let session = self
            .sessions
            .iter_mut()
            .flatten()
            .find(|s| s.id == id)
            .ok_or(IdentityError::NotFound)?;
        if session.user != actor {
            return Err(IdentityError::AccessDenied);
        }
        session.state = SessionState::Closing;
        session.capabilities = 0;
        session.state = SessionState::Closed;
        Ok(())
    }

    // ------------------------=
    // FUNC: ai_profile
    // DESC: Reads one user's scoped AI policy.
    // ------------------=
    pub fn ai_profile(&self, user: StableId) -> Option<AiProfile> {
        self.ai_profiles
            .iter()
            .flatten()
            .find(|p| p.user == user)
            .copied()
    }

    // ------------------------=
    // FUNC: update_ai_profile
    // DESC: Updates the authoritative user-scoped AI provider policy.
    // ------------------=
    pub fn update_ai_profile(
        &mut self,
        actor: StableId,
        user: StableId,
        policy: AiProviderPolicy,
    ) -> Result<AiProfile, IdentityError> {
        if actor != user {
            return Err(IdentityError::AccessDenied);
        }
        let profile = self
            .ai_profiles
            .iter_mut()
            .flatten()
            .find(|p| p.user == user)
            .ok_or(IdentityError::NotFound)?;
        profile.provider_policy = policy;
        profile.remote_processing = policy == AiProviderPolicy::RemoteAllowed;
        let result = *profile;
        self.commit();
        Ok(result)
    }

    // ------------------------=
    // FUNC: update_ai_chat_preferences
    // DESC: Persists desktop chat enablement and one installed model selection for the owning user.
    // ------------------=
    pub fn update_ai_chat_preferences(
        &mut self,
        actor: StableId,
        user: StableId,
        enabled: bool,
        model_index: u8,
    ) -> Result<AiProfile, IdentityError> {
        if actor != user || model_index as usize >= crate::runtime::ai::chat::CHAT_MODELS.len() {
            return Err(IdentityError::AccessDenied);
        }
        let profile = self
            .ai_profiles
            .iter_mut()
            .flatten()
            .find(|profile| profile.user == user)
            .ok_or(IdentityError::NotFound)?;
        profile.chat_enabled = enabled;
        profile.chat_model_index = model_index;
        let result = *profile;
        self.commit();
        Ok(result)
    }

    // ------------------------=
    // FUNC: read_ai_memory
    // DESC: Reads durable semantic AI memory only for its owning user.
    // ------------------=
    pub fn read_ai_memory(
        &self,
        actor: StableId,
        user: StableId,
    ) -> Result<AiMemory, IdentityError> {
        if actor != user {
            return Err(IdentityError::AccessDenied);
        }
        let slot = self
            .users
            .iter()
            .position(|candidate| candidate.map(|value| value.id) == Some(user))
            .ok_or(IdentityError::NotFound)?;
        Ok(self.ai_memories[slot])
    }

    // ------------------------=
    // FUNC: update_ai_memory
    // DESC: Replaces the owning user's bounded durable semantic AI memory.
    // ------------------=
    pub fn update_ai_memory(
        &mut self,
        actor: StableId,
        user: StableId,
        memory: AiMemory,
    ) -> Result<AiMemory, IdentityError> {
        if actor != user {
            return Err(IdentityError::AccessDenied);
        }
        let slot = self
            .users
            .iter()
            .position(|candidate| candidate.map(|value| value.id) == Some(user))
            .ok_or(IdentityError::NotFound)?;
        self.ai_memories[slot] = memory;
        self.commit();
        Ok(memory)
    }

    // ------------------------=
    // FUNC: update_speech_output
    // DESC: Persists reply playback independently of microphone permission.
    // ------------------=
    pub fn update_speech_output(
        &mut self,
        actor: StableId,
        user: StableId,
        enabled: bool,
    ) -> Result<(), IdentityError> {
        if actor != user {
            return Err(IdentityError::AccessDenied);
        }
        let profile = self
            .ai_profiles
            .iter_mut()
            .flatten()
            .find(|p| p.user == user)
            .ok_or(IdentityError::NotFound)?;
        profile.speech_output_enabled = enabled;
        self.commit();
        Ok(())
    }

    // ------------------------=
    // FUNC: voice_profile
    // DESC: Reads one user's scoped voice and microphone preference.
    // ------------------=
    pub fn voice_profile(&self, user: StableId) -> Option<VoiceProfile> {
        self.voice_profiles
            .iter()
            .flatten()
            .find(|p| p.user == user)
            .copied()
    }

    // ------------------------=
    // FUNC: update_voice_profile
    // DESC: Updates explicit voice enablement without granting implicit microphone access.
    // ------------------=
    pub fn update_voice_profile(
        &mut self,
        actor: StableId,
        user: StableId,
        enabled: bool,
        activation: VoiceActivation,
    ) -> Result<VoiceProfile, IdentityError> {
        if actor != user || (enabled && activation == VoiceActivation::Disabled) {
            return Err(IdentityError::AccessDenied);
        }
        let profile = self
            .voice_profiles
            .iter_mut()
            .flatten()
            .find(|p| p.user == user)
            .ok_or(IdentityError::NotFound)?;
        profile.enabled = enabled;
        profile.activation = if enabled {
            activation
        } else {
            VoiceActivation::Disabled
        };
        let result = *profile;
        self.commit();
        Ok(result)
    }

    // ------------------------=
    // FUNC: update_wake_word
    // DESC: Persists the authenticated user's selected local wake phrase.
    // ------------------=
    pub fn update_wake_word(
        &mut self,
        actor: StableId,
        user: StableId,
        wake_word: WakeWord,
    ) -> Result<VoiceProfile, IdentityError> {
        if actor != user {
            return Err(IdentityError::AccessDenied);
        }
        let profile = self
            .voice_profiles
            .iter_mut()
            .flatten()
            .find(|profile| profile.user == user)
            .ok_or(IdentityError::NotFound)?;
        profile.wake_word = wake_word;
        let result = *profile;
        self.commit();
        Ok(result)
    }

    // ------------------------=
    // FUNC: restore_spoken_controls
    // DESC: Mirrors the authenticated JSON controls in the owning user's live voice profile.
    // ------------------=
    pub fn restore_spoken_controls(&mut self, owner: StableId, wake: WakeWord, interrupt: Option<SpokenPhrase>) {
        if let Some(profile) = self.voice_profiles.iter_mut().flatten().find(|p| p.user == owner) {
            profile.wake_word = wake;
            profile.interrupt_word = interrupt;
        }
    }

    // ------------------------=
    // FUNC: update_output_voice
    // DESC: Saves only an installed voice for its owning user without changing microphone authority.
    // ------------------=
    pub fn update_output_voice(&mut self, actor: StableId, user: StableId, voice: u8) -> Result<(), IdentityError> {
        if actor != user { return Err(IdentityError::AccessDenied); }
        if voice as usize >= OUTPUT_VOICE_NAMES.len() { return Err(IdentityError::InvalidInput); }
        let profile = self.voice_profiles.iter_mut().flatten().find(|p| p.user == user).ok_or(IdentityError::NotFound)?;
        profile.output_voice = voice;
        self.commit();
        Ok(())
    }

    // ------------------------=
    // FUNC: complete_onboarding
    // DESC: Commits setup only after machine, user, credential, ownership, and profiles all exist.
    // ------------------=
    pub fn complete_onboarding(&mut self) -> Result<(), IdentityError> {
        let ready = self.machine.is_some()
            && self
                .users
                .iter()
                .flatten()
                .any(|u| u.state == UserState::Active)
            && self
                .credentials
                .iter()
                .flatten()
                .any(|c| c.descriptor.state == CredentialState::Active)
            && self.ownership.iter().flatten().next().is_some();
        if !ready {
            self.onboarding = OnboardingState::RecoveryRequired;
            return Err(IdentityError::InvalidState);
        }
        self.onboarding = OnboardingState::Complete;
        self.commit();
        Ok(())
    }

    // ------------------------=
    // FUNC: encode
    // DESC: Serializes versioned architecture-neutral durable identity state with a checksum.
    // ------------------=
    pub fn encode(&self) -> [u8; IDENTITY_STATE_BYTES] {
        let mut out = [0u8; IDENTITY_STATE_BYTES];
        out[..8].copy_from_slice(b"INFIDN1\0");
        put16(&mut out, 8, IDENTITY_FORMAT_VERSION);
        put16(&mut out, 10, IDENTITY_STATE_BYTES as u16);
        out[12] = self.onboarding as u8;
        out[13] = self.user_count() as u8;
        write_id(&mut out, 141, self.last_desktop_user);
        put64(&mut out, 16, self.next_id);
        put64(&mut out, 24, self.generation);
        if let Some(machine) = self.machine {
            out[32] = 1;
            write_id(&mut out, 40, machine.id);
            write_text(&mut out, 56, machine.display_name);
            put32(&mut out, 105, machine.architecture);
            write_id(&mut out, 109, machine.installation_id);
            put64(&mut out, 125, machine.system_generation);
            put64(&mut out, 133, machine.created);
        }
        for (index, user) in self.users.iter().enumerate() {
            if let Some(user) = user {
                write_user(
                    &mut out,
                    160 + index * 160,
                    *user,
                    self.profiles[index],
                    self.ai_profiles[index],
                    self.voice_profiles[index],
                );
            }
        }
        for (index, credential) in self.credentials.iter().enumerate() {
            if let Some(value) = credential {
                write_credential(&mut out, credential_offset(index), *value);
            }
        }
        for (index, profile) in self.profiles.iter().enumerate() {
            if let Some(value) = profile {
                write_profile(&mut out, 2880 + index * 147, *value);
                out[USER_ICON_THEME_OFFSET + index] = value.icon_theme;
                let accent_at = USER_ACCENT_OFFSET + index * 3;
                out[accent_at] = ((value.accent_rgb >> 16) & 0xff) as u8;
                out[accent_at + 1] = ((value.accent_rgb >> 8) & 0xff) as u8;
                out[accent_at + 2] = (value.accent_rgb & 0xff) as u8;
            }
        }
        out[SYSTEM_PRIMARY_OFFSET] = ((self.primary_rgb >> 16) & 0xff) as u8;
        out[SYSTEM_PRIMARY_OFFSET + 1] = ((self.primary_rgb >> 8) & 0xff) as u8;
        out[SYSTEM_PRIMARY_OFFSET + 2] = (self.primary_rgb & 0xff) as u8;
        out[SYSTEM_BACKGROUND_EFFECTS_OFFSET] =
            encode_background_effects(self.background_opacity, self.background_blur);
        out[USER_DESKTOP_LAYOUTS_OFFSET..USER_DESKTOP_LAYOUTS_OFFSET + DESKTOP_LAYOUT_STATE_BYTES]
            .copy_from_slice(&self.desktop_layouts.encode());
        out[USER_AI_MEMORY_OFFSET..USER_AI_MEMORY_OFFSET + 8].copy_from_slice(b"INFAIM1\0");
        out[USER_AI_MEMORY_OFFSET + 8..USER_AI_MEMORY_OFFSET + 10]
            .copy_from_slice(&1u16.to_le_bytes());
        for index in 0..MAX_USERS {
            let at = USER_AI_MEMORY_OFFSET + 16 + index * AI_MEMORY_SLOT_BYTES;
            let _ = self.ai_memories[index].encode_into(&mut out[at..at + AI_MEMORY_SLOT_BYTES]);
        }
        self.encode_accounts(&mut out[ACCOUNTS_STATE_OFFSET..V5_IDENTITY_STATE_BYTES - 4]);
        let checksum = checksum32(&out[..IDENTITY_STATE_BYTES - 4]);
        put32(&mut out, IDENTITY_STATE_BYTES - 4, checksum);
        out
    }

    // ------------------------=
    // FUNC: decode
    // DESC: Validates and restores durable identity state without restoring transient sessions.
    // ------------------=
    pub fn decode(bytes: &[u8]) -> Result<Self, IdentityError> {
        if !matches!(
            bytes.len(),
            LEGACY_IDENTITY_STATE_BYTES | V2_IDENTITY_STATE_BYTES | V3_IDENTITY_STATE_BYTES | V5_IDENTITY_STATE_BYTES | IDENTITY_STATE_BYTES
        ) {
            return Err(IdentityError::CorruptState);
        }
        let version = get16(bytes, 8);
        let valid_shape = (version == 1 && bytes.len() == LEGACY_IDENTITY_STATE_BYTES)
            || (version == 2 && bytes.len() == V2_IDENTITY_STATE_BYTES)
            || (version == 3 && bytes.len() == V3_IDENTITY_STATE_BYTES)
            || ((version == 4 || version == 5) && bytes.len() == V5_IDENTITY_STATE_BYTES)
            || (version == IDENTITY_FORMAT_VERSION && bytes.len() == IDENTITY_STATE_BYTES);
        if &bytes[..8] != b"INFIDN1\0"
            || !valid_shape
            || get16(bytes, 10) as usize != bytes.len()
            || get32(bytes, bytes.len() - 4) != checksum32(&bytes[..bytes.len() - 4])
        {
            return Err(IdentityError::CorruptState);
        }
        let mut state = Self::new();
        state.onboarding = onboarding_from(bytes[12])?;
        state.next_id = get64(bytes, 16).max(1);
        state.generation = get64(bytes, 24);
        let stored_primary = ((bytes[SYSTEM_PRIMARY_OFFSET] as u32) << 16)
            | ((bytes[SYSTEM_PRIMARY_OFFSET + 1] as u32) << 8)
            | bytes[SYSTEM_PRIMARY_OFFSET + 2] as u32;
        state.primary_rgb = if stored_primary == 0 {
            DEFAULT_PRIMARY_RGB
        } else {
            stored_primary
        };
        let (opacity, blur) = decode_background_effects(bytes[SYSTEM_BACKGROUND_EFFECTS_OFFSET]);
        state.last_desktop_user = read_id(bytes, 141);
        state.background_opacity = opacity;
        state.background_blur = blur;
        if bytes[32] == 1 {
            state.machine = Some(MachineIdentity {
                id: read_id(bytes, 40),
                display_name: read_text(bytes, 56)?,
                architecture: get32(bytes, 105),
                installation_id: read_id(bytes, 109),
                system_generation: get64(bytes, 125),
                created: get64(bytes, 133),
            });
        }
        for index in 0..MAX_USERS {
            let offset = 160 + index * 160;
            if bytes[offset] != 0 {
                let user = read_user(bytes, offset)?;
                state.users[index] = Some(user.0);
                let profile_offset = 2880 + index * 147;
                state.profiles[index] = Some(if bytes[profile_offset] == 0 {
                    user.1
                } else {
                    read_profile(bytes, profile_offset, user.0.id)?
                });
                let icon_theme = bytes[USER_ICON_THEME_OFFSET + index];
                if icon_theme >= crate::ui::icon_theme::ICON_THEME_COUNT {
                    return Err(IdentityError::CorruptState);
                }
                if let Some(profile) = state.profiles[index].as_mut() {
                    profile.face_login_enabled=user.1.face_login_enabled;
                    profile.auto_biometrics_enabled=user.1.auto_biometrics_enabled;
                    profile.no_activity_timeout_minutes = user.1.no_activity_timeout_minutes;
                    profile.icon_theme = icon_theme;
                    let accent_at = USER_ACCENT_OFFSET + index * 3;
                    let stored_accent = ((bytes[accent_at] as u32) << 16)
                        | ((bytes[accent_at + 1] as u32) << 8)
                        | bytes[accent_at + 2] as u32;
                    profile.accent_rgb =
                        if stored_accent == 0 || stored_accent == LEGACY_DEFAULT_ACCENT_RGB {
                            DEFAULT_ACCENT_RGB
                        } else {
                            stored_accent
                        };
                }
                state.ai_profiles[index] = Some(user.2);
                state.voice_profiles[index] = Some(user.3);
                state.ownership[index] = Some(PersonalSpaceOwnership {
                    owner: user.0.id,
                    space: user.0.personal_space_ref,
                });
            }
        }
        for index in 0..if version >= 6 { MAX_CREDENTIALS } else { LEGACY_MAX_CREDENTIALS } {
            let offset = credential_offset(index);
            if bytes[offset] != 0 {
                let credential = read_credential(bytes, offset)?;
                if version < 5 && credential.descriptor.kind == CredentialType::SshEd25519 {
                    return Err(IdentityError::CorruptState);
                }
                state.credentials[index] = Some(credential);
            }
        }
        if version >= 2 {
            state.desktop_layouts = PersistentDesktopLayoutStore::decode(
                &bytes[USER_DESKTOP_LAYOUTS_OFFSET
                    ..USER_DESKTOP_LAYOUTS_OFFSET + DESKTOP_LAYOUT_STATE_BYTES],
            )
            .ok_or(IdentityError::CorruptState)?;
        }
        if version >= 3 {
            if &bytes[USER_AI_MEMORY_OFFSET..USER_AI_MEMORY_OFFSET + 8] != b"INFAIM1\0"
                || get16(bytes, USER_AI_MEMORY_OFFSET + 8) != 1
            {
                return Err(IdentityError::CorruptState);
            }
            for index in 0..MAX_USERS {
                if state.users[index].is_none() {
                    continue;
                }
                let at = USER_AI_MEMORY_OFFSET + 16 + index * AI_MEMORY_SLOT_BYTES;
                state.ai_memories[index] =
                    AiMemory::decode_from(&bytes[at..at + AI_MEMORY_SLOT_BYTES])
                        .ok_or(IdentityError::CorruptState)?;
            }
        }
        if version >= 4 {
            state.decode_accounts(&bytes[ACCOUNTS_STATE_OFFSET..V5_IDENTITY_STATE_BYTES - 4])?;
        } else if let Some(slot) = state.users.iter().position(|user| {
            user.is_some_and(|user| user.state == UserState::Active)
        }) {
            state.memberships[0] = 1 << slot;
        }
        state.validate_accounts()?;
        Ok(state)
    }

    // ------------------------=
    // FUNC: generation
    // DESC: Returns the authoritative state generation used by GUI refresh and IEF events.
    // ------------------=
    pub fn generation(&self) -> u64 {
        self.generation
    }

    // ------------------------=
    // FUNC: commit
    // DESC: Advances authoritative state before any observer notification is emitted.
    // ------------------=
    fn commit(&mut self) {
        self.generation = self.generation.saturating_add(1);
    }

    // ------------------------=
    // FUNC: allocate_id
    // DESC: Allocates a stable typed 128-bit identity independent of display names and paths.
    // ------------------=
    fn allocate_id(&mut self, domain: u8) -> StableId {
        let value = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let mut id = [0u8; 16];
        id[..8].copy_from_slice(&value.to_le_bytes());
        id[8] = domain;
        id[9..16].copy_from_slice(&mix64(value ^ domain as u64).to_le_bytes()[..7]);
        StableId(id)
    }
}

// ------------------------=
// FUNC: validate_handle
// DESC: Validates a portable human handle without treating it as identity or authority.
// ------------------=
fn validate_handle(value: &[u8]) -> Result<(), IdentityError> {
    if value.len() < 2
        || value.len() > 32
        || !value[0].is_ascii_alphabetic()
        || !value
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(*b, b'-' | b'_'))
    {
        return Err(IdentityError::InvalidInput);
    }
    Ok(())
}

// ------------------------=
// FUNC: eq_ascii
// DESC: Compares ASCII identifiers without case sensitivity.
// ------------------=
fn eq_ascii(left: &[u8], right: &[u8]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .all(|(a, b)| a.to_ascii_lowercase() == b.to_ascii_lowercase())
}

// ------------------------=
// FUNC: constant_time_eq
// DESC: Compares verifier bytes without data-dependent early exit.
// ------------------=
fn constant_time_eq(left: &[u8; 32], right: &[u8; 32]) -> bool {
    let mut difference = 0u8;
    for index in 0..32 {
        difference |= left[index] ^ right[index];
    }
    difference == 0
}

// ------------------------=
// FUNC: pbkdf2_hmac_sha256
// DESC: Derives a 256-bit password verifier using PBKDF2-HMAC-SHA256.
// ------------------=
fn pbkdf2_hmac_sha256(password: &[u8], salt: &[u8], iterations: u32) -> [u8; 32] {
    let mut input = [0u8; 68];
    input[..salt.len()].copy_from_slice(salt);
    input[salt.len()..salt.len() + 4].copy_from_slice(&1u32.to_be_bytes());
    let mut block = hmac_sha256(password, &input[..salt.len() + 4]);
    let mut out = block;
    for _ in 1..iterations {
        block = hmac_sha256(password, &block);
        for index in 0..32 {
            out[index] ^= block[index];
        }
    }
    out
}

// ------------------------=
// FUNC: hmac_sha256
// DESC: Computes HMAC-SHA256 for bounded credential derivation inputs.
// ------------------=
fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut normalized = [0u8; 64];
    if key.len() > 64 {
        normalized[..32].copy_from_slice(&sha256(key));
    } else {
        normalized[..key.len()].copy_from_slice(key);
    }
    let mut inner = [0u8; 160];
    let mut outer = [0u8; 96];
    for index in 0..64 {
        inner[index] = normalized[index] ^ 0x36;
        outer[index] = normalized[index] ^ 0x5c;
    }
    inner[64..64 + message.len()].copy_from_slice(message);
    let first = sha256(&inner[..64 + message.len()]);
    outer[64..96].copy_from_slice(&first);
    sha256(&outer)
}

// ------------------------=
// FUNC: sha256
// DESC: Computes SHA-256 without heap allocation for native credential verification.
// ------------------=
fn sha256(message: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h = [
        0x6a09e667u32,
        0xbb67ae85,
        0x3c6ef372,
        0xa54ff53a,
        0x510e527f,
        0x9b05688c,
        0x1f83d9ab,
        0x5be0cd19,
    ];
    let total = ((message.len() + 9 + 63) / 64) * 64;
    for chunk in 0..total / 64 {
        let mut block = [0u8; 64];
        for index in 0..64 {
            let absolute = chunk * 64 + index;
            block[index] = if absolute < message.len() {
                message[absolute]
            } else if absolute == message.len() {
                0x80
            } else {
                0
            };
        }
        if chunk == total / 64 - 1 {
            block[56..64].copy_from_slice(&((message.len() as u64) * 8).to_be_bytes());
        }
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut z) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = z
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            z = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(z);
    }
    let mut out = [0u8; 32];
    for i in 0..8 {
        out[i * 4..i * 4 + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

// ------------------------=
// FUNC: mix64
// DESC: Mixes a monotonic identity counter into non-sequential stable ID bytes.
// ------------------=
fn mix64(mut value: u64) -> u64 {
    value ^= value >> 30;
    value = value.wrapping_mul(0xbf58476d1ce4e5b9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94d049bb133111eb);
    value ^ (value >> 31)
}

// ------------------------=
// FUNC: encode_background_effects
// DESC: Packs opacity and blur into the final backward-compatible preference byte.
// ------------------=
fn encode_background_effects(opacity: u8, blur: u8) -> u8 {
    let opacity_level = opacity.saturating_sub(40) / 4;
    (opacity_level << 4) | blur.min(8).saturating_add(1)
}

// ------------------------=
// FUNC: decode_background_effects
// DESC: Restores packed glass effects while mapping legacy zero bytes to the frosted defaults.
// ------------------=
fn decode_background_effects(packed: u8) -> (u8, u8) {
    if packed == 0 {
        return (DEFAULT_BACKGROUND_OPACITY, DEFAULT_BACKGROUND_BLUR);
    }
    let opacity = 40 + (packed >> 4).min(15) * 4;
    (opacity, (packed & 0x0f).saturating_sub(1).min(8))
}

// ------------------------=
// FUNC: checksum32
// DESC: Computes the identity-state integrity checksum.
// ------------------=
fn checksum32(bytes: &[u8]) -> u32 {
    let mut value = 0x811c9dc5u32;
    for byte in bytes {
        value ^= *byte as u32;
        value = value.wrapping_mul(0x01000193);
    }
    value
}

// ------------------------=
// FUNC: put16
// DESC: Writes an explicit little-endian 16-bit field.
// ------------------=
fn put16(out: &mut [u8], at: usize, value: u16) {
    out[at..at + 2].copy_from_slice(&value.to_le_bytes())
}
// ------------------------=
// FUNC: put32
// DESC: Writes an explicit little-endian 32-bit field.
// ------------------=
fn put32(out: &mut [u8], at: usize, value: u32) {
    out[at..at + 4].copy_from_slice(&value.to_le_bytes())
}
// ------------------------=
// FUNC: put64
// DESC: Writes an explicit little-endian 64-bit field.
// ------------------=
fn put64(out: &mut [u8], at: usize, value: u64) {
    out[at..at + 8].copy_from_slice(&value.to_le_bytes())
}
// ------------------------=
// FUNC: get16
// DESC: Reads an explicit little-endian 16-bit field.
// ------------------=
fn get16(input: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([input[at], input[at + 1]])
}
// ------------------------=
// FUNC: get32
// DESC: Reads an explicit little-endian 32-bit field.
// ------------------=
fn get32(input: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([input[at], input[at + 1], input[at + 2], input[at + 3]])
}
// ------------------------=
// FUNC: get64
// DESC: Reads an explicit little-endian 64-bit field.
// ------------------=
fn get64(input: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(input[at..at + 8].try_into().unwrap())
}
// ------------------------=
// FUNC: write_id
// DESC: Writes a stable 128-bit identity field.
// ------------------=
fn write_id(out: &mut [u8], at: usize, id: StableId) {
    out[at..at + 16].copy_from_slice(&id.0)
}
// ------------------------=
// FUNC: read_id
// DESC: Reads a stable 128-bit identity field.
// ------------------=
fn read_id(input: &[u8], at: usize) -> StableId {
    let mut id = [0u8; 16];
    id.copy_from_slice(&input[at..at + 16]);
    StableId(id)
}
// ------------------------=
// FUNC: write_text
// DESC: Writes one bounded text field with its explicit length.
// ------------------=
fn write_text(out: &mut [u8], at: usize, text: ShortText) {
    out[at] = text.length;
    out[at + 1..at + 49].copy_from_slice(&text.bytes)
}
// ------------------------=
// FUNC: read_text
// DESC: Validates and reads one bounded text field.
// ------------------=
fn read_text(input: &[u8], at: usize) -> Result<ShortText, IdentityError> {
    let length = input[at] as usize;
    if length > 48 {
        return Err(IdentityError::CorruptState);
    }
    let mut bytes = [0u8; 48];
    bytes.copy_from_slice(&input[at + 1..at + 49]);
    Ok(ShortText {
        bytes,
        length: length as u8,
    })
}

// ------------------------=
// FUNC: write_profile
// DESC: Persists the scoped language, region, and appearance preferences for one user.
// ------------------=
fn write_profile(out: &mut [u8], at: usize, profile: UserProfile) {
    write_text(out, at, profile.language);
    write_text(out, at + 49, profile.region);
    write_text(out, at + 98, profile.theme);
}

// ------------------------=
// FUNC: read_profile
// DESC: Restores a typed user preference profile from the versioned identity object.
// ------------------=
fn read_profile(input: &[u8], at: usize, user: StableId) -> Result<UserProfile, IdentityError> {
    Ok(UserProfile {
        face_login_enabled: true,
            auto_biometrics_enabled: true,
        user,
        language: read_text(input, at)?,
        region: read_text(input, at + 49)?,
        theme: read_text(input, at + 98)?,
        icon_theme: 0,
        accent_rgb: DEFAULT_ACCENT_RGB,
        no_activity_timeout_minutes: DEFAULT_NO_ACTIVITY_TIMEOUT_MINUTES,
    })
}

// ------------------------=
// FUNC: write_user
// DESC: Writes a user and its scoped profiles into one durable record.
// ------------------=
fn write_user(
    out: &mut [u8],
    at: usize,
    user: UserIdentity,
    profile: Option<UserProfile>,
    ai: Option<AiProfile>,
    voice: Option<VoiceProfile>,
) {
    out[at] = 1;
    out[at + 1] = user.state as u8;
    write_id(out, at + 2, user.id);
    write_text(out, at + 18, user.display_name);
    write_text(out, at + 67, user.handle);
    put64(out, at + 116, user.created);
    write_id(out, at + 124, user.profile_ref);
    write_id(out, at + 140, user.personal_space_ref);
    out[at + 156] = ai.map(|v| v.provider_policy as u8).unwrap_or(1)
        | if profile.is_some_and(|p| !p.auto_biometrics_enabled) { 0x80 } else { 0 };
    out[at + 157] = ai
        .map(|value| {
            0x80 | (value.remote_processing as u8)
                | ((value.chat_enabled as u8) << 1)
                // Persist the image specialist as 6: historical on-disk 5
                // represented Hermes and must keep that meaning on upgrade.
                // New fast coding index 6 uses unused durable tag 7.
                | ((match value.chat_model_index { 5 => 6, 6 => 7, value => value.min(15) }) << 2)
                | ((!value.speech_output_enabled as u8) << 6)
        })
        .unwrap_or(0x82);
    let timeout_minutes = profile
        .map(|value| value.no_activity_timeout_minutes)
        .unwrap_or(DEFAULT_NO_ACTIVITY_TIMEOUT_MINUTES)
        .clamp(
            MIN_NO_ACTIVITY_TIMEOUT_MINUTES,
            MAX_NO_ACTIVITY_TIMEOUT_MINUTES,
        );
    out[at + 158] = voice.map(|v| v.enabled as u8).unwrap_or(0) | (timeout_minutes << 1);
    out[at + 159] = voice
        .map(|value| (value.activation as u8) | (if value.wake_word == WakeWord::Computer {2 << 2} else {1 << 2}) | (value.output_voice << 4))
        .unwrap_or(1 | (1 << 2))
        | if profile.is_some_and(|p|!p.face_login_enabled) {0x80}else{0}
}

// ------------------------=
// FUNC: read_user
// DESC: Reads and validates a durable user and its scoped profiles.
// ------------------=
fn read_user(
    input: &[u8],
    at: usize,
) -> Result<(UserIdentity, UserProfile, AiProfile, VoiceProfile), IdentityError> {
    let id = read_id(input, at + 2);
    let user = UserIdentity {
        id,
        display_name: read_text(input, at + 18)?,
        handle: read_text(input, at + 67)?,
        created: get64(input, at + 116),
        state: if input[at + 1] == 1 {
            UserState::Active
        } else {
            UserState::Deactivated
        },
        profile_ref: read_id(input, at + 124),
        personal_space_ref: read_id(input, at + 140),
    };
    let profile = UserProfile {
        face_login_enabled: input[at+159]&0x80==0,
        auto_biometrics_enabled: input[at+156]&0x80==0,
        user: id,
        language: ShortText::new(b"English (US)")?,
        region: ShortText::new(b"United States")?,
        theme: ShortText::new(b"Cosmic Dark")?,
        icon_theme: 0,
        accent_rgb: DEFAULT_ACCENT_RGB,
        no_activity_timeout_minutes: match input[at + 158] >> 1 {
            0 => DEFAULT_NO_ACTIVITY_TIMEOUT_MINUTES,
            value if value <= MAX_NO_ACTIVITY_TIMEOUT_MINUTES => value,
            _ => return Err(IdentityError::CorruptState),
        },
    };
    let ai_preferences = input[at + 157];
    let ai_preferences_versioned = ai_preferences & 0x80 != 0;
    let ai = AiProfile {
        user: id,
        provider_policy: match input[at + 156] & 0x7f {
            1 => AiProviderPolicy::LocalOnly,
            2 => AiProviderPolicy::PreferLocal,
            3 => AiProviderPolicy::AskBeforeRemote,
            4 => AiProviderPolicy::RemoteAllowed,
            _ => return Err(IdentityError::CorruptState),
        },
        remote_processing: ai_preferences & 1 != 0,
        chat_enabled: !ai_preferences_versioned || ai_preferences & 2 != 0,
        speech_output_enabled: ai_preferences & 0x40 == 0,
        chat_model_index: if ai_preferences_versioned {
            match (ai_preferences >> 2) & 0x0f {
                0..=4 => (ai_preferences >> 2) & 0x0f,
                6 => 5,
                7 => 6,
                _ => 3, // Former Hermes index 5 and unknown selections use Hermes.
            }
        } else {
            3
        },
    };
    let voice_preferences = input[at + 159]&0x7f;
    let voice_was_uninitialized = voice_preferences == 0;
    let voice = VoiceProfile {
        user: id,
        output_voice: match (voice_preferences >> 4) & 7 {
            value @ 0..=4 => value,
            _ => return Err(IdentityError::CorruptState),
        },
        enabled: voice_was_uninitialized || input[at + 158] & 1 != 0,
        activation: match voice_preferences & 0x03 {
            0 => VoiceActivation::Continuous,
            1 => VoiceActivation::Disabled,
            2 => VoiceActivation::PushToTalk,
            3 => VoiceActivation::Continuous,
            _ => VoiceActivation::Disabled,
        },
        interrupt_word: None, // Custom words are restored from the authenticated JSON profile.
        wake_word: match (voice_preferences >> 2) & 3 {
            0 | 1 => WakeWord::Infinity,
            2 => WakeWord::Computer,
            _ => return Err(IdentityError::CorruptState),
        },
    };
    Ok((user, profile, ai, voice))
}

// ------------------------=
// FUNC: credential_offset
// DESC: Preserves legacy credential offsets and stores additional account keys in the version-six extension.
// ------------------=
fn credential_offset(index: usize) -> usize {
    if index < LEGACY_MAX_CREDENTIALS { 1440 + index * 120 }
    else { EXTRA_CREDENTIALS_OFFSET + (index - LEGACY_MAX_CREDENTIALS) * 120 }
}

// ------------------------=
// FUNC: write_credential
// DESC: Writes credential metadata and verifier without any plaintext secret.
// ------------------=
fn write_credential(out: &mut [u8], at: usize, value: Credential) {
    out[at] = 1;
    out[at + 1] = value.descriptor.kind as u8;
    out[at + 2] = value.descriptor.state as u8;
    write_id(out, at + 4, value.descriptor.id);
    write_id(out, at + 20, value.descriptor.owner);
    put64(out, at + 36, value.descriptor.created);
    put64(out, at + 44, value.descriptor.last_used);
    out[at + 52..at + 68].copy_from_slice(&value.salt);
    out[at + 68..at + 100].copy_from_slice(&value.verifier);
    put32(out, at + 100, value.iterations)
}

// ------------------------=
// FUNC: read_credential
// DESC: Reads and validates a credential verifier record.
// ------------------=
fn read_credential(input: &[u8], at: usize) -> Result<Credential, IdentityError> {
    let mut salt = [0u8; 16];
    salt.copy_from_slice(&input[at + 52..at + 68]);
    let mut verifier = [0u8; 32];
    verifier.copy_from_slice(&input[at + 68..at + 100]);
    let iterations = get32(input, at + 100);
    let kind = match input[at + 1] {
        1 => CredentialType::Password,
        2 => CredentialType::Pin,
        7 => CredentialType::SshEd25519,
        _ => return Err(IdentityError::CorruptState),
    };
    let state = match input[at + 2] {
        1 => CredentialState::Active,
        2 => CredentialState::Revoked,
        _ => return Err(IdentityError::CorruptState),
    };
    if kind == CredentialType::SshEd25519 {
        if iterations != 0 || salt != [0; 16] { return Err(IdentityError::CorruptState); }
        if state == CredentialState::Active {
            let key = ed25519_dalek::VerifyingKey::from_bytes(&verifier)
                .map_err(|_| IdentityError::CorruptState)?;
            if key.is_weak() { return Err(IdentityError::CorruptState); }
        } else if verifier != [0; 32] { return Err(IdentityError::CorruptState); }
    } else if iterations < 1000 {
        return Err(IdentityError::CorruptState);
    }
    Ok(Credential {
        descriptor: CredentialDescriptor {
            id: read_id(input, at + 4),
            owner: read_id(input, at + 20),
            kind,
            state,
            created: get64(input, at + 36),
            last_used: get64(input, at + 44),
        },
        salt,
        verifier,
        iterations,
        failures: 0,
        retry_after: 0,
    })
}

// ------------------------=
// FUNC: onboarding_from
// DESC: Validates the persisted first-boot lifecycle value.
// ------------------=
fn onboarding_from(value: u8) -> Result<OnboardingState, IdentityError> {
    match value {
        1 => Ok(OnboardingState::Required),
        2 => Ok(OnboardingState::InProgress),
        3 => Ok(OnboardingState::Complete),
        4 => Ok(OnboardingState::RecoveryRequired),
        _ => Err(IdentityError::CorruptState),
    }
}
