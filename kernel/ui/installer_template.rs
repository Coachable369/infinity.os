//! Bounded parser for installer layouts authored by InfinityOS Installer Studio.

use super::bitmap::RuntimeBitmap;

const MAGIC: &[u8; 4] = b"IUIT";
const FORMAT_VERSION: u16 = 12;
#[path = "desktop_menu.rs"]
pub mod navigation;
const MAX_SCREEN_COUNT: u16 = 32;
const MAX_ASSET_COUNT: u16 = 128;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallerTemplateRole {
    Masthead = 1,
    Console = 2,
    Content = 3,
    Title = 4,
    Body = 5,
    Image = 6,
    BackButton = 7,
    PrimaryButton = 8,
    Footer = 9,
    Input = 10,
    SectionLabel = 11,
    DateField = 12,
    TimeField = 13,
    TimeZoneSelector = 14,
    OffsetBadge = 15,
    TimeZoneMap = 16,
    Metadata = 17,
    ProgressSegment = 18,
    ProgressBar = 19,
    ProgressHero = 20,
    LiveDetails = 21,
    SettingsNavigationItem = 22,
    SettingsNavigationIcon = 23,
    SettingsArtwork = 24,
    SettingsNavigationLabel = 25,
    SettingsTab = 26,
    SettingsSummaryCard = 27,
    SettingsMainCard = 28,
    SettingsSidebarCard = 29,
    SettingsRowLabel = 30,
    SettingsRowValue = 31,
    SettingsDisclosure = 32,
    SettingsRowAction = 33,
    SettingsSummaryDescription = 34,
    SettingsDetailDescription = 35,
    SettingsDetailSurface = 36,
    SettingsSliderTrack = 37,
    SettingsSliderThumb = 38,
    SceneBackground = 39,
    LoginAccount = 40,
    LoginSecurityKey = 41,
    LoginAddUser = 42,
    LoginRecovery = 43,
    LoginOptions = 44,
    LoginShutdown = 45,
    LoginRestart = 46,
    LoginNetwork = 47,
    LoginAccessibility = 48,
    DesktopBrand = 49,
    DesktopHelp = 50,
    DesktopPrivacy = 51,
    DesktopClock = 52,
    DesktopVolume = 53,
    DesktopNetwork = 54,
    DesktopBluetooth = 55,
    DesktopBattery = 56,
    DesktopDevices = 57,
    DesktopSearch = 58,
    DesktopSettings = 59,
    DesktopMachine = 60,
    DesktopGeneration = 61,
    DesktopRuntime = 62,
    DesktopStorage = 63,
    DesktopInput = 64,
    DesktopVoice = 65,
    DesktopModel = 66,
    DesktopTimeline = 67,
    DesktopComposer = 68,
    DesktopSend = 69,
    DesktopMinimize = 70,
    DesktopClose = 71,
    DesktopDock = 72,
    DockLauncher = 73,
    DockFiles = 74,
    DockSettings = 75,
    DockAbout = 76,
    DockVoice = 77,
    DockSearch = 78,
    DockWidgets = 79,
    DockTrash = 80,
    LauncherSurface = 81,
    LauncherSearch = 82,
    LauncherClose = 83,
    LauncherGrid = 84,
    LauncherCategories = 85,
    LauncherScrollbar = 86,
}

// ------------------------=
// FUNC: settings_row_child_role
// DESC: Identifies elements whose normalized coordinates belong to a native Settings row rather than the global artboard.
// ------------------=
pub const fn settings_row_child_role(role: u8) -> bool {
    role >= InstallerTemplateRole::SettingsRowAction as u8
        && role <= InstallerTemplateRole::SettingsSliderThumb as u8
}

// ------------------------=
// FUNC: settings_basic_row_count
// DESC: Returns the trusted row count for sections sharing the native basic Settings painter.
// ------------------=
pub const fn settings_basic_row_count(section: usize) -> usize {
    match section { 0 | 2 | 4 | 5 | 9 => 5, 3 | 10 => 8, _ => 0 }
}

// ------------------------=
// FUNC: settings_timeout_slider_row
// DESC: Identifies the existing Privacy inactivity timeout binding without deriving authority from authored text.
// ------------------=
pub const fn settings_timeout_slider_row(section: usize, row: usize) -> bool {
    section == 4 && row == 3
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsAction {
    RenameMachine,
    CyclePolicy,
    ToggleChat,
    CycleModel,
    ToggleMicrophone,
    CycleWakeWord,
    ToggleSpeech,
    CycleOutputVoice,
}

impl SettingsAction {
    // ------------------------=
    // FUNC: caption
    // DESC: Returns the trusted native caption for a Settings action and its current service state.
    // ------------------=
    pub const fn caption(
        self,
        chat_enabled: bool,
        voice_enabled: bool,
        speech_enabled: bool,
    ) -> &'static [u8] {
        match self {
            Self::RenameMachine => b"EDIT NAME",
            Self::CyclePolicy => b"CHANGE POLICY",
            Self::ToggleChat => if chat_enabled { b"DISABLE CHAT" } else { b"ENABLE CHAT" },
            Self::CycleModel => b"NEXT MODEL",
            Self::ToggleMicrophone => if voice_enabled { b"RESTRICT" } else { b"GRANT" },
            Self::CycleWakeWord => b"NEXT WAKE WORD",
            Self::CycleOutputVoice => b"NEXT VOICE",
            Self::ToggleSpeech => if speech_enabled { b"MUTE REPLIES" } else { b"SPEAK REPLIES" },
        }
    }
}

// ------------------------=
// FUNC: settings_action_for_row
// DESC: Resolves only the OS-supported Settings row actions, using zero-based section and Metadata ordinals.
// ------------------=
pub const fn settings_action_for_row(section: usize, row: usize) -> Option<SettingsAction> {
    match (section, row) {
        (0, 0) => Some(SettingsAction::RenameMachine),
        (3, 0) => Some(SettingsAction::CyclePolicy),
        (3, 1) => Some(SettingsAction::ToggleChat),
        (3, 2) => Some(SettingsAction::CycleModel),
        (3, 4) | (4, 1) => Some(SettingsAction::ToggleMicrophone),
        (3, 5) => Some(SettingsAction::CycleWakeWord),
        (3, 6) => Some(SettingsAction::ToggleSpeech),
        (3, 7) => Some(SettingsAction::CycleOutputVoice),
        _ => None,
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum SettingsRowInteraction { Details, Edit, Toggle, Cycle, Select }
// ------------------------=
// FUNC: settings_row_interaction
// DESC: Defines shared first-click semantics; complex forms and observed status remain inspectable rather than mutating implicitly.
// ------------------=
pub const fn settings_row_interaction(section:usize,row:usize)->SettingsRowInteraction {
    use SettingsRowInteraction::*;
    match (section,row) {
        (0,0)=>Edit,
        (1,0..=1)|(3,0|2|5|7)|(5,0)|(10,0..=3|5|6)=>Cycle,
        (3,1|4|6)|(4,1|4)|(10,4)=>Toggle,
        (8,5..=7)=>Select,
        _=>Details,
    }
}

// ------------------------=
// FUNC: template_image_uses_aspect_fill
// DESC: Keeps scene-filling wallpaper and map roles edge-to-edge while ordinary artwork remains wholly visible.
// ------------------=
pub const fn template_image_uses_aspect_fill(role: u8) -> bool {
    role == InstallerTemplateRole::Masthead as u8
        || role == InstallerTemplateRole::SceneBackground as u8
        || role == InstallerTemplateRole::TimeZoneMap as u8
}

// ------------------------=
// FUNC: installer_live_details
// DESC: Collects bounded runtime rows for the authored details layer, excluding the separate screen heading.
// ------------------=
pub fn installer_live_details(
    lines: &[[u8; 96]; 6],
    lengths: &[usize; 6],
    line_count: usize,
    prompt: &[u8],
    command: &[u8],
) -> ([u8; 768], usize) {
    let mut text = [0u8; 768];
    let mut length = 0usize;
    let start = if line_count > 1 { 1 } else { 0 };
    for row in start..line_count.min(6) {
        if length > 0 {
            text[length] = b'\n';
            length += 1;
        }
        let count = lengths[row].min(96);
        text[length..length + count].copy_from_slice(&lines[row][..count]);
        length += count;
    }
    if !prompt.is_empty() {
        if length > 0 {
            text[length] = b'\n';
            length += 1;
        }
        for bytes in [prompt, command] {
            let count = bytes.len().min(text.len() - length);
            text[length..length + count].copy_from_slice(&bytes[..count]);
            length += count;
        }
    }
    (text, length)
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallerTemplateVariable {
    None = 0,
    MachineNodeName = 1,
    ProfileName = 2,
    DisplayName = 3,
    Password = 4,
    FacialProfileName = 5,
}

// ------------------------=
// FUNC: login_action
// DESC: Maps authored login controls to the existing bounded authentication actions, never to executable text.
// ------------------=
pub fn login_action(element: &InstallerTemplateElement<'_>) -> Option<usize> {
    if element.hidden || element.opacity == 0 { return None; }
    if element.role == InstallerTemplateRole::Input as u8 { return Some(1); }
    if element.role == InstallerTemplateRole::PrimaryButton as u8 { return Some(2); }
    if element.kind != 5 { return None; }
    match element.role {
        40 => Some(0),
        41..=48 => Some(usize::from(element.role - 38)),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstallerTemplateRect {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstallerTemplateElement<'a> {
    pub id: [u8; 16],
    pub code_identifier: &'a [u8],
    pub kind: u8,
    pub role: u8,
    pub input_variable: u8,
    pub locked: bool,
    pub hidden: bool,
    pub z_index: i16,
    pub frame: InstallerTemplateRect,
    pub fill: [u8; 4],
    pub border: [u8; 4],
    pub opacity: u8,
    pub corner_radius: u8,
    pub surface_material: u8,
    pub corner_style: u8,
    pub font_size: u16,
    pub name: &'a [u8],
    pub text: &'a [u8],
    pub image_asset: &'a [u8],
    pub crop: [u8; 4],
    pub image_fit: u8,
    pub parent_id: [u8; 16],
    pub caption_mode: u8,
    pub caption_color: [u8; 4],
    pub font_family: u8,
    pub text_sharpness: u8,
    pub text_glow: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallerTemplateError {
    Truncated,
    InvalidHeader,
    InvalidVersion,
    InvalidScreenSet,
    InvalidElement,
    InvalidNavigation,
    TrailingData,
}

#[derive(Clone, Copy)]
pub struct InstallerTemplate<'a> {
    data: &'a [u8],
    pub version: u16,
    screen_count: u16,
    asset_count: u16,
    assets_offset: usize,
    navigation_offset: usize,
}

impl<'a> InstallerTemplate<'a> {
    // ------------------------=
    // FUNC: parse
    // DESC: Validates a complete bounded installer template before it can affect runtime UI.
    // ------------------=
    pub fn parse(data: &'a [u8]) -> Result<Self, InstallerTemplateError> {
        Self::parse_profile(data, true, false, false, false)
    }

    // ------------------------=
    // FUNC: parse_settings
    // DESC: Validates a System Settings design without imposing installer navigation controls.
    // ------------------=
    pub fn parse_settings(data: &'a [u8]) -> Result<Self, InstallerTemplateError> {
        Self::parse_profile(data, false, false, false, false)
    }

    // ------------------------=
    // FUNC: parse_boot
    // DESC: Validates two independently authored loading scenes without installer navigation or Settings bindings.
    // ------------------=
    pub fn parse_boot(data: &'a [u8]) -> Result<Self, InstallerTemplateError> {
        Self::parse_profile(data, false, true, false, false)
    }

    // ------------------------=
    // FUNC: parse_login
    // DESC: Validates a single authentication scene retaining visible credential and sign-in controls.
    // ------------------=
    pub fn parse_login(data: &'a [u8]) -> Result<Self, InstallerTemplateError> {
        Self::parse_profile(data, false, false, true, false)
    }

    // ------------------------=
    // FUNC: parse_desktop
    // DESC: Validates desktop chrome without granting actions to decorative or authored text layers.
    // ------------------=
    pub fn parse_desktop(data: &'a [u8]) -> Result<Self, InstallerTemplateError> {
        Self::parse_profile(data, false, false, false, true)
    }

    // ------------------------=
    // FUNC: parse_profile
    // DESC: Parses the shared IUIT format against installer or logged-in Settings structural requirements.
    // ------------------=
    fn parse_profile(
        data: &'a [u8],
        requires_navigation: bool,
        boot: bool,
        login: bool,
        desktop: bool,
    ) -> Result<Self, InstallerTemplateError> {
        let mut reader = Reader::new(data);
        if reader.take(4)? != MAGIC {
            return Err(InstallerTemplateError::InvalidHeader);
        }
        let version = reader.u16()?;
        if version != 15 && version != 14 && version != 13 && version != FORMAT_VERSION && version != 11 && version != 10 && version != 9 && version != 8 && version != 7 && version != 6 {
            return Err(InstallerTemplateError::InvalidVersion);
        }
        let screen_count = reader.u16()?;
        if screen_count == 0 || screen_count > MAX_SCREEN_COUNT {
            return Err(InstallerTemplateError::InvalidScreenSet);
        }
        if (boot && screen_count != 2) || (login && screen_count != 1) || (desktop && screen_count < 3)
            || (!desktop && !login && !boot && !requires_navigation && screen_count != 11) {
            return Err(InstallerTemplateError::InvalidScreenSet);
        }

        let mut seen_screens = 0u32;
        for _ in 0..screen_count {
            let screen = reader.u8()?;
            if screen == 0 || screen as u16 > screen_count {
                return Err(InstallerTemplateError::InvalidScreenSet);
            }
            let screen_bit = 1u32 << (screen - 1);
            if seen_screens & screen_bit != 0 {
                return Err(InstallerTemplateError::InvalidScreenSet);
            }
            seen_screens |= screen_bit;

            let screen_title = reader.short_string()?;
            if screen_title.is_empty() || core::str::from_utf8(screen_title).is_err() {
                return Err(InstallerTemplateError::InvalidScreenSet);
            }
            let count = reader.u16()?;
            let elements_start = reader;
            let mut back_count = 0u8;
            let mut primary_count = 0u8;
            let mut boot_progress_count = 0u8;
            let mut console_count = 0u8;
            let mut input_count = 0u8;
            let mut details_count = 0u8;
            let mut content_count = 0u8;
            let mut title_count = 0u8;
            let mut body_count = 0u8;
            let mut section_count = 0u8;
            let mut row_count = 0u8;
            let mut settings_navigation_count = 0u8;
            let mut settings_icon_count = 0u8;
            let mut settings_artwork_count = 0u8;
            let mut settings_label_count = 0u8;
            let mut settings_tab_count = 0u8;
            let mut settings_summary_count = 0u8;
            let mut settings_main_count = 0u8;
            let mut settings_sidebar_count = 0u8;
            let mut settings_row_label_count = 0u8;
            let mut settings_row_value_count = 0u8;
            let mut settings_disclosure_count = 0u8;
            let mut desktop_roles=0u64;
            for _ in 0..count {
                let element = reader.element()?;
                if (40..=48).contains(&element.role) && (!login || element.kind != 5)
                    || (element.role >= 49 && !desktop) {
                    return Err(InstallerTemplateError::InvalidElement);
                }
                if desktop && element.role>=49 {
                    let valid=match screen {1=>(49..=59).contains(&element.role),2=>(60..=64).contains(&element.role),3=>(65..=71).contains(&element.role),_=>(72..=86).contains(&element.role)};
                    let bit=1u64<<(element.role-49);
                    if !valid||desktop_roles&bit!=0 {return Err(InstallerTemplateError::InvalidElement);}
                    desktop_roles|=bit;
                }
                if boot && element.role == InstallerTemplateRole::ProgressBar as u8 && element.kind == 6 {
                    boot_progress_count = boot_progress_count.saturating_add(1);
                }
                if !element_is_bounded(element.frame) {
                    return Err(InstallerTemplateError::InvalidElement);
                }
                if requires_navigation && settings_row_child_role(element.role) {
                    return Err(InstallerTemplateError::InvalidElement);
                }
                if element.role == InstallerTemplateRole::Console as u8 || (desktop && matches!(element.role, 72 | 81)) {
                    console_count = console_count.saturating_add(1);
                }
                if element.role == InstallerTemplateRole::Content as u8 {
                    content_count = content_count.saturating_add(1);
                }
                if element.role == InstallerTemplateRole::Title as u8 {
                    title_count = title_count.saturating_add(1);
                }
                if element.role == InstallerTemplateRole::Body as u8 {
                    body_count = body_count.saturating_add(1);
                }
                if element.role == InstallerTemplateRole::SectionLabel as u8 {
                    section_count = section_count.saturating_add(1);
                }
                if element.role == InstallerTemplateRole::Metadata as u8 {
                    row_count = row_count.saturating_add(1);
                }
                if element.role == InstallerTemplateRole::SettingsNavigationItem as u8 {
                    settings_navigation_count = settings_navigation_count.saturating_add(1);
                }
                if element.role == InstallerTemplateRole::SettingsNavigationIcon as u8 {
                    settings_icon_count = settings_icon_count.saturating_add(1);
                }
                if element.role == InstallerTemplateRole::SettingsArtwork as u8 {
                    settings_artwork_count = settings_artwork_count.saturating_add(1);
                }
                if element.role == InstallerTemplateRole::SettingsNavigationLabel as u8 {
                    settings_label_count = settings_label_count.saturating_add(1);
                }
                if element.role == InstallerTemplateRole::SettingsTab as u8 {
                    settings_tab_count = settings_tab_count.saturating_add(1);
                }
                if element.role == InstallerTemplateRole::SettingsSummaryCard as u8 {
                    settings_summary_count = settings_summary_count.saturating_add(1);
                }
                if element.role == InstallerTemplateRole::SettingsMainCard as u8 {
                    settings_main_count = settings_main_count.saturating_add(1);
                }
                if element.role == InstallerTemplateRole::SettingsSidebarCard as u8 {
                    settings_sidebar_count = settings_sidebar_count.saturating_add(1);
                }
                if element.role == InstallerTemplateRole::SettingsRowLabel as u8 {
                    settings_row_label_count = settings_row_label_count.saturating_add(1);
                }
                if element.role == InstallerTemplateRole::SettingsRowValue as u8 {
                    settings_row_value_count = settings_row_value_count.saturating_add(1);
                }
                if element.role == InstallerTemplateRole::SettingsDisclosure as u8 {
                    settings_disclosure_count = settings_disclosure_count.saturating_add(1);
                }
                if element.role == InstallerTemplateRole::Input as u8 && !element.hidden {
                    if login && (element.input_variable != 4 || element.opacity == 0) {
                        return Err(InstallerTemplateError::InvalidNavigation);
                    }
                    input_count = input_count.saturating_add(1);
                }
                if element.role == InstallerTemplateRole::LiveDetails as u8 {
                    details_count = details_count.saturating_add(1);
                }
                if element.role == InstallerTemplateRole::BackButton as u8 {
                    back_count = back_count.saturating_add(1);
                    if !functional_button(&element) {
                        return Err(InstallerTemplateError::InvalidNavigation);
                    }
                }
                if element.role == InstallerTemplateRole::PrimaryButton as u8 {
                    primary_count = primary_count.saturating_add(1);
                    if !functional_button(&element) {
                        return Err(InstallerTemplateError::InvalidNavigation);
                    }
                }
            }
            let invalid_installer = requires_navigation
                && (back_count != 1 || primary_count != 1 || console_count == 0);
            let expected_settings_rows = if requires_navigation || boot || login || desktop {
                0
            } else {
                [5u8, 8, 5, 8, 5, 5, 6, 6, 8, 5, 8][screen.saturating_sub(1) as usize]
            };
            let invalid_settings = !desktop && !login && !boot && !requires_navigation
                && (console_count != 1
                    || content_count != 1
                    || title_count == 0
                    || body_count == 0
                    || section_count != 1
                    || (row_count != expected_settings_rows && !(screen == 4 && row_count == 7))
                    || settings_navigation_count != 11
                    || (if version >= 10 { settings_icon_count > 11 } else { settings_icon_count != 11 })
                    || settings_label_count != 11
                    || settings_artwork_count > 1
                    || (screen == 7
                        && (settings_tab_count != 7
                            || settings_summary_count != 1
                            || settings_main_count != 1
                            || settings_sidebar_count != 1))
                    || (screen == 8
                        && (settings_tab_count != 5
                            || settings_summary_count != 1
                            || settings_main_count != 1
                            || settings_sidebar_count != 1))
                    || (![7, 8].contains(&screen)
                        && (settings_tab_count != 0
                            || settings_summary_count != 0
                            || settings_main_count != 0
                            || settings_sidebar_count != 0)));
            let invalid_settings_rows = !desktop && !login && !boot && !requires_navigation
                && ![7, 8].contains(&screen)
                && (settings_row_label_count != row_count
                    || settings_row_value_count != row_count
                    || settings_disclosure_count != row_count);
            if invalid_installer
                || (desktop && console_count != 1)
                || (login && (input_count != 1 || primary_count != 1))
                || (boot && boot_progress_count != 1)
                || invalid_settings
                || invalid_settings_rows
                || input_count > 1
                || details_count > 1
            {
                return Err(InstallerTemplateError::InvalidNavigation);
            }
            if !desktop && !login && !boot && !requires_navigation && version >= 8 {
                validate_settings_actions(elements_start, count, screen as usize - 1)?;
            }
            if !desktop && !login && !boot && !requires_navigation && version >= 9 {
                validate_settings_row_children(elements_start, count, screen as usize - 1)?;
            }
        }
        let expected_screens = if screen_count == MAX_SCREEN_COUNT {
            u32::MAX
        } else {
            (1u32 << screen_count) - 1
        };
        if seen_screens != expected_screens {
            return Err(InstallerTemplateError::InvalidScreenSet);
        }
        let asset_count = reader.u16()?;
        if asset_count > MAX_ASSET_COUNT {
            return Err(InstallerTemplateError::InvalidElement);
        }
        let assets_offset = reader.offset;
        for _ in 0..asset_count {
            let name = reader.short_string()?;
            let bytes = reader.long_bytes()?;
            if name.is_empty()
                || core::str::from_utf8(name).is_err()
                || RuntimeBitmap::parse(bytes).is_none()
            {
                return Err(InstallerTemplateError::InvalidElement);
            }
        }
        let navigation_offset=reader.offset;
        if version==13 || version==15 {
            if !desktop || navigation::Menu::parse(&data[navigation_offset..],screen_count).is_none(){return Err(InstallerTemplateError::InvalidElement);}
            reader.offset=data.len();
        }
        if !reader.is_at_end() {
            return Err(InstallerTemplateError::TrailingData);
        }
        Ok(Self {
            version,
            data,
            screen_count,
            asset_count,
            assets_offset,
            navigation_offset,
        })
    }

    // ------------------------=
    // FUNC: navigation
    // DESC: Returns only the validated optional desktop menu extension, preserving v6-v12 compatibility.
    // ------------------=
    pub fn navigation(&self)->Option<navigation::Menu<'a>> {
        if self.version!=13 && self.version!=15{return None;}navigation::Menu::parse(&self.data[self.navigation_offset..],self.screen_count)
    }

    // ------------------------=
    // FUNC: screen_title
    // DESC: Resolves an authored scene title without relying on editable layer labels.
    // ------------------=
    pub fn screen_title(&self,target:u8)->Option<&'a[u8]> {
        let mut reader=Reader::new(self.data);reader.offset=8;
        for _ in 0..self.screen_count {let id=reader.u8().ok()?;let title=reader.short_string().ok()?;let count=reader.u16().ok()?;
            if id==target{return Some(title);}for _ in 0..count{reader.element().ok()?;}
        }None
    }

    // ------------------------=
    // FUNC: screen_count
    // DESC: Reports the validated number of saved installer screens.
    // ------------------=
    pub const fn screen_count(&self) -> u16 {
        self.screen_count
    }

    // ------------------------=
    // FUNC: asset
    // DESC: Returns a packaged image by its editor-visible asset path.
    // ------------------=
    pub fn asset(&self, target_name: &[u8]) -> Option<&'a [u8]> {
        if target_name.is_empty() { return None; }
        let mut reader = Reader::new(self.data);
        reader.offset = self.assets_offset;
        for _ in 0..self.asset_count {
            let name = reader.short_string().ok()?;
            let bytes = reader.long_bytes().ok()?;
            if name == target_name {
                return Some(bytes);
            }
        }
        None
    }

    // ------------------------=
    // FUNC: element
    // DESC: Finds a role in one validated screen without allocation.
    // ------------------=
    pub fn element(
        &self,
        target_screen: u8,
        target_role: InstallerTemplateRole,
    ) -> Option<InstallerTemplateElement<'a>> {
        let mut reader = Reader::new(self.data);
        reader.take(8).ok()?;
        for _ in 0..self.screen_count {
            let screen = reader.u8().ok()?;
            reader.short_string().ok()?;
            let count = reader.u16().ok()?;
            for _ in 0..count {
                let element = reader.element().ok()?;
                if screen == target_screen && element.role == target_role as u8 {
                    return Some(element);
                }
            }
        }
        None
    }

    // ------------------------=
    // FUNC: element_by_identifier
    // DESC: Resolves one screen element through its authored application binding identifier.
    // ------------------=
    pub fn element_by_identifier(
        &self,
        target_screen: u8,
        target_identifier: &[u8],
    ) -> Option<InstallerTemplateElement<'a>> {
        let mut reader = Reader::new(self.data);
        reader.take(8).ok()?;
        for _ in 0..self.screen_count {
            let screen = reader.u8().ok()?;
            reader.short_string().ok()?;
            let count = reader.u16().ok()?;
            for _ in 0..count {
                let element = reader.element().ok()?;
                if screen == target_screen && element.code_identifier == target_identifier {
                    return Some(element);
                }
            }
        }
        None
    }

    // ------------------------=
    // FUNC: element_count
    // DESC: Reports the number of saved layers in one validated screen.
    // ------------------=
    pub fn element_count(&self, target_screen: u8) -> Option<u16> {
        let mut reader = Reader::new(self.data);
        reader.take(8).ok()?;
        for _ in 0..self.screen_count {
            let screen = reader.u8().ok()?;
            reader.short_string().ok()?;
            let count = reader.u16().ok()?;
            if screen == target_screen {
                return Some(count);
            }
            for _ in 0..count {
                reader.element().ok()?;
            }
        }
        None
    }

    // ------------------------=
    // FUNC: elements
    // DESC: Streams a scene's saved layers in document order with one forward read for native hit testing.
    // ------------------=
    pub fn elements(&self, scene:u8)->Option<impl Iterator<Item=InstallerTemplateElement<'a>> + Clone + 'a> {
        let mut reader=Reader::new(self.data);
        reader.take(8).ok()?;
        for _ in 0..self.screen_count {
            let id=reader.u8().ok()?;
            reader.short_string().ok()?;
            let count=reader.u16().ok()?;
            if id==scene {return Some((0..count).map_while(move |_|reader.element().ok()));}
            for _ in 0..count {reader.element().ok()?;}
        }
        None
    }

    // ------------------------=
    // FUNC: paint_order
    // DESC: Streams ordered screens directly and selects successive sort keys for older unordered documents.
    // ------------------=
    pub fn paint_order(&self, scene:u8)->Option<impl Iterator<Item=InstallerTemplateElement<'a>> + 'a> {
        let mut elements = self.elements(scene)?;
        let key = |e: &InstallerTemplateElement<'_>| (e.z_index, e.id);
        let ordered = elements.clone().map(|e| key(&e)).is_sorted();
        let mut previous = None;
        Some(core::iter::from_fn(move || {
            if ordered { return elements.next(); }
            let next = elements.clone().filter(|e| previous.is_none_or(|p| key(e) > p)).min_by_key(key)?;
            previous = Some(key(&next));
            Some(next)
        }))
    }

    // ------------------------=
    // FUNC: element_at
    // DESC: Returns one saved screen layer by document order without allocation.
    // ------------------=
    pub fn element_at(
        &self,
        target_screen: u8,
        target_index: u16,
    ) -> Option<InstallerTemplateElement<'a>> {
        let mut reader = Reader::new(self.data);
        reader.take(8).ok()?;
        for _ in 0..self.screen_count {
            let screen = reader.u8().ok()?;
            reader.short_string().ok()?;
            let count = reader.u16().ok()?;
            for index in 0..count {
                let element = reader.element().ok()?;
                if screen == target_screen && index == target_index {
                    return Some(element);
                }
            }
        }
        None
    }

    // ------------------------=
    // FUNC: layer_at
    // DESC: Returns a screen layer in the same z-index and UUID order used by the visual editor.
    // ------------------=
    pub fn layer_at(
        &self,
        target_screen: u8,
        target_layer: u16,
    ) -> Option<InstallerTemplateElement<'a>> {
        let mut reader=Reader::new(self.data);
        reader.take(8).ok()?;
        let mut found=None;
        for _ in 0..self.screen_count {
            let screen=reader.u8().ok()?;
            reader.short_string().ok()?;
            let count=reader.u16().ok()?;
            if screen==target_screen {found=Some((reader,count));break;}
            for _ in 0..count {reader.element().ok()?;}
        }
        let (start,count)=found?;
        if target_layer >= count {
            return None;
        }
        let mut candidates=start;
        for _ in 0..count {
            let candidate = candidates.element().ok()?;
            let mut earlier = 0u16;
            let mut comparisons=start;
            for _ in 0..count {
                let comparison = comparisons.element().ok()?;
                if comparison.z_index < candidate.z_index
                    || (comparison.z_index == candidate.z_index && comparison.id < candidate.id)
                {
                    earlier = earlier.saturating_add(1);
                }
            }
            if earlier == target_layer {
                return Some(candidate);
            }
        }
        None
    }
}

#[derive(Clone,Copy)]
struct Reader<'a> {
    data: &'a [u8],
    offset: usize,
    version: u16,
}

impl<'a> Reader<'a> {
    // ------------------------=
    // FUNC: new
    // DESC: Creates a bounded cursor over immutable runtime template bytes.
    // ------------------=
    const fn new(data: &'a [u8]) -> Self {
        let version = if data.len() >= 6 { u16::from_le_bytes([data[4],data[5]]) } else { 0 };
        Self { data, offset: 0, version }
    }

    // ------------------------=
    // FUNC: is_at_end
    // DESC: Reports whether the parser consumed the full template.
    // ------------------=
    fn is_at_end(&self) -> bool {
        self.offset == self.data.len()
    }

    // ------------------------=
    // FUNC: take
    // DESC: Returns the next bounded byte slice and advances the cursor.
    // ------------------=
    fn take(&mut self, count: usize) -> Result<&'a [u8], InstallerTemplateError> {
        let end = self
            .offset
            .checked_add(count)
            .ok_or(InstallerTemplateError::Truncated)?;
        if end > self.data.len() {
            return Err(InstallerTemplateError::Truncated);
        }
        let value = &self.data[self.offset..end];
        self.offset = end;
        Ok(value)
    }

    // ------------------------=
    // FUNC: u8
    // DESC: Reads one unsigned byte from the template.
    // ------------------=
    fn u8(&mut self) -> Result<u8, InstallerTemplateError> {
        Ok(self.take(1)?[0])
    }

    // ------------------------=
    // FUNC: u16
    // DESC: Reads one little-endian unsigned 16-bit value.
    // ------------------=
    fn u16(&mut self) -> Result<u16, InstallerTemplateError> {
        let value = self.take(2)?;
        Ok(u16::from_le_bytes([value[0], value[1]]))
    }

    // ------------------------=
    // FUNC: u32
    // DESC: Reads one little-endian unsigned 32-bit value.
    // ------------------=
    fn u32(&mut self) -> Result<u32, InstallerTemplateError> {
        let value = self.take(4)?;
        Ok(u32::from_le_bytes([value[0], value[1], value[2], value[3]]))
    }

    // ------------------------=
    // FUNC: i16
    // DESC: Reads one little-endian signed 16-bit value.
    // ------------------=
    fn i16(&mut self) -> Result<i16, InstallerTemplateError> {
        Ok(i16::from_le_bytes(self.u16()?.to_le_bytes()))
    }

    // ------------------------=
    // FUNC: color
    // DESC: Reads one runtime RGBA token.
    // ------------------=
    fn color(&mut self) -> Result<[u8; 4], InstallerTemplateError> {
        let value = self.take(4)?;
        Ok([value[0], value[1], value[2], value[3]])
    }

    // ------------------------=
    // FUNC: short_string
    // DESC: Reads a one-byte length-prefixed string slice.
    // ------------------=
    fn short_string(&mut self) -> Result<&'a [u8], InstallerTemplateError> {
        let count = self.u8()? as usize;
        self.take(count)
    }

    // ------------------------=
    // FUNC: long_string
    // DESC: Reads a two-byte length-prefixed string slice.
    // ------------------=
    fn long_string(&mut self) -> Result<&'a [u8], InstallerTemplateError> {
        let count = self.u16()? as usize;
        self.take(count)
    }

    // ------------------------=
    // FUNC: long_bytes
    // DESC: Reads a four-byte length-prefixed binary asset.
    // ------------------=
    fn long_bytes(&mut self) -> Result<&'a [u8], InstallerTemplateError> {
        let count = self.u32()? as usize;
        self.take(count)
    }

    // ------------------------=
    // FUNC: element
    // DESC: Decodes one bounded element record from the runtime template.
    // ------------------=
    fn element(&mut self) -> Result<InstallerTemplateElement<'a>, InstallerTemplateError> {
        let id_bytes = self.take(16)?;
        let mut id = [0u8; 16];
        id.copy_from_slice(id_bytes);
        let code_identifier = self.short_string()?;
        let kind = self.u8()?;
        let role = self.u8()?;
        let input_variable = self.u8()?;
        let flags = self.u8()?;
        if !(1..=6).contains(&kind)
            || role > InstallerTemplateRole::LauncherScrollbar as u8
            || (role == InstallerTemplateRole::SceneBackground as u8 && (kind != 2 || self.version < 10))
            || input_variable > InstallerTemplateVariable::FacialProfileName as u8
            || (kind == 6 && role != InstallerTemplateRole::ProgressBar as u8)
            || (role == InstallerTemplateRole::ProgressBar as u8 && kind != 6)
            || (role == InstallerTemplateRole::ProgressHero as u8 && kind != 2)
            || (role == InstallerTemplateRole::LiveDetails as u8 && kind != 3)
            || (role == InstallerTemplateRole::SettingsNavigationItem as u8 && kind != 1)
            || (role == InstallerTemplateRole::SettingsNavigationIcon as u8 && kind != 2)
            || (role == InstallerTemplateRole::SettingsArtwork as u8 && kind != 2)
            || (role == InstallerTemplateRole::SettingsNavigationLabel as u8 && kind != 3)
            || (role == InstallerTemplateRole::SettingsTab as u8 && kind != 1)
            || (role == InstallerTemplateRole::SettingsSummaryCard as u8 && kind != 1)
            || (role == InstallerTemplateRole::SettingsMainCard as u8 && kind != 1)
            || (role == InstallerTemplateRole::SettingsSidebarCard as u8 && kind != 1)
            || (role == InstallerTemplateRole::SettingsRowLabel as u8 && kind != 3)
            || (role == InstallerTemplateRole::SettingsRowValue as u8 && kind != 3)
            || (role == InstallerTemplateRole::SettingsDisclosure as u8 && kind != 3)
            || (role == InstallerTemplateRole::SettingsRowAction as u8 && (kind != 5 || self.version < 8))
            || (matches!(role, 34 | 35) && (kind != 3 || self.version < 9))
            || (matches!(role, 36..=38) && (kind != 1 || self.version < 9))
            || (role != InstallerTemplateRole::Input as u8
                && input_variable != InstallerTemplateVariable::None as u8)
            || (role == InstallerTemplateRole::Input as u8
                && flags & 2 == 0
                && input_variable == InstallerTemplateVariable::None as u8)
            || (self.version == 6 && flags & !3 != 0)
            || (self.version < 11 && flags & !63 != 0) || flags >> 6 > 2 || (flags >> 4) & 3 > 2
        {
            return Err(InstallerTemplateError::InvalidElement);
        }
        let surface_material = if self.version >= 14 { self.u8()? } else { (flags >> 2) & 3 };
        if surface_material > 28 { return Err(InstallerTemplateError::InvalidElement); }
        let z_index = self.i16()?;
        let frame = InstallerTemplateRect {
            x: self.u16()?,
            y: self.u16()?,
            width: self.u16()?,
            height: self.u16()?,
        };
        let fill = self.color()?;
        let border = self.color()?;
        let opacity = self.u8()?;
        let corner_radius = self.u8()?;
        let font_size = self.u16()?;
        if opacity > 100 || font_size < 6 {
            return Err(InstallerTemplateError::InvalidElement);
        }
        let name = self.short_string()?;
        let text = self.long_string()?;
        let image_asset = self.short_string()?;
        let crop = [self.u8()?, self.u8()?, self.u8()?, self.u8()?];
        let mut parent_id = [0u8; 16];
        let caption_mode = if self.version >= 8 {
            parent_id.copy_from_slice(self.take(16)?);
            self.u8()?
        } else {
            0
        };
        let caption_color = if self.version >= 8 {
            self.color()?
        } else {
            [255; 4]
        };
        let typography = if self.version >= 12 { [self.u8()?, self.u8()?, self.u8()?] } else { [0; 3] };
        if typography[0] > 46 || typography[1] > 100 || typography[2] > 100 {
            return Err(InstallerTemplateError::InvalidElement);
        }
        if caption_mode > 1
            || (settings_row_child_role(role) && parent_id == [0; 16])
            || (!settings_row_child_role(role) && parent_id != [0; 16])
            || (!matches!(role, 33..=35) && caption_mode != 0)
            || (role == InstallerTemplateRole::SettingsSliderThumb as u8 && frame.x != 0)
            || (kind != 5 && caption_color != [255; 4])
        {
            return Err(InstallerTemplateError::InvalidElement);
        }
        if !valid_code_identifier(code_identifier)
            || core::str::from_utf8(name).is_err()
            || core::str::from_utf8(text).is_err()
            || core::str::from_utf8(image_asset).is_err()
        {
            return Err(InstallerTemplateError::InvalidElement);
        }
        if crop[0] > 90
            || crop[1] > 90
            || crop[2] > 90
            || crop[3] > 90
            || crop[0] as u16 + crop[2] as u16 > 95
            || crop[1] as u16 + crop[3] as u16 > 95
        {
            return Err(InstallerTemplateError::InvalidElement);
        }
        Ok(InstallerTemplateElement {
            id,
            code_identifier,
            kind,
            role,
            input_variable,
            locked: flags & 1 != 0,
            hidden: flags & 2 != 0,
            z_index,
            frame,
            fill,
            border,
            opacity,
            corner_radius,
            surface_material,
            corner_style: (flags >> 4) & 3,
            font_size,
            name,
            text,
            image_asset,
            crop,
            image_fit: flags >> 6,
            parent_id,
            caption_mode,
            caption_color,
            font_family: typography[0], text_sharpness: typography[1], text_glow: typography[2],
        })
    }
}

// ------------------------=
// FUNC: validate_settings_actions
// DESC: Requires one typed action for each supported row, bound to a unique same-screen Metadata UUID without allocation.
// ------------------=
fn validate_settings_actions(
    start: Reader<'_>,
    count: u16,
    section: usize,
) -> Result<(), InstallerTemplateError> {
    let mut actions = start;
    let mut bound_rows = 0u16;
    for _ in 0..count {
        let action = actions.element()?;
        if action.role != InstallerTemplateRole::SettingsRowAction as u8 {
            continue;
        }
        let mut peers = start;
        let mut row = 0usize;
        let mut parent_row = None;
        let mut matches = 0u16;
        for _ in 0..count {
            let candidate = peers.element()?;
            if candidate.id == action.parent_id {
                matches = matches.saturating_add(1);
                if candidate.role == InstallerTemplateRole::Metadata as u8 {
                    parent_row = Some(row);
                }
            }
            if candidate.role == InstallerTemplateRole::Metadata as u8 {
                row += 1;
            }
        }
        let row = parent_row.ok_or(InstallerTemplateError::InvalidElement)?;
        if matches != 1 || settings_action_for_row(section, row).is_none() {
            return Err(InstallerTemplateError::InvalidElement);
        }
        let bit = 1u16 << row;
        if bound_rows & bit != 0 {
            return Err(InstallerTemplateError::InvalidElement);
        }
        bound_rows |= bit;
    }
    let mut required_rows = 0u16;
    for row in 0..8 {
        if settings_action_for_row(section, row).is_some() {
            required_rows |= 1u16 << row;
        }
    }
    if bound_rows != required_rows {
        return Err(InstallerTemplateError::InvalidElement);
    }
    Ok(())
}

// ------------------------=
// FUNC: validate_settings_row_children
// DESC: Requires each basic row's description and detail layers plus the single trusted timeout slider, rejecting duplicate or foreign parent bindings.
// ------------------=
fn validate_settings_row_children(start: Reader<'_>, count: u16, section: usize) -> Result<(), InstallerTemplateError> {
    let mut children = start;
    let mut bound = [0u16; 5];
    for _ in 0..count {
        let child = children.element()?;
        if !(34..=38).contains(&child.role) { continue; }
        let mut peers = start;
        let mut row = 0usize;
        let mut parent_row = None;
        let mut matches = 0u16;
        for _ in 0..count {
            let candidate = peers.element()?;
            if candidate.id == child.parent_id {
                matches = matches.saturating_add(1);
                if candidate.role == InstallerTemplateRole::Metadata as u8 { parent_row = Some(row); }
            }
            if candidate.role == InstallerTemplateRole::Metadata as u8 { row += 1; }
        }
        let row = parent_row.ok_or(InstallerTemplateError::InvalidElement)?;
        if matches != 1 || row >= settings_basic_row_count(section)
            || (child.role >= 37 && !settings_timeout_slider_row(section, row)) {
            return Err(InstallerTemplateError::InvalidElement);
        }
        let bit = 1u16 << row;
        let entry = &mut bound[(child.role - 34) as usize];
        if *entry & bit != 0 { return Err(InstallerTemplateError::InvalidElement); }
        *entry |= bit;
    }
    let expected = (1u16 << settings_basic_row_count(section)) - 1;
    let slider = if section == 4 { 1u16 << 3 } else { 0 };
    if bound != [expected, expected, expected, slider, slider] {
        return Err(InstallerTemplateError::InvalidElement);
    }
    Ok(())
}

// ------------------------=
// FUNC: valid_code_identifier
// DESC: Validates an authored dot-camelcase application binding identifier without allocation.
// ------------------=
fn valid_code_identifier(identifier: &[u8]) -> bool {
    if identifier.is_empty() || identifier.len() > 127 {
        return false;
    }
    let mut segment_start = true;
    let mut first_segment = true;
    let mut numeric_segment = false;
    for byte in identifier {
        if *byte == b'.' {
            if segment_start {
                return false;
            }
            segment_start = true;
            first_segment = false;
            numeric_segment = false;
            continue;
        }
        if !byte.is_ascii_alphanumeric() {
            return false;
        }
        if segment_start {
            if first_segment && !byte.is_ascii_lowercase() {
                return false;
            }
            if !first_segment && !byte.is_ascii_lowercase() && !byte.is_ascii_digit() {
                return false;
            }
            numeric_segment = byte.is_ascii_digit();
            segment_start = false;
        } else if numeric_segment && !byte.is_ascii_digit() {
            return false;
        }
    }
    !segment_start
}

// ------------------------=
// FUNC: element_is_bounded
// DESC: Ensures normalized geometry stays inside the 1000 by 1000 artboard.
// ------------------=
fn element_is_bounded(frame: InstallerTemplateRect) -> bool {
    frame.width >= 20
        && frame.height >= 20
        && frame.x as u32 + frame.width as u32 <= 1000
        && frame.y as u32 + frame.height as u32 <= 1000
}

// ------------------------=
// FUNC: functional_button
// DESC: Preserves a visible installer navigation action while allowing authored lock and geometry state.
// ------------------=
fn functional_button(element: &InstallerTemplateElement<'_>) -> bool {
    element.kind == 5 && !element.hidden
}
