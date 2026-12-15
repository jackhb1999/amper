Kotlin Toolchain 插件

# 权限与数据处理

这些操作只在用户主动触发时执行，不会在安装后自动运行。

- 本机进程：点击 `Build` / `Run` / `Test` / `Check` / `Show effective settings`，或模块树下的对应命令时，插件会在当前打开的项目根目录调用本机已安装的 `kotlin` CLI，并通过 `--module` 或 `--include-module` 传入所选模块。需要 `process:kotlin` 权限。
- 网络访问：在依赖窗口点击 `Search`，或调用 `Find Dependency` 并传入关键词时，插件会向 `https://api.klibs.io` 发送请求；请求体只包含你输入的搜索关键词和当前平台筛选条件，不包含项目文件内容、模块名称或凭据。需要 `net:api.klibs.io` 权限。
- 其他：模块发现读取当前项目中的 `module.yaml` / `project.yaml`；选中模块、查询条件和搜索结果保存在本地存储；只有点击 `Copy selected` 时才会把依赖坐标写入剪贴板。

安装前请确认允许上述权限。

# Permissions and data

These operations run only when triggered by the user; nothing starts automatically after installation.

- Local process: `Build`, `Run`, `Test`, `Check`, `Show effective settings`, and their module-tree entries invoke the installed `kotlin` CLI in the open project root and pass the selected module with `--module` or `--include-module`. Requires `process:kotlin`.
- Network: clicking `Search` in the dependency view, or invoking `Find Dependency` with a query, sends the entered text and the selected platform filter to `https://api.klibs.io`. No project files, module names, or credentials are sent. Requires `net:api.klibs.io`.
- Other: module discovery reads `module.yaml` / `project.yaml` in the open project; the selected module, query, and results are kept in local storage; clicking `Copy selected` writes the dependency coordinate to the clipboard.

# 许可证

本项目及随包附带的 OpenIDEA SDK 组件均使用 Apache License 2.0。完整文本见 `LICENSE`，源码中另存为 `LICENSE-APACHE-2.0`。

# 已完成

- 非 Kotlin 项目不再自动激活插件。
- 工具栏的构建、运行、测试按钮现在绑定当前选中模块；未选择模块时按钮禁用。
- 模块树和命令树支持展开/折叠，并记住用户的选择；展开、折叠、选中和打开视图后立即刷新。
- 依赖搜索只刷新一次视图，输出批量写入，复制与打开操作不再触发重绘。


# 依赖库检索
https://klibs.io/

# 工具链接首页
https://kotlin-toolchain.org/latest/


# 代码规范：
https://google.github.io/styleguide/rustguide.html