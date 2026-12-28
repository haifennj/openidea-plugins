# Export to Local (OpenIDEA)

IntelliJ 插件 `export2Local-Optimized` 的 OpenIDEA 移植版。

在项目树里选中文件/文件夹 → 右键 **Export to Local**，在对话框里选择导出目录，
按需勾选「Java 源码」「class」，即可导出为 Maven 项目结构：

- `<模块>/src/main/java/…` ← `src/main/java` 下的选中内容
- `<模块>/src/main/resources/…` ← `src/main/resources` 下的选中内容
- `<模块>/target/classes/…` ← 对应的 class（`.java` 文件导出其同名 `Foo*.class`，含内部类；未编译时会提示）
- 其他文件按模块内相对路径原样复制

默认导出目录：`~/Desktop/<项目名>/<项目名>@<yyyyMMdd_HH>`，可改选任意目录。

## 与本体的差异

- IDEA 的 Module 概念改为按路径推断：优先 `src/main/java`、`src/main/resources`
  标记，否则向上找最近的 `pom.xml` / `build.gradle`，再否则用项目根。
- 拷贝通过系统 `sh` + `cp` 完成（所以能复制被 .gitignore 忽略的 `target/classes`，
  也能写任意目标目录），安装时需授权 `process:sh`（macOS/Linux；Windows 暂不支持）。
- 时间戳使用 UTC。

## 构建

```bash
openidea-plugin build          # 产出 dist/plugin.wasm 并执行校验
openidea-plugin link           # 链接到本机 OpenIDEA（或设置 › 插件 › 从磁盘安装）
```