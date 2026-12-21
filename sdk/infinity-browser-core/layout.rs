//! Native shell geometry from the IDesign Kit. Coordinates are window-local pixels.
use crate::Viewport;
pub const MENU_ROW_HEIGHT: u32 = 28;
pub const MENU_PADDING: u32 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control { Back, Forward, Reload, Address, Go, Downloads, Menu, FileMenu, SettingsMenu, Minimize, Maximize, Close, Content, NewTab, Favorite, FavoritesPrevious, FavoritesNext }

pub struct Layout {
    scale:u32,
    pub file_menu:Viewport,
    pub settings_menu:Viewport,
    pub edit_menu:Viewport,
    pub view_menu:Viewport,
    pub title: Viewport,
    pub tabs: Viewport,
    pub new_tab: Viewport,
    pub back: Viewport,
    pub forward: Viewport,
    pub reload: Viewport,
    pub address: Viewport,
    pub go: Viewport,
    pub downloads: Viewport,
    pub menu: Viewport,
    pub minimize: Viewport,
    pub maximize: Viewport,
    pub close: Viewport,
    pub content: Viewport,
    pub status: Viewport,
    pub favorites: Viewport,
    pub favorite: Viewport,
    pub favorites_previous: Viewport,
    pub favorites_next: Viewport,
    pub download_card: Viewport,
    pub download_save: Viewport,
    pub download_discard: Viewport,
}

impl Layout {
    // ------------------------=
    // FUNC: with_download_list
    // DESC: Expands the downloads drawer within page bounds without changing viewport or action targets.
    // ------------------=
    pub fn with_download_list(mut self,count:usize)->Self {
        let scale=self.scale;
        let extra=(count.min(8) as u32*28*scale).min(self.download_card.y.saturating_sub(self.content.y+8*scale as i32).max(0)as u32);
        self.download_card.y-=extra as i32;self.download_card.height+=extra;self
    }
    // ------------------------=
    // FUNC: find_control
    // DESC: Shares bounded search field and previous, next, close targets with the native painter.
    // ------------------=
    pub fn find_control(&self,index:usize)->Viewport {
        let s=self.scale;let c=self.content;
        if index==0 {Viewport{x:c.x+8*s as i32,y:c.y+4*s as i32,width:c.width-144*s,height:32*s}}
        else {Viewport{x:c.x+c.width as i32-((4-index) as u32*40*s) as i32,y:c.y+4*s as i32,width:32*s,height:32*s}}
    }
    // ------------------------=
    // FUNC: menu_item
    // DESC: Shares dropdown action geometry with pointer dispatch at every scale.
    // ------------------=
    pub fn menu_item(&self,menu:u8,index:usize)->Option<Viewport> {
        if index>=match menu {1=>3,2|3=>1,4=>8,_=>0} {return None;}
        let s=self.scale;let anchor=match menu {1=>self.file_menu,2=>self.settings_menu,3=>self.edit_menu,_=>self.view_menu};
        let top=anchor.y+anchor.height as i32+(MENU_PADDING*s)as i32;
        let height=if menu==4 {(MENU_ROW_HEIGHT*s).min((self.status.y-top).max(0) as u32/8)}else{MENU_ROW_HEIGHT*s};
        Some(Viewport{x:anchor.x+4*s as i32,y:top+(index as u32*height) as i32,
            width:208*s-8*s,height})
    }
    // ------------------------=
    // FUNC: with_favorites
    // DESC: Reclaims the favorites rail for page content when the user hides it.
    // ------------------=
    pub fn with_favorites(mut self,visible:bool)->Self {
        if !visible {let h=self.favorites.height;self.content.y-=h as i32;self.content.height+=h;
            self.favorites.height=0;self.favorite.height=0;self.favorites_previous.height=0;self.favorites_next.height=0;}
        self
    }
    // ------------------------=
    // FUNC: with_tab_count
    // DESC: Keeps the add-tab control immediately after the last visible tab without moving window controls.
    // ------------------=
    pub fn with_tab_count(mut self,count:usize)->Self {
        if let Some((last,_))=count.checked_sub(1).and_then(|index|self.tab(index,count)) {
            self.new_tab.y=last.y+(2*self.scale) as i32;
            self.new_tab.x=last.x+last.width as i32+(8*self.scale) as i32;
        }
        self
    }
    // ------------------------=
    // FUNC: new
    // DESC: Lays out scalable shell chrome while preserving distinct hit targets and page bounds.
    // ------------------=
    pub fn new(width: u32, height: u32, scale: u32) -> Option<Self> {
        if !(1..=4).contains(&scale) || width > i32::MAX as u32 || height > i32::MAX as u32
            || width < 760 * scale || height < 304 * scale { return None; }
        let gap = crate::skin::GAP * scale;
        let gutter = crate::skin::GUTTER * scale;
        let control = crate::skin::CONTROL_HEIGHT * scale;
        let title_height = 48 * scale;
        let toolbar_height = control + 2 * gap;
        let status_height = 24 * scale;
        let tab_height = 36 * scale;
        let menu_height=32*scale;
        let tabs_y = title_height + menu_height;
        let y = tabs_y + tab_height + gap;
        let rect = |x: u32, y: u32, width, height| Viewport { x: x as i32, y: y as i32, width, height };
        let address_x = gutter + 3 * (control + gap);
        let menu_x = width - gutter - control;
        let downloads_x = menu_x - gap - control;
        let window_control = 26 * scale;
        let close_x = width - 12 * scale - window_control;
        let favorites_y = tabs_y + tab_height + toolbar_height;
        let content_y = favorites_y + 36*scale;
        Some(Self {
            scale,
            file_menu:rect(gutter,title_height,56*scale,menu_height),
            settings_menu:rect(gutter+64*scale,title_height,88*scale,menu_height),
            edit_menu:rect(gutter+160*scale,title_height,56*scale,menu_height),
            view_menu:rect(gutter+224*scale,title_height,64*scale,menu_height),
            title: rect(0, 0, width, title_height),
            tabs: rect(16 * scale, tabs_y, width - 176 * scale, tab_height),
            new_tab: rect(width - 152 * scale, tabs_y + 2 * scale, 32 * scale, 32 * scale),
            back: rect(gutter, y, control, control),
            forward: rect(gutter + control + gap, y, control, control),
            reload: rect(gutter + 2 * (control + gap), y, control, control),
            address: rect(address_x, y, downloads_x - gap - address_x, control),
            go: rect(0, 0, 0, 0),
            downloads: rect(downloads_x, y, control, control),
            menu: rect(menu_x, y, control, control),
            minimize: rect(close_x - 2 * (window_control + gap), (title_height - window_control) / 2, window_control, window_control),
            maximize: rect(close_x - window_control - gap, (title_height - window_control) / 2, window_control, window_control),
            close: rect(close_x, (title_height - window_control) / 2, window_control, window_control),
            content: rect(0, content_y, width, height - content_y - status_height),
            status: rect(0, height - status_height, width, status_height),
            favorites: rect(0,favorites_y,width,36*scale),
            favorite: rect(gutter,favorites_y+4*scale,28*scale,28*scale),
            favorites_previous: rect(width-gutter-64*scale,favorites_y+4*scale,28*scale,28*scale),
            favorites_next: rect(width-gutter-28*scale,favorites_y+4*scale,28*scale,28*scale),
            download_card: rect(gutter,height-status_height-80*scale,width-2*gutter,72*scale),
            download_save: rect(width-gutter-212*scale,height-status_height-60*scale,96*scale,36*scale),
            download_discard: rect(width-gutter-108*scale,height-status_height-60*scale,96*scale,36*scale),
        })
    }
    // ------------------------=
    // FUNC: hit
    // DESC: Routes page versus native chrome clicks without treating padding as a control.
    // ------------------=
    pub fn hit(&self, x: i32, y: i32) -> Option<Control> {
        for (bounds, control) in [
            (self.file_menu,Control::FileMenu),(self.settings_menu,Control::SettingsMenu),
            (self.back, Control::Back), (self.forward, Control::Forward),
            (self.reload, Control::Reload), (self.address, Control::Address),
            (self.go, Control::Go), (self.content, Control::Content),
            (self.downloads, Control::Downloads), (self.menu, Control::Menu),
            (self.minimize, Control::Minimize), (self.maximize, Control::Maximize),
            (self.close, Control::Close),
            (self.new_tab, Control::NewTab),
            (self.favorite,Control::Favorite),(self.favorites_previous,Control::FavoritesPrevious),
            (self.favorites_next,Control::FavoritesNext),
        ] {
            if bounds.local(x, y).is_some() { return Some(control); }
        }
        None
    }
    // ------------------------=
    // FUNC: favorite_slots
    // DESC: Keeps readable favorites targets and reserves fixed overflow controls.
    // ------------------=
    pub fn favorite_slots(&self)->usize {let scale=self.scale;((self.favorites.width-144*scale)/(144*scale)).max(1) as usize}
    // ------------------------=
    // FUNC: favorite_item
    // DESC: Shares exact favorite row geometry between painting and pointer dispatch.
    // ------------------=
    pub fn favorite_item(&self,index:usize)->Option<Viewport> {
        if index>=self.favorite_slots() {return None;}let scale=self.scale;
        Some(Viewport{x:((52+144*index as u32)*scale) as i32,y:self.favorites.y+(4*scale) as i32,width:136*scale,height:28*scale})
    }
    // ------------------------=
    // FUNC: tab
    // DESC: Gives each of up to eight native tab slots distinct title and close hit areas at every supported scale.
    // ------------------=
    pub fn tab(&self, index: usize, count: usize) -> Option<(Viewport, Viewport)> {
        if count == 0 || count > 8 || index >= count {return None;}
        let scale = self.scale;
        let slot = (self.tabs.width / count as u32).min(232 * scale);
        let tab = Viewport { x: self.tabs.x + (index as u32 * slot) as i32,
            y: self.tabs.y, width: slot.saturating_sub(8 * scale), height: self.tabs.height };
        let close_inset = (40 * scale).min(tab.width / 2 + 12 * scale);
        let close = Viewport { x: tab.x + tab.width as i32 - close_inset as i32,
            y: tab.y + (6 * scale) as i32, width: 24 * scale, height: 24 * scale };
        Some((tab, close))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // ------------------------=
    // FUNC: menus_and_url_settings_have_distinct_targets
    // DESC: Checks menu adjacency, URL gear placement and bounded dropdown rows across scales.
    // ------------------=
    #[test]
    fn menus_and_url_settings_have_distinct_targets() {
        for s in 1..=4 {let l=Layout::new(900*s,600*s,s).unwrap();
            assert_eq!(l.settings_menu.x,l.file_menu.x+l.file_menu.width as i32+(8*s) as i32);
            assert_eq!(l.downloads.x,l.address.x+l.address.width as i32+(8*s) as i32);
            assert_eq!(l.menu.x,l.downloads.x+l.downloads.width as i32+(8*s) as i32);
            for x in [14,36,58] {assert_eq!(l.hit(x*s as i32,14*s as i32),None);}
            assert_eq!(l.go.width,0);
            assert_eq!(l.hit(l.file_menu.x+1,l.file_menu.y+1),Some(Control::FileMenu));
            assert_eq!(l.hit(l.settings_menu.x+1,l.settings_menu.y+1),Some(Control::SettingsMenu));
            assert!(l.menu_item(2,1).is_none());assert!(l.menu_item(0,0).is_none());
            assert!(l.menu_item(3,0).is_some());assert!(l.menu_item(3,1).is_none());
            assert!(l.menu_item(4,7).is_some());assert!(l.menu_item(4,8).is_none());
            assert!(l.edit_menu.x>l.settings_menu.x+l.settings_menu.width as i32);
            assert!(l.view_menu.x>l.edit_menu.x+l.edit_menu.width as i32);
            for i in 0..4 {let r=l.find_control(i);assert!(l.content.local(r.x,r.y).is_some());
                if i<3 {assert!(r.x+r.width as i32<=l.find_control(i+1).x);}}
            for i in 0..3 {let r=l.menu_item(1,i).unwrap();assert_eq!(r.height,MENU_ROW_HEIGHT*s);assert!(r.x+(r.width as i32)<900*s as i32);}
        }
    }
    // ------------------------=
    // FUNC: favorites_stay_between_navigation_and_content
    // DESC: Verifies readable overflow slots and independent star, page and navigation hits at every scale.
    // ------------------=
    #[test] fn favorites_stay_between_navigation_and_content() {
        for scale in 1..=4 {for width in [760,1024,1920] {
            let l=Layout::new(width*scale,480*scale,scale).unwrap();
            assert_eq!(l.favorites.y+l.favorites.height as i32,l.content.y);
            assert!(l.address.y+l.address.height as i32<=l.favorites.y);
            assert_eq!(l.hit(l.favorite.x,l.favorite.y),Some(Control::Favorite));
            let mut right=l.favorite.x+l.favorite.width as i32;
            for i in 0..l.favorite_slots() {let r=l.favorite_item(i).unwrap();assert!(r.x>right);right=r.x+r.width as i32;
                assert!(l.favorites.local(r.x,r.y).is_some());assert!(l.content.local(r.x,r.y).is_none());
            }assert!(right<l.favorites_previous.x);assert!(l.favorite_item(l.favorite_slots()).is_none());
        }}
    }
    // ------------------------=
    // FUNC: tab_targets_never_overlap_navigation
    // DESC: Exercises all supported tab counts and scales, including separate close and new-tab targets.
    // ------------------=
    #[test]
    fn tab_targets_never_overlap_navigation() {
        for scale in 1..=4 {
            let layout=Layout::new(760*scale,304*scale,scale).unwrap().with_download_list(8);
            for count in 1..=8 {
                let mut right=layout.tabs.x;
                for index in 0..count {
                    let (tab,close)=layout.tab(index,count).unwrap();
                    assert!(tab.x>=right);
                    assert!(tab.local(close.x,close.y).is_some());
                    assert!(tab.local(close.x+close.width as i32-1,close.y+close.height as i32-1).is_some());
                    for y in 0..close.height {for x in 0..close.width {
                        assert!(crate::tab_style::contains(tab.width,tab.height,
                            (close.x-tab.x) as u32+x,(close.y-tab.y) as u32+y));
                    }}
                    assert!(tab.y+tab.height as i32<=layout.address.y);
                    right=tab.x+tab.width as i32;
                }
                assert!(right<layout.new_tab.x);
                let fitted=Layout::new(760*scale,304*scale,scale).unwrap().with_tab_count(count);
                assert_eq!(fitted.new_tab.x,right+(8*scale) as i32);
                assert_eq!(fitted.hit(fitted.new_tab.x,fitted.new_tab.y),Some(Control::NewTab));
                for y in 0..fitted.new_tab.height {for x in 0..fitted.new_tab.width {
                    assert_eq!(fitted.hit(fitted.new_tab.x+x as i32,fitted.new_tab.y+y as i32),Some(Control::NewTab));
                }}
            }
            assert_eq!(layout.hit(layout.new_tab.x,layout.new_tab.y),Some(Control::NewTab));
            assert!(layout.tab(0,0).is_none());
            assert!(layout.tab(0,9).is_none());
        }
    }
    // ------------------------=
    // FUNC: download_consent_stays_inside_viewport_with_separate_actions
    // DESC: Checks native save-card geometry at minimum size and every supported scale.
    // ------------------=
    #[test]
    fn download_consent_stays_inside_viewport_with_separate_actions() {
        for scale in 1..=4 {
            assert!(Layout::new(760*scale,304*scale-1,scale).is_none());
            let layout=Layout::new(760*scale,304*scale,scale).unwrap();
            for button in [layout.download_save,layout.download_discard] {
                assert!(layout.download_card.local(button.x,button.y).is_some());
                assert!(layout.download_card.local(button.x+button.width as i32-1,button.y+button.height as i32-1).is_some());
            }
            assert!(layout.content.local(layout.download_card.x,layout.download_card.y).is_some());
            assert!(layout.content.local(layout.download_card.x+layout.download_card.width as i32-1,
                layout.download_card.y+layout.download_card.height as i32-1).is_some());
            assert!(layout.download_save.x+(layout.download_save.width as i32)<layout.download_discard.x);
        }
    }
    // ------------------------=
    // FUNC: resizing_preserves_chrome_and_changes_content_bounds
    // DESC: Verifies proportional sizing, nonoverlap and correct hit targets at each supported scale.
    // ------------------=
    #[test]
    fn resizing_preserves_chrome_and_changes_content_bounds() {
        for scale in 1..=4 {
            let small = Layout::new(760 * scale, 480 * scale, scale).unwrap();
            let large = Layout::new(1160 * scale, 760 * scale, scale).unwrap();
            assert_eq!(large.address.width - small.address.width, 400 * scale);
            assert_eq!(large.content.height - small.content.height, 280 * scale);
            assert_eq!(small.hit(small.back.x, small.back.y), Some(Control::Back));
            assert_eq!(small.hit(small.back.x + small.back.width as i32, small.back.y), None);
            assert_eq!(small.hit(0, small.content.y), Some(Control::Content));
            assert_eq!(small.hit(0, small.status.y), None);
            assert_eq!(small.content.y as u32 + small.content.height, small.status.y as u32);
            assert!(small.address.width >= 300 * scale);
        }
        assert!(Layout::new(639, 480, 1).is_none());
        assert!(Layout::new(u32::MAX, 480, 1).is_none());
        assert!(Layout::new(640, 480, 0).is_none());
    }
    // ------------------------=
    // FUNC: every_control_has_an_independent_hit_target
    // DESC: Verifies every design-kit control and its outer edges at all supported scales.
    // ------------------=
    #[test]
    fn every_control_has_an_independent_hit_target() {
        for scale in 1..=4 {
            let layout = Layout::new(760 * scale, 480 * scale, scale).unwrap();
            let controls = [
                (layout.back, Control::Back), (layout.forward, Control::Forward),
                (layout.reload, Control::Reload), (layout.address, Control::Address),
                (layout.downloads, Control::Downloads),
                (layout.menu, Control::Menu), (layout.minimize, Control::Minimize),
                (layout.maximize, Control::Maximize), (layout.close, Control::Close),
            ];
            for (bounds, control) in controls {
                assert_eq!(layout.hit(bounds.x, bounds.y), Some(control));
                assert_eq!(layout.hit(bounds.x + bounds.width as i32 - 1,
                    bounds.y + bounds.height as i32 - 1), Some(control));
                assert_eq!(layout.hit(bounds.x + bounds.width as i32, bounds.y), None);
                for (other, other_control) in controls {
                    if control != other_control {
                        assert!(other.local(bounds.x, bounds.y).is_none());
                    }
                }
            }
        }
    }
}
