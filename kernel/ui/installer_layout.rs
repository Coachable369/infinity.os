//! Shared, architecture-neutral geometry for every InfinityOS installer step.

use super::installer_template::{
    InstallerTemplate, InstallerTemplateElement, InstallerTemplateRect, InstallerTemplateRole,
    InstallerTemplateVariable,
};

pub static INSTALLER_TEMPLATE_BYTES: &[u8] =
    include_bytes!("../../assets/boot/installer-screens.iuit");
pub static LOGIN_TEMPLATE_BYTES: &[u8] = include_bytes!("../../assets/boot/login-screens.iuit");

// ------------------------=
// FUNC: login_uses_legacy_animation
// DESC: Keeps legacy water restoration exclusive to the legacy scene, never over authored login layers.
// ------------------=
pub fn login_uses_legacy_animation(bytes: &[u8]) -> bool {
    InstallerTemplate::parse_login(bytes)
        .ok()
        .and_then(|template| template.element_count(1))
        .is_none()
}

// ------------------------=
// FUNC: login_animation_regions
// DESC: Bounds authored motion damage and excludes live credential/action pixels from decorative repainting.
// ------------------=
pub fn login_animation_regions(template: &InstallerTemplate<'_>, width: usize, height: usize)
    -> ([InstallerRect; 64], usize) {
    let empty = InstallerRect { left: 0, top: 0, width: 0, height: 0 };
    let mut regions = [empty; 64];
    let Some(hero) = template.element(1, InstallerTemplateRole::ProgressHero) else { return (regions, 0); };
    if hero.hidden || hero.opacity == 0 { return (regions, 0); }
    regions[0] = scale_template_rect(hero.frame, width, height);
    let mut count = 1;
    for index in 0..template.element_count(1).unwrap_or(0) {
        let Some(element) = template.layer_at(1, index) else { continue; };
        if super::installer_template::login_action(&element).is_none() { continue; }
        let cut = scale_template_rect(element.frame, width, height);
        let mut next = [empty; 64];
        let mut used = 0;
        for region in &regions[..count] {
            let l = region.left.max(cut.left);
            let t = region.top.max(cut.top);
            let r = (region.left + region.width).min(cut.left + cut.width);
            let b = (region.top + region.height).min(cut.top + cut.height);
            let pieces = if l < r && t < b {
                [InstallerRect { height: t - region.top, ..*region },
                 InstallerRect { top: b, height: region.top + region.height - b, ..*region },
                 InstallerRect { top: t, height: b - t, width: l - region.left, ..*region },
                 InstallerRect { left: r, top: t, width: region.left + region.width - r, height: b - t }]
            } else { [*region, empty, empty, empty] };
            for piece in pieces {
                if piece.width == 0 || piece.height == 0 { continue; }
                if used == next.len() { return ([empty; 64], 0); }
                next[used] = piece; used += 1;
            }
        }
        regions = next; count = used;
    }
    (regions, count)
}

// ------------------------=
// FUNC: login_circuit_regions
// DESC: Clips circuits away from all foreground, including the independently animated success hero.
// ------------------=
pub fn login_circuit_regions(template: &InstallerTemplate<'_>, width: usize, height: usize)
    -> ([InstallerRect; 64], usize) {
    let empty = InstallerRect { left: 0, top: 0, width: 0, height: 0 };
    let mut regions = [empty; 64];
    let Some(background) = template.element(1, InstallerTemplateRole::SceneBackground) else { return (regions, 0); };
    if background.hidden || background.opacity == 0 { return (regions, 0); }
    let rect = scale_template_rect(background.frame, width, height);
    let Some(panel) = template.element(1, InstallerTemplateRole::Console) else { return (regions, 0); };
    let card = scale_template_rect(panel.frame, width, height);
    // Bound restoration to the two banks, including the five-pixel halos.
    let wide = width.saturating_sub(card.right()) < width / 4;
    let left = if wide { card.left + card.width / 5 } else { card.right() + 2 };
    let left = left.max(rect.left);
    let mut count = 0;
    for (top, bottom) in [
        (if wide {0} else {card.top.saturating_sub(height * 16 / 100 + 6)}, card.top + card.height * 34 / 100 + 6),
        (card.bottom().saturating_sub(card.height * 28 / 100 + 6), if wide {height} else {card.bottom() + height * 13 / 100 + 6}),
    ] {
        let top = top.max(rect.top);
        let bottom = bottom.min(rect.bottom());
        if bottom > top && rect.right() > left {
            regions[count] = InstallerRect { left, top, width: rect.right()-left, height: bottom-top };
            count += 1;
        }
    }
    for index in 0..template.element_count(1).unwrap_or(0) {
        let Some(element) = template.layer_at(1, index) else { continue; };
        if element.hidden || element.opacity == 0 || element.z_index <= background.z_index { continue; }
        let cut = scale_template_rect(element.frame, width, height);
        let mut next = [empty; 64];
        let mut used = 0;
        for region in &regions[..count] {
            let l = region.left.max(cut.left);
            let t = region.top.max(cut.top);
            let r = (region.left + region.width).min(cut.left + cut.width);
            let b = (region.top + region.height).min(cut.top + cut.height);
            let pieces = if l < r && t < b {
                [InstallerRect { height: t - region.top, ..*region },
                 InstallerRect { top: b, height: region.top + region.height - b, ..*region },
                 InstallerRect { top: t, height: b - t, width: l - region.left, ..*region },
                 InstallerRect { left: r, top: t, width: region.left + region.width - r, height: b - t }]
            } else { [*region, empty, empty, empty] };
            for piece in pieces {
                if piece.width == 0 || piece.height == 0 { continue; }
                if used == next.len() { return ([empty; 64], 0); }
                next[used] = piece; used += 1;
            }
        }
        regions = next; count = used;
    }
    (regions, count)
}

// ------------------------=
// FUNC: login_target_in
// DESC: Hit-tests visible authentication controls in reverse paint order using their authored geometry.
// ------------------=
pub fn login_target_in(template: &InstallerTemplate<'_>, x: i32, y: i32) -> Option<usize> {
    for index in (0..template.element_count(1)?).rev() {
        let element = template.layer_at(1, index)?;
        if scale_template_rect(element.frame, 1000, 1000).contains_point(x, y) {
            if let Some(action) = super::installer_template::login_action(&element) { return Some(action); }
        }
    }
    None
}

// ------------------------=
// FUNC: installer_navigation_target
// DESC: Uses authored button rectangles and visibility for every installer Back and Continue interaction.
// ------------------=
pub fn installer_navigation_target(screen:u8,x:i32,y:i32)->Option<usize> {
    installer_navigation_target_in(&bundled_installer_template().ok()?,screen,x,y)
}

// ------------------------=
// FUNC: installer_navigation_target_in
// DESC: Shares saved and unsaved navigation hit testing, rejecting hidden or transparent controls.
// ------------------=
pub fn installer_navigation_target_in(template:&InstallerTemplate<'_>,screen:u8,x:i32,y:i32)->Option<usize> {
    for (role,focus) in [(InstallerTemplateRole::BackButton,0),(InstallerTemplateRole::PrimaryButton,1)] {
        let Some(element)=template.element(screen,role) else{continue;};
        if !element.hidden && element.opacity>0 && scale_template_rect(element.frame,1000,1000).contains_point(x,y) {
            return Some(focus);
        }
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallerDateTimeTarget {
    Field { focus:usize, part:Option<usize>, adjustment:i8 },
    Map { longitude:i16 },
}

// ------------------------=
// FUNC: installer_date_time_target
// DESC: Resolves live date/time clicks from the same authored rectangles used to paint them.
// ------------------=
pub fn installer_date_time_target(x:i32,y:i32,width:usize,height:usize)->Option<InstallerDateTimeTarget> {
    installer_date_time_target_at_extent(&bundled_installer_template().ok()?,x,y,width,height)
}

// ------------------------=
// FUNC: installer_date_time_target_in
// DESC: Maps an authored field's adjustment zones, date components and map longitude without fixed screen coordinates.
// ------------------=
pub fn installer_date_time_target_in(template:&InstallerTemplate<'_>,x:i32,y:i32)->Option<InstallerDateTimeTarget> {
    installer_date_time_target_at_extent(template,x,y,1000,1000)
}

// ------------------------=
// FUNC: installer_date_time_target_at_extent
// DESC: Preserves map longitude after authored cropping and aspect-fill at the actual framebuffer size.
// ------------------=
fn installer_date_time_target_at_extent(template:&InstallerTemplate<'_>,x:i32,y:i32,width:usize,height:usize)->Option<InstallerDateTimeTarget> {
    for (role,focus) in [(InstallerTemplateRole::DateField,2),(InstallerTemplateRole::TimeField,3),
        (InstallerTemplateRole::TimeZoneSelector,4),(InstallerTemplateRole::TimeZoneMap,0)] {
        let Some(element)=template.element(5,role) else {continue;};
        let r=element.frame;
        if element.hidden || element.opacity==0 || r.width==0 || r.height==0 || x<i32::from(r.x)
            || y<i32::from(r.y) || x>=i32::from(r.x)+i32::from(r.width) || y>=i32::from(r.y)+i32::from(r.height) {continue;}
        let local=(x-i32::from(r.x))*1000/i32::from(r.width);
        if focus==0 {
            let longitude=template.asset(element.image_asset).and_then(super::bitmap::RuntimeBitmap::parse)
                .and_then(|bitmap|bitmap.placement(usize::from(r.width)*width/1000,usize::from(r.height)*height/1000,element.crop,true)
                    .map(|p|((p.source_left+p.source_width*local as usize/1000)*360/bitmap.width())as i32-180))
                .unwrap_or(local*360/1000-180);
            return Some(InstallerDateTimeTarget::Map{longitude:longitude as i16});
        }
        let adjustment=if local<120 {-1}else if local>=880 {1}else{0};
        let part=if adjustment!=0 || focus==4 {None}else if focus==2 {
            Some(if local<440 {0}else if local<660 {1}else{2})
        }else{Some(if local<500 {3}else{4})};
        return Some(InstallerDateTimeTarget::Field{focus,part,adjustment});
    }
    None
}

// ------------------------=
// FUNC: configuration_network_row_rect
// DESC: Derives each network choice from the saved content panel for painting and hit testing.
// ------------------=
pub fn configuration_network_row_rect(
    index: usize,
    width: usize,
    height: usize,
) -> Option<InstallerRect> {
    let template = configuration_template(CONFIGURATION_TEMPLATE_BYTES).ok()?;
    configuration_network_row_rect_in(&template, index, width, height)
}

// ------------------------=
// FUNC: configuration_network_row_rect_in
// DESC: Uses the same native network geometry for saved runtime templates and unsaved Studio drafts.
// ------------------=
pub fn configuration_network_row_rect_in(
    template: &InstallerTemplate<'_>, index: usize, width: usize, height: usize,
) -> Option<InstallerRect> {
    if index >= 3 {
        return None;
    }
    let content = template.element(7, InstallerTemplateRole::Content)?;
    if content.hidden {
        return None;
    }
    let frame = content.frame;
    let gutter = frame.width * 4 / 100;
    Some(scale_template_rect(
        InstallerTemplateRect {
            x: frame.x + gutter,
            y: frame.y + frame.height * 42 / 100 + index as u16 * (frame.height * 20 / 100),
            width: frame.width.saturating_sub(2 * gutter),
            height: (frame.height * 18 / 100).max(1),
        },
        width,
        height,
    ))
}
pub static CONFIGURATION_TEMPLATE_BYTES: &[u8] =
    include_bytes!("../../assets/boot/configuration-screens.iuit");
// ------------------------=
// FUNC: bundled_installer_template
// DESC: Validates the read-only installer document once for drawing and input hit testing.
// ------------------=
pub fn bundled_installer_template() -> Result<InstallerTemplate<'static>, super::installer_template::InstallerTemplateError> {
    use core::sync::atomic::{AtomicU8, Ordering};
    use super::installer_template::InstallerTemplateError;
    static STATE: AtomicU8 = AtomicU8::new(0);
    static mut VALUE: Result<InstallerTemplate<'static>, InstallerTemplateError> =
        Err(InstallerTemplateError::InvalidHeader);
    if STATE.load(Ordering::Acquire) != 2 {
        if STATE.compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed).is_ok() {
            // The bytes are immutable. Publish the complete validation result, including an error.
            unsafe { VALUE = InstallerTemplate::parse(INSTALLER_TEMPLATE_BYTES); }
            STATE.store(2, Ordering::Release);
        } else {
            while STATE.load(Ordering::Acquire) != 2 { core::hint::spin_loop(); }
        }
    }
    unsafe { VALUE }
}

// ------------------------=
// FUNC: configuration_template
// DESC: Reuses validation of the immutable bundled wizard while checking each editable Studio draft independently.
// ------------------=
pub fn configuration_template(bytes: &[u8]) -> Result<InstallerTemplate<'_>, super::installer_template::InstallerTemplateError> {
    use core::sync::atomic::{AtomicU8, Ordering};
    use super::installer_template::InstallerTemplateError;
    static STATE: AtomicU8 = AtomicU8::new(0);
    static mut VALUE: Result<InstallerTemplate<'static>, InstallerTemplateError> =
        Err(InstallerTemplateError::InvalidHeader);
    if core::ptr::eq(bytes, INSTALLER_TEMPLATE_BYTES) { return bundled_installer_template(); }
    if !core::ptr::eq(bytes, CONFIGURATION_TEMPLATE_BYTES) {
        return InstallerTemplate::parse(bytes);
    }
    if STATE.load(Ordering::Acquire) != 2 {
        if STATE.compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed).is_ok() {
            unsafe { VALUE = InstallerTemplate::parse(CONFIGURATION_TEMPLATE_BYTES); }
            STATE.store(2, Ordering::Release);
        } else {
            while STATE.load(Ordering::Acquire) != 2 { core::hint::spin_loop(); }
        }
    }
    // Publication above is the only write to this immutable document.
    unsafe { VALUE }
}

pub const SETTINGS_TEMPLATE_BYTES: &[u8] =
    include_bytes!("../../assets/boot/settings-screens.iuit");

// ------------------------=
// FUNC: settings_template_element
// DESC: Returns one singular WYSIWYG layer from the active System Settings section template.
// ------------------=
pub fn settings_template_element(
    section: usize,
    role: InstallerTemplateRole,
) -> Option<InstallerTemplateElement<'static>> {
    InstallerTemplate::parse_settings(SETTINGS_TEMPLATE_BYTES)
        .ok()?
        .element(section.saturating_add(1) as u8, role)
}

// ------------------------=
// FUNC: settings_template_role_at
// DESC: Returns the requested repeated semantic Settings layer in authored document order.
// ------------------=
pub fn settings_template_role_at(
    section: usize,
    role: InstallerTemplateRole,
    ordinal: usize,
) -> Option<InstallerTemplateElement<'static>> {
    let template = InstallerTemplate::parse_settings(SETTINGS_TEMPLATE_BYTES).ok()?;
    let screen = section.saturating_add(1) as u8;
    let count = template.element_count(screen)?;
    let mut found = 0usize;
    for index in 0..count {
        let element = template.element_at(screen, index)?;
        if element.role == role as u8 {
            if found == ordinal {
                return Some(element);
            }
            found = found.saturating_add(1);
        }
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstallerRect {
    pub left: usize,
    pub top: usize,
    pub width: usize,
    pub height: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstallerWizardLayout {
    pub masthead: InstallerRect,
    pub panel: InstallerRect,
    pub content: InstallerRect,
    pub navigation_rail: InstallerRect,
    pub back_button: InstallerRect,
    pub primary_button: InstallerRect,
    pub footer_rail: InstallerRect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallerConfirmationTarget {
    Cancel,
    Install,
}

impl InstallerRect {
    // ------------------------=
    // FUNC: right
    // DESC: Returns the exclusive right edge of an installer rectangle.
    // ------------------=
    pub const fn right(self) -> usize {
        self.left + self.width
    }

    // ------------------------=
    // FUNC: bottom
    // DESC: Returns the exclusive bottom edge of an installer rectangle.
    // ------------------=
    pub const fn bottom(self) -> usize {
        self.top + self.height
    }

    // ------------------------=
    // FUNC: contains
    // DESC: Reports whether one installer rectangle completely contains another.
    // ------------------=
    pub const fn contains(self, other: Self) -> bool {
        other.left >= self.left
            && other.top >= self.top
            && other.right() <= self.right()
            && other.bottom() <= self.bottom()
    }

    // ------------------------=
    // FUNC: contains_point
    // DESC: Reports whether a normalized pointer coordinate is inside this rectangle.
    // ------------------=
    pub const fn contains_point(self, x: i32, y: i32) -> bool {
        x >= self.left as i32
            && x < self.right() as i32
            && y >= self.top as i32
            && y < self.bottom() as i32
    }
}

// ------------------------=
// FUNC: installer_confirmation_button_frame
// DESC: Returns the normalized frame shared by confirmation rendering and pointer hit testing.
// ------------------=
pub const fn installer_confirmation_button_frame(
    target: InstallerConfirmationTarget,
) -> InstallerRect {
    match target {
        InstallerConfirmationTarget::Cancel => InstallerRect {
            left: 310,
            top: 540,
            width: 170,
            height: 55,
        },
        InstallerConfirmationTarget::Install => InstallerRect {
            left: 520,
            top: 540,
            width: 210,
            height: 55,
        },
    }
}

// ------------------------=
// FUNC: authored_confirmation
// DESC: Uses the screen's editable destructive-action buttons when the warning is part of the authored scene.
// ------------------=
pub fn authored_confirmation()->bool {
    bundled_installer_template().ok().and_then(|t|t.element_by_identifier(7,b"confirmEraseTitle")).is_some()
}

// ------------------------=
// FUNC: installer_confirmation_target
// DESC: Resolves a pointer coordinate to exactly one destructive-confirmation action.
// ------------------=
pub const fn installer_confirmation_target(
    pointer_x: i32,
    pointer_y: i32,
) -> Option<InstallerConfirmationTarget> {
    let cancel = installer_confirmation_button_frame(InstallerConfirmationTarget::Cancel);
    let install = installer_confirmation_button_frame(InstallerConfirmationTarget::Install);
    if cancel.contains_point(pointer_x, pointer_y) {
        Some(InstallerConfirmationTarget::Cancel)
    } else if install.contains_point(pointer_x, pointer_y) {
        Some(InstallerConfirmationTarget::Install)
    } else {
        None
    }
}

// ------------------------=
// FUNC: installer_wizard_layout
// DESC: Resolves the invariant gold-standard installer frame for any wizard screen.
// ------------------=
pub fn installer_wizard_layout(
    screen: u8,
    display_width: usize,
    display_height: usize,
) -> InstallerWizardLayout {
    if let Ok(template) = bundled_installer_template() {
        if let (
            Some(panel),
            Some(content),
            Some(back),
            Some(primary),
            Some(footer),
        ) = (
            template.element(screen, InstallerTemplateRole::Console),
            template.element(screen, InstallerTemplateRole::Content),
            template.element(screen, InstallerTemplateRole::BackButton),
            template.element(screen, InstallerTemplateRole::PrimaryButton),
            template.element(screen, InstallerTemplateRole::Footer),
        ) {
            return InstallerWizardLayout {
                // Optional artwork must not invalidate the authored geometry
                // of functional controls when it is removed in Studio.
                masthead: template.element(screen, InstallerTemplateRole::Masthead)
                    .filter(|element| !element.hidden && element.opacity > 0)
                    .map(|element| scale_template_rect(element.frame, display_width, display_height))
                    .unwrap_or(InstallerRect { left: 0, top: 0, width: 0, height: 0 }),
                panel: scale_template_rect(panel.frame, display_width, display_height),
                content: scale_template_rect(content.frame, display_width, display_height),
                navigation_rail: InstallerRect {
                    left: display_width * 8 / 100,
                    top: display_height * 90 / 100,
                    width: display_width * 84 / 100,
                    height: display_height * 4 / 100,
                },
                back_button: scale_template_rect(back.frame, display_width, display_height),
                primary_button: scale_template_rect(primary.frame, display_width, display_height),
                footer_rail: scale_template_rect(footer.frame, display_width, display_height),
            };
        }
    }
    fallback_installer_wizard_layout(display_width, display_height)
}

// ------------------------=
// FUNC: installer_template_text
// DESC: Returns authored copy for a validated installer screen role.
// ------------------=
pub fn installer_template_text(screen: u8, role: InstallerTemplateRole) -> Option<&'static [u8]> {
    bundled_installer_template()
        .ok()?
        .element(screen, role)
        .map(|element| element.text)
}

// ------------------------=
// FUNC: installer_template_element
// DESC: Returns one complete authored installer element for live semantic controls.
// ------------------=
pub fn installer_template_element(
    screen: u8,
    role: InstallerTemplateRole,
) -> Option<InstallerTemplateElement<'static>> {
    bundled_installer_template()
        .ok()?
        .element(screen, role)
        .filter(|element| !element.hidden)
}

// ------------------------=
// FUNC: installer_template_rect
// DESC: Scales one authored installer element role into the active display coordinate space.
// ------------------=
pub fn installer_template_rect(
    screen: u8,
    role: InstallerTemplateRole,
    display_width: usize,
    display_height: usize,
) -> Option<InstallerRect> {
    let element = bundled_installer_template()
        .ok()?
        .element(screen, role)?;
    (!element.hidden).then(|| scale_template_rect(element.frame, display_width, display_height))
}

// ------------------------=
// FUNC: configuration_template_text
// DESC: Returns authored copy for one validated post-install OS configuration screen role.
// ------------------=
pub fn configuration_template_text(
    step: usize,
    role: InstallerTemplateRole,
) -> Option<&'static [u8]> {
    configuration_template(CONFIGURATION_TEMPLATE_BYTES)
        .ok()?
        .element(step.saturating_add(1) as u8, role)
        .map(|element| element.text)
}

// ------------------------=
// FUNC: configuration_template_rect
// DESC: Scales an authored first-boot element into the active installed-system display.
// ------------------=
pub fn configuration_template_rect(
    step: usize,
    role: InstallerTemplateRole,
    display_width: usize,
    display_height: usize,
) -> Option<InstallerRect> {
    let element = configuration_template(CONFIGURATION_TEMPLATE_BYTES)
        .ok()?
        .element(step.saturating_add(1) as u8, role)?;
    (!element.hidden).then(|| scale_template_rect(element.frame, display_width, display_height))
}

// ------------------------=
// FUNC: configuration_template_input_rect
// DESC: Resolves the single bound field rectangle shared by full-frame, focus, and typing paints.
// ------------------=
pub fn configuration_template_input_rect(
    step: usize,
    display_width: usize,
    display_height: usize,
) -> Option<InstallerRect> {
    (configuration_template_input_variable(step) != InstallerTemplateVariable::None)
        .then(|| {
            configuration_template_rect(
                step,
                InstallerTemplateRole::Input,
                display_width,
                display_height,
            )
        })
        .flatten()
}

// ------------------------=
// FUNC: configuration_template_input_variable
// DESC: Resolves the saved runtime variable bound to the active first-boot input field.
// ------------------=
pub fn configuration_template_input_variable(step: usize) -> InstallerTemplateVariable {
    let value = configuration_template(CONFIGURATION_TEMPLATE_BYTES)
        .ok()
        .and_then(|template| {
            template.element(step.saturating_add(1) as u8, InstallerTemplateRole::Input)
        })
        .filter(|element| !element.hidden)
        .map(|element| element.input_variable)
        .unwrap_or(InstallerTemplateVariable::None as u8);
    match value {
        1 => InstallerTemplateVariable::MachineNodeName,
        2 => InstallerTemplateVariable::ProfileName,
        3 => InstallerTemplateVariable::DisplayName,
        4 => InstallerTemplateVariable::Password,
        _ => InstallerTemplateVariable::None,
    }
}

// ------------------------=
// FUNC: configuration_template_step_for_input_variable
// DESC: Finds the authored first-boot screen that edits a required runtime variable.
// ------------------=
pub fn configuration_template_step_for_input_variable(
    variable: InstallerTemplateVariable,
) -> Option<usize> {
    let template = configuration_template(CONFIGURATION_TEMPLATE_BYTES).ok()?;
    for screen in 1..=template.screen_count() as u8 {
        if template
            .element(screen, InstallerTemplateRole::Input)
            .is_some_and(|element| !element.hidden && element.input_variable == variable as u8)
        {
            return Some(screen.saturating_sub(1) as usize);
        }
    }
    None
}

// ------------------------=
// FUNC: scale_template_rect
// DESC: Scales normalized editor geometry into the active display dimensions.
// ------------------=
pub fn scale_template_rect(
    frame: InstallerTemplateRect,
    display_width: usize,
    display_height: usize,
) -> InstallerRect {
    let left = display_width * frame.x as usize / 1000;
    let top = display_height * frame.y as usize / 1000;
    let right = display_width * (frame.x as usize + frame.width as usize) / 1000;
    let bottom = display_height * (frame.y as usize + frame.height as usize) / 1000;
    let width = if frame.x as usize * 2 + frame.width as usize == 1000 {
        display_width.saturating_sub(left * 2)
    } else {
        right.saturating_sub(left)
    };
    InstallerRect {
        left,
        top,
        width,
        height: bottom.saturating_sub(top),
    }
}

// ------------------------=
// FUNC: fallback_installer_wizard_layout
// DESC: Provides safe compiled geometry when persisted template validation fails.
// ------------------=
fn fallback_installer_wizard_layout(
    display_width: usize,
    display_height: usize,
) -> InstallerWizardLayout {
    let masthead_height = display_height * 30 / 100;
    let masthead_width = (masthead_height * 3).min(display_width * 82 / 100);
    let masthead_left = display_width.saturating_sub(masthead_width) / 2;
    let panel_left = display_width * 2 / 100;
    let panel = InstallerRect {
        left: panel_left,
        top: display_height * 32 / 100,
        width: display_width.saturating_sub(panel_left * 2),
        height: display_height * 66 / 100,
    };
    InstallerWizardLayout {
        masthead: InstallerRect {
            left: masthead_left,
            top: 0,
            width: display_width.saturating_sub(masthead_left * 2),
            height: masthead_height,
        },
        panel,
        content: InstallerRect {
            left: display_width * 38 / 1000,
            top: display_height * 396 / 1000,
            width: display_width * 924 / 1000,
            height: display_height * 404 / 1000,
        },
        navigation_rail: InstallerRect {
            left: display_width * 8 / 100,
            top: display_height * 90 / 100,
            width: display_width * 84 / 100,
            height: display_height * 4 / 100,
        },
        back_button: InstallerRect {
            left: display_width * 135 / 1000,
            top: display_height * 820 / 1000,
            width: display_width * 350 / 1000,
            height: display_height * 55 / 1000,
        },
        primary_button: InstallerRect {
            left: display_width * 510 / 1000,
            top: display_height * 820 / 1000,
            width: display_width * 350 / 1000,
            height: display_height * 55 / 1000,
        },
        footer_rail: InstallerRect {
            left: display_width * 10 / 100,
            top: display_height * 900 / 1000,
            width: display_width * 80 / 100,
            height: display_height * 70 / 1000,
        },
    }
}
