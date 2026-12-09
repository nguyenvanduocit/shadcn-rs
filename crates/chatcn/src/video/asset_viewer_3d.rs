//! Orbit a triangle mesh, change shading and request a turntable export.
use super::parts::{OnePress, action, animate, clamp, col, direction, narrow, panel, quiet, row, status, title, unit};
use crate::agents::parts::Latest;
use crate::observability::parts::{Mark, Sketch, sketch};
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{DragPhase, Role, Signal};
/// Mesh availability.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AssetViewerStatus {
    /// The ready case.
    #[default]
    Ready,
    /// The generating case.
    Generating,
    /// The error case.
    Error,
}
/// Surface presentation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AssetShading {
    /// The matcap case.
    #[default]
    Matcap,
    /// The wireframe case.
    Wireframe,
    /// The both case.
    Both,
}
/// Matcap material.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AssetMatcap {
    /// The clay case.
    #[default]
    Clay,
    /// The porcelain case.
    Porcelain,
    /// The graphite case.
    Graphite,
}
/// Triangle geometry in object coordinates.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct AssetMesh {
    /// The vertices for this record.
    pub vertices: Vec<[f64; 3]>,
    /// The triangles for this record.
    pub triangles: Vec<[usize; 3]>,
}

impl AssetMesh {
    setters!(vertices: Vec<[f64;3]>, triangles: Vec<[usize;3]>);
}
/// Host export request for one turntable cycle.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct AssetExport {
    /// The mesh for this record.
    pub mesh: AssetMesh,
    /// The seconds for this record.
    pub seconds: f64,
    /// The size for this record.
    pub size: (u32, u32),
    /// The shading for this record.
    pub shading: AssetShading,
    /// The matcap for this record.
    pub matcap: AssetMatcap,
}

impl AssetExport {
    setters!(mesh: AssetMesh, seconds: f64, size: (u32,u32), shading: AssetShading, matcap: AssetMatcap);
}
/// Viewer chrome labels.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AssetViewerLabels {
    /// Display title.
    pub title: String,
    /// The empty for this record.
    pub empty: String,
    /// The export for this record.
    pub export: String,
}
impl Default for AssetViewerLabels {
    fn default() -> Self {
        Self {
            title: "3D asset viewer".into(),
            empty: "No mesh yet".into(),
            export: "Export turntable".into(),
        }
    }
}
impl AssetViewerLabels {
    setters!(title: String, empty: String, export: String);
}
/// Inputs for [`asset_viewer_3d`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AssetViewer3dProps {
    /// The mesh for this configuration.
    pub mesh: Option<AssetMesh>,
    /// The src for this configuration.
    pub src: Option<String>,
    /// Alternative text.
    pub alt: String,
    /// The status for this configuration.
    pub status: AssetViewerStatus,
    /// Current progress, if available.
    pub progress: Option<f64>,
    /// Error message, if any.
    pub error: Option<String>,
    /// Callback invoked for retry.
    pub on_retry: Option<gui::Callback<()>>,
    /// The mode for this configuration.
    pub mode: AssetShading,
    /// The matcap for this configuration.
    pub matcap: AssetMatcap,
    /// The turntable for this configuration.
    pub turntable: bool,
    /// The export seconds for this configuration.
    pub export_seconds: f64,
    /// The export size for this configuration.
    pub export_size: (u32, u32),
    /// Callback invoked for export.
    pub on_export: Option<gui::Callback<AssetExport>>,
    /// Callback invoked for exported.
    pub on_exported: Option<gui::Callback<String>>,
    /// The exported for this configuration.
    pub exported: Option<String>,
    /// The exporting for this configuration.
    pub exporting: bool,
    /// The aspect ratio for this configuration.
    pub aspect_ratio: f64,
    /// The labels for this configuration.
    pub labels: AssetViewerLabels,
    /// Whether input is disabled.
    pub disabled: bool,
}
impl Default for AssetViewer3dProps {
    fn default() -> Self {
        Self {
            mesh: Default::default(),
            src: Default::default(),
            alt: "3D asset".into(),
            status: Default::default(),
            progress: Default::default(),
            error: Default::default(),
            on_retry: Default::default(),
            mode: Default::default(),
            matcap: Default::default(),
            turntable: Default::default(),
            export_seconds: 6.0,
            export_size: (720, 720),
            on_export: Default::default(),
            on_exported: Default::default(),
            exported: Default::default(),
            exporting: Default::default(),
            aspect_ratio: 1.0,
            labels: Default::default(),
            disabled: Default::default(),
        }
    }
}
impl AssetViewer3dProps {
    setters!(mesh: Option<AssetMesh>, src: Option<String>, alt: String, status: AssetViewerStatus, progress: Option<f64>, error: Option<String>, mode: AssetShading, matcap: AssetMatcap, turntable: bool, export_seconds: f64, export_size: (u32,u32), exported: Option<String>, exporting: bool, aspect_ratio: f64, labels: AssetViewerLabels, disabled: bool);
    /// Set the handler.
    #[must_use]
    pub fn on_retry(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(move |()| handler()));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_export(mut self, handler: impl Fn(AssetExport) + 'static) -> Self {
        self.on_export = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_exported(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_exported = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the 3d asset viewer.
pub fn asset_viewer_3d<M>(props: impl IntoValue<AssetViewer3dProps, M>) -> Element {
    let props: Value<AssetViewer3dProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let mesh = Computed::new(move || {
            data.with(|p| {
                p.mesh
                    .clone()
                    .or_else(|| p.src.as_deref().and_then(|source| parse_obj(source).ok()))
            })
        });
        let bad = move || {
            data.with(|p| {
                p.status == AssetViewerStatus::Error
                    || (p.status == AssetViewerStatus::Ready && p.src.is_some() && mesh.with(Option::is_none))
            })
        };
        let yaw = Signal::new(0.35_f64);
        let pitch = Signal::new(0.3_f64);
        let zoom = Signal::new(1.0_f64);
        let turn = Signal::new(data.with_untracked(|p| p.turntable));
        let _motion = gui::watch(move || data.with(|p| p.turntable), move |&value, _| turn.set(value));
        let mode = Signal::new(None::<AssetShading>);
        let shading = move || mode.get().unwrap_or_else(|| data.with(|p| p.mode));
        let blocked = move || data.with(|p| p.disabled);
        let drag = Signal::new(None::<(f32, f32)>);
        let active =
            move || turn.get() && !blocked() && !gui::environment::reduced_motion() && mesh.with(Option::is_some);
        animate(active, move |dt| {
            let length = data.with_untracked(|p| clamp(p.export_seconds, 0.5, 120.0));
            yaw.update(|y| *y = (*y + dt * std::f64::consts::TAU / length).rem_euclid(std::f64::consts::TAU));
        });
        let cycle = move || {
            mode.set(Some(match gui::untrack(shading) {
                AssetShading::Matcap => AssetShading::Wireframe,
                AssetShading::Wireframe => AssetShading::Both,
                AssetShading::Both => AssetShading::Matcap,
            }))
        };
        let angles = move |x: f64, y: f64| {
            yaw.update(|a| *a = (*a + x).rem_euclid(std::f64::consts::TAU));
            pitch.update(|a| *a = clamp(*a + y, -1.55, 1.55));
        };
        let reset = move || {
            yaw.set(0.35);
            pitch.set(0.3);
            zoom.set(1.0);
        };
        let export = OnePress::new(move || data.with(|p| p.exporting));
        let _export = gui::watch(
            move || data.with(|p| p.exported.clone()),
            move |path, _| {
                if let Some(path) = path
                    && let Some(f) = latest.now(|p| p.on_exported.clone())
                {
                    f.call(path.clone());
                }
            },
        );
        panel("asset-viewer-3d")
            .child(title(move || data.with(|p| p.labels.title.clone())))
            .child(
                gui::div()
                    .named("asset-viewer-3d-stage")
                    .role(Role::Image)
                    .focusable()
                    .aria_label(move || {
                        Some(format!(
                            "{} · {} triangles",
                            data.with(|p| p.alt.clone()),
                            mesh.with(|v| v.as_ref().map_or(0, |v| v.triangles.len()))
                        ))
                    })
                    .position(Position::Relative)
                    .height(move || narrow(280.0 / clamp(data.with(|p| p.aspect_ratio), 0.4, 4.0)))
                    .overflow(Overflow::Hidden)
                    .background(move || c.get().inset)
                    .child(sketch(move || {
                        let style = shading();
                        let matcap = data.with(|p| p.matcap);
                        let key = c.get();
                        mesh.with(|mesh| {
                            let proxy = if mesh.is_none() && data.with(|p| p.status == AssetViewerStatus::Generating) {
                                Some(lathe_mesh(
                                    &[(0.0, -0.9), (0.7, -0.55), (0.9, 0.25), (0.25, 0.8), (0.0, 0.9)],
                                    16,
                                ))
                            } else {
                                None
                            };
                            mesh.as_ref().or(proxy.as_ref()).map_or_else(Sketch::default, |m| {
                                project(
                                    m,
                                    yaw.get(),
                                    pitch.get(),
                                    zoom.get(),
                                    style,
                                    match matcap {
                                        AssetMatcap::Clay => key.status.amber.bg,
                                        AssetMatcap::Porcelain => key.fg,
                                        AssetMatcap::Graphite => key.fg_subtle,
                                    },
                                    key.border,
                                )
                            })
                        })
                    }))
                    .on_drag(move |e| {
                        if gui::untrack(blocked) {
                            return;
                        }
                        match e.phase {
                            DragPhase::Start => drag.set(Some((e.x, e.y))),
                            DragPhase::Move => {
                                if let Some((x, y)) = drag.get_untracked() {
                                    if (e.x - x).abs() + (e.y - y).abs() > 0.5 {
                                        gui::interact::claim_press();
                                        angles(f64::from(e.x - x) * 0.012, f64::from(e.y - y) * 0.012);
                                        drag.set(Some((e.x, e.y)));
                                    }
                                }
                            }
                            DragPhase::Cancel | DragPhase::End => drag.set(None),
                        }
                    })
                    .on_key_down(move |e| {
                        if gui::untrack(blocked) {
                            return false;
                        }
                        if let Some((x, y)) = direction(e) {
                            let r = if e.modifiers.shift { 45.0_f64 } else { 15.0_f64 }.to_radians();
                            angles(x * r, y * r);
                            return true;
                        }
                        match e.text.as_deref() {
                            Some("+" | "=") => zoom.update(|v| *v = clamp(*v * 1.2, 0.2, 6.0)),
                            Some("-") => zoom.update(|v| *v = clamp(*v / 1.2, 0.2, 6.0)),
                            Some("0") => reset(),
                            Some("t" | "T") => turn.set(!turn.get_untracked()),
                            Some("w" | "W") => cycle(),
                            _ => return false,
                        }
                        true
                    }),
            )
            .child(
                row(5.0)
                    .child(action(
                        "asset-viewer-3d-mode",
                        move || format!("{:?}", shading()),
                        blocked,
                        cycle,
                    ))
                    .child(super::parts::toggle(
                        action(
                            "asset-viewer-3d-turn",
                            || "Turntable".into(),
                            blocked,
                            move || turn.set(!turn.get_untracked()),
                        ),
                        move || turn.get(),
                    ))
                    .child(action("asset-viewer-3d-reset", || "Reset view".into(), blocked, reset)),
            )
            .child(status(move || {
                if data.with(|p| p.status == AssetViewerStatus::Generating) {
                    data.with(|p| {
                        p.progress.map_or_else(
                            || "Generating mesh".into(),
                            |v| format!("Generating mesh · {:.0}%", unit(v) * 100.0),
                        )
                    })
                } else if mesh.with(Option::is_none) && !bad() {
                    data.with(|p| p.labels.empty.clone())
                } else {
                    format!("{:?} shading", shading())
                }
            }))
            .child(show(bad, move || {
                col(5.0)
                    .role(Role::Alert)
                    .child(quiet(c, move || {
                        data.with(|p| p.error.clone().unwrap_or_else(|| "Mesh could not be read".into()))
                    }))
                    .child(show(
                        move || data.with(|p| p.on_retry.is_some()),
                        move || {
                            action(
                                "asset-viewer-3d-retry",
                                || "Retry".into(),
                                blocked,
                                move || {
                                    if let Some(f) = latest.now(|p| p.on_retry.clone()) {
                                        export.run(|| {
                                            f.call(());
                                        });
                                    }
                                },
                            )
                        },
                    ))
            }))
            .child(show(
                move || data.with(|p| p.on_export.is_some()),
                move || {
                    action(
                        "asset-viewer-3d-export",
                        move || {
                            data.with(|p| {
                                if p.exporting {
                                    "Exporting…".into()
                                } else {
                                    p.labels.export.clone()
                                }
                            })
                        },
                        move || blocked() || mesh.with(Option::is_none) || data.with(|p| p.exporting),
                        move || {
                            if let Some(mesh) = mesh.get_untracked()
                                && let Some(f) = latest.now(|p| p.on_export.clone())
                            {
                                let req = latest.now(|p| {
                                    AssetExport::default()
                                        .mesh(mesh)
                                        .seconds(clamp(p.export_seconds, 0.5, 120.0))
                                        .size(p.export_size)
                                        .shading(gui::untrack(shading))
                                        .matcap(p.matcap)
                                });
                                export.run(|| {
                                    f.call(req);
                                });
                            }
                        },
                    )
                },
            ))
    })
    .into_element()
}

/// Parse OBJ positions and polygon faces, including relative vertex indices.
/// The input is OBJ text. File loading belongs to the host.
pub fn parse_obj(source: &str) -> Result<AssetMesh, String> {
    let mut mesh = AssetMesh::default();
    for (line, record) in source.lines().enumerate() {
        let error = || format!("Invalid OBJ at line {}", line.saturating_add(1));
        let mut word = record.split('#').next().unwrap_or_default().split_whitespace();
        match word.next() {
            Some("v") => {
                let mut coord = || {
                    word.next()
                        .and_then(|s| s.parse::<f64>().ok())
                        .filter(|x| x.is_finite())
                        .ok_or_else(error)
                };
                mesh.vertices.push([coord()?, coord()?, coord()?]);
            }
            Some("f") => {
                let mut face = Vec::new();
                for token in word {
                    let n = token
                        .split('/')
                        .next()
                        .and_then(|s| s.parse::<i64>().ok())
                        .ok_or_else(error)?;
                    let len = i64::try_from(mesh.vertices.len()).map_err(|_| error())?;
                    let i = if n < 0 { len.checked_add(n) } else { n.checked_sub(1) }
                        .and_then(|i| usize::try_from(i).ok())
                        .filter(|i| *i < mesh.vertices.len())
                        .ok_or_else(error)?;
                    face.push(i);
                }
                if face.len() < 3 {
                    return Err(error());
                }
                let a = *face.first().ok_or_else(error)?;
                for edge in face.iter().copied().skip(1).collect::<Vec<_>>().windows(2) {
                    let [b, c] = edge else {
                        continue;
                    };
                    mesh.triangles.push([a, *b, *c]);
                }
            }
            _ => {}
        }
    }
    if mesh.triangles.is_empty() {
        return Err("OBJ has no faces".into());
    }
    Ok(mesh)
}
/// Rotate a radius/height profile around Y.
#[must_use]
pub fn lathe_mesh(profile: &[(f64, f64)], segments: u16) -> AssetMesh {
    let mut mesh = AssetMesh::default();
    let n = segments.clamp(3, 128);
    let stride = usize::from(n);
    for &(radius, y) in profile {
        let radius = super::parts::positive(radius);
        let y = if y.is_finite() { y } else { 0.0 };
        for i in 0..n {
            let a = f64::from(i) * std::f64::consts::TAU / f64::from(n);
            mesh.vertices.push([radius * a.cos(), y, radius * a.sin()]);
        }
    }
    for ring in 1..profile.len() {
        let before = ring.saturating_sub(1).saturating_mul(stride);
        let after = ring.saturating_mul(stride);
        for i in 0..stride {
            let j = i.saturating_add(1) % stride;
            mesh.triangles.push([
                before.saturating_add(i),
                after.saturating_add(i),
                before.saturating_add(j),
            ]);
            mesh.triangles.push([
                before.saturating_add(j),
                after.saturating_add(i),
                after.saturating_add(j),
            ]);
        }
    }
    mesh
}
fn project(
    mesh: &AssetMesh,
    yaw: f64,
    pitch: f64,
    zoom: f64,
    mode: AssetShading,
    base: gui::Color,
    ink: gui::Color,
) -> Sketch {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for [x, y, z] in mesh
        .vertices
        .iter()
        .copied()
        .filter(|v| v.iter().all(|v| v.is_finite()))
    {
        let [lx, ly, lz] = lo;
        let [hx, hy, hz] = hi;
        lo = [lx.min(x), ly.min(y), lz.min(z)];
        hi = [hx.max(x), hy.max(y), hz.max(z)];
    }
    let ([lx, ly, lz], [hx, hy, hz]) = (lo, hi);
    let extent = (hx - lx).max(hy - ly).max(hz - lz);
    if !extent.is_finite() || extent <= 0.0 {
        return Sketch::default();
    }
    let points = mesh
        .vertices
        .iter()
        .map(|&[x, y, z]| {
            let [x, y, z] = [
                (x - lx) / extent - (hx - lx) / extent * 0.5,
                (y - ly) / extent - (hy - ly) / extent * 0.5,
                (z - lz) / extent - (hz - lz) / extent * 0.5,
            ];
            let a = x * cy - z * sy;
            let b = x * sy + z * cy;
            let py = y * cp - b * sp;
            let pz = y * sp + b * cp;
            (0.5 + a * zoom * 0.75, 0.5 - py * zoom * 0.75, pz)
        })
        .collect::<Vec<_>>();
    let mut faces = mesh
        .triangles
        .iter()
        .filter_map(|&[a, b, c]| {
            let (a, b, c) = (*points.get(a)?, *points.get(b)?, *points.get(c)?);
            let depth = (a.2 + b.2 + c.2) / 3.0;
            let normal = (b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1);
            depth.is_finite().then_some((depth, normal, [a, b, c]))
        })
        .collect::<Vec<_>>();
    faces.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut marks = Vec::new();
    for (depth, _, p) in faces {
        let pts = p.map(|p| (narrow(p.0), narrow(p.1)));
        if mode != AssetShading::Wireframe {
            marks.push(Mark::Fill {
                pts: pts.to_vec(),
                color: base.opacity(narrow(clamp(0.69 + depth * 0.31, 0.35, 1.0))),
            });
        }
        if mode != AssetShading::Matcap {
            marks.push(Mark::Line {
                pts: pts.into_iter().chain(pts.first().copied()).collect(),
                color: ink,
                width: 1.0,
                dash: None,
            });
        }
    }
    Sketch { relative: true, marks }
}
