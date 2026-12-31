//! The application behind the slint-shell example, as a library so that
//! `tests/` can launch the real thing: its windows, docks, commands and guide.

pub mod fixtures;

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use glam::Vec3;
use jethac_forge_slint::docking::{
    Axis, DockLayout, DockNode, DockPanelSpec, DockSplit, DockTabs, DockingRegistration,
    NamedSlotWidths, create_named_slot_layout, resize_split,
};
use jethac_forge_slint::fixture::Clock;
use jethac_forge_slint::gpu::{GpuContext, wgpu};
use jethac_forge_slint::guide::{GuideController, GuideManifest, PracticeHook};
use jethac_forge_slint::preferences::JsonFilePreferenceStore;
use jethac_forge_slint::settings::{
    SettingField, SettingKind as FieldKind, SettingScope, SettingsCategory, SettingsDraft,
    SettingsRegistration,
};
use jethac_forge_slint::toasts::{ToastAction, ToastKind as Kind, ToastOptions};
use jethac_forge_slint::viewport::controller::ViewportHost;
use jethac_forge_slint::viewport::gizmo::{GizmoMode, GizmoOptions};
use jethac_forge_slint::viewport::render::{ExternalMesh, ExternalPath2D};
use jethac_forge_slint::viewport::types::{
    MeshColor, MeshDescriptor, MeshIndices, MeshTransform, PathDescriptor, Point2D, Revision,
};
use jethac_forge_slint::windows::{
    HostedWindow, ShellHostedWindow, WindowFactory, WindowHost, WindowIdentity,
};
use jethac_forge_slint::{Action, Commands, DockHooks, Menu, MenuItem, ShellWindow, ThemeName};
use slint::ComponentHandle;

slint::include_modules!();
jethac_forge_slint::shell_window!(AppWindow);
jethac_forge_slint::guide_window!(AppWindow);

/// Panel id, title, and whether it is a viewport.
pub const PANELS: [(&str, &str, bool); 6] = [
    ("library", "Library", false),
    ("view-3d", "3D view", true),
    ("view-2d", "2D plan", true),
    ("objects", "Objects", false),
    ("inspector", "Inspector", false),
    ("bottom", "Activity", false),
];

/// Events the application records for the guide, beside the shell's own.
pub const EVENT_EXPORTED: &str = "app.exported";
pub const EVENT_FILTERED: &str = "app.pieces_filtered";
pub const APP_EVENTS: [&str; 2] = [EVENT_EXPORTED, EVENT_FILTERED];

/// What people come to the application to do. Every journey has a tour.
pub const JOURNEYS: [&str; 8] = [
    "find-a-command",
    "check-the-model",
    "read-the-plan",
    "find-a-piece",
    "edit-a-piece",
    "export-the-project",
    "get-help",
    "arrange-the-workspace",
];

const STARTER_PIECES: [&str; 4] = ["Front panel", "Back panel", "Sleeve", "Collar"];

pub fn guide_manifest() -> GuideManifest {
    GuideManifest::from_json_str(include_str!("../guide-manifest.json"))
        .expect("examples/slint-shell/guide-manifest.json must be valid")
}

fn time_of_day(time: std::time::SystemTime) -> String {
    let minutes = time
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .map_or(0, |time| time.as_secs() / 60 % (24 * 60));
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

fn panels() -> Vec<DockPanelSpec> {
    PANELS
        .iter()
        .map(|(id, title, viewport)| {
            let panel = DockPanelSpec::new(*id, *title);
            if *viewport {
                panel.viewport().min_size(Some(240.0), Some(180.0))
            } else {
                panel
            }
        })
        .collect()
}

/// The layout the example opens with and the "design" role selects: the shell's
/// named slots, with an even right column so that the Objects panel's empty
/// states show their buttons without scrolling.
pub fn design_layout() -> DockLayout {
    resize_split(
        &create_named_slot_layout(NamedSlotWidths::default()),
        "inspector-split",
        0.5,
    )
}

/// The layout the "review" role selects: the 3D view and the actions large,
/// Objects beside them, and the drafting panels as tabs behind.
pub fn review_layout() -> DockLayout {
    fn tabs(id: &str, panels: &[&str]) -> Box<DockNode> {
        Box::new(DockNode::Tabs(DockTabs::with_id(
            id,
            panels.iter().map(|panel| (*panel).to_owned()).collect(),
        )))
    }
    DockLayout::new(
        Some(DockNode::Split(DockSplit {
            id: "review-rows".into(),
            axis: Axis::Vertical,
            ratio: 0.7,
            first: Box::new(DockNode::Split(DockSplit {
                id: "review-columns".into(),
                axis: Axis::Horizontal,
                ratio: 0.65,
                first: tabs("review-views", &["view-3d", "view-2d"]),
                second: tabs("review-lists", &["objects", "inspector", "library"]),
            })),
            second: tabs("review-actions", &["bottom"]),
        })),
        Vec::new(),
    )
}

pub fn settings_registration(data_dir: &Path, theme: Rc<dyn Fn(&str)>) -> SettingsRegistration {
    let mut registration = SettingsRegistration::new(
        "slint-shell-example",
        1,
        vec![
            SettingsCategory {
                id: "appearance".into(),
                label: "Appearance".into(),
                description: Some("Applies to every window.".into()),
                fields: vec![SettingField::new(
                    "theme",
                    "Theme",
                    SettingScope::Device,
                    FieldKind::Choice {
                        default: "light".into(),
                        choices: vec![
                            ("light".into(), "Light".into()),
                            ("dark".into(), "Dark".into()),
                        ],
                    },
                )],
            },
            SettingsCategory {
                id: "editor".into(),
                label: "Editor".into(),
                description: None,
                fields: vec![
                    SettingField::new(
                        "autosave",
                        "Autosave",
                        SettingScope::Operator,
                        FieldKind::Boolean { default: true },
                    )
                    .description("Save while you work."),
                    SettingField::new(
                        "grid",
                        "Grid size",
                        SettingScope::Device,
                        FieldKind::Number {
                            default: 10.0,
                            min: 1.0,
                            max: 100.0,
                            step: None,
                        },
                    )
                    .description("Millimetres between grid lines."),
                ],
            },
        ],
    );
    registration.store = Some(Arc::new(JsonFilePreferenceStore::new(
        data_dir.to_path_buf(),
    )));
    registration.appearance = Some(jethac_forge_slint::settings::AppearanceBinding {
        field_id: "theme".into(),
        on_value_change: theme,
    });
    registration
}

/// A cube with one normal per face (24 vertices) and a UV sphere.
fn meshes() -> Vec<MeshDescriptor> {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices: Vec<u16> = Vec::new();
    for (axis, sign) in [
        (0, 1.0f32),
        (0, -1.0),
        (1, 1.0),
        (1, -1.0),
        (2, 1.0),
        (2, -1.0),
    ] {
        let normal = Vec3::from_array(std::array::from_fn(|i| if i == axis { sign } else { 0.0 }));
        let (u, v) = (
            normal.any_orthonormal_vector(),
            normal.cross(normal.any_orthonormal_vector()),
        );
        let base = (positions.len() / 3) as u16;
        for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let p = normal * 0.5 + u * (0.5 * a) + v * (0.5 * b);
            positions.extend_from_slice(&p.to_array());
            normals.extend_from_slice(&normal.to_array());
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    let cube = MeshDescriptor {
        entity_id: "cube".into(),
        revision: Revision::Number(1.0),
        positions,
        normals: Some(normals),
        indices: Some(MeshIndices::U16(indices)),
        color: Some(MeshColor::Rgb(0x9daec1)),
        transform: Some(MeshTransform {
            position: Some(Vec3::new(-1.0, 0.5, 0.0)),
            ..Default::default()
        }),
        ..Default::default()
    };
    let (rings, segments) = (16u32, 32u32);
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    for ring in 0..=rings {
        let theta = std::f32::consts::PI * ring as f32 / rings as f32;
        for segment in 0..=segments {
            let phi = std::f32::consts::TAU * segment as f32 / segments as f32;
            positions.extend_from_slice(&[
                0.6 * theta.sin() * phi.cos(),
                0.6 * theta.cos(),
                0.6 * theta.sin() * phi.sin(),
            ]);
        }
    }
    for ring in 0..rings {
        for segment in 0..segments {
            let a = ring * (segments + 1) + segment;
            let b = a + segments + 1;
            indices.extend_from_slice(&[a, b, a + 1, b, b + 1, a + 1]);
        }
    }
    let sphere = MeshDescriptor {
        entity_id: "sphere".into(),
        revision: Revision::Number(1.0),
        positions,
        indices: Some(MeshIndices::U32(indices)),
        color: Some(MeshColor::Css("#d9a066".into())),
        transform: Some(MeshTransform {
            position: Some(Vec3::new(1.0, 0.6, 0.0)),
            ..Default::default()
        }),
        ..Default::default()
    };
    vec![cube, sphere]
}

fn paths() -> Vec<PathDescriptor> {
    let point = Point2D::new;
    vec![
        PathDescriptor {
            entity_id: "front".into(),
            revision: Revision::Number(1.0),
            points: vec![
                point(0.0, 0.0),
                point(220.0, 0.0),
                point(240.0, 160.0),
                point(-20.0, 160.0),
            ],
            holes: vec![vec![
                point(80.0, 50.0),
                point(140.0, 50.0),
                point(140.0, 100.0),
                point(80.0, 100.0),
            ]],
            closed: true,
            ..Default::default()
        },
        PathDescriptor {
            entity_id: "sleeve".into(),
            revision: Revision::Number(1.0),
            points: vec![
                point(280.0, 20.0),
                point(380.0, 40.0),
                point(360.0, 150.0),
                point(270.0, 130.0),
            ],
            closed: true,
            fill: Some("#3b2f4f".into()),
            ..Default::default()
        },
        PathDescriptor {
            entity_id: "guide".into(),
            revision: Revision::Number(1.0),
            points: vec![
                point(-20.0, 200.0),
                point(120.0, 230.0),
                point(260.0, 200.0),
                point(380.0, 230.0),
            ],
            closed: false,
            stroke: Some("#e0b85c".into()),
            ..Default::default()
        },
    ]
}

/// An engine-style buffer (STORAGE usage) of vec4<f32> positions.
fn storage_buffer(gpu: &GpuContext, vertices: &[[f32; 4]], label: &str) -> wgpu::Buffer {
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: (vertices.len() * 16) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bytes: Vec<u8> = vertices
        .iter()
        .flatten()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    gpu.queue.write_buffer(&buffer, 0, &bytes);
    buffer
}

/// App-owned GPU geometry: vec4<f32> positions, 16-byte stride, uploaded
/// once and drawn by the viewports straight from the buffer.
fn gpu_buffer(gpu: &GpuContext, vertices: &[[f32; 4]], label: &str) -> wgpu::Buffer {
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: (vertices.len() * 16) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bytes: Vec<u8> = vertices
        .iter()
        .flatten()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    gpu.queue.write_buffer(&buffer, 0, &bytes);
    buffer
}

fn setup_viewports(gpu: &GpuContext, viewports: &ViewportHost, window: &slint::Weak<AppWindow>) {
    let plan = viewports.add_2d("plan");
    plan.set_paths(paths());
    plan.set_show_control_points(true);
    plan.set_units(Some("mm".into()));
    // A dimension line the app keeps on the GPU.
    let line = gpu_buffer(
        gpu,
        &[
            [0.0, -30.0, 0.0, 1.0],
            [220.0, -30.0, 0.0, 1.0],
            [0.0, -36.0, 0.0, 1.0],
            [0.0, -24.0, 0.0, 1.0],
            [220.0, -36.0, 0.0, 1.0],
            [220.0, -24.0, 0.0, 1.0],
        ],
        "dimension line",
    );
    plan.set_external(vec![ExternalPath2D {
        vertices: line,
        vertex_count: 6,
        topology: wgpu::PrimitiveTopology::LineList,
        color: [0.44, 0.78, 1.0, 1.0],
    }]);
    let weak = window.clone();
    let selection_plan = plan.clone();
    plan.on_pick(move |hit| {
        let id = hit
            .as_ref()
            .map(|hit| hit.entity_id.clone())
            .unwrap_or_default();
        selection_plan.set_selection(&[id.as_str()]);
        if let Some(window) = weak.upgrade() {
            window.set_selection(id.into());
        }
    });

    let model = viewports.add_3d("model");
    model.set_meshes(meshes());
    model.set_units(Some("m".into()));
    // A ring of triangles the app keeps on the GPU, drawn lit.
    let mut ring = Vec::new();
    for i in 0..48 {
        let (a, b) = (
            std::f32::consts::TAU * i as f32 / 48.0,
            std::f32::consts::TAU * (i + 1) as f32 / 48.0,
        );
        for (angle, radius, height) in [(a, 2.0, 0.0), (b, 2.0, 0.0), (a, 2.0, 0.15)] {
            ring.push([radius * angle.cos(), height, radius * angle.sin(), 1.0]);
        }
    }
    let count = ring.len() as u32;
    let mut ring_mesh = ExternalMesh::new("ring", storage_buffer(gpu, &ring, "ring"), 0, count, 1);
    ring_mesh.color = [0.43, 0.78, 1.0, 1.0];
    model.set_external(vec![ring_mesh]);
    // The transform gizmo follows the picked mesh; drags move it live.
    model.set_gizmo(Some(GizmoOptions::new("cube", GizmoMode::Translate)));
    let weak = window.clone();
    let selection_model = model.clone();
    model.on_pick(move |hit| {
        let id = hit
            .as_ref()
            .map(|hit| hit.entity_id.clone())
            .unwrap_or_default();
        selection_model.set_selection(&[id.as_str()]);
        selection_model.set_gizmo(
            (!id.is_empty()).then(|| GizmoOptions::new(id.clone(), GizmoMode::Translate)),
        );
        if let Some(window) = weak.upgrade() {
            window.set_selection(id.into());
        }
    });
}

/// One open window and its viewports (which own GPU textures and buffers).
pub struct OpenWindow {
    pub id: String,
    pub hosted: Rc<ShellHostedWindow<AppWindow>>,
    pub commands: Rc<Commands>,
    pub viewports: Option<ViewportHost>,
}

/// The project every window shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    /// The piece library is set up.
    pub connected: bool,
    pub pieces: Vec<String>,
    pub read_only: bool,
}

/// What a person can edit in one window.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowEdits {
    pub project_name: String,
    pub fabric: String,
    pub show_grid: bool,
    pub snap: bool,
    pub notes: String,
    pub seam_allowance: String,
    pub mirror: bool,
    pub filter: String,
    pub selection: String,
    pub busy: bool,
}

impl WindowEdits {
    pub fn read(window: &AppWindow) -> Self {
        Self {
            project_name: window.get_project_name().into(),
            fabric: window.get_fabric().into(),
            show_grid: window.get_show_grid(),
            snap: window.get_snap(),
            notes: window.get_notes().into(),
            seam_allowance: window.get_seam_allowance().into(),
            mirror: window.get_mirror(),
            filter: window.get_object_filter().into(),
            selection: window.get_selection().into(),
            busy: window.get_busy(),
        }
    }

    pub fn write(&self, window: &AppWindow) {
        window.set_project_name(self.project_name.as_str().into());
        window.set_fabric(self.fabric.as_str().into());
        window.set_show_grid(self.show_grid);
        window.set_snap(self.snap);
        window.set_notes(self.notes.as_str().into());
        window.set_seam_allowance(self.seam_allowance.as_str().into());
        window.set_mirror(self.mirror);
        window.set_object_filter(self.filter.as_str().into());
        window.set_selection(self.selection.as_str().into());
        window.set_busy(self.busy);
    }
}

pub struct App {
    /// `None` draws no viewports (tests without a GPU).
    pub gpu: Option<GpuContext>,
    /// Where settings, layouts and guide progress are stored.
    pub data_dir: PathBuf,
    /// Where the application reads the time.
    pub clock: Clock,
    pub dark: Rc<Cell<bool>>,
    pub guide: RefCell<Option<GuideController>>,
    pub windows: RefCell<Vec<OpenWindow>>,
    pub project: RefCell<Project>,
}

impl App {
    pub fn new(gpu: Option<GpuContext>, data_dir: PathBuf, dark: bool) -> Rc<Self> {
        Self::with_clock(gpu, data_dir, dark, Clock::System)
    }

    pub fn with_clock(
        gpu: Option<GpuContext>,
        data_dir: PathBuf,
        dark: bool,
        clock: Clock,
    ) -> Rc<Self> {
        Rc::new(Self {
            gpu,
            data_dir,
            clock,
            dark: Rc::new(Cell::new(dark)),
            guide: RefCell::default(),
            windows: RefCell::default(),
            project: RefCell::new(Project {
                connected: true,
                pieces: STARTER_PIECES.map(str::to_owned).to_vec(),
                read_only: false,
            }),
        })
    }

    /// Opens the main window and returns the host that owns every window.
    pub fn open(self: &Rc<Self>) -> Result<WindowHost, Box<dyn std::error::Error>> {
        let host = WindowHost::new(
            "slint-shell-example",
            "example-project",
            PANELS.iter().map(|(id, _, _)| (*id).to_owned()).collect(),
            factory(self.clone()),
        );
        // A closed window leaves the host; release it after its close handler returns.
        let (prune_app, prune_host) = (Rc::downgrade(self), host.clone());
        host.subscribe(move |_, _| {
            let (app, host) = (prune_app.clone(), prune_host.clone());
            slint::Timer::single_shot(Duration::ZERO, move || {
                if let Some(app) = app.upgrade() {
                    app.prune(&host.window_ids());
                }
            });
        });
        host.open_main()?;
        Ok(host)
    }

    pub fn set_theme(&self, dark: bool) {
        self.dark.set(dark);
        let theme = if dark {
            ThemeName::Dark
        } else {
            ThemeName::Light
        };
        for open in self.windows.borrow().iter() {
            open.hosted.window.set_theme(theme);
        }
    }

    /// Drops windows the host no longer has, with their viewport resources.
    fn prune(&self, open: &[String]) {
        self.windows
            .borrow_mut()
            .retain(|window| open.contains(&window.id));
    }

    pub fn edit_project(&self, edit: impl FnOnce(&mut Project)) {
        edit(&mut self.project.borrow_mut());
        for open in self.windows.borrow().iter() {
            self.show_project(&open.hosted.window);
        }
    }

    fn show_project(&self, window: &AppWindow) {
        let project = self.project.borrow();
        let filter = window.get_object_filter().trim().to_lowercase();
        let shown: Vec<slint::SharedString> = project
            .pieces
            .iter()
            .filter(|piece| piece.to_lowercase().contains(&filter))
            .map(|piece| piece.as_str().into())
            .collect();
        window.set_library_connected(project.connected);
        window.set_read_only(project.read_only);
        window.set_piece_count(project.pieces.len() as i32);
        window.set_shown_pieces(slint::ModelRc::new(slint::VecModel::from(shown)));
    }

    fn record_event(&self, event: &str) {
        let guide = self.guide.borrow().clone();
        if let Some(guide) = guide {
            guide.record_event(event);
        }
    }
}

/// Everything a lesson could change, put back when practice ends.
struct Snapshot {
    project: Project,
    dark: bool,
    windows: Vec<(String, WindowEdits)>,
}

struct ExamplePracticeHook {
    app: std::rc::Weak<App>,
    host: WindowHost,
    snapshot: RefCell<Option<Snapshot>>,
}

impl PracticeHook for ExamplePracticeHook {
    fn enter_sandbox(&self, _tour_id: &str) -> Result<(), String> {
        let app = self.app.upgrade().ok_or("The application is closing")?;
        *self.snapshot.borrow_mut() = Some(Snapshot {
            project: app.project.borrow().clone(),
            dark: app.dark.get(),
            windows: app
                .windows
                .borrow()
                .iter()
                .map(|open| (open.id.clone(), WindowEdits::read(&open.hosted.window)))
                .collect(),
        });
        Ok(())
    }

    fn exit_sandbox_discard(&self, _tour_id: &str) {
        let (Some(snapshot), Some(app)) = (self.snapshot.borrow_mut().take(), self.app.upgrade())
        else {
            return;
        };
        // Panels popped out during the lesson go back.
        for id in self.host.window_ids() {
            if !snapshot.windows.iter().any(|(known, _)| *known == id) {
                let _ = self.host.return_to_main(&id);
            }
        }
        for open in app.windows.borrow().iter() {
            if let Some((_, edits)) = snapshot.windows.iter().find(|(id, _)| *id == open.id) {
                edits.write(&open.hosted.window);
            }
        }
        app.set_theme(snapshot.dark);
        app.edit_project(|project| *project = snapshot.project);
    }

    fn is_action_blocked(&self, action_id: &str) -> bool {
        matches!(action_id, "file.export" | "file.print" | "edit.delete")
    }
}

/// An action that changes the project in every window.
fn project_action(
    app: &Rc<App>,
    id: &str,
    label: &str,
    edit: impl Fn(&mut Project) + 'static,
) -> Action {
    let app = Rc::downgrade(app);
    Action::new(id, label).on_invoke(move || {
        if let Some(app) = app.upgrade() {
            app.edit_project(&edit);
        }
    })
}

fn commands(
    host: &WindowHost,
    identity: &WindowIdentity,
    app: &Rc<App>,
    window: &AppWindow,
) -> Rc<Commands> {
    let on_window = |run: fn(&AppWindow)| {
        let window = window.as_weak();
        move || {
            if let Some(window) = window.upgrade() {
                run(&window);
            }
        }
    };
    let theme_app = Rc::downgrade(app);
    let mut actions = vec![
        project_action(app, "file.new", "New project", |project| {
            project.pieces.clear()
        })
        .shortcut("Ctrl N"),
        project_action(app, "file.open", "Open sample project", |project| {
            project.connected = true;
            project.pieces = STARTER_PIECES.map(str::to_owned).to_vec();
        })
        .shortcut("Ctrl O"),
        Action::new("file.export", "Export SVG…")
            .aliases(["vector"])
            .on_invoke(on_window(|window| window.set_export_open(true))),
        Action::new("file.print", "Print").disabled(Some("No printer connected")),
        Action::new("edit.undo", "Undo").shortcut("Ctrl Z"),
        Action::new("edit.delete", "Delete last piece…")
            .on_invoke(on_window(|window| window.set_delete_open(true))),
        project_action(
            app,
            "library.connect",
            "Connect the piece library",
            |project| {
                project.connected = true;
            },
        ),
        project_action(
            app,
            "library.disconnect",
            "Disconnect the piece library",
            |project| {
                project.connected = false;
            },
        ),
        project_action(
            app,
            "objects.add-starters",
            "Add starter pieces",
            |project| {
                project.pieces = STARTER_PIECES.map(str::to_owned).to_vec();
            },
        ),
        Action::new("objects.clear-filter", "Clear the piece filter")
            .on_invoke(on_window(|window| window.set_object_filter("".into()))),
        project_action(app, "access.view-only", "Switch to view-only", |project| {
            project.read_only = true;
        }),
        project_action(
            app,
            "access.request-edit",
            "Request edit access",
            |project| {
                project.read_only = false;
            },
        ),
        Action::new("view.theme", "Toggle theme")
            .shortcut("Ctrl Shift L")
            .on_invoke(move || {
                if let Some(app) = theme_app.upgrade() {
                    app.set_theme(!app.dark.get());
                }
            }),
    ];
    let window_actions = host.window_commands(
        &identity.window_id,
        &PANELS
            .iter()
            .map(|(id, title, _)| (*id, *title))
            .collect::<Vec<_>>(),
    );
    let window_items: Vec<MenuItem> = window_actions
        .iter()
        .map(|action| MenuItem::of(action.id.clone()))
        .collect();
    actions.extend(window_actions);
    Rc::new(
        Commands::new(
            actions,
            vec![
                Menu::new(
                    "file",
                    "File",
                    vec![
                        MenuItem::of("file.new"),
                        MenuItem::of("file.open"),
                        MenuItem::separator("sep"),
                        MenuItem::of("file.export"),
                        MenuItem::of("file.print"),
                    ],
                ),
                Menu::new(
                    "edit",
                    "Edit",
                    vec![
                        MenuItem::of("edit.undo"),
                        MenuItem::of("edit.delete"),
                        MenuItem::separator("sep"),
                        MenuItem::of("library.disconnect"),
                        MenuItem::of("access.view-only"),
                    ],
                ),
                Menu::new(
                    "view",
                    "View",
                    vec![
                        MenuItem::of("view.theme"),
                        MenuItem::of(jethac_forge_slint::commands::SETTINGS_ACTION_ID),
                    ],
                ),
                Menu::new(
                    "window",
                    "Window",
                    vec![
                        MenuItem::submenu(
                            "move",
                            "Move to new window",
                            window_items.clone()[..PANELS.len()].to_vec(),
                        ),
                        MenuItem::separator("sep"),
                        window_items[PANELS.len()].clone(),
                    ],
                ),
            ],
        )
        .with_settings_action("Settings…", Some("Ctrl ,")),
    )
}

/// Opens the native window for an identity, connected to the shared guide.
fn factory(app: Rc<App>) -> WindowFactory {
    Rc::new(
        move |host: &WindowHost, identity: &WindowIdentity, _panels: &[String]| {
            let window = AppWindow::new().map_err(|error| error.to_string())?;
            window.install_runtime();
            window.set_theme(if app.dark.get() {
                ThemeName::Dark
            } else {
                ThemeName::Light
            });
            window.set_window_label(if identity.secondary {
                format!("Window {}", identity.window_id).into()
            } else {
                "Main window".into()
            });
            window.set_opened_at(format!("Opened {} UTC", time_of_day(app.clock.now())).into());
            // A new window starts from what the main one shows.
            if let Some(main) = app.windows.borrow().first() {
                WindowEdits::read(&main.hosted.window).write(&window);
            }
            app.show_project(&window);
            let catalogue = commands(host, identity, &app, &window);

            let toasts = jethac_forge_slint::install_toasts(&window);
            let toast_source = toasts.clone();
            window.on_show_toast(move |kind| {
                let _ = match kind.as_str() {
                    "success" => toast_source.show(
                        "Project saved to disk.",
                        ToastOptions::kind(Kind::Success).title("Saved"),
                    ),
                    "exported" => toast_source.show(
                        "The selection was exported as SVG.",
                        ToastOptions::kind(Kind::Success).title("Exported"),
                    ),
                    "warning" => toast_source.show(
                        "The piece was deleted.",
                        ToastOptions::kind(Kind::Warning).action(ToastAction::new("Undo", || {})),
                    ),
                    "error" => toast_source.show(
                        "The export could not be written.",
                        ToastOptions::kind(Kind::Error).action(ToastAction::new("Retry", || {})),
                    ),
                    _ => toast_source.info("Autosave is on."),
                };
            });
            let (filter_app, weak) = (Rc::downgrade(&app), window.as_weak());
            window.on_filter_changed(move || {
                if let (Some(app), Some(window)) = (filter_app.upgrade(), weak.upgrade()) {
                    app.show_project(&window);
                    if !window.get_object_filter().is_empty() {
                        app.record_event(EVENT_FILTERED);
                    }
                }
            });
            // The guide hears about an export when it has happened, not when
            // its dialog opens.
            let export_app = Rc::downgrade(&app);
            window.on_exported(move || {
                if let Some(app) = export_app.upgrade() {
                    app.record_event(EVENT_EXPORTED);
                }
            });
            let delete_app = Rc::downgrade(&app);
            window.on_deleted(move || {
                if let Some(app) = delete_app.upgrade() {
                    app.edit_project(|project| {
                        project.pieces.pop();
                    });
                }
            });
            let weak = window.as_weak();
            let context_catalogue = catalogue.clone();
            window.on_context_menu(move |x, y| {
                if let Some(window) = weak.upgrade() {
                    window.show_context_menu(
                        &context_catalogue,
                        &[
                            MenuItem::of("file.new"),
                            MenuItem::of("file.open"),
                            MenuItem::separator("sep"),
                            MenuItem::of("file.export"),
                            MenuItem::of("file.print"),
                        ],
                        x,
                        y,
                    );
                }
            });
            let preview_app = Rc::downgrade(&app);
            let theme_preview: Rc<dyn Fn(&str)> = Rc::new(move |value: &str| {
                if let Some(app) = preview_app.upgrade() {
                    app.set_theme(value == "dark");
                }
            });
            let _settings = jethac_forge_slint::install_settings(
                &window,
                settings_registration(&app.data_dir, theme_preview),
                SettingsDraft::new(),
            );

            let (detach_host, window_id) = (host.clone(), identity.window_id.clone());
            let hooks = DockHooks {
                detach: Some(Rc::new(move |panel: &str, at: (f64, f64)| {
                    detach_host
                        .detach(&window_id, panel, Some(at))
                        .map(|_| ())
                        .map_err(|error| error.to_string())
                })),
                ..Default::default()
            };
            let mut registration = DockingRegistration::new("slint-shell-example");
            registration.preference_store =
                Some(Arc::new(JsonFilePreferenceStore::new(app.data_dir.clone())));
            registration.host_scope = Some(identity.persistence_scope());
            let dock = jethac_forge_slint::install_dock(
                &window,
                panels(),
                design_layout(),
                Some(registration),
                hooks,
            );

            let viewports = app.gpu.as_ref().map(|gpu| {
                let viewports = jethac_forge_slint::install_viewports(&window, gpu.clone());
                setup_viewports(gpu, &viewports, &window.as_weak());
                viewports
            });
            let existing = app.guide.borrow().clone();
            let guide = existing.unwrap_or_else(|| {
                let store = Arc::new(JsonFilePreferenceStore::new(app.data_dir.clone()));
                let guide = jethac_forge_slint::install_guide(
                    &window,
                    &identity.window_id,
                    guide_manifest(),
                    Some(store),
                );
                guide.add_role_layout("design", design_layout());
                guide.add_role_layout("review", review_layout());
                guide.set_practice_hook(Rc::new(ExamplePracticeHook {
                    app: Rc::downgrade(&app),
                    host: host.clone(),
                    snapshot: RefCell::default(),
                }));
                *app.guide.borrow_mut() = Some(guide.clone());
                guide
            });
            if identity.secondary {
                jethac_forge_slint::attach_guide_window(&window, &identity.window_id, &guide);
            }
            guide.attach_dock(&identity.window_id, &dock);
            let hosted = ShellHostedWindow::new(host, identity, window, dock);
            // Set through the hosted window so the Window menu stays current as panels move.
            hosted.set_commands(catalogue.clone());
            app.windows.borrow_mut().push(OpenWindow {
                id: identity.window_id.clone(),
                hosted: hosted.clone(),
                commands: catalogue,
                viewports,
            });
            Ok(hosted as Rc<dyn HostedWindow>)
        },
    )
}
