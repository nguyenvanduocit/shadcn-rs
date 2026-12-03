use std::collections::{BTreeMap, BTreeSet};

use super::{BUILT_PRESETS, Design};

const DESIGN: &str = include_str!("../design.rs");
const PARTS: &str = include_str!("parts.rs");
const REGISTRY: &str = include_str!("residual.tsv");
const ROLES: &str = include_str!("roles.tsv");

mod registry;

fn field_types(sources: &[&'static str]) -> BTreeMap<(&'static str, &'static str), &'static str> {
    let mut fields = BTreeMap::new();
    for source in sources {
        let mut owner = "";
        for line in source.lines() {
            if let Some(def) = line.strip_prefix("pub struct ") {
                owner = def.split([' ', '<']).next().unwrap();
            } else if line == "}" {
                owner = "";
            } else if let Some((field, ty)) = line.trim().strip_prefix("pub ").and_then(|s| s.split_once(": ")) {
                fields.insert((owner, field), ty.trim_end_matches(','));
            }
        }
    }
    fields
}

// Debug expands structs into named fields. Keep tuples, enum payloads and arrays together so a
// corner or an [x, y] inset compares as a typed value, including all its arguments.
fn leaves(design: &Design, atomic: bool) -> BTreeMap<String, String> {
    let formatted = format!("{design:#?}");
    let mut lines = formatted.lines().skip(1);
    let fields = field_types(&[DESIGN, PARTS]);
    let mut owners = vec![("Design", "Design")];
    let mut parents = Vec::new();
    let mut leaves = BTreeMap::new();
    while let Some(line) = lines.next() {
        let line = line.trim().trim_end_matches(',');
        if line == "}" {
            parents.pop();
            owners.pop();
            continue;
        }
        let (name, start) = line.split_once(": ").expect("named Debug field");
        let (owner, parent_ty) = *owners.last().expect("field owner");
        let ty = fields.get(&(owner, name)).copied().unwrap_or("");
        let ty = if ty == "T" {
            parent_ty.trim_start_matches("BySize<").trim_end_matches('>')
        } else {
            ty.rsplit("::").next().unwrap()
        };
        let record = start.trim_end_matches(" {");
        // A whole TextRole, Tone or enum is a single design choice. Compare its arguments and
        // discriminant together. The expanded inventory still counts its named subfields.
        if start.ends_with('{') && (!atomic || (record != "TextRole" && fields.keys().any(|(o, _)| *o == record))) {
            parents.push(name);
            owners.push((record, ty));
            continue;
        }
        let mut value = start.to_owned();
        if start.ends_with(['(', '[', '{']) {
            let mut depth = 1_usize;
            for continuation in lines.by_ref() {
                let token = continuation.trim().trim_end_matches(',');
                if token.ends_with(['(', '[', '{']) {
                    depth = depth.checked_add(1).expect("Debug nesting depth");
                } else if matches!(token, ")" | "]" | "}") {
                    depth = depth.checked_sub(1).expect("matching Debug delimiter");
                }
                value.push(' ');
                value.push_str(token);
                if depth == 0 {
                    break;
                }
            }
        }
        assert!(!value.contains("[ ["), "nested array at {name}");
        parents.push(name);
        assert!(leaves.insert(parents.join("."), format!("{ty} {value}")).is_none());
        parents.pop();
    }
    leaves
}

/// Compare each closed typed value (including a TextRole, Tone, Corner or structural enum)
/// as one leaf for the registry and role comparisons. The design-leaves metric expands
/// named Debug fields so its count remains comparable with the original inventory.
#[test]
fn shape() {
    check_shape(REGISTRY);
}

#[test]
#[should_panic(expected = "mira parts.input_group.icon_sm_size")]
fn shape_rejects_changed_cell() {
    let row = REGISTRY
        .lines()
        .find(|line| line.starts_with("parts.input_group.icon_sm_size\t"))
        .unwrap();
    let mut cells: Vec<_> = row.split('\t').collect();
    assert_eq!(cells[6], "size-7");
    cells[6] = "size-9";
    check_shape(&REGISTRY.replace(row, &cells.join("\t")));
}

fn check_shape(source: &str) {
    let decisions: BTreeSet<_> = include_str!("../../../../docs/decisions.tsv")
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .filter(|row| row.get(3..6) == Some(&["architecture", "architect", "decided"]))
        .map(|row| row[0])
        .collect();
    let columns: Vec<_> = source.lines().next().expect("registry header").split('\t').collect();
    assert_eq!(
        columns,
        [
            "path",
            "hook",
            "vega",
            "nova",
            "maia",
            "lyra",
            "mira",
            "luma",
            "rhea",
            "sera",
            "tested_against",
            "decision",
            "note"
        ]
    );
    let built_columns: Vec<_> = BUILT_PRESETS
        .iter()
        .map(|(name, _)| {
            columns
                .iter()
                .position(|column| column == name)
                .expect("built preset in registry")
        })
        .collect();
    let registry: BTreeMap<_, _> = source
        .lines()
        .skip(1)
        .map(|line| {
            let columns: Vec<_> = line.split('\t').collect();
            assert_eq!(columns.len(), 13, "registry columns in {line}");
            assert!(
                columns[..12].iter().all(|s| !s.is_empty()),
                "missing provenance in {line}"
            );
            assert!(decisions.contains(columns[11]), "missing decision in {line}");
            (columns[0], columns)
        })
        .collect();
    assert_eq!(
        registry.len(),
        source.lines().skip(1).count(),
        "duplicate residual paths"
    );
    // Neither preset has a native value yet. Both pinned checkbox sheets apply this
    // fill in light as well as dark, unlike the first five dark-only utilities.
    for name in ["luma", "rhea"] {
        let column = columns.iter().position(|&style| style == name).unwrap();
        assert_eq!(registry["parts.check.off"][column], "bg-input/90", "{name} checkbox");
    }
    validate_schema(
        &[
            DESIGN,
            PARTS,
            include_str!("../theme/ink.rs"),
            include_str!("../theme/palette.rs"),
            include_str!("../theme/scale.rs"),
        ],
        &registry.keys().copied().collect(),
    );
    let presets: Vec<_> = BUILT_PRESETS.iter().map(|(_, design)| leaves(design, true)).collect();
    registry::check(&registry, &presets, &built_columns);
    let mut role_lines = ROLES.lines();
    let role_columns: Vec<_> = role_lines.next().expect("role header").split('\t').collect();
    assert_eq!(role_columns[..10], columns[..10]);
    let roles: BTreeMap<_, _> = role_lines
        .map(|line| {
            let cells: Vec<_> = line.split('\t').collect();
            assert_eq!(cells.len(), role_columns.len(), "role columns in {line}");
            (cells[0], cells)
        })
        .collect();
    assert!(roles.contains_key("colors.chip"), "missing combobox chip role");
    assert_eq!(roles.len(), ROLES.lines().skip(1).count(), "duplicate role paths");
    registry::check(&roles, &presets, &built_columns);
    let max = BUILT_PRESETS
        .iter()
        .map(|(_, preset)| leaves(preset, false).len())
        .max()
        .expect("built presets");
    println!("design-leaves {max}");
    let paths: BTreeSet<_> = presets.iter().flat_map(|preset| preset.keys()).collect();
    let residual: BTreeSet<_> = paths
        .iter()
        .map(|p| p.as_str())
        .filter(|p| p.starts_with("parts."))
        .collect();
    let registered: BTreeSet<_> = registry.keys().copied().collect();
    assert_eq!(
        residual,
        registered,
        "missing {:?}, stale {:?}",
        residual.difference(&registered).collect::<Vec<_>>(),
        registered.difference(&residual).collect::<Vec<_>>()
    );
    for path in &paths {
        if path.starts_with("parts.") {
            println!("residual {path}");
        }
    }
    let mut findings = Vec::new();
    for path in paths
        .into_iter()
        .filter(|p| p.starts_with("parts.") || p.starts_with("density."))
    {
        if path.starts_with("parts.") && presets.iter().all(|p| p.get(path) == presets[0].get(path)) {
            let row = &registry[path.as_str()];
            // A Sera-only switch is already justified by its eighth sheet. At six, reject a
            // shared field unless its first actual difference is documented in an unbuilt sheet.
            let same_in_built_sheets = built_columns.iter().all(|&column| row[column] == row[built_columns[0]]);
            let varies_upstream = row[2..10].windows(2).any(|pair| pair[0] != pair[1]);
            if presets.len() < 6 || !(same_in_built_sheets && varies_upstream) {
                findings.push(format!("{path} shared by all built styles"));
            }
        }
        if registry
            .get(path.as_str())
            .is_some_and(|row| row[12].split_whitespace().any(|tag| tag == "coincidence"))
        {
            continue;
        }
        for role in presets[0].keys().filter(|p| {
            matches!(
                p.split('.').next(),
                Some("size" | "spacing" | "space" | "corners" | "text" | "elevation")
            )
        }) {
            if presets
                .iter()
                .all(|p| p.get(path).is_some() && p.get(path) == p.get(role))
            {
                findings.push(format!("{path} equals {role} in all built styles"));
            }
        }
    }
    for finding in &findings {
        println!("{finding}");
    }
    assert!(presets.len() < 6 || findings.is_empty(), "see design shape report");
}

fn validate_schema(sources: &[&'static str], registered: &BTreeSet<&str>) {
    use syn::visit::Visit;
    let modules: BTreeSet<_> = include_str!("../lib.rs")
        .lines()
        .filter_map(|line| line.strip_prefix("pub mod ")?.strip_suffix(';'))
        .chain(["menu"])
        .collect();
    let items: Vec<_> = sources
        .iter()
        .flat_map(|source| syn::parse_file(source).expect("parse Design schema").items)
        .collect();
    let mut records = BTreeMap::<String, Vec<&syn::Field>>::new();
    let mut aliases = BTreeMap::new();
    for item in &items {
        match item {
            syn::Item::Struct(s) => {
                records.insert(s.ident.to_string(), s.fields.iter().collect());
            }
            syn::Item::Enum(e) => {
                records.insert(
                    e.ident.to_string(),
                    e.variants.iter().flat_map(|v| v.fields.iter()).collect(),
                );
            }
            syn::Item::Type(t) => {
                aliases.insert(t.ident.to_string(), t);
            }
            _ => {}
        }
    }
    let mut pending = vec![(String::from("Design"), String::new(), BTreeSet::new())];
    while let Some((owner, parent, mut ancestors)) = pending.pop() {
        if !ancestors.insert(owner.clone()) {
            continue;
        }
        for field in records.get(&owner).expect("reachable Design type") {
            let name = field.ident.as_ref().map_or_else(String::new, ToString::to_string);
            let path = if parent.is_empty() {
                name.clone()
            } else if name.is_empty() {
                parent.clone()
            } else {
                format!("{parent}.{name}")
            };
            let mut facts = TypeFacts {
                aliases: &aliases,
                arguments: Vec::new(),
                names: BTreeSet::new(),
                optional: false,
                inside_array: false,
                nested_array: false,
            };
            facts.visit_type(&field.ty);
            assert!(!facts.nested_array, "nested array {owner}.{name}");
            assert!(
                !facts.optional || registered.contains(path.as_str()),
                "unregistered Option {owner}.{name}"
            );
            let group = owner == "Design"
                && [("focus", "Focus"), ("field", "Field"), ("parts", "Parts")]
                    .iter()
                    .any(|(n, t)| name == *n && facts.names.contains(*t));
            if !group
                && !path.starts_with("parts.")
                && modules
                    .iter()
                    .any(|m| name == *m || name.strip_prefix(m).is_some_and(|tail| tail.starts_with('_')))
            {
                check_role_readers(&owner, &name);
            }
            for child in facts.names {
                if records.contains_key(&child) {
                    pending.push((child, path.clone(), ancestors.clone()));
                } else {
                    assert!(
                        matches!(
                            child.as_str(),
                            "T" | "f32" | "u8" | "u16" | "bool" | "str" | "Option" | "Duration" | "Color"
                        ),
                        "inspect the definition of {child} at {path}"
                    );
                }
            }
        }
    }
}

struct TypeFacts<'a> {
    aliases: &'a BTreeMap<String, &'a syn::ItemType>,
    arguments: Vec<BTreeMap<String, syn::Type>>,
    names: BTreeSet<String>,
    optional: bool,
    inside_array: bool,
    nested_array: bool,
}

impl<'ast> syn::visit::Visit<'ast> for TypeFacts<'_> {
    fn visit_type_path(&mut self, ty: &'ast syn::TypePath) {
        if let Some(last) = ty.path.segments.last() {
            let name = last.ident.to_string();
            self.optional |= name == "Option";
            // Resolve type arguments in the scope of their caller. Thus Pair<Pair<f32>>
            // visits the inner array while still inside the outer alias's array.
            if let Some(arg) = self.arguments.last().and_then(|scope| scope.get(&name)).cloned() {
                let scope = self.arguments.pop().expect("alias argument scope");
                self.visit_type(&arg);
                self.arguments.push(scope);
                return;
            }
            if let Some(alias) = self.aliases.get(&name) {
                let mut scope = BTreeMap::new();
                let supplied = match &last.arguments {
                    syn::PathArguments::AngleBracketed(args) => Some(&args.args),
                    _ => None,
                };
                let mut supplied = supplied.into_iter().flatten().filter_map(|arg| match arg {
                    syn::GenericArgument::Type(ty) => Some(ty),
                    _ => None,
                });
                for param in alias.generics.type_params() {
                    if let Some(ty) = supplied.next().or(param.default.as_ref()) {
                        scope.insert(param.ident.to_string(), ty.clone());
                    }
                }
                self.arguments.push(scope);
                self.visit_type(&alias.ty);
                self.arguments.pop();
                return;
            }
            self.names.insert(name);
        }
        syn::visit::visit_type_path(self, ty);
    }

    fn visit_type_array(&mut self, ty: &'ast syn::TypeArray) {
        let was_inside = std::mem::replace(&mut self.inside_array, true);
        self.nested_array |= was_inside;
        syn::visit::visit_type_array(self, ty);
        self.inside_array = was_inside;
    }
}

fn check_role_readers(owner: &str, field: &str) {
    let readers = match (owner, field) {
        ("MenuDensity", "item") => [
            (include_str!("../select.rs"), ".menu_row_padding()"),
            (include_str!("../dropdown_menu.rs"), ".menu_row_padding()"),
        ],
        ("Motion", "field") => [
            (include_str!("../textarea.rs"), "look.surface("),
            (include_str!("../native_select.rs"), "look.surface("),
        ],
        ("Density", "menu") => [
            (include_str!("../dropdown_menu.rs"), ".menu_row_padding()"),
            (include_str!("../select.rs"), ".menu_row_padding()"),
        ],
        ("Corners", "field") => [
            (include_str!("../input.rs"), ".corners().field"),
            (include_str!("../select.rs"), ".corners().field"),
        ],
        ("Corners", "item") => [
            (include_str!("../navigation_menu.rs"), ".corners().item"),
            (include_str!("../select.rs"), ".menu_row_corner()"),
        ],
        ("TextRoles", "field") => [
            (include_str!("../input.rs"), ".text().field"),
            (include_str!("../input_otp.rs"), ".text().field"),
        ],
        ("TextRoles", "item") => [
            (include_str!("../navigation_menu.rs"), ".text().item"),
            (include_str!("../select.rs"), ".text().item"),
        ],
        ("TextRoles", "label") => [
            (include_str!("../label.rs"), ".text().label"),
            (include_str!("../field.rs"), ".text().label"),
        ],
        _ => panic!("component field {owner}.{field}"),
    };
    assert!(
        readers.iter().all(|(source, read)| source.contains(read)),
        "{owner}.{field} needs two readers"
    );
}

#[test]
#[should_panic(expected = "unregistered Option Spacing.probe")]
fn optional_scale_is_rejected() {
    validate_schema(
        &[
            "pub struct Design {\n    pub spacing: Spacing,\n}\npub struct Spacing {\n    pub probe: std::option::Option<f32>,\n}",
        ],
        &BTreeSet::new(),
    );
}

#[test]
#[should_panic(expected = "unregistered Option Spacing.probe")]
fn qualified_optional_scale_inside_a_container_is_rejected() {
    validate_schema(
        &[
            "pub struct Design { pub spacing: Spacing }\npub struct Spacing { pub probe: Wrapper<::core::option::Option<f32>> }",
        ],
        &BTreeSet::new(),
    );
}

#[test]
#[should_panic(expected = "nested array Spacing.probe")]
fn nested_array_in_scale_is_rejected() {
    validate_schema(
        &["pub struct Design { pub spacing: Spacing }\npub struct Spacing { pub probe: [Wrapper<[f32; 2]>; 3] }"],
        &BTreeSet::new(),
    );
}

#[test]
#[should_panic(expected = "nested array Spacing.probe")]
fn nested_array_through_a_generic_alias_is_rejected() {
    validate_schema(
        &[
            "type Pair<T> = [T; 2]; pub struct Design { pub spacing: Spacing } pub struct Spacing { pub probe: Pair<Pair<f32>> }",
        ],
        &BTreeSet::new(),
    );
}

#[test]
#[should_panic(expected = "component field NewScale.button_offset")]
fn component_field_in_new_scale_is_rejected() {
    validate_schema(
        &["pub struct Design { pub scale: NewScale }\npub struct NewScale { pub button_offset: f32 }"],
        &BTreeSet::new(),
    );
}

#[test]
fn component_names_match_whole_name_parts() {
    validate_schema(
        &["pub struct Design { pub scale: NewScale } pub struct NewScale { pub selected: bool }"],
        &BTreeSet::new(),
    );
}
