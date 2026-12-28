# AWS 7 Developer (OpenIDEA)

IntelliJ 插件 `AWS7DeveloperPlugin` 的 OpenIDEA 移植版。项目树右键菜单：

- **Write to 'local.gradle'** —— 为选中的应用目录（`apps/<app>`，需含 `manifest.xml`）生成：
  ```
  // <app>
  include('<app>')
  project(':<app>').projectDir = new File(settingsDir,'../../apps/<app>')
  ```
  写入 `local.gradle`；如果这段代码已存在则删除（原插件的“Remove from 'local.gradle'”切换行为）。
- **Link App** —— 在 release 目录中创建/删除符号链接：
  `release/apps/install/<app>` → 应用目录；若存在 `<app>/web/<app>`，同时链接到 `webserver/webapps/portal/apps/<app>`。
  已存在（链接或真实文件）时执行删除，与原插件一致。
- **Copy to Desktop** —— 复制选中项（项目树选中或编辑器右键的当前文件）到 `~/Desktop/<OpenIDEA 项目名>/`。
- **Run Gradle Task…** —— 输入任务名（默认 `build`），在终端标签页里运行项目 `gradlew`（无 wrapper 时用 `gradle`），自动定位最近的 Gradle 子项目。

## 与本体的差异

- 动态子菜单（按目录列出所有 Gradle 任务）无法实现——现在的菜单模型是静态命令，所以改为输入任务名；任务列表可以用 `./gradlew tasks` 查看。
- release 目录按标记文件（`bin/conf/application-dev.yml` 等）在磁盘上识别，不再依赖 IDEA Module。
- 符号链接/删除用到 `ln`、`rm`，复制和 Gradle 用到 `sh`/`cp`，安装时需授权 `process:sh`（macOS/Linux；Windows 暂不支持）。
- 多选时逐个应用处理；原插件多选时隐藏菜单。

## 构建

```bash
openidea-plugin build
openidea-plugin link    # 或 设置 › 插件 › 从磁盘安装
```