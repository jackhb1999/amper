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
    Context, ContextValue, Error, Event, EventKind, HttpRequest, Invocation, LogLevel,
    NotificationLevel, Plugin, register_plugin,
};
use serde_json::{Map, Value, json};
use std::fmt;

/// A CLI action offered under a module node of the tool window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ModuleCommand {
    id: &'static str,
    label: &'static str,
}

/// A CLI action offered under the "Commands" node, with a display hint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ProjectCommand {
    id: &'static str,
    label: &'static str,
    detail: &'static str,
}

/// A template choice in the new-project wizard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ProjectTemplate {
    key: &'static str,
    label: &'static str,
}

/// A file written by the Toolchain plugin scaffold.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ScaffoldFile {
    path: &'static str,
    contents: String,
}

/// Search state reported to the sandboxed dependency page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DependencyStatus {
    Idle,
    Loading,
    Error,
}

impl fmt::Display for DependencyStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Idle => "idle",
            Self::Loading => "loading",
            Self::Error => "error",
        };
        f.write_str(name)
    }
}

const VIEW_ID: &str = "kotlin-toolchain";
const DEPENDENCY_VIEW_ID: &str = "kotlin-dependencies";
const NEW_VIEW_ID: &str = "kotlin-new-project";
const SELECTED_MODULE_KEY: &str = "kotlin-toolchain.selected-module";
const TREE_EXPANDED_PREFIX: &str = "kotlin-toolchain.tree-expanded.";
const DEPENDENCY_QUERY_KEY: &str = "kotlin-toolchain.dependency-query";
const DEPENDENCY_PLATFORM_KEY: &str = "kotlin-toolchain.dependency-platform";
const DEPENDENCY_RESULTS_KEY: &str = "kotlin-toolchain.dependency-results";
const DEPENDENCY_SELECTED_KEY: &str = "kotlin-toolchain.dependency-selected";
const NEW_TEMPLATE_KEY: &str = "kotlin-toolchain.new-template";
const NEW_NAME_KEY: &str = "kotlin-toolchain.new-name";
const NEW_ID_KEY: &str = "kotlin-toolchain.new-id";
const NEW_PARENT_KEY: &str = "kotlin-toolchain.new-parent";
const NEW_TARGETS_KEY: &str = "kotlin-toolchain.new-targets";
const NEW_TEMPLATE_ID_KEY: &str = "kotlin-toolchain.new-template-id";
const NEW_NO_GIT_KEY: &str = "kotlin-toolchain.new-no-git";
const NEW_NO_AI_KEY: &str = "kotlin-toolchain.new-no-ai";
const NEW_OVERWRITE_KEY: &str = "kotlin-toolchain.new-overwrite";
const NEW_NEW_WINDOW_KEY: &str = "kotlin-toolchain.new-new-window";
const NEW_PROJECT_CONTEXT_KEY: &str = "newProjectVisible";
const DOCS_URL: &str = "https://kotlin-toolchain.org/latest/";
const CLI_DOCS_URL: &str = "https://kotlin-toolchain.org/latest/cli/";
const USER_GUIDE_URL: &str = "https://kotlin-toolchain.org/latest/user-guide";
const PLUGIN_GUIDE_URL: &str = "https://kotlin-toolchain.org/latest/user-guide/plugins/overview";
const KMP_WIZARD_URL: &str = "https://kmp.jetbrains.com/?android=true&ios=true&iosui=compose&includeTests=true&buildSystem=kotlin";
const KTOR_WIZARD_URL: &str = "https://start.ktor.io/settings?name=ktor-sample&website=example.com&artifact=com.example.ktor-sample&kotlinVersion=2.5.0&ktorVersion=3.6.3&buildSystem=AMPER&buildSystemArgs.version_catalog=true&engine=NETTY&configurationIn=YAML&addSampleCode=true&plugins=";
const KLIBS_URL: &str = "https://klibs.io/";
const KLIBS_API: &str = "https://api.klibs.io";
const DEFAULT_OUTPUT_CHANNEL: &str = "Kotlin Toolchain";
const KOTLIN_PROGRAM: &str = "kotlin";
const PROJECT_KOTLIN_PROGRAM: &str = "kotlin-project";
const RUN_CONFIG_ID: &str = "kotlin-run";
const RUN_CONFIG_PROJECT_ID: &str = "kotlin-run-project";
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
const RUNNABLE_MODULE_COMMANDS: &[ModuleCommand] = &[
    ModuleCommand {
        id: "build",
        label: "Build",
    },
    ModuleCommand {
        id: "run",
        label: "Run",
    },
    ModuleCommand {
        id: "test",
        label: "Test",
    },
    ModuleCommand {
        id: "check",
        label: "Check",
    },
    ModuleCommand {
        id: "show-settings",
        label: "Show effective settings",
    },
];
const LIBRARY_MODULE_COMMANDS: &[ModuleCommand] = &[
    ModuleCommand {
        id: "build",
        label: "Build",
    },
    ModuleCommand {
        id: "test",
        label: "Test",
    },
    ModuleCommand {
        id: "check",
        label: "Check",
    },
    ModuleCommand {
        id: "show-settings",
        label: "Show effective settings",
    },
];
const PROJECT_COMMANDS: &[ProjectCommand] = &[
    ProjectCommand {
        id: "clean",
        label: "Clean",
        detail: "kotlin clean",
    },
    ProjectCommand {
        id: "show-modules",
        label: "Show modules",
        detail: "kotlin show modules",
    },
    ProjectCommand {
        id: "update",
        label: "Update CLI",
        detail: "kotlin update",
    },
    ProjectCommand {
        id: "install",
        label: "Installation help",
        detail: "kotlin-toolchain.org",
    },
    ProjectCommand {
        id: "find-dependency",
        label: "Find dependency",
        detail: "Search klibs.io",
    },
];
const NEW_TEMPLATES: &[ProjectTemplate] = &[
    ProjectTemplate {
        key: "compose-kmp",
        label: "Compose Multiplatform app",
    },
    ProjectTemplate {
        key: "ktor",
        label: "Ktor server (AMPER)",
    },
    ProjectTemplate {
        key: "kmp-lib",
        label: "Kotlin Multiplatform library",
    },
    ProjectTemplate {
        key: "jvm-cli",
        label: "JVM console application",
    },
    ProjectTemplate {
        key: "toolchain-plugin",
        label: "Toolchain plugin (build-config)",
    },
];
const NEW_TARGETS: &[&str] = &[
    "android, ios",
    "android, ios, desktop",
    "android, ios, desktop, web",
    "android, ios, server",
    "desktop",
    "web",
    "server",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NewTemplate {
    ComposeKmp,
    Ktor,
    KmpLibrary,
    JvmConsole,
    ToolchainPlugin,
}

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
        let _ = host::subscribe(EventKind::RunExited);
        sync_new_project_visibility();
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
        sync_new_project_visibility();
        match id {
            "new-project" => {
                initialize_new_project_form(ctx, arg)?;
                host::reveal_view(NEW_VIEW_ID)?;
                host::refresh_view(NEW_VIEW_ID);
                return Ok(Some("Kotlin project wizard opened".into()));
            }
            "new-project-guide" => {
                host::open_url(USER_GUIDE_URL)?;
                return Ok(Some("Kotlin Toolchain user guide opened".into()));
            }
            "create-project" => return create_project(ctx),
            _ => {}
        }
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
                let message: String =
                    if let Some(query) = arg.map(str::trim).filter(|query| !query.is_empty()) {
                        storage::set(DEPENDENCY_QUERY_KEY, query)?;
                        let count: usize = search_dependencies()?;
                        format!("{count} dependencies found on klibs.io")
                    } else {
                        "Dependency search opened".into()
                    };
                send_dependency_state(DependencyStatus::Idle, "", "")?;
                Ok(Some(message))
            }
            "build" | "run" | "test" | "check" | "clean" | "show-modules" | "show-settings"
            | "update" => run_kotlin_command(id, arg, ctx),
            other => Err(Error::NotFound(format!("command {other}"))),
        }
    }

    fn handle_events(&mut self, events: &[Event], ctx: &Invocation) {
        sync_new_project_visibility();
        for event in events {
            if let Some(exit) = event.run_exited() {
                let (level, message) = if exit.killed {
                    (
                        NotificationLevel::Info,
                        format!("Kotlin Run stopped in the IDE Run window ({})", exit.config),
                    )
                } else {
                    match exit.status {
                        Some(0) => (
                            NotificationLevel::Info,
                            format!("Kotlin Run finished successfully ({})", exit.config),
                        ),
                        Some(code) => (
                            NotificationLevel::Error,
                            format!("Kotlin Run failed with exit code {code} ({})", exit.config),
                        ),
                        None => (
                            NotificationLevel::Info,
                            format!("Kotlin Run ended ({})", exit.config),
                        ),
                    }
                };
                host::notify(level, "Run", &message);
            }
        }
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
        if view == NEW_VIEW_ID {
            return render_new_project_view(ctx);
        }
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
        let toolchain = selected_toolchain();

        let modules = discover_modules(&project).unwrap_or_else(|err| {
            host::log(LogLevel::Warn, &format!("module discovery failed: {err}"));
            Vec::new()
        });
        let selected = selected_module();
        let has_selected_module = selected.is_some();
        let selected_library: bool = selected_module_is_library(&modules, selected.as_deref());
        let run_enabled: bool = has_selected_module && !selected_library;
        let (library_modules, runnable_modules): (Vec<&ModuleInfo>, Vec<&ModuleInfo>) = modules
            .iter()
            .partition(|module| is_library_product(&module.product));
        let mut items =
            Vec::with_capacity(modules.len() * (RUNNABLE_MODULE_COMMANDS.len() + 2) + 10);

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
        push_module_items(
            &mut items,
            &runnable_modules,
            "modules",
            "module",
            toolchain.program,
        );

        let libraries_expanded: bool = is_node_expanded("libraries", true);
        items.push(
            TreeItem::new("libraries", "Libraries")
                .icon("folder")
                .expandable(libraries_expanded),
        );
        push_module_items(
            &mut items,
            &library_modules,
            "libraries",
            "package",
            toolchain.program,
        );

        let commands_expanded: bool = is_node_expanded("commands", true);
        items.push(
            TreeItem::new("commands", "Commands")
                .icon("folder")
                .expandable(commands_expanded),
        );
        for command in PROJECT_COMMANDS {
            items.push(
                TreeItem::new(&format!("command:{}", command.id), command.label)
                    .parent("commands")
                    .icon("run")
                    .detail(&project_command_detail(toolchain.program, command.detail)),
            );
        }

        let result: View = View::new(Body::Tree(items))
            .button(Button::new("refresh", "Refresh").icon("refresh"))
            .button(
                Button::new("build", "Build")
                    .icon("build-project")
                    .enabled(has_selected_module),
            )
            .button(Button::new("run", "Run").icon("run").enabled(run_enabled))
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
        if view == NEW_VIEW_ID {
            return handle_new_project_view(event, ctx);
        }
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
                    send_dependency_state(DependencyStatus::Idle, "", "")?;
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
            ViewEvent::Expand(key) => set_node_expanded(&key, true)?,
            ViewEvent::Collapse(key) => set_node_expanded(&key, false)?,
            ViewEvent::Activate(key) => {
                if !select_module(&key)? {
                    if let Some((module, command)) = parse_module_command(&key) {
                        storage::set(SELECTED_MODULE_KEY, module)?;
                        run_kotlin_command(command, Some(module), ctx)?;
                    } else if let Some(command) = key.strip_prefix("command:") {
                        if command == "find-dependency" {
                            host::reveal_view(DEPENDENCY_VIEW_ID)?;
                            send_dependency_state(DependencyStatus::Idle, "", "")?;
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
    let toolchain = selected_toolchain();
    let requested = arg
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(selected_module);

    let modules: Vec<ModuleInfo> = discover_modules(&project).unwrap_or_default();
    let module: Option<String> =
        requested.filter(|requested| modules.iter().any(|module| module.name == *requested));
    if id == "run" {
        if let Some(name) = module.as_deref() {
            if modules
                .iter()
                .any(|candidate| candidate.name == name && is_library_product(&candidate.product))
            {
                let message: String = format!("Library module {name} cannot be run");
                host::notify(NotificationLevel::Warning, title, &message);
                host::refresh_view(VIEW_ID);
                return Err(Error::Invalid(message));
            }
        }
        return start_ide_run(module.as_deref(), title, toolchain.run_config);
    }
    let use_module = module_filter_enabled() && module.is_some() && supports_module_flag(id);
    let args = command_args(id, if use_module { module.as_deref() } else { None });

    let mut display = String::from(toolchain.program);
    for arg in &args {
        display.push(' ');
        display.push_str(arg);
    }

    let _ = host::output_clear(&channel);
    let _ = host::output_append(&channel, &format!("$ {display}\n"));

    let task = host::begin_task(&format!("Kotlin Toolchain: {title}"), false);
    task.report(0, None, Some("Starting"));

    let command = Command {
        program: toolchain.program.into(),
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

/// Starts the module run as a plugin-owned IDE run configuration. The IDE Run
/// window owns Stop/Rerun and streams output live, so a long-running Kotlin
/// application no longer blocks a synchronous command call.
fn start_ide_run(module: Option<&str>, title: &str, config: &str) -> Result<Option<String>, Error> {
    let use_module = module_filter_enabled() && module.is_some() && supports_module_flag("run");
    let extra: Vec<String> = match module {
        Some(name) if use_module => vec![module_flag("run").into(), name.into()],
        _ => Vec::new(),
    };
    host::start_run(config, &extra, false)?;
    let message = format!(
        "{title} started in the IDE Run window. Use Stop there to end the process; its result is reported in this window."
    );
    host::notify(NotificationLevel::Info, title, &message);
    Ok(Some(message))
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

fn module_command_detail(command: &str, module: &str, program: &str) -> String {
    match command {
        "build" => format!("{program} build --module {module}"),
        "run" => format!("{program} run --module {module}"),
        "test" => format!("{program} test --include-module {module}"),
        "check" => format!("{program} check --module {module}"),
        "show-settings" => format!("{program} show settings --module {module}"),
        other => format!("{program} {other}"),
    }
}

fn project_command_detail(program: &str, detail: &str) -> String {
    detail
        .strip_prefix("kotlin ")
        .map(|rest| format!("{program} {rest}"))
        .unwrap_or_else(|| detail.to_string())
}

fn is_library_product(product: &str) -> bool {
    let product: &str = product.trim();
    product == "lib" || product.rsplit('/').next() == Some("lib")
}

#[must_use]
fn module_commands(product: &str) -> &'static [ModuleCommand] {
    if is_library_product(product) {
        LIBRARY_MODULE_COMMANDS
    } else {
        RUNNABLE_MODULE_COMMANDS
    }
}

fn selected_module_is_library(modules: &[ModuleInfo], selected: Option<&str>) -> bool {
    let Some(name) = selected else {
        return false;
    };
    modules
        .iter()
        .any(|module| module.name == name && is_library_product(&module.product))
}

fn push_module_items(
    items: &mut Vec<TreeItem>,
    modules: &[&ModuleInfo],
    parent: &str,
    icon: &str,
    program: &str,
) {
    for module in modules {
        let label: String = if module.selected {
            format!("* {}", module.name)
        } else {
            module.name.clone()
        };
        let module_key: String = format!("module:{}", module.name);
        let module_expanded: bool = is_node_expanded(&module_key, true);
        items.push(
            TreeItem::new(&module_key, &label)
                .parent(parent)
                .icon(icon)
                .detail(&module.product)
                .expandable(module_expanded),
        );
        for command in module_commands(&module.product) {
            let detail: String = module_command_detail(command.id, &module.name, program);
            items.push(
                TreeItem::new(&module_command_key(&module.name, command.id), command.label)
                    .parent(&module_key)
                    .icon("run")
                    .detail(&detail),
            );
        }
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

#[must_use]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ToolchainSelection {
    program: &'static str,
    run_config: &'static str,
}

fn selected_toolchain() -> ToolchainSelection {
    if host::setting_bool("useProjectKotlin").unwrap_or(false) {
        ToolchainSelection {
            program: PROJECT_KOTLIN_PROGRAM,
            run_config: RUN_CONFIG_PROJECT_ID,
        }
    } else {
        ToolchainSelection {
            program: KOTLIN_PROGRAM,
            run_config: RUN_CONFIG_ID,
        }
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

/// The dependency page is a static asset: state arrives through `post_view_message`,
/// so a state change never changes the frame's document (which would remount it).
const DEPENDENCY_PAGE_HTML: &str = include_str!("../web/dependencies.html");
const DEPENDENCY_PAGE_STYLE: &str = include_str!("../web/dependencies.css");
const DEPENDENCY_PAGE_SCRIPT: &str = include_str!("../web/dependencies.js");

fn render_dependency_view() -> Result<View, Error> {
    // The host buffers messages until the frame mounts, so the static page gets its
    // current state without embedding it in the (frame-keyed) document.
    send_dependency_state(DependencyStatus::Idle, "", "")?;
    Ok(View::new(Body::Html(dependency_page_html()))
        .button(Button::new("refresh", "Refresh results").icon("refresh"))
        .button(Button::new("docs", "klibs.io").icon("help")))
}

/// The sandbox CSP allows only inline styles and scripts, so the two assets are inlined.
#[must_use]
fn dependency_page_html() -> String {
    DEPENDENCY_PAGE_HTML
        .replace("__KOTLIN_TOOLCHAIN_STYLE__", DEPENDENCY_PAGE_STYLE)
        .replace("__KOTLIN_TOOLCHAIN_SCRIPT__", DEPENDENCY_PAGE_SCRIPT)
}

#[must_use]
fn dependency_view_state(status: DependencyStatus, error: &str, notice: &str) -> Value {
    let results = load_dependencies();
    let selected = selected_dependency_index()
        .filter(|index| results.get(*index).is_some())
        .or_else(|| (!results.is_empty()).then_some(0));
    json!({
        "type": "state",
        "locale": host::locale(),
        "query": stored_dependency_query(),
        "platform": stored_dependency_platform(),
        "platforms": PLATFORMS,
        "results": dependencies_to_json(&results),
        "selected": selected,
        "status": status.to_string(),
        "error": error,
        "notice": notice,
    })
}

fn send_dependency_state(status: DependencyStatus, error: &str, notice: &str) -> Result<(), Error> {
    let state = dependency_view_state(status, error, notice);
    host::post_view_message(DEPENDENCY_VIEW_ID, &state.to_string())
}

fn handle_dependency_view(event: ViewEvent) -> Result<(), Error> {
    match event {
        ViewEvent::Message(text) => handle_dependency_message(&text),
        ViewEvent::Button(id) => match id.as_str() {
            "refresh" => send_dependency_state(DependencyStatus::Idle, "", ""),
            "docs" => {
                host::open_url(KLIBS_URL)?;
                Ok(())
            }
            _ => Ok(()),
        },
        _ => Ok(()),
    }
}

fn handle_dependency_message(text: &str) -> Result<(), Error> {
    let message: Value =
        serde_json::from_str(text).map_err(|err| Error::Invalid(format!("view message: {err}")))?;
    let Some(op) = message.get("op").and_then(Value::as_str) else {
        return Ok(());
    };
    match op {
        "search" => {
            if let Some(query) = message.get("query").and_then(Value::as_str) {
                storage::set(DEPENDENCY_QUERY_KEY, query.trim())?;
            }
            if let Some(platform) = message
                .get("platform")
                .and_then(Value::as_str)
                .filter(|value| PLATFORMS.contains(value))
            {
                storage::set(DEPENDENCY_PLATFORM_KEY, platform)?;
            }
            send_dependency_state(DependencyStatus::Loading, "", "")?;
            match search_dependencies() {
                Ok(_) => send_dependency_state(DependencyStatus::Idle, "", ""),
                Err(err) => send_dependency_state(DependencyStatus::Error, &err.to_string(), ""),
            }
        }
        "select" => {
            set_selected_dependency(&message)?;
            send_dependency_state(DependencyStatus::Idle, "", "")
        }
        "copy" => {
            set_selected_dependency(&message)?;
            copy_selected_dependency()?;
            send_dependency_state(DependencyStatus::Idle, "", "copied")
        }
        "open" => {
            set_selected_dependency(&message)?;
            open_selected_dependency()?;
            send_dependency_state(DependencyStatus::Idle, "", "")
        }
        "docs" => {
            host::open_url(KLIBS_URL)?;
            send_dependency_state(DependencyStatus::Idle, "", "")
        }
        "refresh" => send_dependency_state(DependencyStatus::Idle, "", ""),
        _ => Ok(()),
    }
}

fn set_selected_dependency(message: &Value) -> Result<(), Error> {
    let Some(index) = message
        .get("index")
        .and_then(Value::as_u64)
        .map(|value| value as usize)
    else {
        return Ok(());
    };
    if index < load_dependencies().len() {
        storage::set(DEPENDENCY_SELECTED_KEY, &index.to_string())?;
    }
    Ok(())
}

fn open_selected_dependency() -> Result<(), Error> {
    let results = load_dependencies();
    let url = resolve_dependency(&results, selected_dependency_index())
        .map(klibs_project_url)
        .unwrap_or_else(|| KLIBS_URL.into());
    host::open_url(&url)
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
        DEPENDENCY_RESULTS_KEY,
        &dependencies_to_json(&dependencies).to_string(),
    )?;
    storage::set(DEPENDENCY_SELECTED_KEY, "0")?;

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
    storage::get(DEPENDENCY_QUERY_KEY)
        .ok()
        .flatten()
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn stored_dependency_platform() -> String {
    let platform = storage::get(DEPENDENCY_PLATFORM_KEY)
        .ok()
        .flatten()
        .unwrap_or_else(|| "Any".into());
    if PLATFORMS.contains(&platform.as_str()) {
        platform
    } else {
        "Any".into()
    }
}

fn selected_dependency_index() -> Option<usize> {
    storage::get(DEPENDENCY_SELECTED_KEY)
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
    let text = storage::get(DEPENDENCY_RESULTS_KEY)
        .ok()
        .flatten()
        .unwrap_or_default();
    if text.is_empty() {
        Vec::new()
    } else {
        parse_dependencies(&text).unwrap_or_default()
    }
}

fn new_template_key(template: NewTemplate) -> &'static str {
    match template {
        NewTemplate::ComposeKmp => "compose-kmp",
        NewTemplate::Ktor => "ktor",
        NewTemplate::KmpLibrary => "kmp-lib",
        NewTemplate::JvmConsole => "jvm-cli",
        NewTemplate::ToolchainPlugin => "toolchain-plugin",
    }
}

fn new_template_from_key(key: &str) -> NewTemplate {
    match key {
        "ktor" => NewTemplate::Ktor,
        "kmp-lib" => NewTemplate::KmpLibrary,
        "jvm-cli" => NewTemplate::JvmConsole,
        "toolchain-plugin" => NewTemplate::ToolchainPlugin,
        _ => NewTemplate::ComposeKmp,
    }
}

fn new_template_label(template: NewTemplate) -> &'static str {
    let key = new_template_key(template);
    NEW_TEMPLATES
        .iter()
        .find(|candidate| candidate.key == key)
        .map(|candidate| candidate.label)
        .unwrap_or("Compose Multiplatform app")
}

fn new_template_from_label(label: &str) -> Option<NewTemplate> {
    NEW_TEMPLATES
        .iter()
        .find(|candidate| candidate.label == label)
        .map(|candidate| new_template_from_key(candidate.key))
}

fn new_template_default_id(template: NewTemplate) -> &'static str {
    match template {
        NewTemplate::ComposeKmp => "kotlin-multiplatform-app",
        NewTemplate::Ktor => "ktor-server",
        NewTemplate::KmpLibrary => "kotlin-multiplatform-library",
        NewTemplate::JvmConsole | NewTemplate::ToolchainPlugin => "jvm-cli",
    }
}

fn stored_text(key: &str) -> String {
    storage::get(key)
        .ok()
        .flatten()
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn stored_bool(key: &str) -> bool {
    matches!(stored_text(key).as_str(), "1" | "true" | "True" | "TRUE")
}

fn store_bool(key: &str, value: bool) -> Result<(), Error> {
    storage::set(key, if value { "true" } else { "false" })
}

fn new_project_visible() -> bool {
    host::setting_bool("showNewProject").unwrap_or(false)
}

fn sync_new_project_visibility() {
    if let Err(err) = host::set_context(
        NEW_PROJECT_CONTEXT_KEY,
        ContextValue::Flag(new_project_visible()),
    ) {
        host::log(
            LogLevel::Warn,
            &format!("cannot update New Project visibility: {err}"),
        );
    }
}

fn stored_new_template() -> NewTemplate {
    new_template_from_key(&stored_text(NEW_TEMPLATE_KEY))
}

fn stored_new_targets() -> String {
    let targets = stored_text(NEW_TARGETS_KEY);
    if NEW_TARGETS.contains(&targets.as_str()) {
        targets
    } else {
        NEW_TARGETS[0].into()
    }
}

fn initialize_new_project_form(ctx: &Invocation, arg: Option<&str>) -> Result<(), Error> {
    if let Some(template) = arg
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(new_template_from_key)
    {
        storage::set(NEW_TEMPLATE_KEY, new_template_key(template))?;
        storage::set(NEW_TEMPLATE_ID_KEY, new_template_default_id(template))?;
    }
    if stored_text(NEW_TEMPLATE_KEY).is_empty() {
        storage::set(NEW_TEMPLATE_KEY, new_template_key(NewTemplate::ComposeKmp))?;
    }
    if stored_text(NEW_TEMPLATE_ID_KEY).is_empty() {
        storage::set(
            NEW_TEMPLATE_ID_KEY,
            new_template_default_id(stored_new_template()),
        )?;
    }
    if stored_text(NEW_PARENT_KEY).is_empty() {
        if let Some(project) = ctx.project() {
            if let Ok(root) = project.root() {
                storage::set(NEW_PARENT_KEY, &root.replace('\\', "/"))?;
            }
        }
    }
    Ok(())
}

fn render_new_project_view(ctx: &Invocation) -> Result<View, Error> {
    initialize_new_project_form(ctx, None)?;
    let template = stored_new_template();
    let labels: Vec<String> = NEW_TEMPLATES
        .iter()
        .map(|template| template.label.to_string())
        .collect();
    let mut fields = vec![
        Field::new(
            "template",
            "Template",
            FieldValue::Choice(labels, new_template_label(template).into()),
        ),
        Field::new(
            "name",
            "Project name",
            FieldValue::Text(stored_text(NEW_NAME_KEY)),
        ),
        Field::new(
            "id",
            "Project ID",
            FieldValue::Text(stored_text(NEW_ID_KEY)),
        ),
        Field::new(
            "parent",
            "Parent directory",
            FieldValue::Text(stored_text(NEW_PARENT_KEY)),
        ),
        Field::new(
            "template-id",
            "Fallback template ID",
            FieldValue::Text(stored_text(NEW_TEMPLATE_ID_KEY)),
        ),
        Field::new(
            "no-git",
            "Skip Git initialization",
            FieldValue::Checkbox(stored_bool(NEW_NO_GIT_KEY)),
        ),
        Field::new(
            "no-ai",
            "Skip AI agent configuration",
            FieldValue::Checkbox(stored_bool(NEW_NO_AI_KEY)),
        ),
        Field::new(
            "overwrite",
            "Overwrite existing directory",
            FieldValue::Checkbox(stored_bool(NEW_OVERWRITE_KEY)),
        ),
        Field::new(
            "new-window",
            "Open in a new window",
            FieldValue::Checkbox(stored_bool(NEW_NEW_WINDOW_KEY)),
        ),
    ];
    if template == NewTemplate::ComposeKmp {
        let targets: Vec<String> = NEW_TARGETS.iter().map(|value| (*value).into()).collect();
        fields.insert(
            1,
            Field::new(
                "targets",
                "KMP targets",
                FieldValue::Choice(targets, stored_new_targets()),
            ),
        );
    }

    let name = stored_text(NEW_NAME_KEY);
    let parent = stored_text(NEW_PARENT_KEY);
    let target = if name.is_empty() || parent.is_empty() {
        "Choose a parent directory and enter a project name".into()
    } else {
        format!("Project path: {}", join_path(&parent, &name))
    };
    let mut view = View::new(Body::Form(fields));
    for button in new_project_toolbar() {
        view = view.button(button);
    }
    Ok(view.status(&target))
}

/// Icons are names from OpenIDEA's IntelliJ New UI icon catalog.
fn new_project_toolbar() -> Vec<Button> {
    vec![
        Button::new("choose-parent", "Choose parent").icon("folder-open"),
        Button::new("create", "Create project").icon("plus"),
        Button::new("guide", "User guide").icon("toolwindow-documentation"),
        Button::new("plugin-guide", "Plugin guide").icon("plugin"),
        Button::new("kmp-wizard", "KMP settings").icon("mobile"),
        Button::new("ktor-wizard", "Ktor settings").icon("project-ktor"),
        Button::new("back", "Back to tools").icon("arrow-left"),
    ]
}

fn handle_new_project_view(event: ViewEvent, ctx: &Invocation) -> Result<(), Error> {
    match event {
        ViewEvent::Button(id) => match id.as_str() {
            "choose-parent" => {
                let initial = stored_text(NEW_PARENT_KEY);
                let picked = host::pick_directory(
                    "Select the parent directory",
                    (!initial.is_empty()).then_some(initial.as_str()),
                )?;
                if let Some(path) = picked {
                    storage::set(NEW_PARENT_KEY, &path)?;
                }
            }
            "create" => return create_project(ctx).map(|_| ()),
            "guide" => host::open_url(USER_GUIDE_URL)?,
            "plugin-guide" => host::open_url(PLUGIN_GUIDE_URL)?,
            "kmp-wizard" => host::open_url(KMP_WIZARD_URL)?,
            "ktor-wizard" => host::open_url(KTOR_WIZARD_URL)?,
            "back" => {
                host::reveal_view(VIEW_ID)?;
                host::refresh_view(VIEW_ID);
                return Ok(());
            }
            _ => return Ok(()),
        },
        ViewEvent::Field(key, value) => match key.as_str() {
            "template" => {
                if let Some(template) = new_template_from_label(&value) {
                    storage::set(NEW_TEMPLATE_KEY, new_template_key(template))?;
                    storage::set(NEW_TEMPLATE_ID_KEY, new_template_default_id(template))?;
                } else {
                    return Ok(());
                }
            }
            "targets" => {
                if !NEW_TARGETS.contains(&value.as_str()) {
                    return Ok(());
                }
                storage::set(NEW_TARGETS_KEY, &value)?;
            }
            "name" => storage::set(NEW_NAME_KEY, &value)?,
            "id" => storage::set(NEW_ID_KEY, &value)?,
            "parent" => storage::set(NEW_PARENT_KEY, &value)?,
            "template-id" => storage::set(NEW_TEMPLATE_ID_KEY, &value)?,
            "no-git" => store_bool(NEW_NO_GIT_KEY, value == "true")?,
            "no-ai" => store_bool(NEW_NO_AI_KEY, value == "true")?,
            "overwrite" => store_bool(NEW_OVERWRITE_KEY, value == "true")?,
            "new-window" => store_bool(NEW_NEW_WINDOW_KEY, value == "true")?,
            _ => return Ok(()),
        },
        _ => return Ok(()),
    }
    host::refresh_view(NEW_VIEW_ID);
    Ok(())
}

fn create_project(ctx: &Invocation) -> Result<Option<String>, Error> {
    initialize_new_project_form(ctx, None)?;
    let template = stored_new_template();
    let name = stored_text(NEW_NAME_KEY);
    if !is_valid_project_name(&name) {
        let message: &str = "Project name must be a single directory name without /, \\, or :";
        host::notify(NotificationLevel::Warning, "New Kotlin project", message);
        return Err(Error::Invalid(message.into()));
    }
    let parent = stored_text(NEW_PARENT_KEY);
    if parent.is_empty() {
        let message: &str = "Choose a parent directory for the new project";
        host::notify(NotificationLevel::Warning, "New Kotlin project", message);
        return Err(Error::Invalid(message.into()));
    }
    let target = join_path(&parent, &name);
    if !is_absolute_ui_path(&target) {
        let message: &str = "The parent directory must be an absolute path";
        host::notify(NotificationLevel::Warning, "New Kotlin project", message);
        return Err(Error::Invalid(message.into()));
    }
    let id = stored_text(NEW_ID_KEY);
    if !is_valid_project_id(&id) {
        let message: &str = "Project ID may only contain letters, digits, '.', '_' and '-'";
        host::notify(NotificationLevel::Warning, "New Kotlin project", message);
        return Err(Error::Invalid(message.into()));
    }

    let new_window = stored_bool(NEW_NEW_WINDOW_KEY);
    if template == NewTemplate::ToolchainPlugin {
        let project = ctx.project().ok_or_else(|| {
            Error::NotFound("open a project before creating a Toolchain plugin".into())
        })?;
        write_toolchain_plugin_scaffold(&project, &target, &id)?;
        host::open_project(&target, new_window)?;
        let message = format!("Toolchain plugin scaffold created at {target}");
        host::notify(NotificationLevel::Info, "New Kotlin project", &message);
        return Ok(Some(message));
    }

    let supports_new = supports_kotlin_new();
    let args = if supports_new {
        new_project_args(
            template,
            &target,
            &id,
            &stored_new_targets(),
            stored_bool(NEW_NO_GIT_KEY),
            stored_bool(NEW_NO_AI_KEY),
            stored_bool(NEW_OVERWRITE_KEY),
        )
    } else {
        init_project_args(template, &target, &stored_text(NEW_TEMPLATE_ID_KEY))
    };
    run_new_project_command(&args)?;
    host::open_project(&target, new_window)?;
    let message = format!(
        "{} created at {target} with {}",
        new_template_label(template),
        if supports_new {
            "kotlin new"
        } else {
            "kotlin init"
        }
    );
    host::notify(NotificationLevel::Info, "New Kotlin project", &message);
    Ok(Some(message))
}

fn supports_kotlin_new() -> bool {
    let command = Command::new(KOTLIN_PROGRAM).arg("new").arg("-h");
    match host::run_command(&command, None, None) {
        Ok(output) => output.status.unwrap_or(1) == 0 && output.stdout.contains("kotlin new"),
        Err(err) => {
            host::log(
                LogLevel::Warn,
                &format!("cannot check `kotlin new`: {err}; falling back to `kotlin init`"),
            );
            false
        }
    }
}

fn run_new_project_command(args: &[String]) -> Result<(), Error> {
    let channel = output_channel();
    let mut display = String::from(KOTLIN_PROGRAM);
    for arg in args {
        display.push(' ');
        display.push_str(arg);
    }
    let _ = host::output_clear(&channel);
    let _ = host::output_append(&channel, &format!("$ {display}\n"));
    let task = host::begin_task("Kotlin Toolchain: New project", false);
    task.report(0, None, Some("Creating project"));

    let command = Command {
        program: KOTLIN_PROGRAM.into(),
        args: args.to_vec(),
        env: Vec::new(),
    };
    let output = match host::run_command(&command, None, None) {
        Ok(output) => output,
        Err(err) => {
            let message = format!("{err}\nInstall the Kotlin CLI: {CLI_DOCS_URL}\n");
            let _ = host::output_append(&channel, &message);
            host::notify(NotificationLevel::Error, "New Kotlin project", &message);
            return Err(err);
        }
    };
    let _ = host::output_append(&channel, &output.stdout);
    if !output.stderr.is_empty() {
        let _ = host::output_append(&channel, "\n--- stderr ---\n");
        let _ = host::output_append(&channel, &output.stderr);
    }
    if let Some(code) = output.status.filter(|code| *code != 0) {
        let message = format!("Project creation failed (exit code {code}). Output: {channel}");
        host::notify(NotificationLevel::Error, "New Kotlin project", &message);
        task.report(1, Some(1), Some("Failed"));
        return Err(Error::Failed(message));
    }
    if reveal_output() {
        let _ = host::output_reveal(&channel);
    }
    task.report(1, Some(1), Some("Done"));
    host::log(LogLevel::Info, &display);
    Ok(())
}

fn new_project_args(
    template: NewTemplate,
    target: &str,
    id: &str,
    targets: &str,
    no_git: bool,
    no_ai: bool,
    overwrite: bool,
) -> Vec<String> {
    let mut args = vec!["new".into(), target.into()];
    if !id.is_empty() {
        args.push("--project-id".into());
        args.push(id.into());
    }
    match template {
        NewTemplate::ComposeKmp => {
            for platform in parse_targets(targets) {
                args.push("--target-platform".into());
                args.push(platform.to_string());
            }
        }
        NewTemplate::Ktor => args.extend(["--from-template".into(), "ktor-server".into()]),
        NewTemplate::KmpLibrary => args.extend([
            "--from-template".into(),
            "kotlin-multiplatform-library".into(),
        ]),
        NewTemplate::JvmConsole => args.extend(["--from-template".into(), "jvm-cli".into()]),
        NewTemplate::ToolchainPlugin => {}
    }
    if overwrite {
        args.push("--overwrite".into());
    }
    if no_git {
        args.push("--no-git".into());
    }
    if no_ai {
        args.push("--no-ai".into());
    }
    args
}

fn init_project_args(template: NewTemplate, target: &str, template_id: &str) -> Vec<String> {
    let template_id = if template_id.trim().is_empty() {
        new_template_default_id(template)
    } else {
        template_id.trim()
    };
    vec![
        "init".into(),
        template_id.into(),
        "--target-dir".into(),
        target.into(),
    ]
}

fn parse_targets(targets: &str) -> Vec<&str> {
    targets
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .collect()
}

fn join_path(parent: &str, name: &str) -> String {
    let parent = parent.trim().replace('\\', "/");
    let parent = parent.trim_end_matches('/');
    if parent.is_empty() {
        name.into()
    } else {
        format!("{parent}/{name}")
    }
}

fn is_absolute_ui_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    path.len() <= 8192
        && !path.chars().any(char::is_control)
        && (path.starts_with('/')
            || path.starts_with("\\\\")
            || (bytes.first().is_some_and(u8::is_ascii_alphabetic)
                && bytes.get(1) == Some(&b':')
                && matches!(bytes.get(2), Some(b'/' | b'\\'))))
}

fn is_valid_project_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 120
        && name != "."
        && name != ".."
        && !name
            .chars()
            .any(|c| c.is_control() || matches!(c, '/' | '\\' | ':') || c == '\u{0000}')
}

fn is_valid_project_id(id: &str) -> bool {
    id.is_empty()
        || id.len() <= 200
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn sanitize_kotlin_package(id: &str) -> String {
    let parts: Vec<String> = id
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(|part| {
            if part.as_bytes()[0].is_ascii_digit() {
                format!("pkg{part}")
            } else {
                part.to_ascii_lowercase()
            }
        })
        .collect();
    if parts.is_empty() {
        "com.example.plugin".into()
    } else {
        parts.join(".")
    }
}

fn write_toolchain_plugin_scaffold(project: &Project, target: &str, id: &str) -> Result<(), Error> {
    let root = project.root()?.replace('\\', "/");
    let root = root.trim_end_matches('/').to_ascii_lowercase();
    let prefix = format!("{root}/");
    let normalized = target.replace('\\', "/");
    if !normalized.to_ascii_lowercase().starts_with(&prefix) {
        let message: &str = "The Toolchain plugin scaffold must be created inside the open project; choose another template for an arbitrary parent directory";
        host::notify(NotificationLevel::Warning, "New Kotlin project", message);
        return Err(Error::Invalid(message.into()));
    }
    let relative = normalized[prefix.len()..].trim_end_matches('/');
    if relative.is_empty() || relative.split('/').any(|part| part == "..") {
        return Err(Error::Invalid("invalid project path".into()));
    }

    let package = sanitize_kotlin_package(id);
    for file in toolchain_plugin_files(&package) {
        project.write_file(&format!("{relative}/{}", file.path), &file.contents)?;
    }
    Ok(())
}

fn toolchain_plugin_files(package: &str) -> Vec<ScaffoldFile> {
    let project_yaml = "modules:\n  - app\n  - build-config\nplugins:\n  - ./build-config\n";
    let plugin_module = "product: jvm/amper-plugin\n";
    let plugin_yaml = r#"tasks:
  generate:
    action: !com.example.generateSources
      propertiesFile: ${module.rootDir}/config.properties
      generatedSourceDir: ${taskOutputDir}

generated:
  sources:
    - language: kotlin
      directory: ${tasks.generate.action.generatedSourceDir}
"#;
    let generate_sources = r#"package com.example

import org.jetbrains.amper.plugins.*
import java.nio.file.Path
import java.util.*
import kotlin.io.path.*

@TaskAction
@OptIn(ExperimentalPathApi::class)
fun generateSources(
    @Input propertiesFile: Path,
    @Output generatedSourceDir: Path,
) {
    generatedSourceDir.deleteRecursively()
    val outputFile = generatedSourceDir / "properties.kt"
    if (!propertiesFile.isRegularFile()) {
        error("The file $propertiesFile does not exist")
    }
    println("Generating sources")
    val properties = propertiesFile.bufferedReader().use { reader ->
        Properties().apply { load(reader) }
    }.toMap()
    outputFile.createParentDirectories()
    val code = buildString {
        appendLine("package com.example.generated")
        appendLine("public object Config {")
        for ((key, value) in properties) {
            appendLine("    const val `$key`: String = \"$value\"")
        }
        appendLine("}")
    }
    outputFile.writeText(code)
}
"#;
    let app_module = "product: jvm/app\nplugins:\n  build-config:\n    enabled: true\n";
    let app_config = "APP_NAME=My Toolchain App\n";
    let main_kt = format!(
        "package {package}\n\nfun main() {{\n    println(com.example.generated.Config.APP_NAME)\n}}\n"
    );
    vec![
        ScaffoldFile {
            path: "project.yaml",
            contents: project_yaml.into(),
        },
        ScaffoldFile {
            path: "build-config/module.yaml",
            contents: plugin_module.into(),
        },
        ScaffoldFile {
            path: "build-config/plugin.yaml",
            contents: plugin_yaml.into(),
        },
        ScaffoldFile {
            path: "build-config/src/generateSources.kt",
            contents: generate_sources.into(),
        },
        ScaffoldFile {
            path: "app/module.yaml",
            contents: app_module.into(),
        },
        ScaffoldFile {
            path: "app/config.properties",
            contents: app_config.into(),
        },
        ScaffoldFile {
            path: "app/src/Main.kt",
            contents: main_kt,
        },
    ]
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
        let build = module_command_detail("build", "app", KOTLIN_PROGRAM);
        let test = module_command_detail("test", "app", KOTLIN_PROGRAM);
        assert_eq!(build, "kotlin build --module app", "build uses --module");
        assert_eq!(
            test, "kotlin test --include-module app",
            "test uses --include-module"
        );
        assert_eq!(
            module_command_detail("build", "app", PROJECT_KOTLIN_PROGRAM),
            "kotlin-project build --module app",
            "details must reflect the selected toolchain"
        );
        assert_eq!(
            project_command_detail(PROJECT_KOTLIN_PROGRAM, "kotlin clean"),
            "kotlin-project clean"
        );
        assert_eq!(
            project_command_detail(PROJECT_KOTLIN_PROGRAM, "Search klibs.io"),
            "Search klibs.io"
        );
        assert_eq!(
            tree_state_key("modules"),
            "kotlin-toolchain.tree-expanded.modules",
            "tree state keys must be namespaced"
        );
    }

    #[test]
    fn selects_toolchain_from_setting() {
        use openidea_plugin::mock::MockHost;

        let _mock = MockHost::install();
        assert_eq!(
            selected_toolchain(),
            ToolchainSelection {
                program: KOTLIN_PROGRAM,
                run_config: RUN_CONFIG_ID,
            },
            "the default toolchain must remain the configured system Kotlin"
        );

        _mock.set_setting("useProjectKotlin", "true");
        assert_eq!(
            selected_toolchain(),
            ToolchainSelection {
                program: PROJECT_KOTLIN_PROGRAM,
                run_config: RUN_CONFIG_PROJECT_ID,
            }
        );
    }

    #[test]
    fn distinguishes_library_modules() {
        assert!(is_library_product("kmp/lib"), "kmp/lib is a library");
        assert!(is_library_product("jvm/lib"), "jvm/lib is a library");
        assert!(is_library_product("lib"), "bare lib is a library");
        assert!(
            !is_library_product("kmp/app"),
            "kmp/app is a runnable application"
        );
        assert!(
            !is_library_product("kmp/library"),
            "similar words must not match the lib suffix"
        );
        let modules = vec![ModuleInfo {
            name: "core".into(),
            path: "core/module.yaml".into(),
            product: "kmp/lib".into(),
            selected: false,
        }];
        assert!(
            selected_module_is_library(&modules, Some("core")),
            "core must be detected as a selected library module"
        );
    }

    #[test]
    fn launches_kotlin_run_as_an_ide_configuration() {
        use openidea_plugin::mock::MockHost;

        let mock = MockHost::install().with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/project"));
        mock.add_file("module.yaml", "product: jvm/app\n");
        mock.add_file("Main.kt", "fun main() {}\n");

        // The static runDetector from plugin.toml is modeled in the mock.
        mock.set_run_configurations(vec![openidea_plugin::PluginRunConfiguration {
            id: RUN_CONFIG_ID.into(),
            name: "Kotlin Toolchain: Run".into(),
            program: "kotlin".into(),
            args: vec!["run".into()],
            cwd: None,
            test: false,
            framework: None,
        }]);

        let mut plugin = KotlinToolchain::default();
        plugin
            .run_command("run", &mock.invocation(), Some("project"))
            .unwrap();

        let runs = mock.configuration_runs();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].1, RUN_CONFIG_ID);
        assert_eq!(runs[0].2, vec!["--module", "project"]);
        assert!(!runs[0].3, "Run must not be launched in debug mode");
    }

    #[test]
    fn launches_project_run_configuration_when_enabled() {
        use openidea_plugin::mock::MockHost;

        let mock =
            MockHost::install().with_capabilities(&["project.read", "process:kotlin-project"]);
        mock.set_project_root(Some("/project"));
        mock.add_file("module.yaml", "product: jvm/app\n");
        mock.add_file("Main.kt", "fun main() {}\n");
        mock.set_setting("useProjectKotlin", "true");
        mock.set_run_configurations(vec![
            openidea_plugin::PluginRunConfiguration {
                id: RUN_CONFIG_ID.into(),
                name: "Kotlin Toolchain: Run".into(),
                program: KOTLIN_PROGRAM.into(),
                args: vec!["run".into()],
                cwd: None,
                test: false,
                framework: None,
            },
            openidea_plugin::PluginRunConfiguration {
                id: RUN_CONFIG_PROJECT_ID.into(),
                name: "Kotlin Toolchain: Run (project Kotlin)".into(),
                program: PROJECT_KOTLIN_PROGRAM.into(),
                args: vec!["run".into()],
                cwd: None,
                test: false,
                framework: None,
            },
        ]);

        let mut plugin = KotlinToolchain::default();
        plugin
            .run_command("run", &mock.invocation(), Some("project"))
            .unwrap();

        let runs = mock.configuration_runs();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].1, RUN_CONFIG_PROJECT_ID);
        assert_eq!(runs[0].2, vec!["--module", "project"]);
    }

    #[test]
    fn uses_project_process_for_commands_when_enabled() {
        use openidea_plugin::mock::MockHost;

        let mock =
            MockHost::install().with_capabilities(&["project.read", "process:kotlin-project"]);
        mock.set_project_root(Some("/project"));
        mock.add_file("module.yaml", "product: jvm/app\n");
        mock.add_file("Main.kt", "fun main() {}\n");
        mock.set_setting("useProjectKotlin", "true");
        mock.on_process(PROJECT_KOTLIN_PROGRAM, |_, _| {
            Ok(openidea_plugin::ProcessOutput {
                status: Some(0),
                stdout: String::new(),
                stderr: String::new(),
            })
        });

        let mut plugin = KotlinToolchain::default();
        plugin
            .run_command("build", &mock.invocation(), None)
            .unwrap();

        let runs = mock.process_runs();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].program, PROJECT_KOTLIN_PROGRAM);
        assert_eq!(runs[0].args, vec!["build"]);
    }

    #[test]
    fn library_modules_have_no_run_command() {
        let library_commands = module_commands("kmp/lib");
        let app_commands = module_commands("kmp/app");
        assert!(
            !library_commands.iter().any(|command| command.id == "run"),
            "library modules must not offer Run"
        );
        assert!(
            app_commands.iter().any(|command| command.id == "run"),
            "application modules must offer Run"
        );
    }

    #[test]
    fn builds_modern_dependency_page_state() {
        use openidea_plugin::mock::MockHost;

        let mock = MockHost::install().with_capabilities(&["storage"]);
        mock.set_locale("zh-CN");
        storage::set(DEPENDENCY_QUERY_KEY, "ktor").unwrap();
        storage::set(DEPENDENCY_PLATFORM_KEY, "JVM").unwrap();
        storage::set(DEPENDENCY_SELECTED_KEY, "0").unwrap();
        storage::set(
            DEPENDENCY_RESULTS_KEY,
            &dependencies_to_json(&vec![DependencyResult {
                group_id: "io.ktor".into(),
                artifact_id: "ktor-client-core".into(),
                version: "3.4.4".into(),
                description: "Ktor client core".into(),
                platforms: vec!["JVM".into()],
                license: "Apache-2.0".into(),
                scm_link: "https://github.com/ktorio/ktor".into(),
            }])
            .to_string(),
        )
        .unwrap();

        let state = dependency_view_state(DependencyStatus::Idle, "", "");
        assert_eq!(state["type"], "state");
        assert_eq!(state["locale"], "zh-CN");
        assert_eq!(state["query"], "ktor");
        assert_eq!(state["platform"], "JVM");
        assert_eq!(state["selected"], 0);
        assert_eq!(state["results"].as_array().map(Vec::len), Some(1));
        assert_eq!(
            state["platforms"].as_array().map(Vec::len),
            Some(PLATFORMS.len())
        );

        let html = dependency_page_html();
        assert!(html.starts_with("<!doctype html>"));
        assert!(!html.contains("__KOTLIN_TOOLCHAIN_STATE__"));
        assert!(!html.contains("__KOTLIN_TOOLCHAIN_STYLE__"));
        assert!(!html.contains("__KOTLIN_TOOLCHAIN_SCRIPT__"));
        assert!(html.contains("openidea.postMessage"));
        assert!(html.contains("openidea.onMessage"));
        assert!(html.contains("搜索 Kotlin 依赖"));
        assert!(html.contains("--openidea-bg-elevated"));
        assert!(html.contains("SEARCH_DEBOUNCE_MS = 350"));
        assert!(html.contains(
            "setTimeout(function () { timer = null; submitSearch(false); }, SEARCH_DEBOUNCE_MS)"
        ));
        assert!(html.contains("addEventListener('input', function () { state.query = $('query').value; scheduleSearch(); })"));
        assert!(html.contains("function cancelPendingSearch()"));
        assert!(html.contains("html, body { height: 100%; }"));
        assert!(html.contains(".app { position: fixed; inset: 0; padding: 14px;"));
        assert!(html.contains(".workspace { flex: 1; min-height: 0;"));
        assert!(html.contains(".results { flex: 1; min-height: 0; overflow: auto; }"));
        assert!(!html.contains("max-height: min(58vh"));
        assert!(!html.contains("grid-template-rows: minmax(0, 1fr) minmax(0, .7fr)"));
        let search_box = html
            .split("<div class=\"search-box\">")
            .nth(1)
            .unwrap()
            .split("</div>")
            .next()
            .unwrap();
        assert!(
            !search_box.contains("id=\"platform\""),
            "the platform selector must not share the search input's frame"
        );
        assert!(html.contains("<span class=\"divider\" aria-hidden=\"true\"></span>"));
        assert!(html.contains("<span class=\"platform-label\" id=\"platform-label\">"));
        assert!(html.contains("class=\"platform\" id=\"platform\""));
        assert!(html.contains("platformLabel: '支持平台'"));
    }

    #[test]
    fn dependency_page_document_is_static_across_state_changes() {
        use openidea_plugin::mock::MockHost;

        let _mock = MockHost::install().with_capabilities(&["storage"]);
        storage::set(DEPENDENCY_QUERY_KEY, "ktor").unwrap();
        let before = dependency_page_html();
        storage::set(DEPENDENCY_QUERY_KEY, "compose").unwrap();
        storage::set(DEPENDENCY_RESULTS_KEY, "[]").unwrap();
        assert_eq!(
            dependency_page_html(),
            before,
            "a state change must not remount the sandboxed frame"
        );
        assert!(!before.contains("compose"));
    }

    #[test]
    fn render_dependency_view_delivers_state_by_message() {
        use openidea_plugin::mock::MockHost;

        let mock = MockHost::install().with_capabilities(&["storage"]);
        render_dependency_view().unwrap();
        let messages = mock.view_messages();
        assert_eq!(messages.len(), 1, "the static page needs one initial state");
        assert_eq!(messages[0].0, DEPENDENCY_VIEW_ID);
        let state: Value = serde_json::from_str(&messages[0].1).unwrap();
        assert_eq!(state["type"], "state");
        assert_eq!(state["status"], "idle");
    }

    #[test]
    fn dependency_page_select_message_updates_state() {
        use openidea_plugin::mock::MockHost;

        let mock = MockHost::install().with_capabilities(&["storage"]);
        storage::set(
            DEPENDENCY_RESULTS_KEY,
            &dependencies_to_json(&vec![
                DependencyResult {
                    group_id: "io.ktor".into(),
                    artifact_id: "ktor-client-core".into(),
                    version: "3.4.4".into(),
                    description: String::new(),
                    platforms: Vec::new(),
                    license: String::new(),
                    scm_link: String::new(),
                },
                DependencyResult {
                    group_id: "org.jetbrains.compose".into(),
                    artifact_id: "runtime".into(),
                    version: "1.9.0".into(),
                    description: String::new(),
                    platforms: Vec::new(),
                    license: String::new(),
                    scm_link: String::new(),
                },
            ])
            .to_string(),
        )
        .unwrap();

        handle_dependency_view(ViewEvent::Message(r#"{"op":"select","index":1}"#.into())).unwrap();

        assert_eq!(selected_dependency_index(), Some(1));
        let messages = mock.view_messages();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].0, DEPENDENCY_VIEW_ID);
        let state: Value = serde_json::from_str(&messages[0].1).unwrap();
        assert_eq!(state["type"], "state");
        assert_eq!(state["selected"], 1);
        assert_eq!(state["status"], "idle");
    }

    #[test]
    fn dependency_page_reports_loading_then_search_errors() {
        use openidea_plugin::mock::MockHost;

        let mock = MockHost::install().with_capabilities(&["storage"]);
        handle_dependency_view(ViewEvent::Message(
            r#"{"op":"search","query":"","platform":"JVM"}"#.into(),
        ))
        .unwrap();

        let messages = mock.view_messages();
        assert_eq!(messages.len(), 2);
        let loading: Value = serde_json::from_str(&messages[0].1).unwrap();
        let error: Value = serde_json::from_str(&messages[1].1).unwrap();
        assert_eq!(loading["status"], "loading");
        assert_eq!(error["status"], "error");
        assert!(
            error["error"]
                .as_str()
                .unwrap()
                .contains("Enter a library name")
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

    #[test]
    fn builds_kotlin_new_arguments_for_each_template() {
        let compose = new_project_args(
            NewTemplate::ComposeKmp,
            "/work/app",
            "com.example.app",
            "android, ios, desktop, web",
            true,
            true,
            true,
        );
        assert_eq!(
            compose,
            vec![
                "new",
                "/work/app",
                "--project-id",
                "com.example.app",
                "--target-platform",
                "android",
                "--target-platform",
                "ios",
                "--target-platform",
                "desktop",
                "--target-platform",
                "web",
                "--overwrite",
                "--no-git",
                "--no-ai",
            ]
        );
        assert_eq!(
            new_project_args(
                NewTemplate::Ktor,
                "/work/server",
                "",
                "android, ios",
                false,
                false,
                false
            ),
            vec!["new", "/work/server", "--from-template", "ktor-server"]
        );
        assert_eq!(
            new_project_args(
                NewTemplate::KmpLibrary,
                "/work/shared",
                "shared",
                "android, ios",
                false,
                false,
                false
            ),
            vec![
                "new",
                "/work/shared",
                "--project-id",
                "shared",
                "--from-template",
                "kotlin-multiplatform-library",
            ]
        );
        assert_eq!(
            new_project_args(
                NewTemplate::JvmConsole,
                "/work/cli",
                "",
                "android, ios",
                false,
                false,
                false
            ),
            vec!["new", "/work/cli", "--from-template", "jvm-cli"]
        );
    }

    #[test]
    fn builds_kotlin_init_fallback_arguments() {
        assert_eq!(
            init_project_args(NewTemplate::Ktor, "C:/work/server", ""),
            vec!["init", "ktor-server", "--target-dir", "C:/work/server"]
        );
        assert_eq!(
            init_project_args(NewTemplate::ComposeKmp, "/work/app", "custom-template"),
            vec!["init", "custom-template", "--target-dir", "/work/app"]
        );
    }

    #[test]
    fn round_trips_new_project_template_labels() {
        for template in NEW_TEMPLATES {
            assert_eq!(
                new_template_label(new_template_from_key(template.key)),
                template.label,
                "template key {} must map back to its label",
                template.key
            );
            assert_eq!(
                new_template_from_label(template.label).map(new_template_key),
                Some(template.key)
            );
        }
    }

    #[test]
    fn new_project_toolbar_uses_distinct_known_icons() {
        use std::collections::BTreeSet;

        let buttons = new_project_toolbar();
        let icons: Vec<&str> = buttons
            .iter()
            .filter_map(|button| button.icon.as_deref())
            .collect();
        assert_eq!(
            icons.len(),
            buttons.len(),
            "every toolbar button needs an icon"
        );
        assert_eq!(
            BTreeSet::from_iter(icons.iter().copied()).len(),
            icons.len(),
            "toolbar icons must not repeat"
        );
        for icon in [
            "folder-open",
            "plus",
            "toolwindow-documentation",
            "plugin",
            "mobile",
            "project-ktor",
            "arrow-left",
        ] {
            assert!(icons.contains(&icon), "missing IntelliJ icon {icon}");
        }
        assert!(
            include_str!("../plugin.toml").contains("icon = \"plus\""),
            "the New Kotlin Project view must use a known icon"
        );
    }

    #[test]
    fn validates_new_project_inputs() {
        assert!(is_valid_project_name("my-app"));
        assert!(is_valid_project_name("My App"));
        assert!(!is_valid_project_name(""));
        assert!(!is_valid_project_name(".."));
        assert!(!is_valid_project_name("apps/demo"));
        assert!(!is_valid_project_name(r"apps\demo"));
        assert!(is_valid_project_id("com.example.app"));
        assert!(is_valid_project_id(""));
        assert!(!is_valid_project_id("com example"));
        assert_eq!(join_path("C:\\work\\apps\\", "demo"), "C:/work/apps/demo");
        assert_eq!(join_path("/work/apps", "demo"), "/work/apps/demo");
        assert!(is_absolute_ui_path("C:/work/demo"));
        assert!(is_absolute_ui_path("/work/demo"));
        assert!(!is_absolute_ui_path("work/demo"));
        assert_eq!(
            sanitize_kotlin_package("com.example-my_app"),
            "com.example.my.app"
        );
        assert_eq!(sanitize_kotlin_package(""), "com.example.plugin");
    }

    #[test]
    fn generates_official_toolchain_plugin_scaffold() {
        let files = toolchain_plugin_files("com.example");
        let paths: Vec<&str> = files.iter().map(|file| file.path).collect();
        assert_eq!(
            paths,
            vec![
                "project.yaml",
                "build-config/module.yaml",
                "build-config/plugin.yaml",
                "build-config/src/generateSources.kt",
                "app/module.yaml",
                "app/config.properties",
                "app/src/Main.kt",
            ]
        );
        let plugin_yaml = files[2].contents.as_str();
        assert!(!plugin_yaml.contains("product: jvm/amper-plugin"));
        assert!(plugin_yaml.contains("action: !com.example.generateSources"));
        assert!(plugin_yaml.contains("${tasks.generate.action.generatedSourceDir}"));
        let plugin_module = files[1].contents.as_str();
        assert!(plugin_module.contains("product: jvm/amper-plugin"));
        let app_module = files[4].contents.as_str();
        assert!(app_module.contains("build-config:"));
        assert!(app_module.contains("enabled: true"));
        assert!(files[6].contents.contains("package com.example"));
    }

    #[test]
    fn creates_project_with_kotlin_new_and_opens_it() {
        use openidea_plugin::ProcessOutput;
        use openidea_plugin::mock::MockHost;

        let mock =
            MockHost::install().with_capabilities(&["project.read", "process:kotlin", "storage"]);
        mock.on_process(KOTLIN_PROGRAM, |args, _| {
            if args.first().map(String::as_str) == Some("new")
                && args.get(1).map(String::as_str) == Some("-h")
            {
                return Ok(ProcessOutput {
                    status: Some(0),
                    stdout: "Usage: kotlin new [<options>] <project-path>".into(),
                    stderr: String::new(),
                });
            }
            Ok(ProcessOutput {
                status: Some(0),
                stdout: "Project created".into(),
                stderr: String::new(),
            })
        });
        storage::set(NEW_TEMPLATE_KEY, "jvm-cli").unwrap();
        storage::set(NEW_NAME_KEY, "demo").unwrap();
        storage::set(NEW_PARENT_KEY, "/work").unwrap();
        storage::set(NEW_NEW_WINDOW_KEY, "true").unwrap();

        let mut plugin = KotlinToolchain::default();
        plugin
            .run_command("create-project", &mock.invocation(), None)
            .unwrap();

        let runs = mock.process_runs();
        assert_eq!(runs.len(), 2);
        assert_eq!(
            runs[1].args,
            vec!["new", "/work/demo", "--from-template", "jvm-cli"]
        );
        assert_eq!(
            mock.opened_projects(),
            vec![("/work/demo".to_string(), true)]
        );
    }

    #[test]
    fn falls_back_to_kotlin_init_on_older_cli() {
        use openidea_plugin::ProcessOutput;
        use openidea_plugin::mock::MockHost;

        let mock =
            MockHost::install().with_capabilities(&["project.read", "process:kotlin", "storage"]);
        mock.on_process(KOTLIN_PROGRAM, |args, _| {
            if args.first().map(String::as_str) == Some("new") {
                return Ok(ProcessOutput {
                    status: Some(0),
                    stdout: "Usage: kotlin [<options>] <command>".into(),
                    stderr: String::new(),
                });
            }
            Ok(ProcessOutput {
                status: Some(0),
                stdout: String::new(),
                stderr: String::new(),
            })
        });
        storage::set(NEW_TEMPLATE_KEY, "ktor").unwrap();
        storage::set(NEW_NAME_KEY, "server").unwrap();
        storage::set(NEW_PARENT_KEY, "/work").unwrap();
        storage::set(NEW_TEMPLATE_ID_KEY, "ktor-server").unwrap();

        let mut plugin = KotlinToolchain::default();
        plugin
            .run_command("create-project", &mock.invocation(), None)
            .unwrap();

        let runs = mock.process_runs();
        assert_eq!(runs.len(), 2);
        assert_eq!(
            runs[1].args,
            vec!["init", "ktor-server", "--target-dir", "/work/server"]
        );
    }

    #[test]
    fn new_project_action_is_hidden_unless_enabled() {
        use openidea_plugin::mock::MockHost;

        let mock = MockHost::install();
        assert!(
            !new_project_visible(),
            "the New Project action must be hidden by default"
        );
        assert_eq!(NEW_PROJECT_CONTEXT_KEY, "newProjectVisible");

        mock.set_setting("showNewProject", "true");
        assert!(new_project_visible());
        sync_new_project_visibility();
    }
}
