//! A session, written back out as Lua.
//!
//! Every command is one line of script, and the mapping is a `match` over
//! the whole set — so a command added without a line here does not
//! compile. That is the only guarantee worth having: a history with a hole
//! in it is worse than no history, because it looks complete.
//!
//! The script is what a reader would have typed to arrive where the
//! session now is. It is not a recording of what they did: an undo takes
//! the line back off rather than writing `gecko.undo()`, so what comes out
//! is a recipe rather than a diary.

use crate::Command;

/// The preamble a saved script needs to stand on its own.
pub const HEADER: &str = "\
-- Written by gecko. Run it with `gecko run <this file>`, or paste it into
-- the console. A geometry is named rather than carried, so a `.msh` or a
-- `.gcad` it loads has to be beside it.
";

/// The whole journal, as a script.
pub fn write(journal: &[Command]) -> String {
    let mut out = String::from(HEADER);
    for command in journal {
        out.push_str(&line(command));
        out.push('\n');
    }
    out
}

/// One command, as the line that would have made it.
pub fn line(command: &Command) -> String {
    match command {
        Command::AddBlock { corners } => {
            format!(
                "gecko.add_block{{{}}}",
                corners.iter().map(point).collect::<Vec<_>>().join(", ")
            )
        }
        Command::CreateCube { origin, size } => format!(
            "gecko.create_cube{{ origin = {}, size = {} }}",
            point(origin),
            number(*size)
        ),
        Command::MoveNode {
            node,
            to,
            carrying,
            snap,
        } => {
            let mut options = Vec::new();
            if !carrying.is_empty() {
                options.push(format!("carrying = {}", numbers(carrying)));
            }
            if (*snap - crate::SNAP_SHARE).abs() > f64::EPSILON {
                options.push(format!("snap = {}", number(*snap)));
            }
            let tail = if options.is_empty() {
                String::new()
            } else {
                format!(", {{ {} }}", options.join(", "))
            };
            format!("gecko.move_node({node}, {}{tail})", point(to))
        }
        Command::FaceOnSurface { surface } => format!("gecko.face_on_surface({surface})"),
        Command::FrameFieldBlocking { surface } => {
            format!("gecko.frame_field_blocking({surface})")
        }
        Command::MedialAxisBlocking {
            surface,
            size,
            tolerance,
        } => medial_axis_blocking(surface.to_string(), *size, *tolerance),
        Command::MedialAxisBlockings {
            surfaces,
            size,
            tolerance,
        } => {
            let of = if surfaces.is_empty() && size.is_none() && tolerance.is_none() {
                String::new()
            } else {
                numbers(surfaces)
            };
            medial_axis_blocking(of, *size, *tolerance)
        }
        Command::RemoveFace { face } => format!("gecko.remove_face({face})"),
        Command::RemoveFaces { faces } => format!("gecko.remove_faces({})", numbers(faces)),
        Command::Smooth {
            rounds,
            share,
            method,
        } => format!(
            "gecko.smooth{{ rounds = {rounds}, share = {}{} }}",
            number(*share),
            match method {
                crate::Smoother::Cubes => "",
                crate::Smoother::Laplace => ", method = \"laplace\"",
            }
        ),
        Command::SmoothMesh { rounds, share, .. } => format!(
            "gecko.smooth_mesh{{ rounds = {rounds}, share = {} }}",
            number(*share)
        ),
        Command::ExtrudePatch { face, height } => {
            format!("gecko.extrude_patch({face}, {})", number(*height))
        }
        Command::AddSlab {
            corners,
            on,
            thickness,
        } => {
            let points = corners.iter().map(point).collect::<Vec<_>>().join(", ");
            let mut options: Vec<String> = Vec::new();
            if !on.is_empty() {
                options.push(format!("on = {{{}}}", spots(on)));
            }
            if let Some(thickness) = thickness {
                options.push(format!("thickness = {}", number(*thickness)));
            }
            if options.is_empty() {
                format!("gecko.add_slab({{{points}}})")
            } else {
                format!("gecko.add_slab({{{points}}}, {{ {} }})", options.join(", "))
            }
        }
        Command::AddFaceBetween { edges, surface } => match surface {
            Some(surface) => format!(
                "gecko.add_face_between({}, {}, {{ surface = {surface} }})",
                edges[0], edges[1]
            ),
            None => format!("gecko.add_face_between({}, {})", edges[0], edges[1]),
        },
        Command::AddFaceAlong {
            edge,
            face,
            surface,
        } => match surface {
            Some(surface) => {
                format!("gecko.add_face_along({edge}, {face}, {{ surface = {surface} }})")
            }
            None => format!("gecko.add_face_along({edge}, {face})"),
        },
        Command::AddFace {
            corners,
            on,
            surface,
        } => {
            let points = corners.iter().map(point).collect::<Vec<_>>().join(", ");
            let mut options: Vec<String> = Vec::new();
            if !on.is_empty() {
                options.push(format!("on = {{{}}}", spots(on)));
            }
            if let Some(surface) = surface {
                options.push(format!("surface = {surface}"));
            }
            if options.is_empty() {
                format!("gecko.add_face{{{points}}}")
            } else {
                format!("gecko.add_face({{{points}}}, {{ {} }})", options.join(", "))
            }
        }
        Command::GlueFaces { first, second } => format!("gecko.glue_faces({first}, {second})"),
        Command::RemoveChord { face, block } => {
            format!("gecko.remove_chord({face}, {block})")
        }
        Command::PillowChord {
            face,
            block,
            tolerance,
        } => format!("gecko.pillow_chord({face}, {block}, {{ tolerance = {tolerance} }})"),
        Command::RemoveBlock { block } => format!("gecko.remove_block({block})"),
        Command::RemoveBlocks { blocks } => format!("gecko.remove_blocks({})", numbers(blocks)),
        Command::CollapseChord { a, b } => format!("gecko.collapse_chord({a}, {b})"),
        Command::FunSheet {
            surfaces,
            curves,
            share,
        } => {
            let along = if curves.is_empty() {
                format!("surfaces = {}", tags(surfaces))
            } else {
                format!("curves = {}", tags(curves))
            };
            if (*share - gecko_core::PILLOW_SHARE).abs() < 1e-15 {
                format!("gecko.fun_sheet{{ {along} }}")
            } else {
                format!("gecko.fun_sheet{{ {along}, share = {} }}", number(*share))
            }
        }
        Command::PillowBlocks { blocks, outer } => {
            if *outer {
                format!("gecko.pillow_blocks({})", numbers(blocks))
            } else {
                format!(
                    "gecko.pillow_blocks({}, {{ outer = false }})",
                    numbers(blocks)
                )
            }
        }
        Command::RemoveSheet { edge, close } => {
            if *close {
                format!("gecko.remove_sheet({edge})")
            } else {
                format!("gecko.remove_sheet({edge}, false)")
            }
        }
        Command::SplitSheet { edge, at } => {
            format!("gecko.split_sheet({edge}, {})", number(*at))
        }
        Command::Pillow { faces, tolerance } => {
            // A face whose side was left to be found is written bare.
            let patch = faces
                .iter()
                .map(|f| match f.block {
                    Some(block) => format!("{{{}, {block}}}", f.face),
                    None => f.face.to_string(),
                })
                .collect::<Vec<_>>()
                .join(", ");
            format!(
                "gecko.pillow({{{patch}}}{})",
                option("tolerance", *tolerance, crate::SNAP_SHARE)
            )
        }
        Command::ExtrudeFace { faces, height } => {
            // One face reads as one face. Writing a list of one would be
            // honest and unreadable, and a session that grew a block out of
            // a face should say so.
            let picked = faces
                .iter()
                .map(|f| format!("{{{}, {}}}", f.face, f.block))
                .collect::<Vec<_>>()
                .join(", ");
            match faces.as_slice() {
                [one] => format!(
                    "gecko.extrude_face({}, {}, {})",
                    one.face,
                    one.block,
                    number(*height)
                ),
                _ => format!("gecko.extrude_face({{{picked}}}, {})", number(*height)),
            }
        }
        // The contents are not written out — that would be the mesh in the
        // middle of the script rather than a script. The name is, and the
        // header says the file has to be beside it.
        Command::LoadGeometry { name, .. } => format!(
            "gecko.load_geometry({:?})",
            if name.is_empty() {
                "geometry.msh"
            } else {
                name
            }
        ),
        Command::LoadCad { name, .. } => format!(
            "gecko.load_cad({:?})",
            if name.is_empty() {
                "geometry.gcad"
            } else {
                name
            }
        ),
        Command::ClearGeometry => "gecko.clear_geometry()".to_string(),
        Command::LoadBlocking { name, .. } => format!(
            "gecko.load_blocking({:?})",
            if name.is_empty() {
                "blocking.gblock"
            } else {
                name
            }
        ),
        Command::SetDegree { degree } => format!("gecko.set_degree({degree})"),
        Command::MoveControl {
            cell,
            id,
            index,
            to,
        } => format!(
            "gecko.move_control({:?}, {id}, {{{}}}, {})",
            cell.word(),
            index
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(", "),
            point(to)
        ),
        Command::Reset => "gecko.reset()".to_string(),
        Command::Group {
            name,
            blocks,
            written,
            entities,
        } => {
            // Said only when it was said: a line that writes `written =
            // true` on every group would turn a replay of a temporary
            // group into a written one.
            let mut said = Vec::new();
            if let Some(written) = written {
                said.push(format!("written = {written}"));
            }
            said.extend(entities_said(entities));
            let tail = if said.is_empty() {
                String::new()
            } else {
                format!(", {{ {} }}", said.join(", "))
            };
            format!("gecko.group({}, {}{tail})", quoted(name), numbers(blocks))
        }
        Command::Ungroup {
            name,
            blocks,
            entities,
        } => {
            let said = entities_said(entities);
            let tail = if said.is_empty() {
                String::new()
            } else {
                format!(", {{ {} }}", said.join(", "))
            };
            format!("gecko.ungroup({}, {}{tail})", quoted(name), numbers(blocks))
        }
        Command::RenameGroup { name, to } => {
            format!("gecko.rename_group({}, {})", quoted(name), quoted(to))
        }
        Command::DropGroup { name } => format!("gecko.drop_group({})", quoted(name)),
        Command::Classify { tolerance } => format!(
            "gecko.classify({})",
            braces(option("tolerance", *tolerance, crate::SNAP_SHARE))
        ),
        Command::ClassifyNode { nodes, on } => match on {
            Some(on) => format!("gecko.classify_node({}, {})", numbers(nodes), place(on)),
            None => format!("gecko.unclassify_node({})", numbers(nodes)),
        },
        Command::ClassifyEdge { edges, on } => match on {
            Some(on) => format!("gecko.classify_edge({}, {})", numbers(edges), place(on)),
            None => format!("gecko.unclassify_edge({})", numbers(edges)),
        },
        Command::ClassifyFace { faces, on, down } => match on {
            Some(on) => format!(
                "gecko.classify_face({}, {}{})",
                numbers(faces),
                place(on),
                if *down { ", { down = true }" } else { "" }
            ),
            None => format!("gecko.unclassify_face({})", numbers(faces)),
        },
        Command::Merge { dim, tags } => format!(
            "gecko.merge_{}({})",
            if *dim == gecko_geom::CURVE {
                "curves"
            } else {
                "surfaces"
            },
            numbers(tags)
        ),
        Command::MergeSmooth { angle } => format!(
            "gecko.merge_smooth({})",
            braces(option("angle", *angle, crate::MERGE_ANGLE_DEGREES))
        ),
        Command::FreezeNode { nodes, frozen } => format!(
            "gecko.{}({})",
            if *frozen { "freeze_node" } else { "thaw_node" },
            numbers(nodes)
        ),
        Command::BoxGeometry { surfaces, margin } => {
            let mut options = Vec::new();
            if !surfaces.is_empty() {
                options.push(format!("surfaces = {}", numbers(surfaces)));
            }
            if (*margin - crate::BOX_MARGIN).abs() > f64::EPSILON {
                options.push(format!("margin = {}", number(*margin)));
            }
            format!(
                "gecko.box_geometry({})",
                if options.is_empty() {
                    String::new()
                } else {
                    format!("{{ {} }}", options.join(", "))
                }
            )
        }
        Command::SetSegments { edge, segments } => {
            format!("gecko.set_segments({edge}, {segments})")
        }
        Command::Mesh { segments } => {
            format!("gecko.mesh{{ segments = {segments} }}")
        }
        Command::ClearMesh => "gecko.clear_mesh()".to_string(),
        // Neither of these is ever in a journal — the first takes a line
        // off it and the second is not a change to the model — but the
        // match is over the whole set on purpose, so that a command added
        // later cannot slip through without a line.
        Command::AeroBlock {
            vehicle,
            far,
            layers,
            first,
            resolution,
            smoothing,
            insertions,
            wall,
            segments,
            symmetry,
        } => format!(
            "gecko.aero_block{{ vehicle = {}, far = {}, layers = {layers}, first = {}, \
             resolution = {resolution}, smoothing = {smoothing}{}{}{}{} }}",
            tags(vehicle),
            tags(far),
            number(*first),
            if *insertions {
                ""
            } else {
                ", insertions = false"
            },
            match wall {
                Some(crate::PerLayer::All(w)) => format!(", wall = {}", number(*w)),
                Some(crate::PerLayer::Each(w)) => format!(
                    ", wall = {}",
                    numbers(&w.iter().map(|x| number(*x)).collect::<Vec<_>>())
                ),
                None => String::new(),
            },
            match segments {
                Some(crate::PerLayer::All(n)) => format!(", segments = {n}"),
                Some(crate::PerLayer::Each(n)) => format!(", segments = {}", numbers(n)),
                None => String::new(),
            },
            if symmetry.is_empty() {
                String::new()
            } else {
                format!(", symmetry = {}", tags(symmetry))
            }
        ),
        Command::Undo => "gecko.undo()".to_string(),
        // Never journaled: a stepwise smoothing is written as the rounds
        // it ran, once it is over.
        Command::SmoothMeshStep { .. } | Command::SmoothMeshStop => String::new(),
        // Never journaled either: what is shown is not the model.
        Command::ShowSheet { .. }
        | Command::ShowChord { .. }
        | Command::ShowSheetsOf { .. }
        | Command::ShowChordsOf { .. }
        | Command::ShowAllSheets { .. }
        | Command::ShowAllChords { .. }
        | Command::Hide { .. }
        | Command::ShowPlanes { .. }
        | Command::ShowCrossField { .. }
        | Command::ShowMedialAxis { .. } => String::new(),
        Command::Mirror { plane, tolerance } => format!(
            "gecko.mirror{{ plane = {}{} }}",
            given(plane),
            tolerance.map_or(String::new(), |t| format!(", tolerance = {}", number(t)))
        ),
        Command::Symmetrize { plane } => format!("gecko.symmetrize{{ plane = {} }}", given(plane)),
        Command::SymmetrizeMesh { plane } => {
            format!("gecko.symmetrize_mesh{{ plane = {} }}", given(plane))
        }
        Command::SetHistory { steps } => format!("gecko.set_history({steps})"),
    }
}

/// A float, as Lua reads one. Rust's own shortest round-trip form, which
/// prints `1` for 1.0 — a number Lua is happy with either way.
/// What each corner of a laid quadrangle is lying on.
///
/// A corner that follows nothing is written `false`, not left out: a `nil`
/// inside a Lua table literal would end the list there and make the fourth
/// corner the third. The reader takes it back — `Command`'s `spots`.
/// `1, 3`, or `1, {2, 4}` for several taken as one.
fn place(on: &crate::Place) -> String {
    match &on.tag {
        crate::Tags::One(tag) => format!("{}, {tag}", on.dim),
        crate::Tags::Many(tags) => format!("{}, {}", on.dim, numbers(tags)),
    }
}

fn spots(on: &[Option<crate::Spot>]) -> String {
    on.iter()
        .map(|spot| match spot {
            Some(s) => format!("{{ dim = {}, tag = {} }}", s.dim, s.tag),
            None => "false".to_string(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn number(x: f64) -> String {
    format!("{x}")
}

fn point(p: &[f64; 3]) -> String {
    format!("{{{}, {}, {}}}", number(p[0]), number(p[1]), number(p[2]))
}

/// A name, as Lua reads one. Rust's debug form of a string is a quoted
/// Lua string too, escapes and all.
/// A plane as Lua writes one.
fn given(plane: &crate::GivenPlane) -> String {
    format!(
        "{{ point = {}, normal = {} }}",
        point(&plane.point),
        point(&plane.normal)
    )
}

fn quoted(name: &str) -> String {
    format!("{name:?}")
}

/// A group's entities of the geometry, as the options of its line.
fn entities_said(entities: &crate::Entities) -> Vec<String> {
    [
        ("surfaces", &entities.surfaces),
        ("curves", &entities.curves),
        ("corners", &entities.corners),
    ]
    .into_iter()
    .filter(|(_, tags)| !tags.is_empty())
    .map(|(key, tags)| format!("{key} = {}", numbers(tags)))
    .collect()
}

fn numbers<T: std::fmt::Display>(all: &[T]) -> String {
    format!(
        "{{{}}}",
        all.iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// `key = value`, or nothing at all when it is the default the kernel
/// would have used anyway.
fn option(key: &str, value: f64, default: f64) -> String {
    if (value - default).abs() < f64::EPSILON {
        String::new()
    } else {
        format!("{key} = {}", number(value))
    }
}

/// A list of tags as Lua writes one: `{1, 2}`.
fn tags(tags: &[i32]) -> String {
    format!(
        "{{{}}}",
        tags.iter()
            .map(|t| t.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn braces(inner: String) -> String {
    if inner.is_empty() {
        String::new()
    } else {
        format!("{{ {inner} }}")
    }
}

fn medial_axis_blocking(of: String, size: Option<f64>, tolerance: Option<f64>) -> String {
    let options: Vec<String> = [("size", size), ("tolerance", tolerance)]
        .into_iter()
        .filter_map(|(name, x)| x.map(|x| format!("{name} = {x}")))
        .collect();
    if options.is_empty() {
        format!("gecko.medial_axis_blocking({of})")
    } else {
        format!(
            "gecko.medial_axis_blocking({of}, {{ {} }})",
            options.join(", ")
        )
    }
}
