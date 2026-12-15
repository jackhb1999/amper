//! Kotlin Toolchain support for OpenIDEA.
//!
//! The plugin discovers `module.yaml` files in the current project, lets the
//! user pick a module, and runs the Kotlin CLI from the project root. All
//! command output is written to a dedicated Output channel.

use openidea_plugin::host::{self, Command, Project, storage};
use openidea_plugin::views::{
    Body, Button, Field, FieldValue, TreeItem, View, ViewEvent, Viewport, Views,
};
use openidea_plugin::{
    Context, Error, Event, EventKind, HttpRequest, Invocation, LogLevel, NotificationLevel, Plugin,
    register_plugin,
};
use serde_json::{Map, Value, json};

const VIEW_ID: &str = "kotlin-toolchain";
const DEPENDENCY_VIEW_ID: &str = "kotlin-dependencies";
const SELECTED_MODULE_KEY: &str = "kotlin-toolchain.selected-module";
const TREE_EXPANDED_PREFIX: &str = "kotlin-toolchain.tree-expanded.";
const DEP_QUERY_KEY: &str = "kotlin-toolchain.dependency-query";
const DEP_PLATFORM_KEY: &str = "kotlin-toolchain.dependency-platform";
const DEP_RESULTS_KEY: &str = "kotlin-toolchain.dependency-results";
const DEP_MODE_KEY: &str = "kotlin-toolchain.dependency-mode";
const DEP_SELECTED_KEY: &str = "kotlin-toolchain.dependency-selected";
const DOCS_URL: &str = "https://kotlin-toolchain.org/latest/";
const CLI_DOCS_URL: &str = "https://kotlin-toolchain.org/latest/cli/";
const KLIBS_URL: &str = "https://klibs.io/";
const KLIBS_API: &str = "https://api.klibs.io";
const DEFAULT_OUTPUT_CHANNEL: &str = "Kotlin Toolchain";
const MODULE_GLOB: &str = "**/module.yaml";
const PROJECT_FILE_GLOB: &str = "project.yaml";
const KOTLIN_SOURCE_GLOB: &str = "**/*.kt";
const KOTLIN_SCRIPT_GLOB: &str = "**/*.kts";
const MAX_MODULES: u32 = 200;
const PLATFORMS: &[&str] = &[
    "Any",
    "JVM",
    "AndroidJvm",
    "IOS",
    "JavaScript",
    "Wasm",
    "Linux",
    "MacOS",
    "Windows",
];
const MODULE_COMMANDS: &[(&str, &str)] = &[
    ("build", "Build"),
    ("run", "Run"),
    ("test", "Test"),
    ("check", "Check"),
    ("show-settings", "Show effective settings"),
];
const PROJECT_COMMANDS: &[(&str, &str, &str)] = &[
    ("clean", "Clean", "kotlin clean"),
    ("show-modules", "Show modules", "kotlin show modules"),
    ("update", "Update CLI", "kotlin update"),
    ("install", "Installation help", "kotlin-toolchain.org"),
    ("find-dependency", "Find dependency", "Search klibs.io"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
struct ModuleInfo {
    name: String,
    path: String,
    product: String,
    selected: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct DependencyResult {
    group_id: String,
    artifact_id: String,
    version: String,
    description: String,
    platforms: Vec<String>,
    license: String,
    scm_link: String,
}

#[derive(Default)]
struct KotlinToolchain;

impl Plugin for KotlinToolchain {
    fn activate(&mut self, ctx: &Context) -> Result<(), Error> {
        host::log(
            LogLevel::Info,
            &format!(
                "Kotlin Toolchain {} activated (API {})",
                ctx.plugin_version, ctx.api_version
            ),
        );
        let _ = host::subscribe(EventKind::FilesChanged);
        let _ = host::subscribe(EventKind::SettingsChanged);
        Ok(())
    }

    fn deactivate(&mut self) {
        host::log(LogLevel::Info, "Kotlin Toolchain deactivated");
    }

    fn run_command(
        &mut self,
        id: &str,
        ctx: &Invocation,
        arg: Option<&str>,
    ) -> Result<Option<String>, Error> {
        if !project_supported(ctx) {
            return Ok(Some("Kotlin Toolchain is inactive for this project".into()));
        }
        match id {
            "open" => {
                host::reveal_view(VIEW_ID)?;
                host::refresh_view(VIEW_ID);
                Ok(Some("Kotlin Toolchain tool window opened".into()))
            }
            "refresh" => {
                host::refresh_view(VIEW_ID);
                Ok(Some("Kotlin Toolchain modules refreshed".into()))
            }
            "settings" => {
                host::open_settings(Some("toolchain"))?;
                Ok(Some("Kotlin Toolchain settings opened".into()))
            }
            "install" => {
                host::open_url(CLI_DOCS_URL)?;
                Ok(Some("Kotlin Toolchain installation docs opened".into()))
            }
            "find-dependency" => {
                host::reveal_view(DEPENDENCY_VIEW_ID)?;
                if let Some(query) = arg.map(str::trim).filter(|query| !query.is_empty()) {
                    storage::set(DEP_QUERY_KEY, query)?;
                    let count = search_dependencies()?;
                    host::refresh_view(DEPENDENCY_VIEW_ID);
                    Ok(Some(format!("{count} dependencies found on klibs.io")))
                } else {
                    Ok(Some("Dependency search opened".into()))
                }
            }
            "build" | "run" | "test" | "check" | "clean" | "show-modules" | "show-settings"
            | "update" => run_kotlin_command(id, arg, ctx),
            other => Err(Error::NotFound(format!("command {other}"))),
        }
    }

    fn handle_events(&mut self, events: &[Event], ctx: &Invocation) {
        if !project_supported(ctx) {
            return;
        }
        let relevant = events.iter().any(|event| match event {
            Event::FilesChanged(changes) => {
                let mut paths = Vec::with_capacity(
                    changes.created.len() + changes.modified.len() + changes.removed.len(),
                );
                paths.extend(changes.created.iter());
                paths.extend(changes.modified.iter());
                paths.extend(changes.removed.iter());
                paths.iter().any(|path| {
                    let path = path.replace('\\', "/");
                    path.ends_with("/module.yaml")
                        || path == "module.yaml"
                        || path.ends_with("/project.yaml")
                        || path == "project.yaml"
                })
            }
            Event::Other { kind, .. } => kind == "settings-changed",
            _ => false,
        });
        if relevant {
            host::refresh_view(VIEW_ID);
            host::refresh_view(DEPENDENCY_VIEW_ID);
        }
    }
}

impl Views for KotlinToolchain {
    fn render(
        &mut self,
        view: &str,
        _viewport: Option<Viewport>,
        ctx: &Invocation,
    ) -> Result<View, Error> {
        if !project_supported(ctx) {
            return Ok(inactive_view());
        }
        if view == DEPENDENCY_VIEW_ID {
            return render_dependency_view();
        }
        if view != VIEW_ID {
            return Err(Error::NotFound(view.into()));
        }

        let Some(project) = ctx.project() else {
            return Ok(inactive_view());
        };

        let modules = discover_modules(&project).unwrap_or_else(|err| {
            host::log(LogLevel::Warn, &format!("module discovery failed: {err}"));
            Vec::new()
        });
        let selected = selected_module();
        let has_selected_module = selected.is_some();
        let mut items = Vec::with_capacity(modules.len() * (MODULE_COMMANDS.len() + 1) + 8);

        let modules_expanded: bool = is_node_expanded("modules", true);
        items.push(
            TreeItem::new("modules", "Modules")
                .icon("folder")
                .expandable(modules_expanded),
        );
        if modules.is_empty() {
            items.push(
                TreeItem::new("modules-empty", "No module.yaml found in this project")
                    .parent("modules")
                    .icon("info"),
            );
        }
        for module in &modules {
            let label = if module.selected {
                format!("* {}", module.name)
            } else {
                module.name.clone()
            };
            let module_key = format!("module:{}", module.name);
            let module_expanded: bool = is_node_expanded(&module_key, true);
            items.push(
                TreeItem::new(&module_key, &label)
                    .parent("modules")
                    .icon("module")
                    .detail(&module.product)
                    .expandable(module_expanded),
            );
            for (key, label) in MODULE_COMMANDS {
                let detail: String = module_command_detail(key, &module.name);
                items.push(
                    TreeItem::new(&module_command_key(&module.name, key), *label)
                        .parent(&module_key)
                        .icon("run")
                        .detail(&detail),
                );
            }
        }

        let commands_expanded: bool = is_node_expanded("commands", true);
        items.push(
            TreeItem::new("commands", "Commands")
                .icon("folder")
                .expandable(commands_expanded),
        );
        for (key, label, detail) in PROJECT_COMMANDS {
            items.push(
                TreeItem::new(&format!("command:{key}"), *label)
                    .parent("commands")
                    .icon("run")
                    .detail(*detail),
            );
        }

        let result: View = View::new(Body::Tree(items))
            .button(Button::new("refresh", "Refresh").icon("refresh"))
            .button(
                Button::new("build", "Build")
                    .icon("build-project")
                    .enabled(has_selected_module),
            )
            .button(
                Button::new("run", "Run")
                    .icon("run")
                    .enabled(has_selected_module),
            )
            .button(
                Button::new("test", "Test")
                    .icon("test-pending")
                    .enabled(has_selected_module),
            )
            .button(Button::new("dependencies", "Dependencies").icon("search"))
            .button(Button::new("docs", "Docs").icon("help"))
            .button(Button::new("settings", "Settings").icon("settings"));

        let result: View = match selected {
            Some(module) => result.status(&format!("{module} · {} module(s)", modules.len())),
            None => result.status(&format!("{} module(s) · no module selected", modules.len())),
        };
        Ok(result)
    }

    fn handle(&mut self, view: &str, event: ViewEvent, ctx: &Invocation) -> Result<(), Error> {
        if !project_supported(ctx) {
            return Ok(());
        }
        if view == DEPENDENCY_VIEW_ID {
            return handle_dependency_view(event);
        }
        if view != VIEW_ID {
            return Err(Error::NotFound(view.into()));
        }

        match event {
            ViewEvent::Button(id) => match id.as_str() {
                "refresh" => host::refresh_view(view),
                "docs" => host::open_url(DOCS_URL)?,
                "settings" => host::open_settings(Some("toolchain"))?,
                "dependencies" => {
                    host::reveal_view(DEPENDENCY_VIEW_ID)?;
                    return Ok(());
                }
                "build" | "run" | "test" => {
                    let module = selected_module();
                    run_kotlin_command(&id, module.as_deref(), ctx)?;
                }
                _ => {}
            },
            ViewEvent::Select(key) => {
                if select_module(&key)? {
                    host::refresh_view(view);
                }
                return Ok(());
            }
            ViewEvent::Expand(key) => {
                set_node_expanded(&key, true)?;
                return Ok(());
            }
            ViewEvent::Collapse(key) => {
                set_node_expanded(&key, false)?;
                return Ok(());
            }
            ViewEvent::Activate(key) => {
                if !select_module(&key)? {
                    if let Some((module, command)) = parse_module_command(&key) {
                        storage::set(SELECTED_MODULE_KEY, module)?;
                        run_kotlin_command(command, Some(module), ctx)?;
                    } else if let Some(command) = key.strip_prefix("command:") {
                        if command == "find-dependency" {
                            host::reveal_view(DEPENDENCY_VIEW_ID)?;
                            return Ok(());
                        }
                        let module = selected_module();
                        run_kotlin_command(command, module.as_deref(), ctx)?;
                    }
                }
            }
            _ => {}
        }

        host::refresh_view(view);
        Ok(())
    }
}

fn run_kotlin_command(
    id: &str,
    arg: Option<&str>,
    ctx: &Invocation,
) -> Result<Option<String>, Error> {
    if id == "install" {
        host::open_url(CLI_DOCS_URL)?;
        return Ok(Some("Kotlin Toolchain installation docs opened".into()));
    }

    let project = ctx
        .project()
        .ok_or_else(|| Error::NotFound("no project is open".into()))?;
    let channel = output_channel();
    let title = command_title(id);
    let requested = arg
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(selected_module);

    let module = requested.filter(|requested| {
        discover_modules(&project)
            .map(|modules| modules.iter().any(|module| module.name == *requested))
            .unwrap_or(false)
    });
    let use_module = module_filter_enabled() && module.is_some() && supports_module_flag(id);
    let args = command_args(id, if use_module { module.as_deref() } else { None });

    let mut display = String::from("kotlin");
    for arg in &args {
        display.push(' ');
        display.push_str(arg);
    }

    let _ = host::output_clear(&channel);
    let _ = host::output_append(&channel, &format!("$ {display}\n"));

    let task = host::begin_task(&format!("Kotlin Toolchain: {title}"), false);
    task.report(0, None, Some("Starting"));

    let command = Command {
        program: "kotlin".into(),
        args: args.clone(),
        env: Vec::new(),
    };
    let output = match host::run_command(&command, Some(&project), None) {
        Ok(output) => output,
        Err(err) => {
            let message = format!("{err}\nInstall the Kotlin CLI: {CLI_DOCS_URL}\n");
            let _ = host::output_append(&channel, &message);
            host::notify(NotificationLevel::Error, title, &message);
            host::refresh_view(VIEW_ID);
            return Err(err);
        }
    };

    let _ = host::output_append(&channel, &output.stdout);
    if !output.stderr.is_empty() {
        let _ = host::output_append(&channel, "\n--- stderr ---\n");
        let _ = host::output_append(&channel, &output.stderr);
    }

    let success = matches!(output.status, Some(0) | None);
    let summary = match output.status {
        Some(code) if code != 0 => format!("{title} failed (exit code {code}). Output: {channel}"),
        _ => format!("{title} completed. Output: {channel}"),
    };
    let _ = host::output_append(
        &channel,
        &format!("\n[exit code: {}]\n", output.status.unwrap_or(0)),
    );

    if reveal_output() {
        let _ = host::output_reveal(&channel);
    }
    host::notify(
        if success {
            NotificationLevel::Info
        } else {
            NotificationLevel::Error
        },
        title,
        &summary,
    );
    task.report(1, Some(1), Some("Done"));
    host::refresh_view(VIEW_ID);
    host::log(LogLevel::Info, &display);

    if success {
        Ok(Some(summary))
    } else {
        Err(Error::Failed(summary))
    }
}

fn command_args(id: &str, module: Option<&str>) -> Vec<String> {
    let mut args: Vec<String> = match id {
        "build" => vec!["build".into()],
        "run" => vec!["run".into()],
        "test" => vec!["test".into()],
        "check" => vec!["check".into()],
        "clean" => vec!["clean".into()],
        "show-modules" => vec!["show".into(), "modules".into()],
        "show-settings" => vec!["show".into(), "settings".into()],
        "update" => vec!["update".into()],
        other => return vec![other.into()],
    };
    if let Some(module) = module {
        args.push(module_flag(id).into());
        args.push(module.into());
    }
    args
}

fn module_command_key(module: &str, command: &str) -> String {
    format!("module-command:{module}:{command}")
}

fn parse_module_command(key: &str) -> Option<(&str, &str)> {
    let value = key.strip_prefix("module-command:")?;
    let (module, command) = value.rsplit_once(':')?;
    Some((module, command))
}

fn module_command_detail(command: &str, module: &str) -> String {
    match command {
        "build" => format!("kotlin build --module {module}"),
        "run" => format!("kotlin run --module {module}"),
        "test" => format!("kotlin test --include-module {module}"),
        "check" => format!("kotlin check --module {module}"),
        "show-settings" => format!("kotlin show settings --module {module}"),
        other => format!("kotlin {other}"),
    }
}

fn tree_state_key(key: &str) -> String {
    format!("{TREE_EXPANDED_PREFIX}{key}")
}

fn is_node_expanded(key: &str, default_expanded: bool) -> bool {
    match storage::get(&tree_state_key(key)) {
        Ok(Some(value)) => value == "1",
        Ok(None) | Err(_) => default_expanded,
    }
}

fn set_node_expanded(key: &str, expanded: bool) -> Result<(), Error> {
    let value: &str = if expanded { "1" } else { "0" };
    storage::set(&tree_state_key(key), value)
}

fn select_module(key: &str) -> Result<bool, Error> {
    let Some(module) = key.strip_prefix("module:") else {
        return Ok(false);
    };
    storage::set(SELECTED_MODULE_KEY, module)?;
    Ok(true)
}

fn is_kotlin_project(project: &Project) -> bool {
    let globs: [&str; 4] = [
        MODULE_GLOB,
        PROJECT_FILE_GLOB,
        KOTLIN_SOURCE_GLOB,
        KOTLIN_SCRIPT_GLOB,
    ];
    for glob in globs {
        match project.find_files(glob, 1) {
            Ok(files) => {
                if !files.is_empty() {
                    return true;
                }
            }
            Err(_) => {}
        }
    }
    false
}

fn project_supported(ctx: &Invocation) -> bool {
    match ctx.project() {
        Some(project) => is_kotlin_project(&project),
        None => false,
    }
}

fn inactive_view() -> View {
    View::message("Kotlin Toolchain is inactive for this project")
}

fn module_flag(id: &str) -> &'static str {
    if id == "test" {
        "--include-module"
    } else {
        "--module"
    }
}

fn supports_module_flag(id: &str) -> bool {
    matches!(id, "build" | "run" | "test" | "check" | "show-settings")
}

fn command_title(id: &str) -> &'static str {
    match id {
        "build" => "Build",
        "run" => "Run",
        "test" => "Test",
        "check" => "Check",
        "clean" => "Clean",
        "show-modules" => "Show modules",
        "show-settings" => "Show effective settings",
        "update" => "Update CLI",
        _ => "Kotlin Toolchain",
    }
}

fn output_channel() -> String {
    host::setting_string("outputChannel")
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_OUTPUT_CHANNEL.into())
}

fn reveal_output() -> bool {
    host::setting_bool("revealOutput").unwrap_or(true)
}

fn module_filter_enabled() -> bool {
    host::setting_bool("includeModuleFlag").unwrap_or(true)
}

fn selected_module() -> Option<String> {
    storage::get(SELECTED_MODULE_KEY)
        .ok()
        .flatten()
        .filter(|value| !value.trim().is_empty())
}

fn discover_modules(project: &Project) -> Result<Vec<ModuleInfo>, Error> {
    let root = project.root()?.replace('\\', "/");
    let root = root.trim_end_matches('/').to_string();
    let mut paths = project.find_files(MODULE_GLOB, MAX_MODULES)?;
    if project.exists("module.yaml")? {
        paths.push("module.yaml".into());
    }

    let mut modules = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let selected = selected_module();
    for path in paths {
        let normalized = path.replace('\\', "/");
        let relative = relative_path(&root, &normalized);
        if is_ignored_path(&relative) || !seen.insert(relative.clone()) {
            continue;
        }
        let text = match project.read_file(&path) {
            Ok(text) => text,
            Err(err) => {
                host::log(LogLevel::Warn, &format!("cannot read {relative}: {err}"));
                continue;
            }
        };
        let name = module_name(&relative, &root);
        modules.push(ModuleInfo {
            selected: selected.as_deref() == Some(name.as_str()),
            name,
            path: relative,
            product: parse_product(&text),
        });
    }
    modules.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(modules)
}

fn relative_path(root: &str, path: &str) -> String {
    let prefix = format!("{root}/").to_ascii_lowercase();
    if path.to_ascii_lowercase().starts_with(&prefix) {
        path[prefix.len()..].to_string()
    } else {
        path.to_string()
    }
}

fn module_name(relative_path: &str, root: &str) -> String {
    let directory = relative_path
        .strip_suffix("/module.yaml")
        .or_else(|| relative_path.strip_suffix("module.yaml"))
        .unwrap_or("");
    if directory.is_empty() {
        root.rsplit('/')
            .find(|part| !part.is_empty())
            .unwrap_or("project")
            .to_string()
    } else {
        directory
            .rsplit('/')
            .next()
            .unwrap_or(directory)
            .to_string()
    }
}

fn is_ignored_path(path: &str) -> bool {
    path.split('/').any(|part| {
        matches!(
            part,
            "build" | ".gradle" | ".idea" | ".kotlin" | "node_modules" | "out"
        )
    })
}

fn parse_product(text: &str) -> String {
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some(rest) = trimmed.strip_prefix("product:") else {
            continue;
        };
        let inline = yaml_scalar(rest);
        if !inline.is_empty() {
            return inline;
        }
        for child in lines.by_ref() {
            let child = child.trim();
            if child.is_empty() || child.starts_with('#') {
                continue;
            }
            if let Some(value) = child.strip_prefix("type:") {
                let value = yaml_scalar(value);
                if !value.is_empty() {
                    return value;
                }
            }
            break;
        }
    }
    "unknown".into()
}

fn yaml_scalar(value: &str) -> String {
    let value = value.trim();
    let value = value
        .split_once(" #")
        .map(|(value, _)| value)
        .unwrap_or(value);
    let value = value.trim();
    if value.len() >= 2
        && ((value.starts_with('"') && value.ends_with('"'))
            || (value.starts_with('\'') && value.ends_with('\'')))
    {
        value[1..value.len() - 1].to_string()
    } else {
        value.to_string()
    }
}

fn render_dependency_view() -> Result<View, Error> {
    let mode = storage::get(DEP_MODE_KEY)
        .ok()
        .flatten()
        .unwrap_or_else(|| "form".into());
    if mode == "results" {
        let results = load_dependencies();
        let selected = selected_dependency_index();
        let body = if results.is_empty() {
            Body::Message("No dependencies found; run a search first".into())
        } else {
            let items = results
                .iter()
                .enumerate()
                .map(|(index, dependency)| {
                    let marker = if Some(index) == selected { "* " } else { "" };
                    TreeItem::new(
                        &format!("dep:{index}"),
                        &format!("{marker}{}", dependency.artifact_id),
                    )
                    .icon("package")
                    .detail(&dependency_detail(dependency))
                })
                .collect();
            Body::Tree(items)
        };
        let status = match selected.and_then(|index| results.get(index)) {
            Some(dependency) => format!(
                "Selected: {} · {} result(s)",
                dependency.artifact_id,
                results.len()
            ),
            None => format!("{} dependencies from klibs.io", results.len()),
        };
        return Ok(View::new(body)
            .button(Button::new("search", "Search").icon("search"))
            .button(Button::new("edit", "Edit query").icon("edit"))
            .button(Button::new("copy", "Copy selected").icon("copy"))
            .button(Button::new("open-klibs", "Open on klibs.io").icon("help"))
            .status(&status));
    }

    if mode == "detail" {
        let results = load_dependencies();
        let Some(dependency) = resolve_dependency(&results, selected_dependency_index()) else {
            return Ok(View::message("No dependency selected")
                .button(Button::new("back", "Back to results").icon("undo"))
                .button(Button::new("search", "Search").icon("search")));
        };
        let detail_expanded: bool = is_node_expanded("detail", true);
        let mut items = vec![
            TreeItem::new("detail", "Dependency details")
                .icon("package")
                .expandable(detail_expanded),
        ];
        items.push(
            TreeItem::new("detail-coordinate", "Coordinate")
                .parent("detail")
                .icon("copy")
                .detail(&dependency_coordinate(dependency)),
        );
        items.push(
            TreeItem::new("detail-version", "Latest version")
                .parent("detail")
                .icon("info")
                .detail(&dependency.version),
        );
        if !dependency.license.is_empty() {
            items.push(
                TreeItem::new("detail-license", "License")
                    .parent("detail")
                    .icon("info")
                    .detail(&dependency.license),
            );
        }
        if !dependency.description.is_empty() {
            items.push(
                TreeItem::new("detail-description", "Description")
                    .parent("detail")
                    .icon("info")
                    .detail(&short_text(&dependency.description, 240)),
            );
        }
        let platforms_expanded: bool = is_node_expanded("detail-platforms", true);
        items.push(
            TreeItem::new("detail-platforms", "Platforms")
                .parent("detail")
                .icon("folder")
                .expandable(platforms_expanded),
        );
        if dependency.platforms.is_empty() {
            items.push(
                TreeItem::new("platform-any", "Any")
                    .parent("detail-platforms")
                    .icon("info"),
            );
        } else {
            for platform in &dependency.platforms {
                items.push(
                    TreeItem::new(&format!("platform:{platform}"), platform)
                        .parent("detail-platforms")
                        .icon("module"),
                );
            }
        }
        items.push(
            TreeItem::new("detail-source", "Source")
                .parent("detail")
                .icon("github")
                .detail(&dependency.scm_link),
        );
        return Ok(View::new(Body::Tree(items))
            .button(Button::new("back", "Back to results").icon("undo"))
            .button(Button::new("copy", "Copy selected").icon("copy"))
            .button(Button::new("open-klibs", "Open on klibs.io").icon("help"))
            .button(Button::new("search", "Search").icon("search"))
            .status(&format!("{} · klibs.io", dependency_coordinate(dependency))));
    }

    let query = stored_dependency_query();
    let platform = stored_dependency_platform();
    let body = Body::Form(vec![
        Field::new("query", "Search query", FieldValue::Text(query)),
        Field::new(
            "platform",
            "Platform",
            FieldValue::Choice(
                PLATFORMS.iter().map(|value| (*value).to_string()).collect(),
                platform,
            ),
        ),
    ]);
    Ok(View::new(body)
        .button(Button::new("search", "Search").icon("search"))
        .button(Button::new("docs", "klibs.io").icon("help"))
        .status("Search Kotlin Multiplatform dependencies on klibs.io"))
}

fn handle_dependency_view(event: ViewEvent) -> Result<(), Error> {
    match event {
        ViewEvent::Button(id) => match id.as_str() {
            "search" => {
                search_dependencies()?;
            }
            "edit" => storage::set(DEP_MODE_KEY, "form")?,
            "back" => storage::set(DEP_MODE_KEY, "results")?,
            "copy" => {
                copy_selected_dependency()?;
                return Ok(());
            }
            "open-klibs" => {
                let results = load_dependencies();
                let dependency = resolve_dependency(&results, selected_dependency_index());
                let url: String = dependency
                    .map(klibs_project_url)
                    .unwrap_or_else(|| KLIBS_URL.into());
                host::open_url(&url)?;
                return Ok(());
            }
            "docs" => {
                host::open_url(KLIBS_URL)?;
                return Ok(());
            }
            _ => return Ok(()),
        },
        ViewEvent::Field(key, value) => {
            match key.as_str() {
                "query" => storage::set(DEP_QUERY_KEY, &value)?,
                "platform" => storage::set(DEP_PLATFORM_KEY, &value)?,
                _ => {}
            }
            return Ok(());
        }
        ViewEvent::Select(key) => {
            if let Some(index) = dependency_index(&key) {
                storage::set(DEP_SELECTED_KEY, &index.to_string())?;
            }
            return Ok(());
        }
        ViewEvent::Expand(key) => {
            set_node_expanded(&key, true)?;
            return Ok(());
        }
        ViewEvent::Collapse(key) => {
            set_node_expanded(&key, false)?;
            return Ok(());
        }
        ViewEvent::Activate(key) => {
            if let Some(index) = dependency_index(&key) {
                storage::set(DEP_SELECTED_KEY, &index.to_string())?;
                storage::set(DEP_MODE_KEY, "detail")?;
            }
        }
        _ => return Ok(()),
    }
    host::refresh_view(DEPENDENCY_VIEW_ID);
    Ok(())
}

fn search_dependencies() -> Result<usize, Error> {
    let query = stored_dependency_query();
    if query.is_empty() {
        let message = "Enter a library name to search on klibs.io";
        host::notify(NotificationLevel::Warning, "Dependency search", message);
        return Err(Error::Invalid(message.into()));
    }

    let platform = stored_dependency_platform();
    let mut filters: Map<String, Value> = Map::new();
    if platform != "Any" {
        filters.insert(platform.clone(), json!([]));
    }
    let limit = (host::setting_number("dependencyLimit").unwrap_or(20.0) as u32).clamp(1, 100);
    let body = json!({
        "query": query,
        "targetGroupFilters": vec![filters],
        "owner": null,
        "sortBy": "relevance"
    })
    .to_string();
    let url = format!("{KLIBS_API}/search/packages?page=1&limit={limit}");
    let mut request = HttpRequest::post(&url, body)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json");
    request.timeout_ms = Some(30_000);

    let task = host::begin_task("klibs.io: Search dependencies", false);
    task.report(0, None, Some("Querying klibs.io"));
    let response = match host::fetch(&request) {
        Ok(response) => response,
        Err(err) => {
            let message = format!("klibs.io request failed: {err}");
            host::notify(NotificationLevel::Error, "Dependency search", &message);
            return Err(err);
        }
    };
    if !(200..300).contains(&response.status) {
        let message = format!("klibs.io returned HTTP {}", response.status);
        host::notify(NotificationLevel::Error, "Dependency search", &message);
        return Err(Error::Failed(message));
    }

    let dependencies = parse_dependencies(&response.text())?;
    storage::set(
        DEP_RESULTS_KEY,
        &dependencies_to_json(&dependencies).to_string(),
    )?;
    storage::set(DEP_MODE_KEY, "results")?;
    storage::set(DEP_SELECTED_KEY, "0")?;

    let channel = output_channel();
    let _ = host::output_clear(&channel);
    let mut output: String = format!("$ klibs.io search: {query} (platform: {platform})\n");
    for dependency in &dependencies {
        output.push_str(&format!(
            "{}\n  {}\n  {}\n",
            dependency_coordinate(dependency),
            dependency.description,
            dependency.platforms.join(", ")
        ));
    }
    let _ = host::output_append(&channel, &output);
    if reveal_output() {
        let _ = host::output_reveal(&channel);
    }
    task.report(1, Some(1), Some("Done"));
    host::notify(
        NotificationLevel::Info,
        "Dependency search",
        &format!("{} dependencies found on klibs.io", dependencies.len()),
    );
    Ok(dependencies.len())
}

fn stored_dependency_query() -> String {
    storage::get(DEP_QUERY_KEY)
        .ok()
        .flatten()
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn stored_dependency_platform() -> String {
    let platform = storage::get(DEP_PLATFORM_KEY)
        .ok()
        .flatten()
        .unwrap_or_else(|| "Any".into());
    if PLATFORMS.contains(&platform.as_str()) {
        platform
    } else {
        "Any".into()
    }
}

fn dependency_index(key: &str) -> Option<usize> {
    key.strip_prefix("dep:")
        .and_then(|value| value.parse::<usize>().ok())
}

fn selected_dependency_index() -> Option<usize> {
    storage::get(DEP_SELECTED_KEY)
        .ok()
        .flatten()
        .and_then(|value| value.parse::<usize>().ok())
}

fn resolve_dependency<'a>(
    dependencies: &'a [DependencyResult],
    selected: Option<usize>,
) -> Option<&'a DependencyResult> {
    selected
        .and_then(|index| dependencies.get(index))
        .or_else(|| dependencies.first())
}

fn copy_selected_dependency() -> Result<(), Error> {
    let results = load_dependencies();
    match resolve_dependency(&results, selected_dependency_index()) {
        Some(dependency) => copy_dependency(dependency),
        None => {
            host::notify(
                NotificationLevel::Warning,
                "Dependency search",
                "No result to copy",
            );
            Ok(())
        }
    }
}

fn short_text(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        text.to_string()
    } else {
        let short: String = text.chars().take(limit.saturating_sub(1)).collect();
        format!("{short}…")
    }
}

fn klibs_project_url(dependency: &DependencyResult) -> String {
    let Some(path) = dependency.scm_link.strip_prefix("https://github.com/") else {
        return KLIBS_URL.into();
    };
    let path = path.trim_end_matches('/').trim_end_matches(".git");
    if path.is_empty() || path.matches('/').count() < 1 {
        KLIBS_URL.into()
    } else {
        format!("https://klibs.io/project/{path}")
    }
}

fn dependency_coordinate(dependency: &DependencyResult) -> String {
    format!(
        "{}:{}:{}",
        dependency.group_id, dependency.artifact_id, dependency.version
    )
}

fn dependency_detail(dependency: &DependencyResult) -> String {
    let platforms = if dependency.platforms.is_empty() {
        "any".into()
    } else {
        dependency.platforms.join(", ")
    };
    format!(
        "{} · {} · {}",
        dependency_coordinate(dependency),
        short_text(&dependency.description, 90),
        platforms
    )
}

fn copy_dependency(dependency: &DependencyResult) -> Result<(), Error> {
    let coordinate = dependency_coordinate(dependency);
    match host::copy_to_clipboard(&coordinate) {
        Ok(()) => host::notify(NotificationLevel::Info, "Dependency copied", &coordinate),
        Err(err) => {
            host::log(LogLevel::Warn, &format!("clipboard copy failed: {err}"));
            host::notify(
                NotificationLevel::Warning,
                "Dependency coordinate",
                &coordinate,
            );
        }
    }
    Ok(())
}

fn parse_dependencies(text: &str) -> Result<Vec<DependencyResult>, Error> {
    let value: Value = serde_json::from_str(text)
        .map_err(|err| Error::Failed(format!("invalid klibs.io response: {err}")))?;
    let array = value
        .as_array()
        .ok_or_else(|| Error::Failed("klibs.io response is not an array".into()))?;
    let mut dependencies = Vec::with_capacity(array.len());
    for item in array {
        let group_id = item.get("groupId").and_then(Value::as_str).unwrap_or("");
        let artifact_id = item.get("artifactId").and_then(Value::as_str).unwrap_or("");
        if group_id.is_empty() || artifact_id.is_empty() {
            continue;
        }
        let mut platforms: Vec<String> = item
            .get("targetGroups")
            .and_then(Value::as_object)
            .map(|groups| groups.keys().cloned().collect())
            .unwrap_or_default();
        platforms.sort();
        dependencies.push(DependencyResult {
            group_id: group_id.into(),
            artifact_id: artifact_id.into(),
            version: item
                .get("latestVersion")
                .and_then(Value::as_str)
                .unwrap_or("")
                .into(),
            description: item
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .into(),
            platforms,
            license: item
                .get("licenseName")
                .and_then(Value::as_str)
                .unwrap_or("")
                .into(),
            scm_link: item
                .get("scmLink")
                .and_then(Value::as_str)
                .unwrap_or("")
                .into(),
        });
    }
    Ok(dependencies)
}

fn dependencies_to_json(dependencies: &[DependencyResult]) -> Value {
    let items: Vec<Value> = dependencies
        .iter()
        .map(|dependency| {
            let mut groups = Map::new();
            for platform in &dependency.platforms {
                groups.insert(platform.clone(), json!([]));
            }
            json!({
                "groupId": dependency.group_id,
                "artifactId": dependency.artifact_id,
                "latestVersion": dependency.version,
                "description": dependency.description,
                "licenseName": dependency.license,
                "scmLink": dependency.scm_link,
                "targetGroups": groups,
            })
        })
        .collect();
    Value::Array(items)
}

fn load_dependencies() -> Vec<DependencyResult> {
    let text = storage::get(DEP_RESULTS_KEY)
        .ok()
        .flatten()
        .unwrap_or_default();
    if text.is_empty() {
        Vec::new()
    } else {
        parse_dependencies(&text).unwrap_or_default()
    }
}

register_plugin!(KotlinToolchain, views);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_scalar_product() {
        let yaml = "# Kotlin module\nproduct: jvm/app # server\ndependencies: []\n";
        assert_eq!(parse_product(yaml), "jvm/app");
    }

    #[test]
    fn parses_nested_product_type() {
        let yaml = "product:\n  type: kmp/lib\n  platforms: [jvm, android]\n";
        assert_eq!(parse_product(yaml), "kmp/lib");
    }

    #[test]
    fn builds_cli_arguments() {
        assert_eq!(command_args("build", None), vec!["build"]);
        assert_eq!(
            command_args("build", Some("app")),
            vec!["build", "--module", "app"]
        );
        assert_eq!(
            command_args("run", Some("app")),
            vec!["run", "--module", "app"]
        );
        assert_eq!(
            command_args("test", Some("app")),
            vec!["test", "--include-module", "app"]
        );
        assert_eq!(
            command_args("check", Some("app")),
            vec!["check", "--module", "app"]
        );
        assert_eq!(
            command_args("show-settings", Some("shared")),
            vec!["show", "settings", "--module", "shared"]
        );
        assert_eq!(command_args("show-modules", None), vec!["show", "modules"]);
        assert!(supports_module_flag("build"));
        assert!(supports_module_flag("run"));
        assert!(supports_module_flag("test"));
        assert!(supports_module_flag("check"));
        assert!(supports_module_flag("show-settings"));
        assert!(!supports_module_flag("clean"));
    }

    #[test]
    fn parses_module_command_keys() {
        let key = module_command_key("feature:app", "test");
        assert_eq!(parse_module_command(&key), Some(("feature:app", "test")));
        assert_eq!(parse_module_command("module:app"), None);
        assert_eq!(parse_module_command("module-command:app"), None);
        let (module, command) =
            parse_module_command(&key).expect("generated module command key must parse");
        assert_eq!(
            command_args(command, Some(module)),
            vec!["test", "--include-module", "feature:app"],
            "module command key must select the matching CLI flag"
        );
    }

    #[test]
    fn formats_module_command_details() {
        let build = module_command_detail("build", "app");
        let test = module_command_detail("test", "app");
        assert_eq!(build, "kotlin build --module app", "build uses --module");
        assert_eq!(
            test, "kotlin test --include-module app",
            "test uses --include-module"
        );
        assert_eq!(
            tree_state_key("modules"),
            "kotlin-toolchain.tree-expanded.modules",
            "tree state keys must be namespaced"
        );
    }

    #[test]
    fn derives_module_names() {
        assert_eq!(module_name("app/module.yaml", "/work/project"), "app");
        assert_eq!(
            module_name("features/shared/module.yaml", "/work/project"),
            "shared"
        );
        assert_eq!(module_name("module.yaml", "/work/project"), "project");
    }

    #[test]
    fn computes_relative_paths() {
        assert_eq!(
            relative_path("/work/project", "/work/project/app/module.yaml"),
            "app/module.yaml"
        );
        assert_eq!(relative_path("/work/project", "module.yaml"), "module.yaml");
    }

    #[test]
    fn ignores_generated_directories() {
        assert!(is_ignored_path("app/build/module.yaml"));
        assert!(!is_ignored_path("app/module.yaml"));
    }

    #[test]
    fn parses_klibs_package_results() {
        let response = r#"[
            {
                "groupId": "io.ktor",
                "artifactId": "ktor-client-core",
                "description": "Ktor client core",
                "latestVersion": "3.4.4",
                "licenseName": "Apache-2.0",
                "scmLink": "https://github.com/ktorio/ktor",
                "targetGroups": {"JVM": [], "IOS": ["ios_arm64"]}
            }
        ]"#;
        let dependencies = parse_dependencies(response).unwrap();
        assert_eq!(dependencies.len(), 1);
        assert_eq!(
            dependency_coordinate(&dependencies[0]),
            "io.ktor:ktor-client-core:3.4.4"
        );
        assert_eq!(dependencies[0].platforms, vec!["IOS", "JVM"]);
        assert_eq!(dependencies[0].license, "Apache-2.0");
    }

    #[test]
    fn dependency_results_round_trip() {
        let dependencies = vec![DependencyResult {
            group_id: "org.jetbrains.compose".into(),
            artifact_id: "runtime".into(),
            version: "1.9.0".into(),
            description: "Compose runtime".into(),
            platforms: vec!["JVM".into(), "Wasm".into()],
            license: "Apache-2.0".into(),
            scm_link: "https://github.com/JetBrains/compose-multiplatform".into(),
        }];
        let json = dependencies_to_json(&dependencies).to_string();
        assert_eq!(parse_dependencies(&json).unwrap(), dependencies);
    }

    #[test]
    fn resolves_selected_dependency() {
        let dependencies = vec![
            DependencyResult {
                group_id: "io.ktor".into(),
                artifact_id: "ktor-client-core".into(),
                version: "3.4.4".into(),
                description: "Ktor client core".into(),
                platforms: vec!["JVM".into()],
                license: "Apache-2.0".into(),
                scm_link: "https://github.com/ktorio/ktor".into(),
            },
            DependencyResult {
                group_id: "org.jetbrains.compose".into(),
                artifact_id: "runtime".into(),
                version: "1.9.0".into(),
                description: "Compose runtime".into(),
                platforms: vec!["JVM".into()],
                license: "Apache-2.0".into(),
                scm_link: "https://github.com/JetBrains/compose-multiplatform".into(),
            },
        ];
        assert_eq!(dependency_index("dep:1"), Some(1));
        assert_eq!(dependency_index("dep:bad"), None);
        assert_eq!(
            resolve_dependency(&dependencies, Some(1))
                .map(|dependency| dependency.artifact_id.as_str()),
            Some("runtime")
        );
        assert_eq!(
            resolve_dependency(&dependencies, Some(99))
                .map(|dependency| dependency.artifact_id.as_str()),
            Some("ktor-client-core")
        );
        assert_eq!(
            resolve_dependency(&dependencies, None)
                .map(|dependency| dependency.artifact_id.as_str()),
            Some("ktor-client-core")
        );
        assert_eq!(
            klibs_project_url(&dependencies[0]),
            "https://klibs.io/project/ktorio/ktor"
        );
    }
}
