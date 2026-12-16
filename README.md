Kotlin Toolchain 插件

# 权限与数据处理

这些操作只在用户主动触发时执行，不会在安装后自动运行。

- 本机进程：点击 `Build` / `Run` / `Test` / `Check` / `Show effective settings`，或模块树下的对应命令时，插件会在当前打开的项目根目录调用 Kotlin CLI，并通过 `--module` 或 `--include-module` 传入所选模块。默认调用系统 `kotlin`，需要 `process:kotlin` 权限；开启项目 CLI 开关后调用 `kotlin-project`，需要 `process:kotlin-project` 权限。
- 网络访问：在依赖窗口点击 `Search`，或调用 `Find Dependency` 并传入关键词时，插件会向 `https://api.klibs.io` 发送请求；请求体只包含你输入的搜索关键词和当前平台筛选条件，不包含项目文件内容、模块名称或凭据。需要 `net:api.klibs.io` 权限。
- 其他：模块发现读取当前项目中的 `module.yaml` / `project.yaml`；选中模块、查询条件和搜索结果保存在本地存储；只有点击 `Copy selected` 时才会把依赖坐标写入剪贴板。

安装前请确认允许上述权限。

# Permissions and data

These operations run only when triggered by the user; nothing starts automatically after installation.

- Local process: `Build`, `Run`, `Test`, `Check`, `Show effective settings`, and their module-tree entries invoke a Kotlin CLI in the open project root and pass the selected module with `--module` or `--include-module`. By default they call the system `kotlin` and require `process:kotlin`; with the project CLI switch enabled they call `kotlin-project` and require `process:kotlin-project`.
- Network: clicking `Search` in the dependency view, or invoking `Find Dependency` with a query, sends the entered text and the selected platform filter to `https://api.klibs.io`. No project files, module names, or credentials are sent. Requires `net:api.klibs.io`.
- Other: module discovery reads `module.yaml` / `project.yaml` in the open project; the selected module, query, and results are kept in local storage; clicking `Copy selected` writes the dependency coordinate to the clipboard.

# 许可证

本项目及随包附带的 OpenIDEA SDK 组件均使用 Apache License 2.0。完整文本见 `LICENSE`，源码中另存为 `LICENSE-APACHE-2.0`。

# 已完成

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
https://klibs.io/

# 工具链接首页
https://kotlin-toolchain.org/latest/


# 代码规范：
https://google.github.io/styleguide/rustguide.html