//! Inactive buffers live outside the kernel stack. Only the local desktop owns this store.
use super::*;
use crate::ui::{
    editor_tools::Language,
    text_editor::{DOCUMENT_NAME_CAPACITY, DOCUMENT_PATH_CAPACITY, TAB_LIMIT},
};

struct ParkedDocument {
    buffer: TextDocument,
    path: [u8; DOCUMENT_PATH_CAPACITY],
    path_len: usize,
    name: [u8; DOCUMENT_NAME_CAPACITY],
    name_len: usize,
    revision: crate::storage::editor_objects::MemoryRevision,
    language: Language,
    scroll: usize,
}
impl ParkedDocument {
    const EMPTY: Self = Self {
        buffer: TextDocument::new(),
        path: [0; DOCUMENT_PATH_CAPACITY],
        path_len: 0,
        name: [0; DOCUMENT_NAME_CAPACITY],
        name_len: 0,
        revision: None,
        language: Language::Plain,
        scroll: 0,
    };

    // ------------------------=
    // FUNC: exchange
    // DESC: Exchanges complete document state, including undo history and optimistic save version.
    // ------------------=
    fn exchange(&mut self, console: &mut ConsoleRuntime) {
        use core::mem::swap;
        swap(&mut self.buffer, &mut console.editor_document);
        swap(&mut self.path, &mut console.editor_document_path);
        swap(&mut self.path_len, &mut console.editor_document_path_length);
        swap(&mut self.name, &mut console.editor_document_name);
        swap(&mut self.name_len, &mut console.editor_document_name_length);
        swap(&mut self.revision, &mut console.editor_memory_revision);
        swap(&mut self.language, &mut console.editor_tools.language);
        swap(&mut self.scroll, &mut console.editor_scroll_row);
    }
}
static mut PARKED: [ParkedDocument; TAB_LIMIT] = [const { ParkedDocument::EMPTY }; TAB_LIMIT];
impl ConsoleRuntime {
    // ------------------------=
    // FUNC: switch_editor_tab
    // DESC: Restores an open buffer and invalidates pending operations bound to the previous buffer.
    // ------------------=
    pub(super) fn switch_editor_tab(&mut self, index: usize) {
        if self.output.remote.is_some() || index == self.editor_tab || index >= TAB_LIMIT {
            return;
        }
        self.reset_editor_generation();
        self.editor_tools.finish_tool();
        self.editor_tools.notice = b"";
        unsafe {
            PARKED[self.editor_tab].exchange(self);
            PARKED[index].exchange(self);
        }
        self.editor_tab = index;
        self.editor_selection_dragging = false;
        self.editor_scroll_dragging = false;
    }
    // ------------------------=
    // FUNC: new_editor_tab
    // DESC: Allocates an empty tab without discarding any previous buffer.
    // ------------------=
    pub(super) fn new_editor_tab(&mut self) -> bool {
        if self.output.remote.is_some() {
            return false;
        }
        let Some(i) = (0..TAB_LIMIT).find(|i| self.editor_tab_mask & (1 << i) == 0) else {
            self.editor_tools.notice = b"Close a tab to open another document.";
            return false;
        };
        self.switch_editor_tab(i);
        self.editor_tab_mask |= 1 << i;
        self.clear_editor_buffer();
        true
    }
    // ------------------------=
    // FUNC: clear_editor_buffer
    // DESC: Resets active document identity, language, history and viewport together.
    // ------------------=
    pub(super) fn clear_editor_buffer(&mut self) {
        self.editor_document.clear();
        self.editor_document_path_length = 0;
        self.editor_document_name_length = 0;
        self.editor_memory_revision = None;
        self.editor_scroll_row = 0;
        self.editor_tools.language = Language::Plain;
        self.editor_tools.notice = b"";
    }
    // ------------------------=
    // FUNC: close_editor_tab
    // DESC: Releases the active buffer and restores a neighbouring open document.
    // ------------------=
    pub(super) fn close_editor_tab(&mut self) {
        self.editor_document.erase_private();
        self.editor_document_path.fill(0);
        self.editor_document_name.fill(0);
        self.clear_editor_buffer();
        let others = self.editor_tab_mask & !(1 << self.editor_tab);
        if others != 0 {
            self.switch_editor_tab(others.trailing_zeros() as usize);
            self.editor_tab_mask = others;
        } else {
            self.reset_editor_generation();
        }
    }
    // ------------------------=
    // FUNC: parked_dirty_tab
    // DESC: Locates another changed document before closing the window or signing out.
    // ------------------=
    pub(super) fn parked_dirty_tab(&self) -> Option<usize> {
        (0..TAB_LIMIT).find(|&i| {
            self.output.remote.is_none()
                && i != self.editor_tab
                && self.editor_tab_mask & (1 << i) != 0
                && unsafe { !PARKED[i].buffer.is_saved() }
        })
    }
    // ------------------------=
    // FUNC: existing_editor_tab
    // DESC: Finds an already open path, including a modified buffer.
    // ------------------=
    pub(super) fn existing_editor_tab(&self, path: &[u8]) -> Option<usize> {
        if self.editor_document_path[..self.editor_document_path_length] == *path {
            return Some(self.editor_tab);
        }
        (0..TAB_LIMIT).find(|&i| {
            self.output.remote.is_none()
                && i != self.editor_tab
                && self.editor_tab_mask & (1 << i) != 0
                && unsafe {
                    let tab = &PARKED[i];
                    tab.path[..tab.path_len] == *path
                }
        })
    }
    // ------------------------=
    // FUNC: publish_editor_tabs
    // DESC: Supplies only lightweight tab labels and active state to the shared native painter.
    // ------------------=
    pub(super) fn publish_editor_tabs(&self, view: &mut crate::ui::editor_tools::Presentation) {
        view.tab_mask = self.editor_tab_mask;
        view.active_tab = self.editor_tab;
        for i in 0..TAB_LIMIT {
            if self.output.remote.is_some() || self.editor_tab_mask & (1 << i) == 0 {
                continue;
            }
            let name = if self.editor_tab == i {
                &self.editor_document_name[..self.editor_document_name_length]
            } else {
                unsafe {
                    let tab = &PARKED[i];
                    &tab.name[..tab.name_len]
                }
            };
            view.tab_names[i][..name.len()].copy_from_slice(name);
            view.tab_lengths[i] = name.len();
        }
    }
    // ------------------------=
    // FUNC: clear_editor_tabs
    // DESC: Clears retained tab state at window teardown and session handoff.
    // ------------------=
    pub(super) fn clear_editor_tabs(&mut self) {
        if self.output.remote.is_some() {
            return;
        }
        for i in 0..TAB_LIMIT {
            if self.editor_tab_mask & (1 << i) != 0 {
                unsafe {
                    PARKED[i].buffer.erase_private();
                    PARKED[i].path.fill(0);
                    PARKED[i].name.fill(0);
                }
            }
        }
        self.editor_document.erase_private();
        self.clear_editor_buffer();
        self.editor_tab_mask = 1;
        self.editor_tab = 0;
    }
}
