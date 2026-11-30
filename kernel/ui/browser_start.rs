//! Maps the authored start-page canvas onto the browser's responsive page layout.
use infinity_browser_core::{welcome::Layout, Viewport};
use super::{app_scene, geometry::Rect};

pub enum Element { Brand, Headline, Continuation, Description, Browse, Settings, Hero, Card(usize), Footer }

// ------------------------=
// FUNC: page_height
// DESC: Keeps relocated controls reachable when the authored page extends past its factory footer.
// ------------------=
pub fn page_height(page: &Layout) -> u32 {
    use Element::*;
    [Brand, Headline, Continuation, Description, Browse, Settings, Hero, Card(0), Card(1), Card(2), Footer]
        .iter().fold(page.height(), |height, element| {
            let rect = element.placement(page);
            height.max((rect.y - page.area.y) as u32 + rect.height)
        })
}

impl Element {
    // ------------------------=
    // FUNC: placement
    // DESC: Gets the same responsive rectangle for native painting and pointer input.
    // ------------------=
    pub fn placement(&self, page: &Layout) -> Viewport {
        let reference = Layout::new(Viewport { x: 0, y: 0, width: 1180, height: 720 }, 1, 0);
        let (key, base) = self.factory(&reference);
        let (_, current) = self.factory(page);
        let rect = Rect { x: base.x, y: base.y, width: base.width, height: base.height };
        let saved = app_scene::geometry(key, Rect { x: 0, y: 0, width: 1180, height: 720 }, 1, rect);
        let scale = page.scale as i32;
        let x = (current.x + (saved.x - rect.x) * scale).clamp(page.area.x,
            page.area.x + page.area.width.saturating_sub(1) as i32);
        let width = (current.width as i32 + (saved.width as i32 - base.width as i32) * scale)
            .max(1) as u32;
        Viewport { x, y: (current.y + (saved.y - rect.y) * scale).max(page.area.y),
            width: width.min(page.area.width.saturating_sub((x - page.area.x) as u32)),
            height: (current.height as i32 + (saved.height as i32 - base.height as i32) * scale).max(1) as u32 }
    }

    // ------------------------=
    // FUNC: factory
    // DESC: Links an immutable control identity to its wide or compact factory layout.
    // ------------------=
    fn factory(&self, page: &Layout) -> (&'static [u8], Viewport) {
        match self {
            Self::Brand => (b"browser.start.brand", page.copy(0).0),
            Self::Headline => (b"browser.start.headline", page.copy(1).0),
            Self::Continuation => (b"browser.start.continuation", page.copy(2).0),
            Self::Description => (b"browser.start.description", page.copy(3).0),
            Self::Browse => (b"browser.start.browse", page.button(0)),
            Self::Settings => (b"browser.start.settings", page.button(1)),
            Self::Hero => (b"browser.start.hero", page.hero()),
            Self::Card(0) => (b"browser.start.tabs", page.card(0)),
            Self::Card(1) => (b"browser.start.bookmarks", page.card(1)),
            Self::Card(_) => (b"browser.start.personalize", page.card(2)),
            Self::Footer => (b"browser.start.footer", page.footer()),
        }
    }
}

// ------------------------=
// FUNC: chrome_layout
// DESC: Resolves Studio menu and toolbar rectangles for both presentation and input routing.
// ------------------=
pub fn chrome_layout(width:u32,height:u32,scale:u32)->Option<infinity_browser_core::layout::Layout> {
    let mut layout=infinity_browser_core::layout::Layout::new(width,height,scale)?;
    let parent=Rect{x:0,y:0,width,height};
    for (key,field) in [
        (b"browser.navigation.file_menu".as_slice(), &mut layout.file_menu),
        (b"browser.navigation.settings_menu".as_slice(), &mut layout.settings_menu),
        (b"browser.navigation.edit_menu".as_slice(), &mut layout.edit_menu),
        (b"browser.navigation.view_menu".as_slice(), &mut layout.view_menu),
        (b"browser.navigation.tabs".as_slice(), &mut layout.tabs),
        (b"browser.navigation.favorite".as_slice(), &mut layout.favorite),
        (b"browser.navigation.back".as_slice(), &mut layout.back),
        (b"browser.navigation.forward".as_slice(), &mut layout.forward),
        (b"browser.navigation.reload".as_slice(), &mut layout.reload),
        (b"browser.navigation.address".as_slice(), &mut layout.address),
        (b"browser.navigation.downloads".as_slice(), &mut layout.downloads),
        (b"browser.navigation.menu".as_slice(), &mut layout.menu),
    ] {
        let fallback=Rect{x:field.x,y:field.y,width:field.width,height:field.height};
        let r=app_scene::geometry(key,parent,scale as usize,fallback);
        *field=Viewport{x:r.x,y:r.y,width:r.width,height:r.height};
    }
    Some(layout)
}
