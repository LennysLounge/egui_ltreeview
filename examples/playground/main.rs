mod data;
use std::{collections::HashSet, env};

use data::*;
use eframe::CreationContext;
use egui::{
    Color32, DragValue, Id, Label, Modifiers, Panel, Response, ScrollArea, ThemePreference, Ui,
};
use egui_ltreeview::{
    Action, DirPosition, IndentHintStyle, NodeBuilder, RowLayout, TreeView, TreeViewBuilder,
    TreeViewState,
};
use uuid::Uuid;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), eframe::Error> {
    unsafe {
        env::set_var("RUST_BACKTRACE", "1");
    };
    //env_logger::init(); // Log to stderr (if you run with `RUST_LOG=debug`).
    let options = eframe::NativeOptions {
        ..Default::default()
    };
    eframe::run_native(
        "Egui_ltreeview example",
        options,
        Box::new(|cc| Ok(Box::new(new_app(cc)))),
    )
}
#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast as _;

    // Redirect `log` message to `console.log` and friends:
    eframe::WebLogger::init(log::LevelFilter::Debug).ok();

    let web_options = eframe::WebOptions::default();

    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window()
            .expect("No window")
            .document()
            .expect("No document");

        let canvas = document
            .get_element_by_id("the_canvas_id")
            .expect("Failed to find the_canvas_id")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("the_canvas_id was not a HtmlCanvasElement");

        let start_result = eframe::WebRunner::new()
            .start(
                canvas,
                web_options,
                Box::new(|cc| Ok(Box::new(new_app(cc)))),
            )
            .await;

        // Remove the loading text and spinner:
        if let Some(loading_text) = document.get_element_by_id("loading_text") {
            match start_result {
                Ok(_) => {
                    loading_text.remove();
                }
                Err(e) => {
                    loading_text.set_inner_html(
                        "<p> The app has crashed. See the developer console for details. </p>",
                    );
                    panic!("Failed to start eframe: {e:?}");
                }
            }
        }
    });
}

fn new_app(cc: &CreationContext) -> MyApp {
    cc.egui_ctx.set_theme(ThemePreference::Dark);
    egui_extras::install_image_loaders(&cc.egui_ctx);
    MyApp::default()
}

struct MyApp {
    tree: Node,
    settings_id: Uuid,
    settings: Settings,
    tree_view_state: TreeViewState<Uuid>,
    show_windows_for: HashSet<Uuid>,
}

#[derive(Default)]
struct Settings {
    scroll_vertical: bool,
    scroll_horizontal: bool,
    override_indent: Option<f32>,
    indent_hint: IndentHintStyle,
    override_striped: Option<bool>,
    row_layout: RowLayout,
    min_width_enabled: bool,
    min_width: f32,
    max_width_enabled: bool,
    max_width: f32,
    min_height_enabled: bool,
    min_height: f32,
    show_size: bool,
    allow_multi_select: bool,
    range_selection_modifier: Modifiers,
    set_selection_modifier: Modifiers,
    allow_drag_and_drop: bool,
    fill_available_width: bool,
    fill_available_height: bool,
    node_element_gap: f32,
}

enum ContextMenuActions {
    Delete(Uuid),
    AddLeaf(Uuid, DirPosition<Uuid>),
    AddDir(Uuid, DirPosition<Uuid>),
}

impl Default for MyApp {
    fn default() -> Self {
        Self {
            tree: make_tree(),
            settings_id: Uuid::new_v4(),
            settings: Settings {
                row_layout: RowLayout::CompactAlignedLabels,
                allow_multi_select: true,
                allow_drag_and_drop: true,
                scroll_vertical: true,
                range_selection_modifier: Modifiers::SHIFT,
                set_selection_modifier: Modifiers::COMMAND,
                fill_available_height: true,
                fill_available_width: true,
                max_width: 500.0,
                node_element_gap: 2.0,
                ..Default::default()
            },
            tree_view_state: TreeViewState::default(),
            show_windows_for: HashSet::new(),
        }
    }
}

impl eframe::App for MyApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        Panel::bottom(Id::unique("footer")).show(ui, |ui| {
            ui.label(format!("App version: {}", env!("CARGO_PKG_VERSION")))
        });
        Panel::left(Id::unique("tree view"))
            .resizable(true)
            .show(ui, |ui| {
                ScrollArea::both()
                    .scroll([
                        self.settings.scroll_horizontal,
                        self.settings.scroll_vertical,
                    ])
                    .scroll_bar_visibility(
                        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                    )
                    .show(ui, |ui| {
                        show_tree_view(ui, self);
                    });
                ui.take_available_width();
            });
        egui::CentralPanel::default().show(ui, |ui| {
            if self.tree_view_state.selected().len() > 1 {
                ui.label("Multiple nodes selected");
                egui::Grid::new("settings grid").show(ui, |ui| {
                    for id in self.tree_view_state.selected() {
                        self.tree.find_mut(id, &mut |node| {
                            ui.label(node.name());
                            ui.label(format!("{:?}", node.id()));
                            ui.end_row();
                        });
                    }
                });
            } else {
                if let Some(selected_node) = self.tree_view_state.selected().first() {
                    if *selected_node == self.settings_id {
                        show_settings(ui, &mut self.settings);
                    } else {
                        self.tree.find_mut(selected_node, &mut |node| {
                            show_node_content(ui, node);
                        });
                    }
                }
            }
        });

        let opened_nodes = self
            .show_windows_for
            .iter()
            .map(|node_id| *node_id)
            .collect::<Vec<_>>();
        for node_id in opened_nodes {
            let mut open = true;
            self.tree.find_mut(&node_id, &mut |node| {
                egui::Window::new(node.name())
                    .id(Id::unique(node_id))
                    .open(&mut open)
                    .show(ui, |ui| {
                        show_node_content(ui, node);
                    });
            });

            if open == false {
                self.show_windows_for.remove(&node_id);
            }
        }
    }
}

fn show_tree_view(ui: &mut Ui, app: &mut MyApp) -> Response {
    let mut context_menu_actions = Vec::<ContextMenuActions>::new();
    let (response, actions) = TreeView::new(ui.make_persistent_id("Names tree view"))
        .override_striped(app.settings.override_striped)
        .override_indent(app.settings.override_indent)
        .indent_hint_style(app.settings.indent_hint)
        .row_layout(app.settings.row_layout)
        .min_width(if app.settings.min_width_enabled {
            app.settings.min_width
        } else {
            0.0
        })
        .max_width(if app.settings.max_width_enabled {
            app.settings.max_width
        } else {
            f32::INFINITY
        })
        .min_height(if app.settings.min_height_enabled {
            app.settings.min_height
        } else {
            0.0
        })
        .fill_available_width(app.settings.fill_available_width)
        .fill_available_height(app.settings.fill_available_height)
        .allow_multi_selection(app.settings.allow_multi_select)
        .range_selection_modifier(app.settings.range_selection_modifier)
        .set_selection_modifier(app.settings.set_selection_modifier)
        .fallback_context_menu(|ui, selected_nodes| {
            ui.set_min_width(250.0);
            ui.label("selected nodes:");
            for node in selected_nodes {
                ui.label(format!("{}", node));
            }
        })
        .allow_drag_and_drop(app.settings.allow_drag_and_drop)
        .node_element_gap(app.settings.node_element_gap)
        .show_state(ui, &mut app.tree_view_state, |mut builder| {
            builder.node(
                NodeBuilder::leaf(app.settings_id)
                    .icon(|ui| {
                        egui::Image::new(egui::include_image!("settings.png"))
                            .tint(ui.visuals().widgets.noninteractive.fg_stroke.color)
                            .paint_at(ui, ui.max_rect());
                    })
                    .label_ui(|ui| {
                        ui.add(Label::new("Settings").selectable(false));
                    }),
            );
            show_node(&mut builder, &app.tree, &mut context_menu_actions);
            builder.close_dir();
        });

    for action in actions.iter() {
        match action {
            Action::Move(dnd) => {
                for source_node in &dnd.source {
                    if let Some(source) = app.tree.remove(source_node) {
                        _ = app.tree.insert(&dnd.target, dnd.position, source);
                    }
                }
            }
            Action::SetSelected(_) => {}
            Action::Drag(_dnd) => {}
            Action::Activate(activate) => {
                activate.selected.iter().for_each(|node_id| {
                    app.show_windows_for.insert(*node_id);
                });
            }
            Action::DragExternal(..) => {}
            Action::MoveExternal(..) => {}
            Action::DirOpened(_) => {}
            Action::DirClosed(_) => {}
        }
    }
    if app.settings.show_size {
        ui.painter().rect_stroke(
            response.rect,
            0.0,
            (1.0, Color32::BLACK),
            egui::StrokeKind::Inside,
        );
    }
    for action in context_menu_actions {
        match action {
            ContextMenuActions::Delete(uuid) => {
                app.tree.remove(&uuid);
            }
            ContextMenuActions::AddLeaf(parent_uuid, position) => {
                let leaf = Node::file("new file");
                let id = *leaf.id();
                _ = app.tree.insert(&parent_uuid, position, leaf);
                app.tree_view_state.set_selected(vec![id]);
                app.tree_view_state.expand_node(&parent_uuid);
            }
            ContextMenuActions::AddDir(parent_uuid, parent) => {
                let dir = Node::dir("new directory", vec![]);
                let id = *dir.id();
                _ = app.tree.insert(&parent_uuid, parent, dir);
                app.tree_view_state.set_selected(vec![id]);
                app.tree_view_state.expand_node(&parent_uuid);
            }
        }
    }

    response
}

fn show_node(
    builder: &mut TreeViewBuilder<Uuid>,
    node: &Node,
    actions: &mut Vec<ContextMenuActions>,
) {
    match node {
        Node::Directory(dir) => show_dir(builder, dir, actions),
        Node::File(file) => show_file(builder, file, actions),
    }
}
fn show_dir(
    builder: &mut TreeViewBuilder<Uuid>,
    dir: &Directory,
    actions: &mut Vec<ContextMenuActions>,
) {
    let mut node = NodeBuilder::dir(dir.id)
        .label(&dir.name)
        .activatable(dir.activatable)
        .context_menu(|ui| {
            ui.set_width(100.0);

            ui.label("dir:");
            ui.label(&dir.name);
            ui.separator();
            if ui.button("delete").clicked() {
                actions.push(ContextMenuActions::Delete(dir.id));
                ui.close();
            }
            ui.separator();
            if ui.button("new file").clicked() {
                actions.push(ContextMenuActions::AddLeaf(dir.id, DirPosition::Last));
                ui.close();
            }
            if ui.button("new directory").clicked() {
                actions.push(ContextMenuActions::AddDir(dir.id, DirPosition::Last));
                ui.close();
            }
        });
    if dir.icon {
        node = node.icon(|ui| {
            egui::Image::new(egui::include_image!("folder.png"))
                .tint(ui.visuals().widgets.noninteractive.fg_stroke.color)
                .paint_at(ui, ui.max_rect());
        });
    }
    if dir.custom_closer {
        node = node.closer(|ui, state| {
            let color = if state.is_hovered {
                ui.visuals().widgets.hovered.fg_stroke.color
            } else {
                ui.visuals().widgets.noninteractive.fg_stroke.color
            };
            if state.is_open {
                egui::Image::new(egui::include_image!("folder_open.png"))
                    .tint(color)
                    .paint_at(ui, ui.max_rect());
            } else {
                egui::Image::new(egui::include_image!("folder.png"))
                    .tint(color)
                    .paint_at(ui, ui.max_rect());
            }
        });
    }
    if dir.show_accessory {
        node = node.accessory(|ui| {
            ui.add_enabled(
                false,
                egui::Label::new(&dir.accessory_text).selectable(false),
            );
        });
    }
    builder.node(node);

    for node in dir.children.iter() {
        show_node(builder, node, actions);
    }

    builder.close_dir();
}
fn show_file(
    builder: &mut TreeViewBuilder<Uuid>,
    file: &File,
    actions: &mut Vec<ContextMenuActions>,
) {
    let parent_node = builder
        .parent_id()
        .expect("All nodes should have a parent")
        .clone();
    let mut node = NodeBuilder::leaf(file.id)
        //.label(&file.name)
        .label_ui(|ui| {
            ui.add(egui::Label::new(&file.name).selectable(false).truncate());
        })
        .activatable(file.activatable)
        .context_menu(|ui| {
            ui.set_width(100.0);

            ui.label("file:");
            ui.label(&file.name);
            if ui.button("delete").clicked() {
                actions.push(ContextMenuActions::Delete(file.id));
                ui.close();
            }
            ui.separator();
            if ui.button("new file").clicked() {
                actions.push(ContextMenuActions::AddLeaf(
                    parent_node,
                    DirPosition::After(file.id),
                ));
                ui.close();
            }
            if ui.button("new directory").clicked() {
                actions.push(ContextMenuActions::AddDir(
                    parent_node,
                    DirPosition::After(file.id),
                ));
                ui.close();
            }
        });
    if file.icon {
        node = node.icon(|ui| {
            egui::Image::new(egui::include_image!("user.png"))
                .tint(ui.visuals().widgets.noninteractive.fg_stroke.color)
                .paint_at(ui, ui.max_rect());
        });
    }
    if file.show_accessory {
        node = node.accessory(|ui| {
            ui.add_enabled(
                false,
                egui::Label::new(&file.accessory_text).selectable(false),
            );
        });
    }
    builder.node(node);
}

fn show_settings(ui: &mut Ui, settings: &mut Settings) {
    egui::Grid::new("settings grid").show(ui, |ui| {
        ui.strong("Egui:");
        ui.end_row();

        ui.label("Indent:");
        let mut indent = ui.global_style().spacing.indent;
        ui.add(DragValue::new(&mut indent).range(0.0..=f32::INFINITY));
        ui.global_style_mut(|style| {
            style.spacing.indent = indent;
        });
        ui.end_row();
        ui.label("Item spacing:");
        ui.horizontal(|ui| {
            let mut spacing = ui.global_style().spacing.item_spacing;
            ui.add(DragValue::new(&mut spacing.x));
            ui.add(DragValue::new(&mut spacing.y));
            ui.global_style_mut(|style| {
                style.spacing.item_spacing = spacing;
            });
        });
        ui.end_row();

        ui.label("Icon width:");
        let mut icon_width = ui.global_style().spacing.icon_width;
        ui.add(DragValue::new(&mut icon_width).range(0.0..=f32::INFINITY));
        ui.global_style_mut(|style| {
            style.spacing.icon_width = icon_width;
        });
        ui.end_row();

        ui.label("Scroll horizontal:");
        ui.checkbox(&mut settings.scroll_horizontal, "");
        ui.end_row();
        ui.label("Scroll vertical:");
        ui.checkbox(&mut settings.scroll_vertical, "");
        ui.end_row();
        ui.label("Striped:");
        let mut striped = ui.global_style().visuals.grid.striped;
        ui.checkbox(&mut striped, "");
        ui.global_style_mut(|style| {
            style.visuals.grid.striped = striped;
        });
        ui.end_row();
        ui.label("Show size:");
        ui.checkbox(&mut settings.show_size, "");
        ui.end_row();

        ui.end_row();

        ui.strong("Tree view settings");
        ui.end_row();

        ui.label("allow multi select");
        ui.checkbox(&mut settings.allow_multi_select, "");
        ui.end_row();

        ui.add_enabled_ui(settings.allow_multi_select, |ui| {
            ui.label("select range modifier");
        });
        ui.add_enabled_ui(settings.allow_multi_select, |ui| {
            ui.horizontal(|ui| {
                let modifiers = &mut settings.range_selection_modifier;
                ui.checkbox(&mut modifiers.alt, "alt");
                ui.checkbox(&mut modifiers.ctrl, "ctrl");
                ui.checkbox(&mut modifiers.shift, "shift");
                ui.checkbox(&mut modifiers.mac_cmd, "mac cmd");
                ui.checkbox(&mut modifiers.command, "command");
            });
        });
        ui.end_row();

        ui.add_enabled_ui(settings.allow_multi_select, |ui| {
            ui.label("select set modifier");
        });
        ui.add_enabled_ui(settings.allow_multi_select, |ui| {
            ui.horizontal(|ui| {
                let modifiers = &mut settings.set_selection_modifier;
                ui.checkbox(&mut modifiers.alt, "alt");
                ui.checkbox(&mut modifiers.ctrl, "ctrl");
                ui.checkbox(&mut modifiers.shift, "shift");
                ui.checkbox(&mut modifiers.mac_cmd, "mac cmd");
                ui.checkbox(&mut modifiers.command, "command");
            });
        });
        ui.end_row();

        ui.label("allow drag and drop");
        ui.checkbox(&mut settings.allow_drag_and_drop, "");
        ui.end_row();

        ui.label("Override striped");
        ui.horizontal(|ui| {
            let mut override_enabled = settings.override_striped.is_some();
            if ui.checkbox(&mut override_enabled, "").changed() {
                if override_enabled {
                    settings.override_striped = Some(ui.visuals().grid.striped);
                } else {
                    settings.override_striped = None;
                }
            };
            ui.add_enabled_ui(override_enabled, |ui| {
                let mut override_striped_value = settings
                    .override_striped
                    .unwrap_or(ui.visuals().grid.striped);
                let res = ui.checkbox(&mut override_striped_value, "");
                if res.changed() && override_enabled {
                    settings.override_striped = Some(override_striped_value);
                }
            });
        });
        ui.end_row();

        ui.label("Override indent");
        ui.horizontal(|ui| {
            let mut override_enabled = settings.override_indent.is_some();
            if ui.checkbox(&mut override_enabled, "").changed() {
                if override_enabled {
                    settings.override_indent = Some(ui.spacing().indent);
                } else {
                    settings.override_indent = None;
                }
            };
            ui.add_enabled_ui(override_enabled, |ui| {
                let mut override_indent_value =
                    settings.override_indent.unwrap_or(ui.spacing().indent);
                let res = ui.add(
                    egui::DragValue::new(&mut override_indent_value).range(0.0..=f32::INFINITY),
                );
                if res.changed() && override_enabled {
                    settings.override_indent = Some(override_indent_value);
                }
            });
        });
        ui.end_row();

        ui.label("Indent hint");
        egui::ComboBox::from_id_salt("indent hint style combo box")
            .selected_text(match settings.indent_hint {
                IndentHintStyle::None => "None",
                IndentHintStyle::Line => "Line",
                IndentHintStyle::Hook => "Hook",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut settings.indent_hint, IndentHintStyle::None, "None");
                ui.selectable_value(&mut settings.indent_hint, IndentHintStyle::Line, "Line");
                ui.selectable_value(&mut settings.indent_hint, IndentHintStyle::Hook, "Hook");
            });
        ui.end_row();

        ui.label("Row layout");
        egui::ComboBox::from_id_salt("row layout combo box")
            .selected_text(match settings.row_layout {
                RowLayout::Compact => "Compact",
                RowLayout::CompactAlignedLabels => "CompactAlignedLabels",
                RowLayout::AlignedIcons => "AlignedIcons",
                RowLayout::AlignedIconsAndLabels => "AlignedLabels",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut settings.row_layout, RowLayout::Compact, "Compact");
                ui.selectable_value(
                    &mut settings.row_layout,
                    RowLayout::CompactAlignedLabels,
                    "Compact aligned labels",
                );
                ui.selectable_value(
                    &mut settings.row_layout,
                    RowLayout::AlignedIcons,
                    "Aligned icons",
                );
                ui.selectable_value(
                    &mut settings.row_layout,
                    RowLayout::AlignedIconsAndLabels,
                    "Aligned icons and labels",
                );
            });
        ui.end_row();

        ui.label("min width");
        ui.horizontal(|ui| {
            ui.checkbox(&mut settings.min_width_enabled, "");
            ui.add_enabled(
                settings.min_width_enabled,
                egui::DragValue::new(&mut settings.min_width).range(0.0..=f32::INFINITY),
            );
        });
        ui.end_row();

        ui.label("max width");
        ui.horizontal(|ui| {
            ui.checkbox(&mut settings.max_width_enabled, "");
            ui.add_enabled(
                settings.max_width_enabled,
                egui::DragValue::new(&mut settings.max_width).range(0.0..=f32::INFINITY),
            );
        });
        ui.end_row();

        ui.label("min height");
        ui.horizontal(|ui| {
            ui.checkbox(&mut settings.min_height_enabled, "");
            ui.add_enabled(
                settings.min_height_enabled,
                egui::DragValue::new(&mut settings.min_height).range(0.0..=f32::INFINITY),
            );
        });
        ui.end_row();

        ui.label("fill available width");
        ui.checkbox(&mut settings.fill_available_width, "");
        ui.end_row();

        ui.label("fill available height");
        ui.checkbox(&mut settings.fill_available_height, "");
        ui.end_row();

        ui.label("node element gap");
        ui.add(DragValue::new(&mut settings.node_element_gap));
        ui.end_row();
    });
}

fn show_node_content(ui: &mut Ui, node: &mut Node) {
    egui::Grid::new("settings grid").show(ui, |ui| {
        ui.label("Id");
        ui.label(format!("{:?}", node.id()));
        ui.end_row();

        match node {
            Node::Directory(dir) => {
                ui.label("Name");
                ui.text_edit_singleline(&mut dir.name);
                ui.end_row();

                ui.label("Show custom closer");
                ui.checkbox(&mut dir.custom_closer, "");
                ui.end_row();

                ui.label("Show icon");
                ui.checkbox(&mut dir.icon, "");
                ui.end_row();

                ui.label("activatable");
                ui.checkbox(&mut dir.activatable, "");
                ui.end_row();

                ui.label("show accessory");
                ui.checkbox(&mut dir.show_accessory, "");
                ui.end_row();

                ui.label("accessory text");
                ui.text_edit_singleline(&mut dir.accessory_text);
                ui.end_row();
            }
            Node::File(file) => {
                ui.label("Name");
                ui.text_edit_singleline(&mut file.name);
                ui.end_row();

                ui.label("Show icon");
                ui.checkbox(&mut file.icon, "");
                ui.end_row();

                ui.label("activatable");
                ui.checkbox(&mut file.activatable, "");
                ui.end_row();

                ui.label("show accessory");
                ui.checkbox(&mut file.show_accessory, "");
                ui.end_row();

                ui.label("accessory text");
                ui.text_edit_singleline(&mut file.accessory_text);
                ui.end_row();
            }
        }
    });
}
