# AWS File Export (OpenIDEA)

IntelliJ 插件 `AWSFileExportPlugin` 的 OpenIDEA 移植版。

右键 Tools 菜单（或「查找操作」）里的 **一键导出(…)** 命令，会把 AWS release
目录中固定的一组页面/资源打包成 zip，输出到：

```
~/Desktop/<项目名>/<项目名>@<yyyyMMdd_HH><名称>.zip
```

zip 内的目录结构与原插件一致（以 release 目录名开头）。

## 与本体的差异

- release 目录不再通过 IDEA Module 识别，而是按磁盘上的标记文件查找
  （`bin/conf/application-dev.yml`、`bin/conf/server.xml`、`bin/system.xml`）。
- 原插件「一键导出(更多)」子菜单中的条目在 OpenIDEA 里没有对应菜单，
  通过「查找操作」(⌘⇧A) 搜索命令名使用。
- 时间戳使用 UTC（WASM 沙箱拿不到系统时区）。
- 打包依赖系统的 `sh` 和 `zip` 命令，因此安装时需授权 `process:sh`
  （macOS/Linux 可用；Windows 暂不支持）。

## 构建

```bash
openidea-plugin build          # 产出 dist/plugin.wasm 并执行校验
openidea-plugin link           # 链接到本机 OpenIDEA（或设置 › 插件 › 从磁盘安装）
```