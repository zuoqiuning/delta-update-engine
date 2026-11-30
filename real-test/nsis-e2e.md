# 真实 NSIS 安装目录 → 更新 → 回滚 e2e（手动验收）

`delta-update-e2e` 用真实文件系统与真实 CLI 产物，但**不启动真实 Tauri 窗口、不执行真实 NSIS 安装**。Tauri 用户最常踩的坑是“安装目录形态与 `release --to` 不一致”，这一条只能靠真实 NSIS 安装验收。本文是可照抄的步骤与断言清单；与 [测试计划 §8.3](../docs/testing/test-plan.md) 的真实环境验收互补。

## 为什么必须真实跑一次

- `target/release` ≠ 安装目录：前者有上万个构建产物，后者只有主 exe、`resources/`、`externalBin/`、`uninstall.exe`。
- 清单里的相对路径必须和安装目录**逐字节一致**，否则更新会替换错文件或留下旧 exe。
- `uninstall.exe` 由 NSIS 生成、不在清单里，更新器刻意不动它。

## 前置条件

1. 一个真实 Tauri 2 应用，已按[接入指南](../docs/guides/getting-started.md)接入插件（含 `run_with_delta_update` 入口）。
2. Windows 10+，NSIS  installer（`bundle.targets` 含 `nsis`），`installMode` 定为 `perUser` 或 `perMachine` 之一。
3. 一把测试密钥（`delta-update keygen`）与一个本地发布通道（本地目录 + `delta-update serve`）。

## 步骤

### 1. 生成与安装目录同构的快照

```powershell
delta-update tauri-snapshot --dir client --clean
# 检查输出：client/release/snapshot/ 应只有主 exe + resources/ + externalBin/
# 确认没有 uninstall.exe、没有 .rlib/.d/incremental/
```

安装 NSIS 包到默认位置（`perUser` → `%LOCALAPPDATA%\Programs\<App>`；`perMachine` → `%ProgramFiles%\<App>`），记下实际安装根 `R`。

### 2. 断言快照 == 安装根（除卸载器）

```powershell
# 列出安装根与快照的相对路径，逐项比对（忽略 uninstall.exe）
Get-ChildItem -Recurse -File $R | ForEach-Object { $_.FullName.Substring($R.Length+1) } | Sort > installed.txt
Get-ChildItem -Recurse -File client/release/snapshot | ForEach-Object { $_.FullName.Substring((Resolve-Path client/release/snapshot).Path.Length+1) } | Sort > snapshot.txt
Compare-Object (Get-Content installed.txt | Where-Object { $_ -ne 'uninstall.exe' }) (Get-Content snapshot.txt)
```

不相等就停下来修正 `tauri.conf.json`（resource/externalBin 声明）或快照命令，不要继续。

### 3. 发 v1 → v2

```powershell
delta-update release --config delta-update.release.json --json   # 或完整 CLI 参数
delta-update serve --dir ./channel --port 8123
```

启动已安装应用，等待 `Prepared`，退出触发替换，再次启动后断言：

- 版本显示为 v2；
- `R` 下每个文件哈希与新清单一致：`delta-update doctor --journal-dir <dir> --install-root $R --json` 的 `missing`/`mismatched` 均为空；
- `uninstall.exe` 仍存在且字节未变。

### 4. 回滚分支（崩溃循环）

构造“新版本启动即崩溃”（例如临时让 v2 的 WebView 初始化失败），连续启动 4 次（默认 `crash_loop_threshold=3`，第 4 次 `attempts > 3` 回滚）：

- 第 4 次启动后版本回到 v1，`R` 与旧清单一致；
- `check` 不再自动准备同一坏版本（`skipped_version` 生效）；
- `inspect --journal-dir --json` 的 `history` 含一条 `rolled_back`。

## 记录证据

失败时归档：`inspect --export --redact` 的诊断包、`worker.log` 尾部、两次快照/安装根路径比对。不要直接改代码猜测原因。
