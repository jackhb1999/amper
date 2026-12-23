Kotlin Toolchain 插件

# 权限与数据处理

这些操作只在用户主动触发时执行，不会在安装后自动运行。

- 本机进程：点击 `Build` / `Run` / `Test` / `Check` / `Show effective settings`，或模块树下的对应命令时，插件会在当前打开的项目根目录调用 Kotlin CLI，并通过 `--module` 或 `--include-module` 传入所选模块。默认调用系统 `kotlin`，需要 `process:kotlin` 权限；开启项目 CLI 开关后调用 `kotlin-project`，需要 `process:kotlin-project` 权限。
- 网络访问：在依赖窗口输入关键词触发防抖检索、切换平台、点击 `Search`，或调用 `Find Dependency` 并传入关键词时，插件会向 `https://api.klibs.io` 发送请求；请求体只包含你输入的搜索关键词和当前平台筛选条件，不包含项目文件内容、模块名称或凭据。页面本身运行在无网络的沙箱中，只通过消息把操作交给插件。需要 `net:api.klibs.io` 权限。
- 新建项目：点击 `Kotlin Toolchain: New Project` 并确认 `Create project` 时，插件调用本机 `kotlin new <绝对路径>` 创建项目；旧版 CLI 没有 `new` 子命令时回退到 `kotlin init`。创建完成后调用 IDE 的打开项目流程。日志写入 Kotlin Toolchain Output 面板。
- 插件骨架：选择 `Toolchain plugin (build-config)` 时，插件使用 `project.write` 在当前项目内写入官方 `build-config` 骨架（`project.yaml`、`app/`、`build-config/`），不会请求任意目录的写权限；因此需要把父目录选在当前项目下。
- 文档链接：向导中的 `User guide`、`Plugin guide`、`KMP settings` 与 `Ktor settings` 按钮只在点击时打开对应网页。
- 其他：模块发现读取当前项目中的 `module.yaml` / `project.yaml`；选中模块、查询条件和搜索结果保存在本地存储；只有点击 `Copy selected` 时才会把依赖坐标写入剪贴板。

安装前请确认允许上述权限。

# Permissions and data

These operations run only when triggered by the user; nothing starts automatically after installation.

- Local process: `Build`, `Run`, `Test`, `Check`, `Show effective settings`, and their module-tree entries invoke a Kotlin CLI in the open project root and pass the selected module with `--module` or `--include-module`. By default they call the system `kotlin` and require `process:kotlin`; with the project CLI switch enabled they call `kotlin-project` and require `process:kotlin-project`.
- Network: debounced typing, platform changes, clicking `Search`, or invoking `Find Dependency` with a query sends the entered text and the selected platform filter to `https://api.klibs.io`. No project files, module names, or credentials are sent. The page runs in an offline sandbox and delegates operations to the plugin by message. Requires `net:api.klibs.io`.
- New projects: choosing `Kotlin Toolchain: New Project` and clicking `Create project` invokes `kotlin new <absolute-path>`; older CLIs without `new` fall back to `kotlin init`. The IDE's normal project-open flow runs after creation, and logs go to the Kotlin Toolchain Output channel.
- Plugin scaffold: selecting `Toolchain plugin (build-config)` writes the official `build-config` skeleton (`project.yaml`, `app/`, `build-config/`) inside the open project with `project.write`; no arbitrary-directory write grant is requested, so the parent directory must be inside the current project.
- Documentation: the wizard's `User guide`, `Plugin guide`, `KMP settings`, and `Ktor settings` buttons open their web pages only when clicked.
- Other: module discovery reads `module.yaml` / `project.yaml` in the open project; the selected module, query, and results are kept in local storage; clicking `Copy selected` writes the dependency coordinate to the clipboard.

# 许可证

本项目及随包附带的 OpenIDEA SDK 组件均使用 Apache License 2.0。完整文本见 `LICENSE`，源码中另存为 `LICENSE-APACHE-2.0`。

# 已完成

- 依赖检索页重设计为现代沙箱页面：输入防抖、结果卡片、详情面板、键盘导航和主题自适应；前端拆分到 `web/`，Rust 侧按 Google Rust 风格指南整理。
- 新增 Kotlin 项目向导：支持 Compose/KMP 平台组合、Ktor、多平台库、JVM 控制台应用与 Toolchain 插件骨架，并在创建后打开项目。
- 库模块单独显示在“库模块”节点，不提供运行命令，工具栏 Run 也会在选中库模块时禁用。
- 模块运行通过 `Kotlin Toolchain: Run` 运行/调试配置在 IDE 运行窗口中执行：日志实时输出，可随时用 Stop 结束进程，运行结束会在插件中提示结果；不再是会阻塞并可被中断的同步命令。
- 设置中可切换系统 Kotlin CLI 与项目自带 Kotlin CLI；项目模式使用独立的 `process:kotlin-project` 授权和 `Kotlin Toolchain: Run (project Kotlin)` 运行配置。
- 插件图标与主工具窗图标改为 Kotlin 主题。
- 非 Kotlin 项目不再自动激活插件。
- 工具栏的构建、运行、测试按钮现在绑定当前选中模块；未选择模块时按钮禁用。
- 模块树和命令树支持展开/折叠，并记住用户的选择；展开、折叠、选中和打开视图后立即刷新。
- 依赖搜索只刷新一次视图，输出批量写入；平台筛选变更后立即刷新表单，文本输入仍保持流畅。
- 依赖搜索选项、结果列表和所选依赖详情现在集中在同一页面；完整详情视图仍可通过 `Details` 打开。

# 项目自带 Kotlin CLI

在插件设置中开启 `Use the project's bundled Kotlin CLI` 后，所有同步命令改用逻辑进程 `process:kotlin-project`，Run 使用 `Kotlin Toolchain: Run (project Kotlin)` 配置。请先在 `Settings > Plugins` 中把该插件的 `process:kotlin-project` 指向项目自带的 `kotlin.bat`（Windows）或 `kotlin`（Unix）可执行文件，使用绝对路径；关闭开关时仍使用系统 `kotlin` 与 `Kotlin Toolchain: Run`。

# 依赖库检索

依赖窗口已改为主题自适应的沙箱页面，不需要外部资源或额外权限：

- 顶部搜索栏包含关键词输入框、竖分隔线、带「支持平台」标签的独立平台下拉与搜索按钮；输入停止 350 ms 后自动检索，按 Enter 立即检索，切换平台即时刷新。窄面板下平台下拉独占一行，不会与输入框挤在一起。
- 页面以 iframe 视口为基准铺满工具窗；左侧结果列表与右侧详情面板填满剩余高度并各自滚动，不再受固定最大高度或窄屏上下分栏限制；状态更新时保留滚动位置，键盘导航会自动把选中项滚动到可见区域。
- 结果卡片展示 group/artifact、版本、描述和平台标签；详情可复制 Maven 坐标或在 klibs.io 中打开。
- 支持 ↑/↓ 键盘导航、加载中指示、错误状态、复制提示、空结果引导、窄屏工具栏换行与 `prefers-reduced-motion`。
- 中英文界面按 IDE 语言自动切换，颜色与控件尺寸跟随 IDE 主题和 Compact Mode。
- 页面逻辑只通过 `openidea.postMessage` / `onMessage` 与插件通信；实际网络请求、Output 日志与剪贴板操作仍由插件代码执行。
- 前端源码位于 `web/dependencies.html`、`web/dependencies.css`、`web/dependencies.js`，由 `include_str!` 内联进沙箱文档（CSP 只允许内联样式与脚本）。页面文档是静态的，状态改由 `host::post_view_message` 投递，因此状态变化不会重建 iframe、也不会打断输入焦点和防抖计时器。
- 输入停止 350 ms 后才发起检索，连续输入只请求一次；Enter、搜索按钮和平台切换立即检索并取消待执行的防抖，重复查询不会重复请求。可运行 `node web/dependencies.test.js` 验证这些行为。

https://klibs.io/

# 工具链接首页
https://kotlin-toolchain.org/latest/

# 新建 Kotlin 项目

新建项目入口默认隐藏。请先在设置中打开 `Kotlin Toolchain > Toolchain > Show the New Kotlin Project action`，然后从 `Tools` 菜单或命令面板运行 `Kotlin Toolchain: New Project`；打开向导后选择模板、填写项目名、项目 ID 与父目录，然后点击 `Create project`。关闭该设置会同时隐藏命令、Tools 菜单项和向导视图。

- `Compose Multiplatform app`：使用 `kotlin new --target-platform` 按 KMP 向导的 Android/iOS/Desktop/Web/Server 组合生成应用。
- `Ktor server (AMPER)`：使用 `kotlin new --from-template=ktor-server`。
- `Kotlin Multiplatform library`：使用 `kotlin new --from-template=kotlin-multiplatform-library`。
- `JVM console application`：使用 `kotlin new --from-template=jvm-cli`。
- `Toolchain plugin (build-config)`：在当前项目内写入官方插件骨架，包含 `jvm/amper-plugin` 插件模块、`plugin.yaml` 任务/生成源码配置，以及启用了该插件的 `app` 模块。父目录必须位于当前项目内；其他模板可以选择任意绝对路径。

安装的是旧版 Kotlin CLI 时，`new` 子命令不可用，向导自动使用 `kotlin init <template-id> --target-dir <path>`；可在 `Fallback template ID` 字段覆盖模板 ID。向导同时提供用户指南、插件指南、[KMP 配置器](https://kmp.jetbrains.com/?android=true&ios=true&iosui=compose&includeTests=true&buildSystem=kotlin)和 [Ktor 生成器](https://start.ktor.io/settings?name=ktor-sample&website=example.com&artifact=com.example.ktor-sample&kotlinVersion=2.5.0&ktorVersion=3.6.3&buildSystem=AMPER&buildSystemArgs.version_catalog=true&engine=NETTY&configurationIn=YAML&addSampleCode=true&plugins=)链接。

工具栏图标取自 OpenIDEA 内置的 IntelliJ New UI 图标集（对应 [IntelliJ Icons](https://intellij-icons.jetbrains.design/)）：`folder-open` (`nodes/folder`)、`plus` (`general/add`)、`toolwindow-documentation`、`plugin` (`nodes/plugin`)、`mobile`、`project-ktor` 和 `arrow-left` (`general/left`)。每个操作都有不同且语义匹配的图标，视图图标也从无效的 `add` 修正为 `plus`。

当前 OpenIDEA 插件 SDK 没有项目生成器贡献点，因此本插件无法向原生 `File → New → Project → Kotlin` 注入模板；等价入口是上述命令与工具窗口向导。

# 代码规范

遵循 [Google Rust Style Guide](https://google.github.io/styleguide/rustguide.html)，并以 `cargo fmt -- --check` 保证格式一致。已落实到源码的规则包括：不使用 glob 导入（除 `mod tests` 内的 `use super::*`）、每条 `use` 只导入一个模块、纯函数标注 `#[must_use]`、用实现 `Display` 的 `DependencyStatus` 枚举代替字符串状态、用命名字段结构体（`ModuleCommand`、`ProjectCommand`、`ProjectTemplate`、`ScaffoldFile`）代替元组表、优先使用借用和模式匹配、避免非通用缩写（`DEPENDENCY_*` 替代 `DEP_*`）、为类型与关键函数补充文档注释。