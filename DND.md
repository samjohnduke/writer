You can support full reparenting cleanly; you just need to make the drag state and drop logic a bit richer.

Below is a concrete pattern you can adapt.

---

## 1. Model: represent drop intent (before / into / after)

Add an enum to represent *how* you’re dropping relative to a target node:

```rust
#[derive(Clone, Copy, Debug)]
pub enum DropKind {
    Before, // as sibling before target
    Into,   // as child of target
    After,  // as sibling after target
}

#[derive(Clone, Debug)]
pub struct DropTarget {
    pub target_id: u64,
    pub kind: DropKind,
}

#[derive(Clone, Debug)]
pub struct DraggingState {
    pub node_id: u64,
    pub drop_target: Option<DropTarget>,
}

pub struct TreeNode {
    pub id: u64,
    pub parent: Option<u64>,
    pub children: Vec<u64>,
    pub label: String,
    pub is_expanded: bool,
}

pub struct TreeState {
    pub nodes: HashMap<u64, TreeNode>,
    pub root_ids: Vec<u64>,
    pub dragging: Option<DraggingState>,
}
```

---

## 2. Prevent illegal reparenting (no dropping into descendants)

Utility to check ancestry:

```rust
impl TreeState {
    fn is_ancestor_of(&self, ancestor: u64, child: u64) -> bool {
        let mut cur = self.nodes.get(&child).and_then(|n| n.parent);
        while let Some(pid) = cur {
            if pid == ancestor {
                return true;
            }
            cur = self.nodes.get(&pid).and_then(|n| n.parent);
        }
        false
    }
}
```

You’ll use this to skip invalid drop targets like “drag A into A’s child”.

---

## 3. Starting the drag

Attach to `on_mouse_down` (or a dedicated drag handle):

```rust
impl TreeState {
    pub fn start_drag(&mut self, node_id: u64) {
        self.dragging = Some(DraggingState {
            node_id,
            drop_target: None,
        });
    }
}
```

---

## 4. Computing drop target from cursor position

On each `on_mouse_move` for a row, figure out whether the cursor is in the “before / into / after” zone of that row.

Assume you know (or can compute) the row’s local height and the cursor’s y offset within that row (`local_y`).

Basic rule:

- top 25% → `Before`
- middle 50% → `Into`
- bottom 25% → `After`

```rust
impl TreeState {
    pub fn update_drag_hover_on_row(
        &mut self,
        row_node_id: u64,
        local_y: f32,
        row_height: f32,
    ) {
        let Some(drag) = &mut self.dragging else {
            return;
        };

        // Can't drop on itself
        if drag.node_id == row_node_id {
            drag.drop_target = None;
            return;
        }

        // Can't drop into own descendants
        if self.is_ancestor_of(drag.node_id, row_node_id) {
            drag.drop_target = None;
            return;
        }

        let top = row_height * 0.25;
        let bottom = row_height * 0.75;

        let kind = if local_y < top {
            DropKind::Before
        } else if local_y > bottom {
            DropKind::After
        } else {
            DropKind::Into
        };

        drag.drop_target = Some(DropTarget {
            target_id: row_node_id,
            kind,
        });
    }
}
```

The only GPUI‑specific bit here is getting `local_y`. A common pattern is:

- use `element.on_mouse_move(|ev, window, cx| {...})`
- query the element’s bounds or keep a fixed row height (e.g. 24 px)
- compute `local_y = ev.position.y - row_top_y`

If you’re using uniform row height, you can skip precise geometry and just map `ev.local_position().y` (if exposed) into that fixed height.

---

## 5. Committing the drop (full reparenting)

When `on_mouse_up` happens (ideally on the whole tree container, not just a row), translate `DropTarget` into (parent, index) and mutate the tree.

```rust
impl TreeState {
    pub fn finish_drag(&mut self) {
        let Some(drag) = self.dragging.take() else {
            return;
        };

        let Some(drop) = drag.drop_target else {
            // no valid destination hovered
            return;
        };

        let node_id = drag.node_id;

        // Remove from old parent
        let old_parent = self.nodes[&node_id].parent;
        if let Some(pid) = old_parent {
            let parent = self.nodes.get_mut(&pid).unwrap();
            parent.children.retain(|&cid| cid != node_id);
        } else {
            self.root_ids.retain(|&rid| rid != node_id);
        }

        // Resolve new parent + index based on DropKind
        let (new_parent, insert_index) = match drop.kind {
            DropKind::Into => {
                // Child of target
                let target = self.nodes.get_mut(&drop.target_id).unwrap();
                if !target.is_expanded {
                    target.is_expanded = true;
                }
                let idx = target.children.len();
                (Some(drop.target_id), idx)
            }
            DropKind::Before | DropKind::After => {
                let target = &self.nodes[&drop.target_id];
                let parent = target.parent; // sibling under same parent
                let siblings: &mut Vec<u64> = if let Some(pid) = parent {
                    &mut self.nodes.get_mut(&pid).unwrap().children
                } else {
                    &mut self.root_ids
                };

                let pos = siblings
                    .iter()
                    .position(|&id| id == drop.target_id)
                    .unwrap_or(0);

                let idx = match drop.kind {
                    DropKind::Before => pos,
                    DropKind::After => pos + 1,
                    DropKind::Into => unreachable!(),
                };

                (parent, idx.min(siblings.len()))
            }
        };

        // Insert into new parent
        if let Some(pid) = new_parent {
            let parent = self.nodes.get_mut(&pid).unwrap();
            let idx = insert_index.min(parent.children.len());
            parent.children.insert(idx, node_id);
        } else {
            let idx = insert_index.min(self.root_ids.len());
            self.root_ids.insert(idx, node_id);
        }

        // Update parent link
        self.nodes.get_mut(&node_id).unwrap().parent = new_parent;
    }
}
```

This lets you:

- Move a node anywhere in the tree
- Turn it into a child of any other node (`Into`)
- Reorder as siblings (`Before` / `After`)
- Promote/demote between root and non‑root

You can add extra rules easily, e.g.:

- Disallow dropping into leaf nodes (or certain types) by clearing `drop_target`
- Auto‑expand the target on hover before committing

---

## 6. Wiring into GPUI / GPUI Component

Sketch of how a row might look with handlers:

```rust
fn render_node_row(
    state: &TreeState,
    id: u64,
) -> impl gpui::IntoElement {
    let node = &state.nodes[&id];

    let row_height = 24.0_f32; // for example

    div()
        .key(id)
        .h_flex()
        .items_center()
        .height(px(row_height))
        .on_mouse_down({
            let id = id;
            move |_ev, _window, cx| {
                cx.update(|s: &mut TreeState, _| s.start_drag(id));
            }
        })
        .on_mouse_move({
            let id = id;
            move |ev, window, cx| {
                // You can track row's top Y via layout info; as a simplification:
                let local_y = ev.position.y; // or convert from global
                cx.update(|s: &mut TreeState, _| {
                    s.update_drag_hover_on_row(id, local_y, row_height);
                });
                window.request_redraw();
            }
        })
        // Visual feedback: e.g. highlight border depending on s.dragging.drop_target
        .child(node.label.clone())
}
```

And one global handler for mouse up on the tree container:

```rust
fn render_tree_root(state: &TreeState) -> impl IntoElement {
    div()
        .on_mouse_up(|_ev, _window, cx| {
            cx.update(|s: &mut TreeState, _| s.finish_drag());
        })
        .child(/* recursive tree rows */)
}
```

---

## 7. Optional: horizontal drag to change level

If you want “indent to change parent” (like VS Code file explorer):

- While dragging, also track the global X position.
- Convert delta X into an “intended depth change” (`-1`, `0`, `+1`, etc.).
- When computing `(new_parent, index)`, climb up to parent or grandparent accordingly.

That’s just extra logic on top of the same `DraggingState`.

---
