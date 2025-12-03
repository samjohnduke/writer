use gpui::*;
use gpui_component::{v_flex, h_flex, tree::{tree, TreeState, TreeItem, TreeEntry}, list::ListItem, IconName};
use std::collections::HashMap;
use std::hash::Hash;
use std::fmt::Debug;

/// Represents a drop operation result
#[derive(Clone, Debug)]
pub struct DropResult<ItemId> {
    pub dragged_id: ItemId,
    pub target_id: ItemId,
    pub kind: DropKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropKind {
    Before, // as sibling before target
    Into,   // as child of target
    After,  // as sibling after target
}

/// Trait for items that can be dragged and dropped in a tree
pub trait DraggableItem: Clone + Debug + 'static {
    /// The ID type for this item (must be Clone, Copy, Eq, Hash, Debug)
    type ItemId: Clone + Copy + Eq + Hash + Debug + 'static;
    
    /// Get a unique ID for this item
    fn id(&self) -> Self::ItemId;
    
    /// Get the parent ID of this item (None for root items)
    fn parent_id(&self) -> Option<Self::ItemId>;
    
    /// Get the display label for this item
    fn label(&self) -> String;
    
    /// Check if this item can have children (is a folder/container)
    fn can_have_children(&self) -> bool;
    
    /// Get children of this item
    fn children(&self) -> Vec<Self::ItemId>;
}

/// Internal drag state
#[derive(Clone, Debug)]
struct DraggingState<ItemId> {
    node_id: ItemId,
    drop_target: Option<DropTarget<ItemId>>,
    mouse_position: gpui::Point<f32>,
    last_notify_position: gpui::Point<f32>,
    last_y_position: f32,
}

#[derive(Clone, Debug)]
struct DropTarget<ItemId> {
    target_id: ItemId,
    kind: DropKind,
}

#[derive(Clone, Debug)]
struct MouseDownState<ItemId> {
    node_id: ItemId,
    position: gpui::Point<f32>,
}

#[derive(Clone, Debug)]
struct FolderHoverState<ItemId> {
    folder_id: ItemId,
    hover_start_time: std::time::Instant,
}

/// Generic drag-and-drop tree component
/// 
/// This component handles drag-and-drop logic for tree structures.
/// It uses composition to render items - you provide a render callback
/// that receives the item ID and data, and returns the UI element.
pub struct DragAndDropTree<Item: DraggableItem> {
    /// Current tree state - map of ID to item
    items: HashMap<Item::ItemId, Item>,
    /// Root item IDs in order
    root_items: Vec<Item::ItemId>,
    /// Expanded folder/item IDs
    expanded: std::collections::HashSet<Item::ItemId>,
    /// Mapping from String ID (used by TreeItem) to ItemId
    string_id_to_item_id: HashMap<String, Item::ItemId>,
    /// Tree state for rendering
    tree_state: Option<Entity<TreeState>>,
    /// Current drag state
    dragging: Option<DraggingState<Item::ItemId>>,
    /// Mouse down state for click detection
    mouse_down: Option<MouseDownState<Item::ItemId>>,
    /// Flag to prevent click after drag
    just_finished_drag: bool,
    /// Folder hover state for auto-expansion
    folder_hover: Option<FolderHoverState<Item::ItemId>>,
    /// Callback when items are reordered - receives the new tree structure
    on_reorder: Option<std::sync::Arc<dyn Fn(DropResult<Item::ItemId>, &mut Context<Self>) + Send + Sync>>,
    /// Callback to render a single item - receives (item_id, item_data, depth, is_selected, is_dragging)
    render_item: Option<std::sync::Arc<dyn Fn(Item::ItemId, &Item, usize, bool, bool) -> gpui::AnyElement + Send + Sync>>,
    /// Callback to check if an item is expanded
    is_expanded_cb: Option<std::sync::Arc<dyn Fn(Item::ItemId) -> bool + Send + Sync>>,
    /// Callback to toggle expansion
    on_toggle_expand: Option<std::sync::Arc<dyn Fn(Item::ItemId, &mut Context<Self>) + Send + Sync>>,
    /// Callback when item is clicked
    on_item_click: Option<std::sync::Arc<dyn Fn(Item::ItemId, &mut Context<Self>) + Send + Sync>>,
    /// Callback to get drag preview info (item_id, title, is_container)
    drag_preview_info: Option<std::sync::Arc<dyn Fn(Item::ItemId) -> (String, bool) + Send + Sync>>,
}

impl<Item: DraggableItem> DragAndDropTree<Item> {
    pub fn new() -> Self {
        Self {
            items: HashMap::new(),
            root_items: Vec::new(),
            expanded: std::collections::HashSet::new(),
            string_id_to_item_id: HashMap::new(),
            tree_state: None,
            dragging: None,
            mouse_down: None,
            just_finished_drag: false,
            folder_hover: None,
            on_reorder: None,
            render_item: None,
            is_expanded_cb: None,
            on_toggle_expand: None,
            on_item_click: None,
            drag_preview_info: None,
        }
    }
    
    /// Set the items in the tree
    pub fn set_items(&mut self, items: HashMap<Item::ItemId, Item>, root_items: Vec<Item::ItemId>) {
        self.items = items;
        self.root_items = root_items;
        // Rebuild string ID mapping
        self.string_id_to_item_id.clear();
        for (item_id, _) in &self.items {
            let string_id = format!("{:?}", item_id);
            self.string_id_to_item_id.insert(string_id, *item_id);
        }
    }
    
    /// Set expanded state for an item
    pub fn set_expanded(&mut self, id: Item::ItemId, expanded: bool) {
        if expanded {
            self.expanded.insert(id);
        } else {
            self.expanded.remove(&id);
        }
    }
    
    /// Set callback for when items are reordered
    /// The callback receives a DropResult describing the drag operation
    pub fn on_reorder<F>(mut self, callback: F) -> Self
    where
        F: Fn(DropResult<Item::ItemId>, &mut Context<Self>) + Send + Sync + 'static,
    {
        self.on_reorder = Some(std::sync::Arc::new(callback));
        self
    }
    
    /// Set callback to render a single item
    /// Receives: (item_id, item_data, depth, is_selected, is_dragging)
    pub fn render_item<F>(mut self, callback: F) -> Self
    where
        F: Fn(Item::ItemId, &Item, usize, bool, bool) -> gpui::AnyElement + Send + Sync + 'static,
    {
        self.render_item = Some(std::sync::Arc::new(callback));
        self
    }
    
    /// Set callback to check if an item is expanded
    pub fn is_expanded_cb<F>(mut self, callback: F) -> Self
    where
        F: Fn(Item::ItemId) -> bool + Send + Sync + 'static,
    {
        self.is_expanded_cb = Some(std::sync::Arc::new(callback));
        self
    }
    
    /// Set callback to toggle expansion
    pub fn on_toggle_expand<F>(mut self, callback: F) -> Self
    where
        F: Fn(Item::ItemId, &mut Context<Self>) + Send + Sync + 'static,
    {
        self.on_toggle_expand = Some(std::sync::Arc::new(callback));
        self
    }
    
    /// Set callback when item is clicked
    pub fn on_item_click<F>(mut self, callback: F) -> Self
    where
        F: Fn(Item::ItemId, &mut Context<Self>) + Send + Sync + 'static,
    {
        self.on_item_click = Some(std::sync::Arc::new(callback));
        self
    }
    
    /// Set callback to get drag preview info
    pub fn drag_preview_info<F>(mut self, callback: F) -> Self
    where
        F: Fn(Item::ItemId) -> (String, bool) + Send + Sync + 'static,
    {
        self.drag_preview_info = Some(std::sync::Arc::new(callback));
        self
    }
    
    /// Convert string ID (from TreeItem) back to ItemId
    fn string_id_to_item_id(&self, string_id: &str) -> Option<Item::ItemId> {
        self.string_id_to_item_id.get(string_id).copied()
    }
    
    /// Get children of an item
    fn children(&self, parent_id: Option<Item::ItemId>) -> Vec<Item::ItemId> {
        if let Some(parent) = parent_id {
            self.items.get(&parent)
                .and_then(|item| Some(item.children()))
                .unwrap_or_default()
        } else {
            self.root_items.clone()
        }
    }
    
    /// Check if an item is expanded
    fn is_expanded(&self, id: Item::ItemId) -> bool {
        if let Some(callback) = &self.is_expanded_cb {
            callback(id)
        } else {
            self.expanded.contains(&id)
        }
    }
    
    /// Record mouse down for potential drag
    fn record_mouse_down(&mut self, node_id: Item::ItemId, position: gpui::Point<f32>) {
        self.mouse_down = Some(MouseDownState { node_id, position });
    }
    
    /// Check if we should start dragging based on mouse movement
    fn check_and_start_drag(&mut self, current_position: gpui::Point<f32>) -> bool {
        if let Some(mouse_down) = &self.mouse_down {
            const DRAG_THRESHOLD: f32 = 5.0; // pixels
            let dx = current_position.x - mouse_down.position.x;
            let dy = current_position.y - mouse_down.position.y;
            let distance = (dx * dx + dy * dy).sqrt();
            
            if distance > DRAG_THRESHOLD {
                // Start dragging
                self.dragging = Some(DraggingState {
                    node_id: mouse_down.node_id,
                    drop_target: None,
                    mouse_position: current_position,
                    last_notify_position: current_position,
                    last_y_position: current_position.y,
                });
                self.mouse_down = None;
                return true;
            }
        }
        false
    }
    
    /// Cancel mouse down state
    fn cancel_mouse_down(&mut self) {
        self.mouse_down = None;
    }
    
    /// Update drag hover state on a row
    fn update_drag_hover_on_row(
        &mut self,
        row_node_id: Item::ItemId,
        local_y: f32,
        row_height: f32,
        _cx: &mut Context<Self>,
    ) {
        let drag_node_id = if let Some(drag) = &self.dragging {
            drag.node_id
        } else {
            return;
        };

        // Can't drop on itself
        if drag_node_id == row_node_id {
            if let Some(drag) = &mut self.dragging {
                drag.drop_target = None;
            }
            return;
        }

        // Check if row is a container (can have children)
        let is_row_container = self.items.get(&row_node_id)
            .map(|item| item.can_have_children())
            .unwrap_or(false);

        const ROW_HEIGHT: f32 = 24.0;
        let row_height = if row_height > 0.0 { row_height } else { ROW_HEIGHT };
        let local_y_normalized = local_y.max(0.0).min(row_height);
        
        // Determine drop kind based on position
        let kind = if is_row_container {
            // For containers: default to "Into" unless in very top 3% (Before) or very bottom 3% (After)
            const EDGE_THRESHOLD: f32 = 0.03;
            let top_edge = row_height * EDGE_THRESHOLD;
            let bottom_edge = row_height * (1.0 - EDGE_THRESHOLD);
            
            if local_y_normalized < top_edge {
                DropKind::Before
            } else if local_y_normalized > bottom_edge {
                DropKind::After
            } else {
                DropKind::Into
            }
        } else {
            // For non-containers: use position-based logic
            let top_threshold = row_height * 0.25;
            if local_y_normalized < top_threshold {
                DropKind::Before
            } else {
                DropKind::After
            }
        };

        // Set drop target
        if let Some(drag) = &mut self.dragging {
            drag.drop_target = Some(DropTarget {
                target_id: row_node_id,
                kind,
            });
        }
    }
    
    /// Finish drag operation
    fn finish_drag(&mut self, cx: &mut Context<Self>) {
        self.mouse_down = None;
        self.folder_hover = None;
        
        let Some(drag) = self.dragging.take() else {
            return;
        };
        
        self.just_finished_drag = true;

        let Some(drop) = drag.drop_target else {
            self.dragging = None;
            return;
        };

        let dragged_id = drag.node_id;
        
        // Can't drop on itself
        if dragged_id == drop.target_id {
            self.dragging = None;
            return;
        }
        
        // Calculate new order based on drop target
        // This is a simplified version - the actual implementation would need
        // to handle parent changes, order index updates, etc.
        // For now, we'll just call the callback with the new order
        
        // Call the reorder callback with the drop result
        if let Some(callback) = &self.on_reorder {
            let result = DropResult {
                dragged_id,
                target_id: drop.target_id,
                kind: drop.kind,
            };
            callback(result, cx);
        }
        
        self.dragging = None;
    }
    
    /// Build tree items for rendering
    fn build_tree_items(&self) -> Vec<TreeItem> {
        let dragged_id = self.dragging.as_ref().map(|d| d.node_id);
        let drop_target = self.dragging.as_ref().and_then(|d| d.drop_target.as_ref());
        
        fn build_recursive<Item: DraggableItem>(
            parent_id: Option<Item::ItemId>,
            tree: &DragAndDropTree<Item>,
            dragged_id: Option<Item::ItemId>,
            drop_target: Option<&DropTarget<Item::ItemId>>,
        ) -> Vec<TreeItem> {
            let mut items = Vec::new();
            
            let children: Vec<Item::ItemId> = tree.children(parent_id);
            
            let mut display_items: Vec<Item::ItemId> = if drop_target.is_some() {
                children.iter()
                    .filter(|&&id| Some(id) != dragged_id)
                    .copied()
                    .collect()
            } else {
                children.clone()
            };
            
            // Insert dragged item at correct position if there's a drop target
            if let (Some(dragged), Some(drop)) = (dragged_id, drop_target) {
                let should_insert = match drop.kind {
                    DropKind::Into => {
                        if let Some(parent) = parent_id {
                            parent == drop.target_id
                        } else {
                            false
                        }
                    }
                    DropKind::Before | DropKind::After => {
                        children.contains(&drop.target_id)
                    }
                };
                
                if should_insert {
                    let insert_pos = match drop.kind {
                        DropKind::Into => display_items.len(),
                        DropKind::Before => {
                            display_items.iter()
                                .position(|&id| id == drop.target_id)
                                .unwrap_or(display_items.len())
                        }
                        DropKind::After => {
                            display_items.iter()
                                .position(|&id| id == drop.target_id)
                                .map(|pos| pos + 1)
                                .unwrap_or(display_items.len())
                        }
                    };
                    let insert_idx = insert_pos.min(display_items.len());
                    display_items.insert(insert_idx, dragged);
                }
            }
            
            // Build TreeItems
            for item_id in display_items {
                if let Some(item) = tree.items.get(&item_id) {
                    let is_expanded = tree.is_expanded(item_id);
                    let label = item.label();
                    let child_items = if item.can_have_children() {
                        build_recursive(Some(item_id), tree, dragged_id, drop_target)
                    } else {
                        Vec::new()
                    };
                    
                    items.push(
                        TreeItem::new(format!("{:?}", item_id), label)
                            .expanded(is_expanded)
                            .children(child_items)
                    );
                }
            }
            
            items
        }
        
        build_recursive(None, self, dragged_id, drop_target)
    }
}

impl<Item: DraggableItem> Render for DragAndDropTree<Item> {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tree_items = self.build_tree_items();
        
        // Initialize or update tree state
        let tree_state = if let Some(state) = &self.tree_state {
            state.update(cx, |state, cx| {
                state.set_items(tree_items, cx);
            });
            state.clone()
        } else {
            let state = cx.new(|cx| {
                TreeState::new(cx).items(tree_items)
            });
            self.tree_state = Some(state.clone());
            state
        };
        
        let render_item_cb = self.render_item.clone();
        let on_toggle_expand_cb = self.on_toggle_expand.clone();
        let on_item_click_cb = self.on_item_click.clone();
        let panel_entity = cx.entity();
        let string_id_map = self.string_id_to_item_id.clone();
        let items_map = self.items.clone();
        let dragging_node_id = self.dragging.as_ref().map(|d| d.node_id);
        
        // Get drag preview info if dragging
        let drag_preview = if let Some(drag) = &self.dragging {
            if let Some(preview_cb) = &self.drag_preview_info {
                let (title, is_container) = preview_cb(drag.node_id);
                Some((drag.mouse_position, title, is_container))
            } else {
                None
            }
        } else {
            None
        };
        
        v_flex()
            .size_full()
            .relative()
            .on_mouse_move({
                let panel_entity = panel_entity.clone();
                move |ev, _, cx| {
                    panel_entity.update(cx, |tree, cx| {
                        if let Some(drag) = &mut tree.dragging {
                            let new_position = gpui::Point {
                                x: ev.position.x.into(),
                                y: ev.position.y.into(),
                            };
                            
                            // Update mouse position for drag preview
                            drag.mouse_position = new_position;
                            drag.last_y_position = new_position.y;
                            
                            // Throttle notifications
                            let diff_x: f32 = new_position.x - drag.last_notify_position.x;
                            let diff_y: f32 = new_position.y - drag.last_notify_position.y;
                            let dx = diff_x.abs();
                            let dy = diff_y.abs();
                            if dx > 1.0 || dy > 1.0 {
                                drag.last_notify_position = new_position;
                                cx.notify();
                            }
                        }
                    });
                }
            })
            .on_mouse_up(MouseButton::Left, {
                let panel_entity = panel_entity.clone();
                move |_, _, cx| {
                    panel_entity.update(cx, |tree, cx| {
                        if tree.dragging.is_some() {
                            tree.finish_drag(cx);
                        } else {
                            tree.cancel_mouse_down();
                        }
                    });
                }
            })
            .child(
                div()
                    .size_full()
                    .relative()
                    .child(
                        tree(&tree_state, {
                            let render_item_cb = render_item_cb.clone();
                            let on_item_click_cb = on_item_click_cb.clone();
                            let string_id_map = string_id_map.clone();
                            let items_map = items_map.clone();
                            let dragging_node_id = dragging_node_id;
                            let panel_entity = panel_entity.clone();
                            move |ix, entry: &TreeEntry, selected, _window, _cx| {
                                let item_id_str = entry.item().id.to_string();
                                let depth = entry.depth();
                                let label = entry.item().label.clone();
                                
                                // Convert string ID back to ItemId
                                let item_id_opt = string_id_map.get(&item_id_str).copied();
                                
                                // Check if this item is being dragged
                                let is_being_dragged = item_id_opt
                                    .and_then(|id| dragging_node_id.map(|drag_id| id == drag_id))
                                    .unwrap_or(false);
                                
                                // Build the list item
                                let mut list_item = ListItem::new(ix)
                                    .selected(selected)
                                    .pl(px(16.) * depth as f32 + px(12.))
                                    .opacity(if is_being_dragged { 0.5 } else { 1.0 });
                                
                                // Add click handler if we have an item ID
                                if let Some(item_id) = item_id_opt {
                                    if let Some(click_cb) = &on_item_click_cb {
                                        let click_cb = click_cb.clone();
                                        let panel_entity_clone = panel_entity.clone();
                                        list_item = list_item.on_click(move |_, _, cx| {
                                            // Check if we just finished a drag
                                            let just_finished = panel_entity_clone.read(cx).just_finished_drag;
                                            if just_finished {
                                                panel_entity_clone.update(cx, |tree, _| {
                                                    tree.just_finished_drag = false;
                                                });
                                                return;
                                            }
                                            
                                            panel_entity_clone.update(cx, |tree, cx| {
                                                click_cb(item_id, cx);
                                            });
                                        });
                                    }
                                    
                                    // Wrap content in a div with mouse handlers for drag
                                    let panel_entity_clone = panel_entity.clone();
                                    let item_content = div()
                                        .on_mouse_down(MouseButton::Left, {
                                            let item_id = item_id;
                                            let panel_entity = panel_entity_clone.clone();
                                            move |ev, _, cx| {
                                                panel_entity.update(cx, |tree, _| {
                                                    let position = gpui::Point {
                                                        x: ev.position.x.into(),
                                                        y: ev.position.y.into(),
                                                    };
                                                    tree.record_mouse_down(item_id, position);
                                                });
                                            }
                                        })
                                        .on_mouse_move({
                                            let item_id = item_id;
                                            let panel_entity = panel_entity_clone.clone();
                                            move |ev, _, cx| {
                                                panel_entity.update(cx, |tree, cx| {
                                                    let position = gpui::Point {
                                                        x: ev.position.x.into(),
                                                        y: ev.position.y.into(),
                                                    };
                                                    
                                                    let started_drag = tree.check_and_start_drag(position);
                                                    if started_drag {
                                                        cx.notify();
                                                    } else if tree.dragging.is_some() {
                                                        // Update drag hover state
                                                        const ROW_HEIGHT: f32 = 24.0;
                                                        let local_y: f32 = position.y;
                                                        
                                                        // Map position to effective y
                                                        let effective_y = if local_y >= ROW_HEIGHT * 0.9 {
                                                            ROW_HEIGHT * 0.95
                                                        } else if local_y <= ROW_HEIGHT * 0.1 {
                                                            ROW_HEIGHT * 0.05
                                                        } else {
                                                            ROW_HEIGHT * 0.5
                                                        };
                                                        
                                                        let old_drop_target = tree.dragging.as_ref()
                                                            .and_then(|d| d.drop_target.as_ref())
                                                            .map(|dt| (dt.target_id, dt.kind));
                                                        
                                                        tree.update_drag_hover_on_row(
                                                            item_id,
                                                            effective_y,
                                                            ROW_HEIGHT,
                                                            cx,
                                                        );
                                                        
                                                        let new_drop_target = tree.dragging.as_ref()
                                                            .and_then(|d| d.drop_target.as_ref())
                                                            .map(|dt| (dt.target_id, dt.kind));
                                                        
                                                        if old_drop_target != new_drop_target {
                                                            cx.notify();
                                                        }
                                                    }
                                                });
                                            }
                                        })
                                        .child(
                                            // Render the item content
                                            if let Some(render_cb) = &render_item_cb {
                                                if let Some(item) = items_map.get(&item_id) {
                                                    render_cb(item_id, item, depth, selected, is_being_dragged)
                                                } else {
                                                    div().child(label.clone()).into_any_element()
                                                }
                                            } else {
                                                // Default rendering
                                                div().child(label.clone()).into_any_element()
                                            }
                                        );
                                    
                                    list_item = list_item.child(item_content);
                                } else {
                                    // Fallback if we can't find the item ID
                                    list_item = list_item.child(label.clone());
                                }
                                
                                list_item
                            }
                        })
                    )
            )
            .child(
                // Drag preview
                if let Some((mouse_pos, title, is_container)) = drag_preview {
                    div()
                        .absolute()
                        .left(px(mouse_pos.x + 10.0))
                        .top(px(mouse_pos.y + 10.0))
                        .bg(rgb(0x2a2a2a))
                        .border(px(1.0))
                        .rounded_md()
                        .px_2()
                        .py_1()
                        .shadow_lg()
                        .opacity(0.9)
                        .child(
                            h_flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    if is_container {
                                        IconName::Folder.into_any_element()
                                    } else {
                                        IconName::File.into_any_element()
                                    }
                                )
                                .child(
                                    div()
                                        .child(title)
                                )
                        )
                        .into_any_element()
                } else {
                    div().into_any_element()
                }
            )
    }
}

