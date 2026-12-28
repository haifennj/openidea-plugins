# Handy Export Jar (OpenIDEA)

IntelliJ 插件 `export-jar`（Handy Export Jar 2）的 OpenIDEA 移植版。

## 用法

- 项目树 / 编辑器右键 / 编辑器标签页 / Tools 菜单 → **Export Jar…**
  - 选择输出 jar（默认 `~/Desktop/<项目名>/<项目名>.jar`，会记住上次路径）
  - 勾选：导出 Java/Kotlin 源码、导出 class、包含测试文件、添加目录条目、先编译
  - 点「开始导出」：先跑 Gradle/Maven 编译（可关），再把选中文件和编译产物按包路径打进 jar
- Tools 菜单 → **Export Jar from Local Changes…**：用 Git 待提交（新增/修改）的文件走同一流程

## Jar 内路径规则

- `src/main/java`、`src/main/kotlin`、`src/main/resources`（及 `src/test/...`）下的文件保留相对该源根的路径（即包路径）；测试源需勾选「包含测试文件」
- class 从这些目录查找：Maven `target/classes`、Gradle `build/classes/{java,kotlin}/{main,test}`、IntelliJ `out/production|test/classes`；`Foo.java` 收集 `Foo*.class`（含内部类）
- 其他文件按最近模块根（`pom.xml` / `build.gradle` 祖先）的相对路径
- jar 带 `META-INF/MANIFEST.MF`（`Manifest-Version: 2.5.0`，与原插件一致）

## 与本体的差异（及限制）

- 设置界面是网页对话框；原插件的「模板」功能（按模板快捷导出、动态子菜单）没有移植，只记住上次的输出路径与勾选项
- 编译用项目自己的构建工具子进程（优先 `aws/modules/gradlew`，其次根部 `gradlew`/`mvnw`/`mvn`）。Gradle 会通过 `local.gradle` 反查选中模块对应的工程，只编译这些工程（`:工程名:classes`）；找不到映射时才退回全量 `classes`。超时 15 分钟（可取消勾选「先编译」）
- 单文件上限 16 MiB（插件读写 API 限制）；打包依赖系统 `sh`/`zip`（macOS/Linux，Windows 暂不支持）
- 「Export Jar from Local Changes」需要可选的 `vcs.read` 权限；删除的文件不导出
- 原插件的提交对话框按钮（ExportCommitExecutor）没有对应扩展点，未移植

## 构建

```bash
openidea-plugin build
openidea-plugin link    # 或 设置 › 插件 › 从磁盘安装
```