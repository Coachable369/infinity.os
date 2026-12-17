#[path="../kernel/ui/geometry.rs"] mod geometry;
#[path="../kernel/ui/app_scene.rs"] mod app_scene;
#[path = "../kernel/ui/session_state.rs"]
mod session_state;
#[path = "../kernel/ui/spatial.rs"]
mod spatial;
use spatial::*;
#[test]
// ------------------------=
// FUNC: tab_controls_have_real_gutters
// DESC: Verifies glowing tab controls retain a noninteractive gutter between adjacent hit bounds.
// ------------------=
fn tab_controls_have_real_gutters() {
    for index in 0..2 {
        let (x, _, width, _) = spatial_tab(index, false);
        let (next, _, _, _) = spatial_tab(index + 1, false);
        assert!(next >= x + width + 12);
    }
}
#[test]
// ------------------------=
// FUNC: spatial_workspace_excludes_independent_surfaces
// DESC: Ensures Holographic Desktop and World Shift are not exposed as Spatial Desktop tabs.
// ------------------=
fn spatial_workspace_excludes_independent_surfaces() {
    assert_eq!(TABS, [b"Gravity Wall".as_slice(), b"Matter Shelf", b"Constellations"]);
}
#[test]
// ------------------------=
// FUNC: editor_save_buttons_are_explicit_and_safe
// DESC: Exercises shared button geometry and excludes add-another for category and delete confirmations.
// ------------------=
fn editor_save_buttons_are_explicit_and_safe() {
    for mode in [2,4,5] {
        for (i,(x,y,w,h)) in EDITOR_BUTTONS.iter().copied().enumerate() {
            assert_eq!(editor_action(mode,2,(x+w/2) as i32,(y+h/2) as i32),Some([EditorAction::Cancel,EditorAction::Save,EditorAction::SaveAndAdd][i]));
        }
    }
    for mode in [1,3,6] {assert_eq!(editor_action(mode,2,700,540),None);}
    assert_eq!(editor_action(2,2,110,400),None);
    assert_eq!(editor_action(2,3,700,540),None);
}
#[test]
// ------------------------=
// FUNC: categories_rings_and_world_appearance_roundtrip
// DESC: Verifies idea assignment, unique rings, zoom geometry, and durable world appearance without external services.
// ------------------=
fn categories_rings_and_world_appearance_roundtrip() {
    let owner = [1; 16];
    let mut s = SpatialState::new(owner);
    for name in [b"Ideas".as_slice(), b"Projects", b"Research", b"Personal"] {
        let group = s.add_category(owner, name).unwrap();
        let mut idea = clipping();
        idea.collection = group as u8;
        let id = s.gather(owner, idea).unwrap();
        assert_eq!(s.items[id].unwrap().collection, group as u8);
        assert_eq!(
            ring_hit(&s, 500 + ring_radius(&s, group) as i32, 475),
            Some(group as u8)
        );
    }
    assert_eq!(s.add_category(owner, b"ideas"), Err(Error::Invalid));
    assert_eq!(s.add_category(owner, b"More"), Err(Error::Capacity));
    let before = ring_card(&s, 1);
    s.ring_zoom[1] = 255;
    assert_ne!(ring_card(&s, 1), before);
    s.world_enabled = true;
    s.active_world = 2;
    s.world_icons = [0, 1, 2, 3];
    s.world_accents[2] = 0x123456;
    s.world_primary[2] = 0x102030;
    s.world_skin[2] = 1;
    assert_eq!(
        SpatialState::decode(owner, &s.encode(owner).unwrap()),
        Ok(s)
    );
}
#[test]
// ------------------------=
// FUNC: legacy_spatial_record_migrates_without_losing_ideas
// DESC: Reconstructs the previous zero-extension wire format and verifies bounded migration.
// ------------------=
fn legacy_spatial_record_migrates_without_losing_ideas() {
    let owner = [1; 16];
    let mut s = SpatialState::new(owner);
    s.gather(owner, clipping()).unwrap();
    let mut bytes = s.encode(owner).unwrap();
    bytes[26..29].fill(0);
    bytes[7264..7408].fill(0);
    let sum = bytes[..STATE_BYTES - 4].iter().fold(2166136261u32, |v, b| {
        (v ^ u32::from(*b)).wrapping_mul(16777619)
    });
    bytes[STATE_BYTES - 4..].copy_from_slice(&sum.to_le_bytes());
    let restored = SpatialState::decode(owner, &bytes).unwrap();
    assert_eq!(restored.items, s.items);
    assert!(!restored.categories[0].get().is_empty());
    assert_eq!(
        SpatialState::decode(owner, &restored.encode(owner).unwrap()),
        Ok(restored)
    );
}
#[test]
// ------------------------=
// FUNC: collection_controls_share_drop_geometry_and_preserve_sources
// DESC: Tests destination boundaries, non-mutating previews, and confirmed metadata-only organization.
// ------------------=
fn collection_controls_share_drop_geometry_and_preserve_sources() {
    let owner = [1; 16];
    let mut state = SpatialState::new(owner);
    let index = state.gather(owner, clipping()).unwrap();
    let source = state.items[index].unwrap();
    for group in 0..WORLD_COUNT {
        let (x, y, w, h) = collection_card(group);
        assert_eq!(collection_hit(x as i32, y as i32), Some(group as u8));
        assert_eq!(
            collection_hit((x + w - 1) as i32, (y + h - 1) as i32),
            Some(group as u8)
        );
        assert_eq!(collection_hit((x + w) as i32, y as i32), None);
        assert_eq!(collection_hit(x as i32, (y + h) as i32), None);
        let before = state;
        let request = DropRequest::new(&state, index, DropTarget::Collection(group as u8)).unwrap();
        assert_eq!(state, before);
        let DropTarget::Collection(destination) = request.target else {
            panic!()
        };
        state
            .place(owner, index, destination, x.min(710) as u16, 230)
            .unwrap();
        let result = state.items[index].unwrap();
        assert_eq!(result.collection, group as u8);
        assert_eq!(
            (result.object, result.path, result.text),
            (source.object, source.path, source.text)
        );
    }
    assert_eq!(collection_hit(-1, 750), None);
    assert_eq!(collection_hit(1000, 750), None);
}

#[test]
// ------------------------=
// FUNC: gravity_actions_are_compact_distinct_and_bounded
// DESC: Verifies primary and overflow actions retain separate usable targets inside the action dock.
// ------------------=
fn gravity_actions_are_compact_distinct_and_bounded() {
    let first = gravity_primary_action(0);
    let second = gravity_primary_action(1);
    let more = gravity_overflow_button();
    for (index,bounds) in [first,second,more].iter().enumerate() {
        assert_eq!(gravity_footer_hover((bounds.0+bounds.2/2) as i32,(bounds.1+bounds.3/2) as i32),Some(index));
        assert_eq!(gravity_footer_hover((bounds.0+bounds.2) as i32,bounds.1 as i32),None);
    }
    assert!(first.0 + first.2 < second.0);
    assert!(second.0 + second.2 < more.0);
    assert!(more.0 + more.2 <= 1000 && more.1 + more.3 <= 900);
    for index in 0..4 {
        let row = gravity_overflow_action(index);
        assert!(contains(row, (row.0 + 1) as i32, (row.1 + 1) as i32));
        assert!(row.0 + row.2 <= 1000 && row.1 + row.3 <= 900);
        if index != 0 {
            let previous = gravity_overflow_action(index - 1);
            assert!(previous.1 + previous.3 < row.1);
        }
    }
}

#[test]
// ------------------------=
// FUNC: center_orb_pulse_expands_fades_and_wraps
// DESC: Verifies staggered halo phases expand continuously, fade as they grow, and restart cleanly.
// ------------------=
fn center_orb_pulse_expands_fades_and_wraps() {
    let start = orb_pulse(0, 0);
    let middle = orb_pulse(30, 0);
    let end = orb_pulse(59, 0);
    assert!(start.0 < middle.0 && middle.0 < end.0);
    assert!(start.1 > middle.1 && middle.1 > end.1);
    assert_eq!(orb_pulse(60, 0), start);
    assert_eq!(orb_pulse(0, 1), orb_pulse(20, 0));
    assert_eq!(orb_pulse(0, 2), orb_pulse(40, 0));
}
#[test]
// ------------------------=
// FUNC: carousel_endpoints_retarget_depth_and_activation
// DESC: Exercises all window counts and focus pairs, visible-position retargeting, matching depth hits, and second-click activation.
// ------------------=
fn carousel_endpoints_retarget_depth_and_activation() {
    for zoom in [0, 128, 255] {
        for count in 1..=OVERVIEW_COUNT {
            for first in 0..count {
                let initial = OverviewFrame::new(None, first, zoom, count, 255);
                assert_eq!(initial.order[count - 1], first);
                for next in 0..count {
                    let start = OverviewFrame::new(Some(initial.phase), next, zoom, count, 0);
                    assert_eq!(start.bounds, initial.bounds);
                    let end = OverviewFrame::new(Some(initial.phase), next, zoom, count, 255);
                    assert_eq!(
                        end.bounds,
                        OverviewFrame::new(None, next, zoom, count, 255).bounds
                    );
                    assert_eq!(end.order[count - 1], next);
                    for progress in [1, 64, 128, 192, 254] {
                        let frame =
                            OverviewFrame::new(Some(initial.phase), next, zoom, count, progress);
                        let retarget =
                            OverviewFrame::new(Some(frame.phase), first, zoom, count, 0);
                        assert_eq!(frame.bounds, retarget.bounds);
                        let front = frame.order[count - 1];
                        let (x, y, w, h) = frame.bounds[front];
                        assert_eq!(
                            frame.hit((x + w / 2) as i32, (y + h / 2) as i32),
                            Some(front)
                        );
                        assert!(!overview_activates(next, next, true));
                    }
                    assert_eq!(overview_activates(next, first, false), next == first);
                    // Native-resolution card atlases remain bounded at supported 4K size.
                    let pixels: usize = (0..count)
                        .map(|i| {
                            let a = initial.bounds[i];
                            let b = end.bounds[i];
                            (a.2.max(b.2) * 3840 / 1000 + 24) * (a.3.max(b.3) * 2160 / 1000 + 24)
                        })
                        .sum();
                    assert!(pixels <= 12 * 1024 * 1024);
                }
            }
        }
    }
}
#[test]
// ------------------------=
// FUNC: queued_refresh_waits_for_transition_then_runs
// DESC: Verifies moving and closing scenes retain their pixels without discarding pending refresh work.
// ------------------=
fn queued_refresh_waits_for_transition_then_runs() {
    for elapsed in [0, 99, 100, 220, 1000] {
        assert!(!refresh_due(true, elapsed, true, false));
        assert!(!refresh_due(true, elapsed, false, true));
        assert!(!refresh_due(false, elapsed, false, false));
        assert_eq!(refresh_due(true, elapsed, false, false), elapsed >= 100);
    }
}
#[test]
// ------------------------=
// FUNC: depth_staged_overview_keeps_every_window_reachable
// DESC: Checks containment and exposed hit areas for all small-session stack orders and zoom levels.
// ------------------=
fn depth_staged_overview_keeps_every_window_reachable() {
    for count in 1..=5 {
        for focus in 0..count {
            for zoom in [0, 128, 255] {
                let mut exposed = [false; 5];
                for y in (230..780).step_by(5) {
                    for x in (80..920).step_by(5) {
                        let contains = |index| {
                            let (a, b, w, h) = overview_bounds(index, focus, zoom, count);
                            assert!(a >= 80 && a + w <= 920 && b >= 230 && b + h < 790);
                            x >= a && x < a + w && y >= b && y < b + h
                        };
                        let hit = if contains(focus) {
                            Some(focus)
                        } else {
                            (0..count).find(|&index| contains(index))
                        };
                        if let Some(index) = hit {
                            exposed[index] = true;
                        }
                    }
                }
                assert!(exposed[..count].iter().all(|&visible| visible));
            }
        }
    }
}
#[test]
// ------------------------=
// FUNC: keyboard_navigation_skips_removed_references
// DESC: Exercises sparse collections, reverse traversal, wrapping and the empty state.
// ------------------=
fn keyboard_navigation_skips_removed_references() {
    let mut state = SpatialState::new([1; 16]);
    assert_eq!(next_reference(&state, 15, false), 0);
    state.items[3] = Some(clipping());
    state.items[11] = Some(clipping());
    assert_eq!(next_reference(&state, 0, false), 3);
    assert_eq!(next_reference(&state, 3, false), 11);
    assert_eq!(next_reference(&state, 11, false), 3);
    assert_eq!(next_reference(&state, 3, true), 11);
    state.items[3] = None;
    assert_eq!(next_reference(&state, 11, false), 11);
}
#[test]
// ------------------------=
// FUNC: coalesced_drag_release_preserves_final_placement
// DESC: Verifies final position is identical with zero or many held samples and remains inside the interactive stage.
// ------------------=
fn coalesced_drag_release_preserves_final_placement() {
    let origin = (290, 230);
    let press = (385, 270);
    let release = (600, 520);
    let direct = drag_position(origin, press, release);
    assert_eq!(direct, (505, 480));
    for steps in 1..32 {
        for step in 0..steps {
            let _ = drag_position(
                origin,
                press,
                (385 + 215 * step / steps, 270 + 250 * step / steps),
            );
        }
        assert_eq!(drag_position(origin, press, release), direct);
    }
    assert_eq!(
        drag_position(origin, press, (i32::MIN, i32::MAX)),
        (80, 620)
    );
}
#[test]
// ------------------------=
// FUNC: independent_overview_fits_every_window_and_keeps_zoom_bounded
// DESC: Verifies ten independent identities fit above actions and focused zoom preserves surrounding cards.
// ------------------=
fn independent_overview_fits_every_window_and_keeps_zoom_bounded() {
    for count in 6..=OVERVIEW_COUNT {
        for index in 0..count {
            let r = overview_bounds(index, 0, 0, count);
            assert!(r.0 >= 80 && r.0 + r.2 <= 920);
            assert!(r.1 >= 230 && r.1 + r.3 < 805);
            let frame = OverviewFrame::new(None, 0, 0, count, 255);
            assert!((r.1..r.1+r.3).step_by(6).any(|y| (r.0..r.0+r.2).step_by(6)
                .any(|x| frame.hit(x as i32,y as i32) == Some(index))));
            assert!(overview_bounds(index,index,255,count).2 > overview_bounds(index,index,0,count).2);
            if index != 0 {
                assert!(overview_bounds(index, 0, 255, count).2 <= overview_bounds(0, 0, 255, count).2);
            }
        }
    }
}
#[test]
// ------------------------=
// FUNC: drop_proposals_are_non_mutating_and_reject_invalid_destinations
// DESC: Exercises confirmation staging without modifying references or source identities.
// ------------------=
fn drop_proposals_are_non_mutating_and_reject_invalid_destinations() {
    let mut state = SpatialState::new([1; 16]);
    let index = state.gather([1; 16], clipping()).unwrap();
    let before = state;
    let request = DropRequest::new(&state, index, DropTarget::Collection(3)).unwrap();
    assert_eq!(request.index, index);
    assert_eq!(state, before);
    assert!(DropRequest::new(&state, index, DropTarget::Collection(4)).is_none());
    assert!(DropRequest::new(&state, 16, DropTarget::Editor).is_none());
    assert!(DropRequest::new(&state, 1, DropTarget::Editor).is_none());
    let mut folder = Label::empty();
    folder.set(b"/home/default");
    assert!(DropRequest::new(&state, index, DropTarget::Folder(folder)).is_none());
    state.items[index].as_mut().unwrap().object = [7; 16];
    assert!(DropRequest::new(&state, index, DropTarget::Folder(folder)).is_some());
    folder.set(b"relative");
    assert!(DropRequest::new(&state, index, DropTarget::Folder(folder)).is_none());
}
#[test]
// ------------------------=
// FUNC: shelf_pages_keep_gutters_and_hidden_items_noninteractive
// DESC: Checks shared rendering and hit-test geometry for every shelf page and boundary.
// ------------------=
fn shelf_pages_keep_gutters_and_hidden_items_noninteractive() {
    for focus in 0..16 {
        let mut visible = 0;
        for index in 0..16 {
            if let Some(rect) = shelf_card(index, focus) {
                visible += 1;
                assert_eq!(index / 4, focus / 4);
                assert!(contains(rect, rect.0 as i32, 690));
                assert!(!contains(rect, (rect.0 + rect.2) as i32, 690));
                assert!(!contains(rect, rect.0 as i32, 790));
                assert!(rect.1 >= 690 && rect.1 + rect.3 < 805);
            }
        }
        assert_eq!(visible, 4);
    }
    assert_eq!(shelf_card(16, 16), None);
}
// ------------------------=
// FUNC: clipping
// DESC: Builds a deliberately collected text clipping for behavioral tests.
// ------------------=
fn clipping() -> Item {
    let mut name = Label::empty();
    assert!(name.set(b"Research"));
    let mut text = Label::empty();
    assert!(text.set(b"Collected deliberately"));
    Item {
        object: [0; 16],
        path: Label::empty(),
        name,
        text,
        collection: 0,
        x: 300,
        y: 400,
        links: 0,
        parent: None,
        expanded: false,
    }
}
#[test]
// ------------------------=
// FUNC: idea_tree_visibility_persistence_and_removal
// DESC: Exercises nested ideas, collapse, editing, owner enforcement, durable state and branch removal.
// ------------------=
fn idea_tree_visibility_persistence_and_removal() {
    let owner = [1; 16];
    let mut state = SpatialState::new(owner);
    let root = state.gather(owner, clipping()).unwrap();
    let mut child = clipping();
    child.parent = Some(root as u8);
    let child_index = state.gather(owner, child).unwrap();
    child.parent = Some(child_index as u8);
    let leaf = state.gather(owner, child).unwrap();
    assert!(!state.visible(child_index));
    state.items[root].as_mut().unwrap().expanded = true;
    assert!(state.visible(child_index));
    assert!(!state.visible(leaf));
    state.items[child_index].as_mut().unwrap().expanded = true;
    assert!(state.visible(leaf));
    assert!(state.items[leaf]
        .as_mut()
        .unwrap()
        .text
        .set(b"Updated idea"));
    let encoded = state.encode(owner).unwrap();
    assert_eq!(SpatialState::decode(owner, &encoded).unwrap(), state);
    assert_eq!(state.remove([2; 16], root), Err(Error::Owner));
    assert_eq!(state.branch(root).count_ones(), 3);
    state.place(owner, root, 1, 100, 200).unwrap();
    assert_eq!(state.items[leaf].unwrap().collection, 1);
    assert_eq!(state.items[leaf].unwrap().parent, Some(child_index as u8));
    state.remove(owner, child_index).unwrap();
    assert!(state.items[root].is_some());
    assert!(state.items[leaf].is_none());
    assert!(state.items[child_index].is_none());
    assert_eq!(
        SpatialState::decode(owner, &state.encode(owner).unwrap()).unwrap(),
        state
    );
    child.parent = Some(15);
    assert_eq!(state.gather(owner, child), Err(Error::Invalid));
    state.items[root].as_mut().unwrap().parent = Some(root as u8);
    assert_eq!(
        SpatialState::decode(owner, &state.encode(owner).unwrap()),
        Err(Error::Corrupt)
    );
}
#[test]
// ------------------------=
// FUNC: ownership_relationships_and_roundtrip
// DESC: Verifies cross-user denial, symmetric links, non-destructive removal and durable reload.
// ------------------=
fn ownership_relationships_and_roundtrip() {
    let owner = [1; 16];
    let mut state = SpatialState::new(owner);
    assert_eq!(state.gather([2; 16], clipping()), Err(Error::Owner));
    let a = state.gather(owner, clipping()).unwrap();
    let b = state.gather(owner, clipping()).unwrap();
    state.connect(owner, a, b).unwrap();
    state.place(owner, b, 3, 900, 100).unwrap();
    assert_eq!(state.items[a].unwrap().links, 1 << b);
    assert_eq!(state.items[b].unwrap().links, 1 << a);
    let bytes = state.encode(owner).unwrap();
    assert_eq!(SpatialState::decode(owner, &bytes), Ok(state));
    assert_eq!(SpatialState::decode([2; 16], &bytes), Err(Error::Owner));
    state.remove(owner, a).unwrap();
    assert_eq!(state.items[b].unwrap().links, 0);
    let before = state;
    assert_eq!(state.place(owner, b, 4, 0, 0), Err(Error::Invalid));
    assert_eq!(state, before);
    let mut corrupt = bytes;
    corrupt[500] ^= 1;
    assert_eq!(SpatialState::decode(owner, &corrupt), Err(Error::Corrupt));
    assert_eq!(
        SpatialState::decode(owner, &bytes[..100]),
        Err(Error::Corrupt)
    );
}
#[test]
// ------------------------=
// FUNC: capacity_and_clear_are_bounded
// DESC: Verifies fixed resource limits, explicit removal and slot reuse without overwriting content.
// ------------------=
fn capacity_and_clear_are_bounded() {
    let owner = [1; 16];
    let mut state = SpatialState::new(owner);
    for i in 0..ITEM_COUNT {
        assert_eq!(state.gather(owner, clipping()), Ok(i));
    }
    let before = state;
    assert_eq!(state.gather(owner, clipping()), Err(Error::Capacity));
    assert_eq!(state, before);
    state.remove(owner, 7).unwrap();
    assert_eq!(state.gather(owner, clipping()), Ok(7));
    assert_eq!(state.connect(owner, 1, 1), Err(Error::Missing));
    assert!(!Label::<4>::empty().set(b"oversized"));
}

#[test]
// ------------------------=
// FUNC: geometry_matches_hits_and_clamps_placement
// DESC: Tests actual card geometry at zoom endpoints, gutters, free placement and z-order.
// ------------------=
fn geometry_matches_hits_and_clamps_placement() {
    for zoom in [0, 64, 128, 255] {
        for focus in 0..5 {
            for i in 0..5 {
                let rect = overview_card(i, focus, zoom);
                assert!(contains(rect, rect.0 as i32 + 1, rect.1 as i32 + 1));
                assert!(!contains(rect, (rect.0 + rect.2) as i32, rect.1 as i32));
                assert!(rect.0 + rect.2 <= 900 && rect.1 + rect.3 <= 740);
            }
        }
    }
    for i in 0..4 {
        let rect = world_card(i);
        assert!(!contains(rect, (rect.0 + rect.2 + 1) as i32, rect.1 as i32));
    }
    let mut state = SpatialState::new([1; 16]);
    let a = state.gather([1; 16], clipping()).unwrap();
    let b = state.gather([1; 16], clipping()).unwrap();
    assert_eq!(hit_item(&state, 301, 401), Some(b));
    state.remove([1; 16], b).unwrap();
    assert_eq!(hit_item(&state, 301, 401), Some(a));
    state.place([1; 16], a, 2, 1000, 1000).unwrap();
    assert_eq!(item_card(a, &state.items[a].unwrap()), (710, 620, 190, 110));
    assert_eq!(hit_item(&state, 79, 229), None);
}

#[test]
// ------------------------=
// FUNC: world_layout_survives_roundtrip
// DESC: Verifies per-world app visibility, placement, identity label and navigation state survive serialization.
// ------------------=
fn world_layout_survives_roundtrip() {
use session_state::{DesktopResumeSurface, DesktopSessionLayout, WindowPlacement};
    let mut state = SpatialState::new([3; 16]);
    let placement = WindowPlacement::new(100, 120, 600, 500, false, true);
    let layout = DesktopSessionLayout {
        home: placement,
        editor: placement,
        command: placement,
        task_manager: placement,
        settings: placement,
        desktop_item_positions: [[0; 2]; 7],
        focused_surface: DesktopResumeSurface::TextEditor,
        settings_section: 0,
        settings_expanded_row: None,
        settings_scroll_offset: 0,
        input_preferences: [0; 8],
        app_drawer_left: false,
        app_drawer_floating: [301, 201],
        widget_transparency:57, weather_position:[789,654], widgets: 0x8000_0100_0123_4567,
    };
    state.worlds[2].layout = Some(layout);
    state.worlds[2].name.set(b"Research");
    state.worlds[2].location.set(b"/home/default/documents");
    state.worlds[2]
        .editor
        .set(b"/home/default/documents/research.txt");
    state.active_world = 2;
    state.reduced_motion = true;
    let bytes = state.encode([3; 16]).unwrap();
    assert_eq!(SpatialState::decode([3; 16], &bytes), Ok(state));
    state.active_world = 4;
    assert_eq!(state.encode([3; 16]), Err(Error::Invalid));
}

#[test]
// ------------------------=
// FUNC: carousel_preserves_circular_neighbours
// DESC: Every selection places its next app to the right and previous app to the left, including wraparound.
// ------------------=
fn carousel_preserves_circular_neighbours() {
    for count in 3..=5 {
        for focus in 0..count {
            let center = spatial::overview_bounds(focus, focus, 0, count);
            let next = spatial::overview_bounds((focus + 1) % count, focus, 0, count);
            let previous = spatial::overview_bounds((focus + count - 1) % count, focus, 0, count);
            assert!(previous.0 < center.0);
            assert!(next.0 > center.0);
        }
    }
}

#[test]
// ------------------------=
// FUNC: galaxy_hierarchy_motion_and_camera
// DESC: Verifies root and child visibility, orbital depth, a continuous approach, and reverse depth order for hit tests.
// ------------------=
fn galaxy_hierarchy_motion_and_camera() {
    let mut state=SpatialState::new([1;16]);
    state.items[0]=Some(clipping());
    state.selected_ring=state.items[0].unwrap().collection;
    state.items[1]=Some(Item{parent:Some(0),..clipping()});
    state.items[2]=Some(Item{parent:Some(1),..clipping()});
    state.categories[0].set(b"Research");
    state.categories[1].set(b"Engineering");
    let view=galaxy::Camera{aspect:1000,planet:None,overview:false,formation:[255;16],phase:0,approach:255,origin:(500,480)};
    let sun=view.sun(&state,usize::from(state.selected_ring)).unwrap();
    let planet=view.body(&state,0).unwrap();
    assert_ne!(planet.sprite,sun.sprite);
    let moon=view.body(&state,1).unwrap();
    let later=galaxy::Camera{phase:317,..view};
    let moving=later.body(&state,0).unwrap();
    let satellite=later.body(&state,1).unwrap();
    assert_ne!((planet.x,planet.y),(moving.x,moving.y));
    assert_ne!((moon.x-planet.x,moon.y-planet.y),(satellite.x-moving.x,satellite.y-moving.y));
    assert_eq!(sun.x,later.sun(&state,usize::from(state.selected_ring)).unwrap().x);
    let wide=galaxy::Camera{overview:true,..view};
    assert_ne!(wide.sun(&state,0).unwrap().x,wide.sun(&state,1).unwrap().x);
    let group=usize::from(state.selected_ring);
    for t in [0,64,128,191,255] {
        let inward=galaxy::Camera{approach:t,..view};
        let outward=galaxy::Camera{overview:true,approach:255-t,..view};
        let tip=inward.spiral(group,64,0);
        assert_eq!(inward.project(group,tip),outward.project(group,tip));
        let sun=inward.sun(&state,group).unwrap();
        assert_eq!((sun.x,sun.y),(inward.project(group,tip).0,inward.project(group,tip).1));
    }
    assert!(wide.sun(&state,2).is_none());
    state.categories[2].set(b"New system");
    assert!(wide.sun(&state,2).is_some());
    assert_eq!(wide.zoom_target(&state,99),Some(group));
    assert_eq!(view.zoom_target(&state,1),Some(0));
    assert_eq!(galaxy::Camera{planet:Some(0),..view}.zoom_target(&state,0),None);
    assert_ne!(gravity_zoom_button(false),gravity_zoom_button(true));
    let arrival=galaxy::Camera{planet:Some(0),origin:(planet.x,planet.y),approach:0,..view};
    let initial=arrival.body(&state,0).unwrap();
    assert_eq!((initial.x,initial.y),(planet.x,planet.y));
    let orbit=galaxy::Camera{approach:255,..arrival};
    assert_eq!((orbit.body(&state,0).unwrap().x,orbit.body(&state,0).unwrap().y),(500,480));
    assert!(orbit.body(&state,1).is_some() && orbit.body(&state,2).is_some());
    let (order,n)=orbit.order(&state);
    assert_eq!(n,3);
    assert!(orbit.body(&state,order[0]).unwrap().depth<=orbit.body(&state,order[1]).unwrap().depth);
}
