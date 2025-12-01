use crate::app_model::AppModel;
use domain::{Resource, ResourceId, ResourceKind};
use gpui::{SharedString, *};
use gpui_component::{button::Button, h_flex, v_flex, input::{Input, InputState, InputEvent}};

pub struct ResourcesPanel {
    app_model: Entity<AppModel>,
    _selected_resource_id: Option<ResourceId>,
    resource_name_input_state: Option<Entity<InputState>>,
    resource_description_input_state: Option<Entity<InputState>>,
    resource_body_input_state: Option<Entity<InputState>>,
    // Field editing: (key, value) input states
    _resource_field_states: std::collections::HashMap<String, (Option<Entity<InputState>>, Option<Entity<InputState>>)>,
}

impl ResourcesPanel {
    pub fn new(app_model: Entity<AppModel>) -> Self {
        Self {
            app_model,
            _selected_resource_id: None,
            resource_name_input_state: None,
            resource_description_input_state: None,
            resource_body_input_state: None,
            _resource_field_states: std::collections::HashMap::new(),
        }
    }

    #[allow(dead_code)]
    fn create_resource(&mut self, kind: ResourceKind, _window: &mut Window, cx: &mut Context<Self>) {
        let app_model = self.app_model.clone();
        app_model.update(cx, |app, _| {
            if let Some(open_book) = app.active_book_mut() {
                let resource_id = ResourceId::new();
                let now = chrono::Utc::now();
                
                let name = match kind {
                    ResourceKind::Character => "New Character",
                    ResourceKind::Place => "New Place",
                    ResourceKind::Object => "New Object",
                };
                
                let resource = Resource {
                    id: resource_id,
                    book_id: open_book.book.id,
                    kind,
                    name: name.to_string(),
                    short_description: String::new(),
                    fields: std::collections::BTreeMap::new(),
                                                                body_ytext_key: Some(format!("resource:{}:body", resource_id.0)),
                    created_at: now,
                    updated_at: now,
                };
                
                // Insert resource into YDoc
                if let Err(e) = open_book.doc.set_resource(&resource) {
                    eprintln!("Failed to create resource: {}", e);
                    return;
                }
                
                // Refresh cached resources
                if let Err(e) = open_book.refresh() {
                    eprintln!("Failed to refresh resources: {}", e);
                }
                
                // Save snapshot
                if let Err(e) = open_book.save_snapshot() {
                    eprintln!("Failed to save snapshot: {}", e);
                }
                
                // Select the newly created resource
                open_book.active_resource_id = Some(resource_id);
            }
        });
    }
}

impl Render for ResourcesPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Extract data first to avoid borrow conflicts
        let (resources_by_kind_vec, selected_resource, selected_resource_id) = {
            let app = self.app_model.read(cx);
            let active_book = app.active_book();
            
            if let Some(book) = active_book {
                let selected_id = book.active_resource_id;
                let selected = selected_id.and_then(|id| {
                    book.resources.iter().find(|r| r.id == id)
                });
                
                // Group resources by kind
                let mut by_kind: std::collections::HashMap<ResourceKind, Vec<Resource>> = 
                    std::collections::HashMap::new();
                for resource in &book.resources {
                    by_kind.entry(resource.kind).or_insert_with(Vec::new).push(resource.clone());
                }
                
                // Convert to Vec and sort by kind for consistent display
                let mut sorted: Vec<(ResourceKind, Vec<Resource>)> = by_kind.into_iter().collect();
                sorted.sort_by_key(|(kind, _)| match kind {
                    ResourceKind::Character => 0,
                    ResourceKind::Place => 1,
                    ResourceKind::Object => 2,
                });
                
                (sorted, selected.cloned(), selected_id)
            } else {
                (Vec::new(), None, None)
            }
        };

        v_flex()
            .size_full()
            .bg(rgb(0x252525))
            .p_4()
            .text_color(rgb(0xffffff))
            .gap_4()
            .child(
                // Resources header
                h_flex()
                    .items_center()
                    .justify_between()
                    .pb_2()
                    .border_b(px(1.0))
                    .border_color(rgb(0x444444))
                    .child("Resources")
            )
            .child(
                // Resources list grouped by kind
                v_flex()
                    .gap_2()
                    .flex_1()
                    .children(resources_by_kind_vec.iter().map(|(kind, resources)| {
                        let kind_name = match kind {
                            ResourceKind::Character => "Characters",
                            ResourceKind::Place => "Places",
                            ResourceKind::Object => "Objects",
                        };
                        
                        v_flex()
                            .gap_1()
                            .child(
                                h_flex()
                                    .items_center()
                                    .justify_between()
                                    .child(kind_name)
                                    .child(
                                        {
                                            let btn_id: SharedString = format!("new_{:?}", kind).into();
                                            Button::new(btn_id.clone())
                                                .label("+ New")
                                                .on_click({
                                                    let app_model = self.app_model.clone();
                                                    let kind_clone = *kind;
                                                    move |_, _window, cx| {
                                                        // Create resource
                                                        app_model.update(cx, |app, _| {
                                                            if let Some(open_book) = app.active_book_mut() {
                                                                let resource_id = ResourceId::new();
                                                                let now = chrono::Utc::now();
                                                                
                                                                let name = match kind_clone {
                                                                    ResourceKind::Character => "New Character",
                                                                    ResourceKind::Place => "New Place",
                                                                    ResourceKind::Object => "New Object",
                                                                };
                                                                
                                                                let resource = Resource {
                                                                    id: resource_id,
                                                                    book_id: open_book.book.id,
                                                                    kind: kind_clone,
                                                                    name: name.to_string(),
                                                                    short_description: String::new(),
                                                                    fields: std::collections::BTreeMap::new(),
                                                                    body_ytext_key: Some(format!("resource:{}:body", resource_id.0)),
                                                                    created_at: now,
                                                                    updated_at: now,
                                                                };
                                                                
                                                                if let Err(e) = open_book.doc.set_resource(&resource) {
                                                                    eprintln!("Failed to create resource: {}", e);
                                                                    return;
                                                                }
                                                                
                                                                if let Err(e) = open_book.refresh() {
                                                                    eprintln!("Failed to refresh resources: {}", e);
                                                                }
                                                                
                                                                if let Err(e) = open_book.save_snapshot() {
                                                                    eprintln!("Failed to save snapshot: {}", e);
                                                                }
                                                                
                                                                open_book.active_resource_id = Some(resource_id);
                                                            }
                                                        });
                                                    }
                                                })
                                        }
                                    )
                            )
                            .child(
                                v_flex()
                                    .gap_1()
                                    .children(resources.iter().enumerate().map(|(idx, resource)| {
                                        let resource_id = resource.id;
                                        let resource_name = resource.name.clone();
                                        let _is_selected = selected_resource_id == Some(resource_id);
                                        let btn_id: SharedString = format!("resource_{}_{}", kind_name, idx).into();
                                        
                                        Button::new(btn_id.clone())
                                            .label(resource_name.clone())
                                            .on_click({
                                                let app_model = self.app_model.clone();
                                                move |_, _, cx| {
                                                    app_model.update(cx, |app, _| {
                                                        if let Some(open_book) = app.active_book_mut() {
                                                            open_book.active_resource_id = Some(resource_id);
                                                        }
                                                    });
                                                }
                                            })
                                    }))
                            )
                    }))
            )
            .child(
                // Resource editor (when a resource is selected)
                if let Some(resource) = selected_resource {
                    let resource_id = resource.id;
                    let resource_body_text = {
                        let app = self.app_model.read(cx);
                        if let Some(book) = app.active_book() {
                            if let Some(ref body_key) = resource.body_ytext_key {
                                book.doc.get_text(body_key)
                            } else {
                                String::new()
                            }
                        } else {
                            String::new()
                        }
                    };
                    
                    // Initialize input states if needed
                    let resource_changed = selected_resource_id != Some(resource_id);
                    if resource_changed || self.resource_name_input_state.is_none() {
                        let name_state = cx.new(|cx| {
                            let mut state = InputState::new(window, cx);
                            state = state.placeholder("Resource name");
                            state.set_value(resource.name.clone(), window, cx);
                            state
                        });
                        self.resource_name_input_state = Some(name_state);
                    }
                    
                    if resource_changed || self.resource_description_input_state.is_none() {
                        let desc_state = cx.new(|cx| {
                            let mut state = InputState::new(window, cx);
                            state = state.placeholder("Short description");
                            state.set_value(resource.short_description.clone(), window, cx);
                            state
                        });
                        self.resource_description_input_state = Some(desc_state);
                    }
                    
                    if resource_changed || self.resource_body_input_state.is_none() {
                        let body_state = cx.new(|cx| {
                            let mut state = InputState::new(window, cx);
                            state = state.multi_line().rows(10).placeholder("Resource body...");
                            state.set_value(resource_body_text.clone(), window, cx);
                            state
                        });
                        self.resource_body_input_state = Some(body_state);
                    }
                    
                    let name_state = self.resource_name_input_state.as_ref().unwrap();
                    let desc_state = self.resource_description_input_state.as_ref().unwrap();
                    let body_state = self.resource_body_input_state.as_ref().unwrap();
                    
                    // Subscribe to name changes
                    let app_model_name = self.app_model.clone();
                    let resource_id_name = resource_id;
                    let _ = cx.subscribe(name_state, move |_this: &mut ResourcesPanel, state: Entity<InputState>, ev: &InputEvent, cx| {
                        match ev {
                            InputEvent::Change => {
                                let state = state.read(cx);
                                let new_name = state.text().to_string();
                                app_model_name.update(cx, |app, _| {
                                    if let Some(open_book) = app.active_book_mut() {
                                        if let Some(resource) = open_book.resources.iter_mut().find(|r| r.id == resource_id_name) {
                                            resource.name = new_name.clone();
                                            if let Err(e) = open_book.doc.set_resource(resource) {
                                                eprintln!("Failed to update resource name: {}", e);
                                            } else {
                                                if let Err(e) = open_book.refresh() {
                                                    eprintln!("Failed to refresh: {}", e);
                                                }
                                                if let Err(e) = open_book.save_snapshot() {
                                                    eprintln!("Failed to save snapshot: {}", e);
                                                }
                                            }
                                        }
                                    }
                                });
                            }
                            _ => {}
                        }
                    });
                    
                    // Subscribe to description changes
                    let app_model_desc = self.app_model.clone();
                    let resource_id_desc = resource_id;
                    let _ = cx.subscribe(desc_state, move |_this: &mut ResourcesPanel, state: Entity<InputState>, ev: &InputEvent, cx| {
                        match ev {
                            InputEvent::Change => {
                                let state = state.read(cx);
                                let new_desc = state.text().to_string();
                                app_model_desc.update(cx, |app, _| {
                                    if let Some(open_book) = app.active_book_mut() {
                                        if let Some(resource) = open_book.resources.iter_mut().find(|r| r.id == resource_id_desc) {
                                            resource.short_description = new_desc.clone();
                                            if let Err(e) = open_book.doc.set_resource(resource) {
                                                eprintln!("Failed to update resource description: {}", e);
                                            } else {
                                                if let Err(e) = open_book.refresh() {
                                                    eprintln!("Failed to refresh: {}", e);
                                                }
                                                if let Err(e) = open_book.save_snapshot() {
                                                    eprintln!("Failed to save snapshot: {}", e);
                                                }
                                            }
                                        }
                                    }
                                });
                            }
                            _ => {}
                        }
                    });
                    
                    // Subscribe to body changes
                    let app_model_body = self.app_model.clone();
                    let _resource_id_body = resource_id;
                    let body_key = resource.body_ytext_key.clone();
                    if let Some(ref body_key_str) = body_key {
                        let body_key_clone = body_key_str.clone();
                        // Track previous body text for incremental updates
                        let previous_body_text = resource_body_text.clone();
                        let _ = cx.subscribe(body_state, move |_this: &mut ResourcesPanel, state: Entity<InputState>, ev: &InputEvent, cx| {
                            match ev {
                                InputEvent::Change => {
                                    let state = state.read(cx);
                                    let new_text = state.text().to_string();
                                    
                                    app_model_body.update(cx, |app, _| {
                                        if let Some(open_book) = app.active_book_mut() {
                                            // Use incremental updates if we have previous content
                                            // Note: We'd need to track this per-resource, but for now use simple approach
                                            if !previous_body_text.is_empty() && previous_body_text != new_text {
                                                open_book.doc.apply_text_diff(&body_key_clone, &previous_body_text, &new_text);
                                            } else {
                                                open_book.doc.set_text(&body_key_clone, &new_text);
                                            }
                                            
                                            if let Err(e) = open_book.save_snapshot() {
                                                eprintln!("Failed to save snapshot: {}", e);
                                            }
                                        }
                                    });
                                }
                                _ => {}
                            }
                        });
                    }
                    
                    // Get fields for this resource
                    let resource_fields = resource.fields.clone();
                    
                    v_flex()
                        .gap_2()
                        .pt_4()
                        .border_t(px(1.0))
                        .border_color(rgb(0x444444))
                        .child(
                            // Resource name editor
                            Input::new(name_state)
                        )
                        .child(
                            // Resource description editor
                            Input::new(desc_state)
                        )
                        .child(
                            // Resource fields editor
                            v_flex()
                                .gap_2()
                                .pb_2()
                                .border_b(px(1.0))
                                .border_color(rgb(0x444444))
                                .child("Fields:")
                                .child(
                                    v_flex()
                                        .gap_1()
                                        .children(resource_fields.iter().map(|(key, value)| {
                                            let key_clone = key.clone();
                                            let value_clone = value.clone();
                                            
                                            h_flex()
                                                .gap_2()
                                                .items_center()
                                                .child(
                                                    {
                                                        // Key input
                                                        let key_state = cx.new(|cx| {
                                                            let mut state = InputState::new(window, cx);
                                                            state = state.placeholder("Field name");
                                                            state.set_value(key_clone.clone(), window, cx);
                                                            state
                                                        });
                                                        // Subscribe to key changes
                                                        let app_model_key = self.app_model.clone();
                                                        let resource_id_key = resource_id;
                                                        let old_key = key_clone.clone();
                                                        let _ = cx.subscribe(&key_state, move |_this: &mut ResourcesPanel, state: Entity<InputState>, ev: &InputEvent, cx| {
                                                            match ev {
                                                                InputEvent::Change => {
                                                                    let state = state.read(cx);
                                                                    let new_key = state.text().to_string();
                                                                    if new_key != old_key && !new_key.is_empty() {
                                                                        app_model_key.update(cx, |app, _| {
                                                                            if let Some(open_book) = app.active_book_mut() {
                                                                                if let Some(resource) = open_book.resources.iter_mut().find(|r| r.id == resource_id_key) {
                                                                                    if let Some(old_value) = resource.fields.remove(&old_key) {
                                                                                        resource.fields.insert(new_key.clone(), old_value);
                                                                                        if let Err(e) = open_book.doc.set_resource(resource) {
                                                                                            eprintln!("Failed to update resource: {}", e);
                                                                                        } else {
                                                                                            if let Err(e) = open_book.refresh() {
                                                                                                eprintln!("Failed to refresh: {}", e);
                                                                                            }
                                                                                            if let Err(e) = open_book.save_snapshot() {
                                                                                                eprintln!("Failed to save snapshot: {}", e);
                                                                                            }
                                                                                        }
                                                                                    }
                                                                                }
                                                                            }
                                                                        });
                                                                    }
                                                                }
                                                                _ => {}
                                                            }
                                                        });
                                                        Input::new(&key_state)
                                                    }
                                                )
                                                .child(":")
                                                .child(
                                                    {
                                                        // Value input
                                                        let value_state = cx.new(|cx| {
                                                            let mut state = InputState::new(window, cx);
                                                            state = state.placeholder("Field value");
                                                            state.set_value(value_clone.clone(), window, cx);
                                                            state
                                                        });
                                                        // Subscribe to value changes
                                                        let app_model_value = self.app_model.clone();
                                                        let resource_id_value = resource_id;
                                                        let field_key = key_clone.clone();
                                                        let _ = cx.subscribe(&value_state, move |_this: &mut ResourcesPanel, state: Entity<InputState>, ev: &InputEvent, cx| {
                                                            match ev {
                                                                InputEvent::Change => {
                                                                    let state = state.read(cx);
                                                                    let new_value = state.text().to_string();
                                                                    app_model_value.update(cx, |app, _| {
                                                                        if let Some(open_book) = app.active_book_mut() {
                                                                            if let Some(resource) = open_book.resources.iter_mut().find(|r| r.id == resource_id_value) {
                                                                                resource.fields.insert(field_key.clone(), new_value.clone());
                                                                                if let Err(e) = open_book.doc.set_resource(resource) {
                                                                                    eprintln!("Failed to update resource: {}", e);
                                                                                } else {
                                                                                    if let Err(e) = open_book.refresh() {
                                                                                        eprintln!("Failed to refresh: {}", e);
                                                                                    }
                                                                                    if let Err(e) = open_book.save_snapshot() {
                                                                                        eprintln!("Failed to save snapshot: {}", e);
                                                                                    }
                                                                                }
                                                                            }
                                                                        }
                                                                    });
                                                                }
                                                                _ => {}
                                                            }
                                                        });
                                                        Input::new(&value_state)
                                                    }
                                                )
                                                .child(
                                                    Button::new({
                                                        let btn_id: SharedString = format!("delete_field_{}", key_clone).into();
                                                        btn_id.clone()
                                                    })
                                                        .label("×")
                                                        .on_click({
                                                            let app_model = self.app_model.clone();
                                                            let resource_id_field = resource_id;
                                                            let key_to_delete = key_clone.clone();
                                                            move |_, _, cx| {
                                                                app_model.update(cx, |app, _| {
                                                                    if let Some(open_book) = app.active_book_mut() {
                                                                        if let Some(resource) = open_book.resources.iter_mut().find(|r| r.id == resource_id_field) {
                                                                            resource.fields.remove(&key_to_delete);
                                                                            if let Err(e) = open_book.doc.set_resource(resource) {
                                                                                eprintln!("Failed to update resource: {}", e);
                                                                            } else {
                                                                                if let Err(e) = open_book.refresh() {
                                                                                    eprintln!("Failed to refresh: {}", e);
                                                                                }
                                                                                if let Err(e) = open_book.save_snapshot() {
                                                                                    eprintln!("Failed to save snapshot: {}", e);
                                                                                }
                                                                            }
                                                                        }
                                                                    }
                                                                });
                                                            }
                                                        })
                                                )
                                        }))
                                )
                                .child(
                                    Button::new("add_field")
                                        .label("+ Add Field")
                                        .on_click({
                                            let app_model = self.app_model.clone();
                                            let resource_id_add = resource_id;
                                            move |_, _, cx| {
                                                app_model.update(cx, |app, _| {
                                                    if let Some(open_book) = app.active_book_mut() {
                                                        if let Some(resource) = open_book.resources.iter_mut().find(|r| r.id == resource_id_add) {
                                                            // Add a new empty field
                                                            let new_key = format!("field_{}", resource.fields.len());
                                                            resource.fields.insert(new_key.clone(), String::new());
                                                            if let Err(e) = open_book.doc.set_resource(resource) {
                                                                eprintln!("Failed to update resource: {}", e);
                                                            } else {
                                                                if let Err(e) = open_book.refresh() {
                                                                    eprintln!("Failed to refresh resources: {}", e);
                                                                }
                                                                if let Err(e) = open_book.save_snapshot() {
                                                                    eprintln!("Failed to save snapshot: {}", e);
                                                                }
                                                            }
                                                        }
                                                    }
                                                });
                                            }
                                        })
                                )
                        )
                        .child(
                            // Resource body editor
                            Input::new(body_state).h_full()
                        )
                } else {
                    v_flex()
                        .pt_4()
                        .text_color(rgb(0x888888))
                        .items_center()
                        .justify_center()
                        .child("Select a resource to edit")
                }
            )
    }
}
