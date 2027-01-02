//! The entries `plugin.json` declares, run by SolidCraft.

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::paths::{self, Place};
use crate::template::{self, Words};
use crate::time;
use crate::vault::{self, History, Part, Parts, Row, Version};

wit_bindgen::generate!({ path: "wit", world: "panel-dialog-plugin" });

use craft::plugin::types::{CommandFailure, Datum, FieldFailure, PluginError, Value as Cell};
use craft::plugin::ui::{
    self, ButtonSpec, Column, Declarations, DockZone, Layout, ListSpec, Node, PanelSpec, SelectionMode, SplitSpec, TableSpec, UiEvent, Widget,
};
use craft::plugin::{clock, commands, design_state, files, forms, user_storage};

const PARTS: &str = "parts";
const VERSIONS: &str = "versions";
const GRANT: &str = "workspace";
/// Computers looked for past a gap: a folder without a list is a computer that was interrupted.
const GAP: u32 = 3;
/// The note in each folder the plugin makes.
const NOTE: &str = "README.txt";
/// This computer's name in the user's settings: SolidCraft does not tell a plugin.
const COMPUTER: &str = "computer";
/// A random number that tells this computer's list from the others.
const TOKEN: &str = "token";
/// Versions shown at most. The listener that follows tab changes has a small budget, and as it may
/// not clear a panel, it blanks the rows it does not use.
const ROWS: usize = 40;

type Reply = Result<Value, PluginError>;

/// What a design carries in its own file.
#[derive(Serialize, Deserialize, Default, Clone)]
struct Kept {
    /// The working file this history belongs to, so a Save As starts a history of its own.
    #[serde(default)]
    path: String,
    #[serde(default)]
    template: String,
    #[serde(default)]
    versions: Vec<Version>,
}

struct Plugin;
export!(Plugin);

impl exports::craft::plugin::entry::Guest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        let params: Value = serde_json::from_str(&params).map_err(|e| invalid("params", e))?;
        match entry.as_str() {
            "open-panel" => open_panel(&params),
            "refresh" => refresh(&params),
            "follow" => follow(&params),
            "ask-check-in" => ask("check-in", json!({"comment": ""})),
            "ask-label" => ask("label", json!({})),
            "ask-settings" => ask("settings", json!({})),
            "check-in" => check_in(&params),
            "restore" => restore(&params),
            "settings" => settings(&params),
            "label" => label(&params),
            _ => Err(invalid("entry", format!("no entry `{entry}`"))),
        }
        .map(|reply| reply.to_string())
    }
}

impl exports::craft::plugin::dialog_provider::Guest for Plugin {
    /// Starts the forms with what the design already has. A failing hook would fail the run it
    /// belongs to, so anything unreadable leaves the manifest's defaults.
    fn update_fields(entry: String, _values: String) -> Result<String, PluginError> {
        let kept = kept().unwrap_or_default();
        let (number, version) = match run("document.inspect", json!({"timeline": false, "bodies": false})) {
            Ok(design) => (text(&design["metadata"], "part_number"), shown(&design)),
            Err(_) => (String::new(), 0),
        };
        let mut reply = json!({"part_number": {"default": number}, "template": {"default": template_of(&kept)}});
        if entry == "settings" {
            reply["version"] = json!({"default": version.max(1)});
            reply["computer"] = json!({"default": computer()});
        }
        Ok(reply.to_string())
    }
}

impl exports::craft::plugin::ui_provider::Guest for Plugin {
    /// The panel, as `runtime.ui` in plugin.json declares it: the host checks they are equal.
    fn describe() -> Declarations {
        let button = |label: &str, entry: &str| ButtonSpec { label: label.into(), icon: None, entry: entry.into() };
        let column = |key: &str, label: &str| Column { key: key.into(), label: label.into(), unit: None };
        let table = |bind: &str, select: SelectionMode, columns: Vec<Column>| {
            Widget::Table(TableSpec { bind: bind.into(), row_id: "id".into(), columns, select, on_select: None, on_edit: None })
        };
        let panel = |id: &str, title: &str, widgets: Vec<Widget>| PanelSpec {
            id: id.into(),
            title: title.into(),
            zones: vec![DockZone::Left, DockZone::Right, DockZone::Bottom],
            layout: Layout { root: 0, nodes: widgets.into_iter().map(|widget| Node { widget }).collect() },
        };
        let parts = vec![
            Widget::Group(vec![1, 2]),
            Widget::Toolbar(vec![button("Refresh", "refresh")]),
            table("/parts", SelectionMode::None, vec![column("name", "Part"), column("number", "Number"), column("version", "Version")]),
        ];
        let versions = vec![
            Widget::Group(vec![1, 2, 3]),
            Widget::Toolbar(vec![button("Check in", "ask-check-in"), button("Restore", "restore")]),
            Widget::Toolbar(vec![button("Add label", "ask-label"), button("Settings", "ask-settings"), button("Refresh", "refresh")]),
            Widget::Split(SplitSpec { vertical: true, first: 4, second: 5 }),
            Widget::ItemList(ListSpec { bind: "/design".into(), on_select: None }),
            table("/versions", SelectionMode::Single, vec![column("version", "Version"), column("saved", "Saved"), column("comment", "Comment"), column("by", "By")]),
        ];
        Declarations { ui_version: 1, panels: vec![panel(PARTS, "Parts", parts), panel(VERSIONS, "Versions", versions)], workspaces: vec![] }
    }

    fn on_event(_event: UiEvent) -> Result<(), PluginError> {
        Ok(())
    }

    fn on_enter(_workspace: String) -> Result<(), PluginError> {
        Ok(())
    }

    fn on_exit(_workspace: String) -> Result<(), PluginError> {
        Ok(())
    }
}

// ---- The panels ----

fn open_panel(params: &Value) -> Reply {
    let info = run("doc.info", json!({}))?;
    let parts = all_parts()?;
    let design = design()?;
    let at = info["path"].as_str().or(params["design_file"].as_str()).unwrap_or_default();
    // An entry that only reads cannot ask where the workspace is, so the lists say which part this is.
    let listed = parts.parts.iter().map(|p| &p.path).filter(|p| paths::belongs(at, p)).max_by_key(|p| p.len()).cloned();
    let working = listed.or_else(|| Some(design.kept.path.clone()).filter(|p| paths::belongs(at, p))).unwrap_or_default();
    let versions = if working.is_empty() { vec![] } else { vault::merge(&read_history(&working)?, design.known(&working)) };
    show_parts(&parts)?;
    show_versions(&design.line(&working), &versions)?;
    ui::show_panel(PARTS, true)?;
    ui::show_panel(VERSIONS, true)?;
    Ok(json!({"design": working, "versions": versions, "parts": parts.parts.len()}))
}

/// Reads the lists again, with what other computers checked in. A part opened from a new folder
/// takes its line along.
fn refresh(params: &Value) -> Reply {
    let mut parts = all_parts()?;
    let (line, versions) = match locate(params) {
        Ok(place) => {
            let design = design_at(&place.working)?;
            let versions = vault::merge(&read_history(&place.working)?, design.known(&place.working));
            if let Some(newest) = versions.last() {
                let mut lines = vec![design.part(&place.working, newest)];
                lines.extend(moved_from(&design, &place.working, &parts)?);
                if lines.iter().fold(false, |changed, line| parts.put(line.clone()) || changed) {
                    record(&lines)?;
                }
            }
            (design.line(&place.working), versions)
        }
        // Not saved yet, or outside the workspace: the list of parts is still of use.
        Err(PluginError::Unsupported(why)) => (why, vec![]),
        Err(e) => return Err(e),
    };
    show_parts(&parts)?;
    show_versions(&line, &versions)?;
    Ok(json!({"versions": versions, "parts": parts.parts.iter().filter(|p| !p.gone).map(|p| &p.path).collect::<Vec<_>>()}))
}

/// The line that takes the open part out of the folder it was checked in from, when it was moved
/// and not copied.
fn moved_from(design: &Design, working: &str, parts: &Parts) -> Result<Option<Part>, PluginError> {
    let old = &design.kept.path;
    match parts.parts.iter().find(|p| p.path == *old && !p.gone) {
        Some(part) if old != working && !exists(old)? => Ok(Some(Part { gone: true, ..part.clone() })),
        _ => Ok(None),
    }
}

/// The host runs this when the open design changes, without folders and on a small budget: it shows
/// the versions the design carries.
fn follow(params: &Value) -> Reply {
    if params["design"].is_null() {
        ui::set_data(VERSIONS, &version_rows("No design is open", &[], true))?;
        return Ok(json!({}));
    }
    let kept = kept()?;
    let line = if kept.path.is_empty() { "Not checked in yet" } else { &kept.path };
    ui::set_data(VERSIONS, &version_rows(line, &kept.versions, true))?;
    Ok(json!({"versions": kept.versions.len()}))
}

/// Replaces a panel's data, so that a shorter list leaves no old rows behind.
fn fill(panel: &str, data: &[Datum]) -> Result<(), PluginError> {
    ui::clear_data(panel)?;
    ui::set_data(panel, data)
}

fn show_versions(line: &str, versions: &[Version]) -> Result<(), PluginError> {
    fill(VERSIONS, &version_rows(line, versions, false))
}

fn version_rows(line: &str, versions: &[Version], blank_rest: bool) -> Vec<Datum> {
    let cell = |path: String, words: String| Datum { path, value: Cell::Text(words) };
    let mut rows: Vec<[String; 5]> = versions.iter().rev().take(ROWS).map(|v| [format!("v{}", v.n), format!("v{:03}", v.n), v.saved.clone(), v.comment.clone(), v.by.clone()]).collect();
    if blank_rest {
        rows.resize(ROWS, Default::default());
    }
    let mut data = vec![cell("/design/0/label".into(), line.into())];
    for (i, row) in rows.into_iter().enumerate() {
        data.extend(["id", "version", "saved", "comment", "by"].into_iter().zip(row).map(|(key, words)| cell(format!("/versions/{i}/{key}"), words)));
    }
    data
}

fn show_parts(parts: &Parts) -> Result<(), PluginError> {
    let mut data = vec![];
    for (i, row) in parts.tree().into_iter().enumerate() {
        let mut put = |key: &str, words: &str| data.push(Datum { path: format!("/parts/{i}/{key}"), value: Cell::Text(words.into()) });
        let level = match row {
            Row::Folder { name, indent } => {
                put("id", &format!("d{i}"));
                put("name", &format!("{name}/"));
                indent
            }
            Row::Part { part, name, indent } => {
                put("id", &format!("p{}", part.path));
                put("name", name);
                put("number", &part.part_number);
                put("version", &format!("v{:03}", part.newest.n));
                indent
            }
        };
        data.push(Datum { path: format!("/parts/{i}/indent"), value: Cell::Integer(level as i64) });
    }
    fill(PARTS, &data)
}

fn ask(entry: &str, params: Value) -> Reply {
    forms::open(entry, &params.to_string())?;
    Ok(json!({"form": entry}))
}

// ---- Versions ----

fn check_in(params: &Value) -> Reply {
    let place = working(params)?;
    let design = design_at(&place.working)?;
    let stored = read_history(&place.working)?;
    let known = design.known(&place.working);
    if let Some(v) = vault::newer(&stored, known)
        && params["anyway"].as_bool() != Some(true)
    {
        let by = if v.by.is_empty() { String::new() } else { format!(" on {}", v.by) };
        return Err(PluginError::Unsupported(format!(
            "{} was checked in{by} ({}) and is not part of the design you have open. Open it to compare, or tick Check in anyway to put yours on top",
            v.label, v.saved
        )));
    }
    let versions = vault::merge(&stored, known);
    // A copy made with Save As starts at 1, whatever its original had reached.
    let copied = versions.is_empty() && !design.kept.path.is_empty() && design.kept.path != place.working;
    let n = vault::next(&versions, if copied { 1 } else { design.version });
    let version = store(&design, &place.working, &versions, n, one_line(&text(params, "comment")))?;
    Ok(json!({
        "message": format!("Checked in {}. Press Ctrl+S to save the working file with it", version.label),
        "version": n, "label": version.label, "file": paths::version_file(&place.working, n),
    }))
}

/// Writes the open design as version `n` and enters it in the lists. The design keeps its new
/// number and history; nothing else about it changes.
fn store(design: &Design, working: &str, before: &[Version], n: u32, comment: String) -> Result<Version, PluginError> {
    let file = paths::version_file(working, n);
    let slot = my_slot()?;
    let claim = paths::claim(working, n, slot);
    write_note(&claim)?;
    // Only now, with the claim on the share: whoever comes later sees it. Giving up removes it.
    if claimed_by_another(working, n, slot)? {
        return Err(PluginError::Unsupported("Another computer is checking in this part right now. Choose Refresh in a moment and look at its version first. If none is, a check in was interrupted: set a higher version in Settings".into()));
    }
    if exists(&file)? {
        return Err(PluginError::Unsupported(format!("{file} is there already: another computer has just checked in. Choose Refresh and look at it first. If it is not listed then, set a higher version in Settings")));
    }
    let saved = now();
    let words = design.words(&saved);
    let version = Version { n, label: plain(design, &words, n)?, saved, by: computer(), comment };
    let mine = [version.clone()];

    design.set_parameters(&words, n)?;
    keep(&Kept { path: working.into(), template: design.kept.template.clone(), versions: vault::merge(before, &mine) })?;

    write_note(paths::folder(&file))?;
    save_copy(&file)?;

    let versions = vault::merge(&vault::merge(&read_history(working)?, before), &mine);
    write_list(&paths::history_file(working), &History { versions: versions.clone(), ..History::default() })?;
    let mut parts = all_parts()?;
    let mut lines = vec![design.part(working, &version)];
    lines.extend(moved_from(design, working, &parts)?);
    record(&lines)?;
    for line in lines {
        parts.put(line);
    }
    show_parts(&parts)?;
    show_versions(&design.line(working), &versions)?;
    Ok(version)
}

/// Brings the picked version into the open tab, which stays the working file: saved or checked in, it
/// is the newest again. (A plugin can not open a tab: `doc.open` replaces the design it runs on.)
fn restore(params: &Value) -> Reply {
    let place = working(params)?;
    let row = text(params, "row");
    let Some(n) = row.strip_prefix('v').and_then(|n| n.parse::<u32>().ok()) else {
        return Err(PluginError::Unsupported("Pick a version in the list first".into()));
    };
    // What is on screen would be gone, and the undo history with it.
    if run("doc.info", json!({}))?["unsaved"].as_bool() == Some(true) && params["design_file"].is_null() {
        return Err(PluginError::Unsupported("The design has unsaved changes. Save it or check it in first".into()));
    }
    let versions = vault::merge(&read_history(&place.working)?, design()?.known(&place.working));
    let Some(version) = versions.iter().find(|v| v.n == n) else {
        return Err(PluginError::Unsupported(format!("v{n} is not in the list any more. Choose Refresh")));
    };
    run("doc.open", json!({"path": granted(&paths::version_file(&place.working, n))}))?;
    // A stored version is named after its own file.
    run("component.rename", json!({"component": 0, "name": paths::stem(&place.working)}))?;
    // The old version knows only what was there before it.
    keep(&Kept { path: place.working.clone(), template: kept()?.template, versions: versions.clone() })?;
    show_parts(&all_parts()?)?;
    show_versions(&design_at(&place.working)?.line(&place.working), &versions)?;
    Ok(json!({"message": format!("This is {} again. Check it in to make it the newest version", version.label), "restored": n, "versions": versions}))
}

// ---- The label ----

fn settings(params: &Value) -> Reply {
    let mut design = design()?;
    design.take(params)?;
    let n = params["version"].as_u64().map_or(design.version.max(1), |n| n as u32);
    let words = design.words(&now());
    let label = plain(&design, &words, n)?;
    design.set_parameters(&words, n)?;
    keep(&design.kept)?;
    // Registers this computer in the workspace. Two doing that in the same moment, in their first
    // check ins, would take each other for one. Without a workspace folder there is nothing to do.
    let _ = my_slot();
    if let Some(name) = params["computer"].as_str().map(one_line).filter(|name| *name != computer()) {
        user_storage::set(COMPUTER, &json!(name).to_string())?;
    }
    Ok(json!({"message": format!("The label reads {label}"), "label": label}))
}

fn label(params: &Value) -> Reply {
    let mut design = design()?;
    design.take(params)?;
    let n = design.version.max(1);
    let words = design.words(&now());
    let reads = plain(&design, &words, n)?;
    let face = &params["face"][0];
    if face["type"] != "face" {
        return Err(invalid("face", "pick the flat face the label goes on, at the place where it goes"));
    }
    let number = |key: &str, default: f64| params[key].as_f64().unwrap_or(default);
    // With the unit: a bare number would be inches in an inch design.
    let mm = |key: &str, default: f64| format!("{} mm", number(key, default));
    let engrave = text(params, "mode") != "emboss";

    design.set_parameters(&words, n)?;
    keep(&design.kept)?;

    let name = design.free_sketch_name();
    run(
        "sketch.create",
        json!({
            "plane": {"face": face["point"], "body": face["body"], "index": face["index"]},
            "attachment": {"origin": {"type": "point", "p": face["point"]}},
            "name": name,
        }),
    )?;
    run(
        "sketch.text",
        json!({
            "text_expression": "PV_Label", "at": [mm("dx", 0.0), mm("dy", 0.0)], "angle": number("angle", 0.0),
            "height": mm("height", 5.0), "align": "center", "vertical_align": "middle",
            "bold": params["bold"].as_bool().unwrap_or(false), "font": text(params, "font"),
        }),
    )?;
    run("sketch.finish", json!({}))?;
    run(
        "solid.extrude",
        json!({
            "sketch": name, "distance": mm("depth", 0.4),
            "direction": if engrave { "negative" } else { "positive" }, "operation": if engrave { "cut" } else { "join" },
        }),
    )?;
    Ok(json!({"message": format!("Added the label {reads}"), "label": reads, "sketch": name}))
}

// ---- The design ----

struct Design {
    name: String,
    number: String,
    revision: String,
    project: String,
    author: String,
    /// The version the model shows; 0 before the plugin's parameters exist.
    version: u32,
    sketches: Vec<String>,
    kept: Kept,
}

/// The open design, known to be the one at `working`.
fn design_at(working: &str) -> Result<Design, PluginError> {
    Ok(Design { name: paths::stem(working).into(), ..design()? })
}

fn design() -> Result<Design, PluginError> {
    let d = run("document.inspect", json!({"timeline": false, "bodies": false}))?;
    let meta = &d["metadata"];
    Ok(Design {
        name: text(&d, "name"),
        number: text(meta, "part_number"),
        revision: text(meta, "revision"),
        project: text(meta, "project"),
        author: text(meta, "author"),
        version: shown(&d),
        sketches: d["sketches"].as_array().into_iter().flatten().map(|s| text(s, "name")).collect(),
        kept: kept()?,
    })
}

impl Design {
    /// Part number and template from a form. The part number is the design's own property, which
    /// SolidCraft's parts lists and drawings read too.
    fn take(&mut self, params: &Value) -> Result<(), PluginError> {
        if let Some(number) = params["part_number"].as_str().map(one_line)
            && number != self.number
        {
            run("document.metadata.set", json!({"key": "part_number", "value": number}))?;
            self.number = number;
        }
        if let Some(t) = params["template"].as_str() {
            self.kept.template = one_line(t);
        }
        Ok(())
    }

    fn number_or_name(&self) -> &str {
        if self.number.is_empty() { &self.name } else { &self.number }
    }

    fn part(&self, working: &str, newest: &Version) -> Part {
        Part { path: working.into(), part_number: self.number.clone(), newest: newest.clone(), gone: false }
    }

    /// The versions the design carries, when they are of the part at `working`.
    fn known(&self, working: &str) -> &[Version] {
        if self.kept.path == working { &self.kept.versions } else { &[] }
    }

    fn words(&self, saved: &str) -> Words {
        Words {
            name: self.name.clone(),
            revision: self.revision.clone(),
            project: self.project.clone(),
            author: self.author.clone(),
            date: saved.split(' ').next().unwrap_or_default().into(),
        }
    }

    /// The three parameters the label is built from, added the first time. A text in any sketch can
    /// use `PV_Label` too.
    fn set_parameters(&self, words: &Words, n: u32) -> Result<(), PluginError> {
        let label = template::expression(&template_of(&self.kept), words).map_err(|e| invalid("template", e))?;
        // In quotes, so that a number such as `100 + 2` stays the words it is.
        let number = template::quoted(self.number_or_name());
        for (name, unit, expression) in [("PV_PartNumber", "text", number), ("PV_Version", "", n.to_string()), ("PV_Label", "text", label)] {
            let parameter = json!({"name": name, "unit": unit, "expression": expression, "comment": "Part Vault"});
            if run("parameters.change", parameter.clone()).is_err() {
                run("parameters.add", parameter)?;
            }
        }
        Ok(())
    }

    fn free_sketch_name(&self) -> String {
        (1..).map(|i| if i == 1 { "Part Vault label".to_string() } else { format!("Part Vault label {i}") }).find(|n| !self.sketches.contains(n)).unwrap_or_default()
    }

    fn line(&self, at: &str) -> String {
        match (at.is_empty(), self.number.is_empty()) {
            (true, _) => "Not checked in yet".into(),
            (false, true) => at.into(),
            (false, false) => format!("{} · {at}", self.number),
        }
    }
}

fn shown(design: &Value) -> u32 {
    let of = |p: &Value| p["value"].as_f64().filter(|v| (1.0..=999_999.0).contains(v)).map_or(0, |v| v.round() as u32);
    design["params"].as_array().into_iter().flatten().find(|p| p["name"] == "PV_Version").map_or(0, of)
}

fn plain(design: &Design, words: &Words, n: u32) -> Result<String, PluginError> {
    template::plain(&template_of(&design.kept), words, design.number_or_name(), n).map_err(|e| invalid("template", e))
}

fn template_of(kept: &Kept) -> String {
    if kept.template.is_empty() { template::DEFAULT.into() } else { kept.template.clone() }
}

fn kept() -> Result<Kept, PluginError> {
    let document = run("storage.get", json!({}))?["document"].take();
    if document.is_null() {
        return Ok(Kept::default());
    }
    serde_json::from_value(document).map_err(|e| invalid("storage", e))
}

fn keep(kept: &Kept) -> Result<(), PluginError> {
    run("storage.set", json!({"document": kept})).map(|_| ())
}

// ---- The workspace ----

/// Where the open design lives. `design_file` stands in for a design that has no file, in scripts
/// and tests.
fn locate(params: &Value) -> Result<Place, PluginError> {
    let info = run("doc.info", json!({}))?;
    // The only command that answers with the folder a grant stands for.
    let root = text(&run("doc.recovery_list", json!({"dir": granted("").trim_end_matches('/')}))?, "dir");
    let path = match (info["path"].as_str(), params["design_file"].as_str()) {
        (Some(path), _) => path.to_string(),
        (None, Some(file)) => format!("{root}/{file}"),
        (None, None) => return Err(PluginError::Unsupported(format!("Save the design in the workspace folder first ({root})"))),
    };
    let found = paths::place(&root, &path);
    if found.is_err() {
        // `Z:\\frame\\bracket.sc` in a workspace known as `\\\\nas\\cad`: the design's history says
        // which part it is, or the lock file SolidCraft keeps beside an open design.
        let kept = kept()?.path;
        for tail in paths::tails(&root, &path) {
            let place = paths::place(&root, &format!("{root}/{tail}")).map_err(PluginError::Unsupported)?;
            if place.working == kept || is_open_in(&tail)? {
                return Ok(place);
            }
        }
    }
    found.map_err(PluginError::Unsupported)
}

/// Where the open design lives, which must be a working file and not a stored version.
fn working(params: &Value) -> Result<Place, PluginError> {
    let place = locate(params)?;
    match place.version {
        None => Ok(place),
        Some(n) => Err(PluginError::Unsupported(format!("This is the stored v{n:03}. To go on from it, open {} and choose Restore there", place.working))),
    }
}

fn is_open_in(file: &str) -> Result<bool, PluginError> {
    let (folder, name) = (paths::folder(file), file.rsplit('/').next().unwrap_or(file));
    let locks = match run("file.locks", json!({"folder": granted(folder).trim_end_matches('/')})) {
        Ok(reply) => reply,
        Err(PluginError::CommandFailed(_)) => return Ok(false),
        Err(e) => return Err(e),
    };
    Ok(locks["locks"].as_array().into_iter().flatten().any(|l| text(l, "design").replace('\\', "/").rsplit('/').next() == Some(name)))
}

fn read_history(working: &str) -> Result<Vec<Version>, PluginError> {
    read_list::<History>(&paths::history_file(working)).map(|h| h.versions)
}

fn read_file(file: &str) -> Result<Option<Vec<u8>>, PluginError> {
    match files::read_file(GRANT, file) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(PluginError::InvalidInput(f)) if f.reason == "no such file" => Ok(None),
        Err(e) => Err(e),
    }
}

/// Writes a file and the folders it is in. That fails when another computer makes the same folder
/// at the same moment; the second time it is there.
fn write_file(file: &str, bytes: &[u8]) -> Result<(), PluginError> {
    files::write_file(GRANT, file, bytes).or_else(|_| files::write_file(GRANT, file, bytes))
}

/// One of the lists, empty when its file is not there yet.
fn read_list<T: DeserializeOwned + Default>(file: &str) -> Result<T, PluginError> {
    match read_file(file)? {
        Some(bytes) => vault::parse(&bytes, file).map_err(PluginError::Unsupported),
        None => Ok(T::default()),
    }
}

fn write_list<T: Serialize>(file: &str, list: &T) -> Result<(), PluginError> {
    let text = serde_json::to_string_pretty(list).map_err(|e| invalid(file, e))?;
    write_file(file, text.as_bytes())
}

/// Every computer's list as one.
fn all_parts() -> Result<Parts, PluginError> {
    let mut all = Parts::default();
    let (mut slot, mut last) = (1, 0);
    while slot <= last + GAP {
        let list: Parts = read_list(&list_of(slot))?;
        if !list.computer.is_empty() {
            last = slot;
        }
        for part in list.parts {
            all.put(part);
        }
        slot += 1;
    }
    Ok(all)
}

/// Enters lines in this computer's own list, which no other computer writes.
fn record(lines: &[Part]) -> Result<(), PluginError> {
    let file = list_of(my_slot()?);
    let mut list: Parts = read_list(&file)?;
    for line in lines {
        list.put(line.clone());
    }
    write_list(&file, &list)
}

fn list_of(slot: u32) -> String {
    format!("{}/computer.json", paths::computer(slot))
}

/// This computer's folder in this workspace; the first time, the first one that is free.
fn my_slot() -> Result<u32, PluginError> {
    let token = token()?;
    let mut slot = 1;
    loop {
        let list: Parts = read_list(&list_of(slot))?;
        if list.computer == token {
            return Ok(slot);
        }
        if list.computer.is_empty() {
            write_list(&list_of(slot), &Parts { computer: token, ..Parts::default() })?;
            return Ok(slot);
        }
        slot += 1;
    }
}

/// Whether another computer is in the middle of taking number `n`. One that is done has left its
/// note in the folder, and then the version's file says more.
fn claimed_by_another(working: &str, n: u32, mine: u32) -> Result<bool, PluginError> {
    let (mut slot, mut last) = (1, mine);
    while slot <= last + GAP {
        let claim = paths::claim(working, n, slot);
        if slot != mine && folder_exists(&claim)? && read_file(&format!("{claim}/{NOTE}"))?.is_none() {
            return Ok(true);
        }
        if !read_list::<Parts>(&list_of(slot))?.computer.is_empty() {
            last = last.max(slot);
        }
        slot += 1;
    }
    Ok(false)
}

fn folder_exists(folder: &str) -> Result<bool, PluginError> {
    match run("file.locks", json!({"folder": granted(folder)})) {
        Ok(_) => Ok(true),
        Err(PluginError::CommandFailed(f)) if missing(&f.reason) => Ok(false),
        Err(e) => Err(e),
    }
}

/// A note in `folder`. Writing it makes the folder, which `file.save` needs.
fn write_note(folder: &str) -> Result<(), PluginError> {
    write_file(&format!("{folder}/{NOTE}"), b"Written by the Part Vault plugin for SolidCraft.\nVersions are ordinary design files. Keep a versions folder beside the designs it belongs to.\n")
}

/// ENOENT, or Windows' ERROR_FILE_NOT_FOUND and ERROR_PATH_NOT_FOUND, or the app's own words.
fn missing(reason: &str) -> bool {
    ["(os error 2)", "(os error 3)", "folder does not exist"].iter().any(|e| reason.contains(e))
}

/// Copying a file onto itself is always refused, and the reason says whether the file is there.
/// (Reading it instead would end the run for any design over 1 MiB.)
fn exists(path: &str) -> Result<bool, PluginError> {
    match commands::run("file.copy", &json!({"path": granted(path), "destination": granted(path)}).to_string()) {
        // Anything else is a file that is there: what a system says about it differs.
        Err(PluginError::CommandFailed(f)) => Ok(!missing(&f.reason)),
        Err(e) => Err(e),
        Ok(_) => Ok(true),
    }
}

/// The design as it is now, as a file of its own. Saving renames the design after that file, so the
/// checkpoint puts its name back.
fn save_copy(file: &str) -> Result<(), PluginError> {
    let checkpoint = run("edit.checkpoint", json!({}))?["checkpoint"].clone();
    run("file.save", json!({"path": granted(file)}))?;
    run("edit.restore_checkpoint", json!({"checkpoint": checkpoint})).map(|_| ())
}

fn granted(path: &str) -> String {
    format!("grant:{GRANT}/{path}")
}

// ---- Small things ----

fn now() -> String {
    time::stamp(seconds())
}

fn seconds() -> u64 {
    // Seconds, milliseconds or nanoseconds: only seconds are this small.
    let mut seconds = clock::now();
    while seconds > 100_000_000_000 {
        seconds /= 1000;
    }
    seconds
}

/// The host's design revision is a random number, the only one a plugin gets: two computers that
/// start within the same second still differ.
fn token() -> Result<String, PluginError> {
    if let Some(token) = user_storage::get(TOKEN)?.and_then(|t| serde_json::from_str::<String>(&t).ok()) {
        return Ok(token);
    }
    let state: Value = serde_json::from_str(&design_state::get_token()?).map_err(|e| invalid("design", e))?;
    let token: String = text(&state, "revision").chars().take_while(|c| c.is_ascii_hexdigit()).take(16).collect();
    if token.len() < 16 {
        return Err(PluginError::Unsupported("SolidCraft gave no design revision".into()));
    }
    user_storage::set(TOKEN, &json!(token).to_string())?;
    Ok(token)
}

fn computer() -> String {
    user_storage::get(COMPUTER).ok().flatten().and_then(|json| serde_json::from_str(&json).ok()).unwrap_or_default()
}

fn run(command: &str, args: Value) -> Reply {
    let reply = commands::run(command, &args.to_string())?;
    serde_json::from_str(&reply).map_err(|e| PluginError::CommandFailed(CommandFailure { command: command.into(), reason: e.to_string() }))
}

fn text(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or_default().to_string()
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect()
}

fn invalid(field: &str, reason: impl ToString) -> PluginError {
    PluginError::InvalidInput(FieldFailure { field: field.into(), reason: reason.to_string() })
}
