# Changelog

本项目遵循 [SemVer](https://semver.org/)。发布前必须同步更新本文件。

## [1.3.0] - 2026-12-01

接入体验改进（基于真实接入反馈）：

- **新增 `delta-update keygen`**：CLI 内置 minisign 密钥对生成（`--out/--name/--password-env`），强制非空密码并在写盘前自检，彻底去掉 Windows 上手工安装 minisign、交互输密码、`-W` 密钥读不了这一步。输出可直接粘贴的公钥与 key id，支持 `--json`。
- **新增 `delta-update tauri-snapshot`**：读取 `tauri.conf.json` 的 `bundle.mainBinaryName/resources/externalBin`，从 `target/release` 生成与安装目录同构的发布快照，解决“`--to` 误指 `target/release`”导致清单路径与安装目录不一致的问题。支持文件/目录资源、glob、目标三元组后缀的 sidecar；明确 `uninstall.exe` 是 NSIS 产物、不在清单管理范围。
- **endpoint 防呆**：`doctor --check-config` 默认对 `your-bucket`/`changeme` 等占位 endpoint 返回非零（`--allow-placeholder` 仅供本地脚手架测试）；新增 `delta-update config set --endpoint` 原子改写并保持 `.bak`。
- **发布配置与摘要**：`release --config <file>` 从 snake_case JSON 读全部参数（命令行显式 flag 优先），`release --json` 输出机器可读摘要，缓解 Windows shell 拼接引号问题。
- **状态可观测性**：`status`/事件 payload 新增 `last_error`（离开 `Failed` 后仍保留，成功的 `check` 清除），前端 `describeUpdate` 新增 `errorIsTransient`（网络/超时静默重试 vs 配置/签名提示用户）与 `progressPercent`（自动处理 `total=0`）。均为新增可选字段，协议保持兼容。
- **修复多基线审计缺口**：`audit_release()` 现遍历每个 `FileEntry.deltas[]` 并 HEAD 校验对象，`release --pipeline` 审计与 `promote --verify` 不再漏检额外基线补丁缺失。
- **发布端基线上限校验**：`manifest::build()` 拒绝每文件超过 16 个基线或重复 `from_version`，避免生成客户端 `parse_manifest` 会拒绝的清单。
- **Range 回退可见性**：服务端不支持 Range 或对象过小时从静默 `debug` 改为 `warn`，慢速单流下载可解释。
- **文档纠偏**：明确“应用只需插件、`delta-update-engine` 是传递依赖”、npm 与 Rust 版本对齐、`--to` 语义、多窗口 capability 按 label 收窄、monorepo `--dir`、设置页展示 `last_error`；修正 `modules.md` 中“注册表路径定位/阈值默认 2”两处与实现不符的表述（实现为 exe 权威定位、阈值 3）。
- **分发与验收**：release 工作流新增预编译 Windows x64 CLI 二进制作为 Release 资产；`real-test/nsis-e2e.md` 给出真实安装目录 → 更新 → 回滚的手动验收步骤。

## [1.2.0] - 2026-11-21

- **状态快照携带 `target_version` / `skipped_version`**：`status` 与 `delta-update://state` 现在总是带上最近一次检查找到的可用版本，以及被 `skip_version`/回滚记录的版本。窗口在检查之后才打开时，可以直接渲染“有 v2.1.0 可用”，不必再跑一次 `check`。`target_version` 总是输出（`null` 表示检查过但没有更新，旧插件缺少该键），`skipped_version` 无值则省略；旧前端不受影响，`types_contract` 已覆盖。
- **`describeUpdate` 增加 `canSkip`**：只有存在可用版本且状态为 `Idle`/`Cancelled`/`Failed` 时为 `true`，与 `skip_version` 拒绝 `UpdateRequired`、`Prepared` 的规则一致，UI 不必再各自拼条件。
- **`init` / `migrate` 支持 `--json`**：stdout 只输出一个 JSON 对象（配置、写入了什么、从现有配置复用了哪些字段、capability 警告），人类说明全部不再输出，警告改走 stderr。CI 与 Agent 不必再解析分步中文说明，也不会因为 `--write` 与否而拿到不同结构。
- **`clear_skipped_version` 立即刷新窗口**：清除标记后插件重新推送当前状态，已打开窗口马上撤销“已跳过”提示，不必等下一次 `check` 或轮询 `status`（配合新增的 `skipped_version` 字段）。
- **`canPrepare` 尊重 `retryable`**：`Failed` 状态下只有 `error.retryable` 为真才给出“重试/准备”按钮；签名不匹配、清单 schema 过新、配置错误这类不可重试失败不再显示一个必然再次失败的按钮。
- **提供 `plugins.delta-update` 的 JSON Schema**：新增 [config.schema.json](docs/reference/config.schema.json)，复制到 `src-tauri/` 后在配置对象里写一行 `"$schema": "./delta-update.schema.json"` 即可获得编辑器补全与默认值提示。`$schema` 不再被当作未知字段告警；`config_schema` 测试锁定字段集合、默认值与必填项，字段增删不会让 schema 静默漂移。
- **配置文档默认值纠偏**：`crash_loop_threshold` 的默认值在协议文档里仍写作 `2`（代码与其余文档早就是 `3`），已统一为 `3`，并补上遗漏的 `exit_grace_period_secs` 与 `signing_headers` 两个字段。
- **API 参考里的配置结构纠偏**：`api-plugin.md` 把 `auto_apply` / `auto_confirm` 写成默认 `true`，并漏掉 `check_interval_secs`、`proxy`、`headers`、`signing_headers`；现已与 `Config` 完全一致，并注明以 JSON Schema 为准。
- **`describeUpdate` 增加 `canCheck`**：非忙碌状态（含 `Idle`/`Committed`/`RolledBack`）为 `true`，`Checking`/`Downloading`/`Preparing`/`Committing`/`RollingBack` 为 `false`；“检查更新”按钮不再需要在业务代码里判断状态字符串。
- **`canPrepare` 只对真实可安装的版本为真**：`target_version` 为 `null`（检查过、没有更新）时，即使处于 `Idle` 也不会显示“准备更新”；`Cancelled` 改为 `true`，用户取消后可以再次调用 `prepare()` 继续下载（暂存文件与断点续传仍然有效）。旧插件不返回 `target_version` 时按缺失处理，行为不变。
- **接入示例统一用派生标志**：`getting-started` 的 React 示例改用 `isReady`，不再自己比较 `state.state === 'Prepared'`，与“不要散落字符串比较”的建议一致。
- **后台检查失败不再把界面打成 `Failed`**：`auto_check` 与定时检查失败时保持原稳定状态并写日志，离线启动不会出现错误横幅；手动 `check()` 仍返回错误并发布 `Failed`。`canCheck`/`canPrepare` 的语义因此更适合“后台静默、手动可见”的交互。
- **`skipped_version` 改为进程内缓存**：启动时读一次 journal，`skip_version` / `clear_skipped_version` / 每次 `check` 后更新，不再在每次进度事件里读磁盘。
- **接入即得编辑器补全**：`init --write` / `--merge-config` 与 `migrate --write` 现在会自动写入 `src-tauri/delta-update.schema.json` 并在配置里加 `$schema`，无需手工复制；`--json` 信封新增 `schema_written` / `schema_path`。schema 以 `assets/config.schema.json` 内嵌进 CLI，`schema_sync` 测试保证它与文档版本字节一致。
- **CI 模板支持多基线**：`examples/ci/` 的 GitHub Actions 与 GitLab CI 模板加上 `--baseline` 示例与注意事项，`ci-release.md` 新增"保留最近两三个产物"的接入小节与检查项。
- **`promote`：canary → stable 不再重打包**：新增 `delta-update promote --version <V> --channel stable`，只改写清单的 `channel` 并重签，补丁与对象保持不变；`--verify` 在切换前 HEAD 校验全部对象（含多基线补丁），缺对象时拒绝提升；多签名发布要求传入与 `signing_key_ids` 一致的 `--additional-signing-key`。`--json` 输出 `{v, tool, version, from_channel, channel, manifest_bytes, signatures, dry_run}`。
- **多基线升级**：`release` 新增可重复的 `--baseline VERSION=DIR`（需同时提供 `--from`），为每个旧版本生成补丁并写入清单 `deltas`（每文件最多 16 项）。客户端按自身运行版本精确匹配补丁，没有匹配项直接下载全量；跳版本升级不再必然退化成整文件下载。`delta_key`/`delta_size`/`strategy` 继续描述主基线，旧客户端行为不变，schema 无需升级。`verify` / `inspect --from-release` / `doctor` 会校验全部基线对象，`--pipeline` 报告的 `baselines` 为每个基线给出补丁数、体积与**客户端节省字节**，便于判断是否值得继续维护某个旧基线。清单接近 8 MiB 客户端上限时会警告，超限时报错并提示减少基线或使用 `.deltaignore`。

## [1.1.0] - 2026-11-20

本次是候选版之后的第一个稳定版。升级前请阅读：

- **向后兼容**：清单 schema 不变；`check` 新增的 `skipped_version`、诊断包新增的 `history` 都是可选字段，旧客户端与旧 payload 不受影响。
- **权限**：`init` 默认写入 `delta-update:manage-confirm`（`manage` + `confirm_healthy`）；已有接入可继续使用 `default` / `manage`，无需改动。
- **建议顺序**：先升级宿主（插件 + 前端 SDK），再启用多签名/信封；多签名由发布端 `--additional-signing-key` 开启，旧客户端仍读主签名。
- **npm**：`tauri-plugin-delta-update-api@1.1.0` 是稳定版，`latest` 指向它；预发布版本仍走 `next`。
- **版本号统一为 1.1.0**：workspace crate、npm 包、path 依赖与文档示例同步升级；发布工作流的版本校验与 `cargo xtask version-sync` 覆盖同一来源。
- **`migrate --write` 的依赖行不再硬编码版本**：生成的迁移指南从 crate 版本取值，并有测试锁定；此前会一直提示 `1.0.0-rc.4`，发布 1.1.0 后会把用户带到旧版本。
- **按目录规范拆分超标文件**：`pipeline/mod.rs` 2680→27 行（命令实现回到 `commands/*`，阶段与共享 helper 进 `pipeline/{audit,keys,sbom,self_test}.rs`）；`engine.rs` 1216→726（`engine/{scan,commit}.rs`）；`fetch/http.rs` 1158→796（`http/{ranged,support}.rs`）；`staging/prepare.rs` 923→661（`prepare/{download,progress}.rs`）。对外路径通过 `pipeline` 的 re-export 保持不变，`cargo xtask ci` 全绿。
- **文档按 600 行规则拆为索引 + 分册**：`api.md`（引擎/错误/插件/CLI）、`protocol.md`（数据/运行时/配置）、`release.md`（流程/检查/打包）、`getting-started.md`（接入/后续/参考）各自保留原路径作为索引，现有链接与 `docs/README.md` 已同步；`docs/reviews/` 明确为只追加、不拆分的历史快照。
- **目录规范对齐真实布局**：`directory-structure.md` 补上 `diagnostics.rs`/`history.rs`/`worker_log.rs`、`engine/*`、`http/*`、`prepare/*`、`commands/doctor/*`、`publisher/s3*`、插件权限集与全部测试文件；明确 `tests/` 与生成权限目录不受 12 文件上限约束，`error.rs` 这类穷尽映射表可超过 800 行。
- **根目录清理**：删除 `ci3.log` 与 `publish-dryrun.log`；`导出源码.bat` / `项目完整源码.md` 标记为已被 `.gitignore` 忽略的本地工具产物，不进入仓库。
- **`doctor --check-config` 抓出权限标识拼写错误**：解析 `src-tauri/capabilities/*.json` 时，除坏 JSON 外，任何未知的 `delta-update:*` 标识（如 `manage-confrim`）都会让检查失败。Tauri 运行时本来就会拒绝这类标识，但表现为启动失败；现在在 CI/本地就能定位到具体文件与字符串。合法的集合、`allow-<command>`、`deny-<command>` 与 `*` 均被接受（有正反用例），并有一条测试直接枚举插件的 `permissions/` 目录，新增命令时不会让 doctor 误报。
- **`key-info` / `verify-key` 支持 `--json`**：分别输出 `{v,tool,public_key,key_id}` 与 `{v,tool,matches,public_key}`，脚本/Agent 不必再解析 `public key:` / `key id:` / `key pair matches` 这类人类文案；`verify-key` 不匹配时仍打印 JSON 并以退出码 `1` 结束。`key_id` 固定大写十六进制。cli-contract 新增 §2.9 说明。
- **迁移与示例文档的事实修正**：`migrating-from-updater` 的 npm 包名从不存在 `@delta-update/plugin-api` 改为真实的 `tauri-plugin-delta-update-api`，并补上 `skipVersion`/`clearSkippedVersion`/`getUpdateHistory` 的定位；`minimal-tauri-app` 的本地联调改用 `delta-update serve`，不再要求安装 Python。
- **启动时打印一行“解析后的配置”**：`build_engine` 成功后输出 `delta update configured`，含 `origin`（仅 scheme + host + port）、`channel`、`current_version`、`install_root`、`journal_root` 与三个 `auto_*` 开关。排查“为什么没更新”先看这一行，即可区分配置未生效与检查失败；预签名参数、查询串与路径前缀不会进日志（有单测锁定脱敏规则）。
- **`inspect --bundle` 也能看到更新史**：直接消费诊断包里的 `history`，人类输出多一行 `recent updates: v2.1.0 rolled_back (crash loop), v2.0.0 ok`，`--json` 给出新→旧 5 条。旧版插件导出的包没有该字段时保持空数组，其余输出不变——支持同学拿到用户上传的单个 JSON 就能同时看到文件对照与更新结果。
- **`inspect --journal-dir` 直接回答“上次更新成功了吗”**：人类输出新增「最近更新」三行（版本、结果、原因、相对时间），`--json` 增加 `history`（最近 10 条终态）。此前只有 `--export` 诊断包带历史，排查现场还得再跑一条命令；现在同一条命令的状态、worker 事件、更新史放在一起。`types_contract` 同步校验 `UpdateRecord` 的字段与 `completed`/`rolled_back`/`failed` 字面量，历史记录的手写 TS 类型不会再悄悄漂移。
- **诊断包自带更新史**：`inspect --export` 与 `export_diagnostics` 写出的单文件 JSON 新增 `history`（最近 20 条终态：completed / rolled_back / failed 及原因、错误码），附到工单即可回答“之前几次更新是否成功”，不必让用户再执行 `get_update_history`。troubleshooting 的 journal 目录清单也补上了一直遗漏的 `update_history.jsonl`。
- **权限文档与默认集合对齐**：`getting-started` §3.3 的 capability 示例、`architecture`/`security`/`protocol`/`test-plan` 与迁移示例统一写实际的默认集合 `delta-update:manage-confirm`；同时修正 `manage` 的命令清单（漏了 `get_update_history`）和 `security.md` 的“10 个命令”计数。此前读者会以为 `init` 写入的是 `default`，或以为 `manage` 少一个命令。
- **`describeUpdate` 增加 `canCancel`**：只有 `Downloading` / `Preparing` 为 `true`，与 `cancel_prepare` 真正能停止的阶段一致。此前 UI 用 `isBusy` 控制“取消”按钮时，会在 `Checking`/`Committing`/`RollingBack` 显示一个点了也没效果的按钮；现在所有框架共享同一条规则。
- **SDK 的“稍后提醒”闭环**：`UpdateController` 与 `useUpdater()` 新增 `clearSkip`（对应 `clear_skipped_version`），配合 `check()` 新返回的 `skipped_version`，示例里可以用 `available` / `skipped_version` 两个分支决定“现在更新 / 仍然更新”，不必在业务代码里自己记录跳过状态。npm 包 README 补上这段流程。
- **`check` 结果暴露被跳过的版本**：`CheckOutcome`/`CheckResult`/TS `CheckResult` 新增 `skipped_version`（旧 payload 缺失时为 `null`）。用户调用 `skip_version` 后，`check` 仍返回 `available: false`，但同时给出被跳过的版本号，UI 可以显示“已跳过 2.0.0 · 仍要更新”并调用 `clearSkippedVersion()`，不必把“已是最新”和“用户跳过”混为一谈。`types_contract` 新增 `CheckResult` 字段集合校验，手写的两份定义不会静默分叉。
- **健康确认只有一份实现**：命令 `confirm_healthy` 与 Rust facade 共用 `commands::acknowledge_health`，避免两条路径在重置计数、清理 Journal、回到 `Idle` 的细节上分叉。
- **发布包内容检查覆盖 `manage-confirm`**：`release.yml` 在 publish 前用 `cargo package --list` 断言插件包包含 `permissions/manage-confirm.toml`，默认权限集不会因漏打包在用户侧退化。
- **文档版本号门禁扩展**：`xtask contract-check` 现在同时校验根 `README.md` 的 `cargo add tauri-plugin-delta-update@{version}` 与 `troubleshooting.md` 的 `version = "{version}"`，三处接入示例不会再各自漂移。
- **接入文档事实纠偏**：`getting-started` 与 `migrate` 生成指南中的 crate 版本改为真实的 `1.0.0-rc.4`（此前为无效的 `0.1`）；架构/模块/协议/API 文档统一为 10 个命令、默认阈值 3（第四次启动回滚）、`blobs/<sha256>` 全量键；删除 `CommitJournal` 幻影结构，改为真实的 `Journal` + `journal::plan::build`；`xtask contract-check` 新增“文档版本号必须等于 workspace 版本”的断言。
- **默认权限与健康确认的闭环说明**：`init` 与接入指南明确二选一——前端调用 `confirm_healthy` 用默认的 `manage-confirm` 权限集；保持 `manage` 则设置 `auto_confirm: true` 或改用 Rust facade。示例不再用固定 3 秒延时确认，改为“应用初始化完成后调用”的 `confirmWhenReady()`。
- **预签名服务加固**：`HttpSigningService` 对响应体施加 64 KiB 上限并在 JSON 解析前检查；新增 `signing_headers` 配置（只发给预签名服务，不会把清单鉴权头泄露给第三方主机），`doctor --check-config` 同步校验 header 名称与值。
- **路径链接防护**：journal 重放对目标路径的每个已存在段检查符号链接/junction/reparse point，拒绝经链接逃逸出安装根；新增 Windows junction 拒绝用例。`security.md` 与 `permission-model.md` 同步为已实现的防线。
- **健康确认计数竞态**：`confirm_healthy` 在存在 `commit.journal` 时持有更新锁再重置计数，避免与 worker 的启动计数互相覆盖；无待处理提交时仍保持无锁，长 prepare 不会阻塞确认。
- **`check` 扫描并行哈希**：`scan_local` 仍串行遍历目录（保持错误确定性），但把文件哈希放到有界 rayon 池（`min(CPU, 8)`），并严格复用 `size + mtime` 缓存；大安装的首次 `check` 随核心数加速，缓存命中时行为不变。
- **`prepare` 并行校验未变化文件**：`verify_unchanged_files` 改为 rayon 并行哈希（线程数取 `min(CPU, 8)`），每文件仍独立计算与比对，不引入任何缓存或信任假设；大安装的 `prepare` 前置校验随核心数线性加速，`Progress::Scanning` 的频率不变（每 50 个一次）。
- **`..` 诊断精确化**：`journal/verify.rs` 的 `install_root` 比较与 `apply/applier.rs` 的 `journal_root` 比较遇到未解析的 `..` 时，直接报 `install_root/journal_root contains '..'`，不再退化成"不一致"的模糊提示；判断下沉为 `path::has_parent_component`，与 `validate_scope` 共用。
- **跨卷回退确定性 e2e**：新增 `cross_volume_forced`。用 `FaultyFs` 对放置 `App.exe` 的那次 rename 注入一次 `CrossesDevices`，验证 copy + fsync + 原子 rename 回退；`FaultyFs::fired()` 让用例能断言故障确实命中，避免在单卷机器上"看似通过但什么都没测"。为此新增 `apply_commit_verified_with_fs`，e2e 走的仍是生产验签序列。
- **故障注入断言补齐**：`committer_fault_injection` 的三处注入都断言 `FaultyFs::fired()`（含 `corrupt_on_rename`），`fetch_fault_injection` 的中断用例与 `presign_refresh` 的过期签名用例断言 `MockServer::faults_served()`。这类用例一旦目标路径写错，就会从"测了回退"退化成"什么都没测"。
- **`doctor --simulate-failure patch --reason`**：新增 `source-mismatch`（默认）/`format`/`target-hash`/`memory` 四个分支，分别产出 `E_PATCH_SOURCE_MISMATCH`、`E_PATCH_FORMAT_MISMATCH`、`E_PATCH_TARGET_HASH_MISMATCH`、`E_PATCH_MEMORY_BUDGET`，信封增加 `reason` 字段。四个分支分别走 `apply_patch` 的源哈希检查、容器头检查、内存预算，以及复用 plan 时的 `verify_plan`，不是手写 payload。
- **接入漏接检测**：`run_applier_from_context` 会记录入口已被调用；插件 `setup` 若发现"配置存在但入口未调用"，debug 构建直接 panic 并给出正确写法，release 构建以同一条消息禁用更新。这是最隐蔽的接入失败模式——漏接后更新能准备成功，但重启进 worker 的那一步永远不会执行。
- **安装形态交叉校验**：`doctor --check-config` 读取 `bundle.windows.nsis.installMode`，当 `perMachine` / `both` 搭配 `auto_apply: true` 时给出警告（提权会出现在用户未预期的时刻），JSON 信封增加 `install_mode` 与 `warnings`。
- **`init` 最后一公里**：缺少 `--public-key` 时直接给出三步命令（`minisign -G` → `key-info` → 重跑 `init`）；接入步骤打印可直接粘贴的 `main.rs` 片段。
- **编译期公钥 pin（`pinned-keys` feature）**：启用后信任根变为 `signing_public_keys ∩ DELTA_UPDATE_PINNED_PUBLIC_KEYS`，交集为空时 GUI 与 worker 都拒绝启动并给出明确错误。per-user 安装的配置目录可写，这是把"配置正确才安全"变成"编译期确定才安全"的分水岭；未启用 feature 时行为与之前完全一致。
- **发布侧签名自验**：`sign_manifest` 写完签名后立即用同一把密钥派生的公钥验签，签名与公钥不匹配时中止发布，避免发布出客户端必然拒绝的版本。
- **前端参数来源契约**：新增 `param_provenance_contract`，静态断言所有 Tauri 命令只接收 `AppHandle` / `State` / 受限的 `limit`，写入目标、信任公钥、版本号不能来自前端。
- **`update.lock` 携带持有者信息**：持锁期间写入 `{pid, started_at_unix, boot_id}`，正常释放时截断。因此"文件里还有内容"精确表示上一个进程在更新中被杀，回收锁时以 `cleared an update lock left by a process...` 记录 pid、间隔与是否跨启动；`update.lock` 本身仍由 OS 释放，不会阻塞下一次启动。
- **replay 重校验 staged 源**：新增 `tampered_staged_source_blocks_replay`，证明 `begin_commit` 之后被改写的暂存文件会在重放阶段（而不是只在原进程的提交前检查）被拒绝。
- **协议治理入口**：新增 [RFC 流程与索引](docs/rfcs/README.md)，多签名与密钥轮换作为首个 RFC（Draft，目标 1.1.0）落地；`CONTRIBUTING.md` 写明 rc 只收修复、公开 API 新增进 minor、契约测试先行，PR 模板补对应勾选项。
- **发布流水线平台解耦**：`release.yml` 的 publish 改到 `ubuntu-latest`（crate 本身是 Windows-only，用 `--no-verify` 发布，Windows 的 verify job 已完成构建与测试）；npm 步骤同步改为 bash。
- **平台矩阵前置**：README 首屏与插件 crate 文档首段明确 Windows 10+ 桌面、三种安装形态与不支持项；`per-machine-install.md` 补 NSIS `perMachine` 最小配置与 UAC 路径示例。
- **错误码与建议同表**：`EngineError` 文档说明 `code`/`action`/`user_action` 是三张穷尽匹配表，新增变体不补建议就无法编译；补测试覆盖每个变体至少有非空错误码与用户建议。
- **pinned-keys 的轮换与信任边界说明**：交集为空时的启动错误直接给出轮换顺序（先发布 pinned 含新公钥的客户端，再切服务端密钥）；`security.md` 增加“安装形态 × 信任根”矩阵，说明信任根是编译期内嵌配置、pinned-keys 防的是构建期配置被改而非二进制替换；`versioning.md` §5 同步轮换时序。
- **锁与契约的收尾**：`UpdateLock::drop` 在 panic 展开时同样截断元数据（新增用例证明），`write_info` 失败也会清空文件；参数来源契约的扫描器改为“解析失败即报错”，并补“带路径的命令必须被扫出”等正反用例；发布流水线在 publish 前用 `cargo package --list` 断言三个 crate 的包内容包含 `Cargo.toml`/`src/lib.rs`（插件另含 `permissions/default.toml`），弥补 `--no-verify` 跳过的打包检查。
- **`check` 对发布窗口重试**：`latest.json` 与 `latest.json.minisig` 是两个对象，发布瞬间会读到不匹配的一对。`check` 现在重拉两次（200ms / 600ms）再判定；耗尽后仍返回原签名错误码与 `retryable = false`，只在消息里标注“发布可能正在进行”。把窗口误判成瞬时错误会让真实篡改看起来像运维。
- **发布顺序收紧**：`publish_manifests` 改为 version manifest 先写，`latest` 签名与 `latest` manifest 紧挨着写 —— 版本化清单的中间态是“清单无签名”（错误清晰），`latest` 的不匹配窗口缩到最小。
- **发布报告改为净传输量**：`release --pipeline` 报告新增 `release_kind`（`initial` / `incremental` / `rollback`），并把指标拆成 `client`（`full_download_bytes`、`net_savings_bytes`）与 `publish`（`uploaded_full_bytes` / `uploaded_delta_bytes` / `reused_full_bytes` / `reused_full_blobs`）两个子对象。`patched_full` 只统计实际走 delta 的文件，回退 full 的 Modified 文件不计入；`changed_bytes` 只作全量基数。
- **RFC 0001 推进为 Accepted**：动机改为“轮换窗口”，补 S7 的真实不匹配窗口分析（`publish_manifests` 当前的 PUT 顺序与客户端不重试的事实）、单对象信封（方案 A，新键避免 flag day）、客户端重试（方案 B，1.0.x 兜底）与双键发布语义（写入顺序、旧键失败不回滚信封、旧键退役条件）；测试计划按 `Detached` / `Envelope` 分组并标注 1.0.1 / 1.1.0 目标版本。
- **发布端内存估算改为逐文件槽位**：峰值按“最大的 `jobs` 个补丁输入之和 × 6”计算，不再用 `jobs × patch_max_file_size`；不可压缩扩展名与超过上限的文件不会进入 qbsdiff，也不计入。`--dry-run` 额外打印前 10 个最大输入，便于直接调 `--jobs` / `--patch-max-file-size`。
- **`init --write` 校验 capability 覆盖**：写出 `capabilities/delta-update.json` 后检查它是否真的授予 `delta-update:*`、是否覆盖 `tauri.conf.json` 里的所有窗口；缺权限或漏窗口时打印要改的文件与确切数组项，避免运行时只看到“command not allowed”。
- **依赖自动升级**：新增 `.github/dependabot.yml`，覆盖 cargo、npm 与 GitHub Actions。
- **多签名（RFC 0001 Detached 部分）**：发布侧新增可重复的 `--additional-signing-key`，为每把附加私钥写 `manifests/<version>.json.minisig.<key_id>` 与 `latest.json.minisig.<key_id>`，并把 key id 写入清单 `signing_key_ids`；客户端在主签名失败时按声明依次尝试，任一通过即接受。主签名仍是旧客户端的唯一入口，未声明附加签名时行为与之前完全一致。`Fetcher::fetch_attachment` 带默认实现，外部 fetcher 无需改动。
- **单对象信封（RFC 0001 方案 A）**：`release` 与 `rollback` 额外写 `manifests/latest.envelope.json`，把清单文本与主签名放进同一个对象，新客户端优先读取，彻底消除“清单与签名来自不同版本”的窗口；信封存在但验签失败直接拒绝，不回退旧路径，信封缺失（404）才回退 `latest.json` + `.minisig`。旧客户端不认识该文件，行为不变。
- **扫描与补丁共享 `--jobs`**：哈希扫描改为在固定大小线程池里并行（walk 仍串行以保持大小写冲突错误的确定性），`--jobs` 同时控制扫描与补丁生成，避免两个阶段各自按核数开池。
- **`inspect --bundle` 交叉检查**：新增 `journal_only`，列出“journal 触碰过但签名清单没有”的路径（排除被删除的文件）；正常 bundle 为空，非空说明 bundle 混了版本或 journal 被篡改。未变化文件“清单有、journal 无”不列为异常。
- **bench 分级门禁**：`bench-check` 按操作类型使用阈值——`scan_tree` / `patch_header` / `hash_tree` 为 5%，其余 I/O 类保持 10%；`bench.yml` 显式传入两个阈值，输出也按实际阈值报告。
- **worker 启动记录安装形态**：`apply_started` / `recovery_started` 事件新增 `form=per-machine|per-user|portable`，由可执行文件位置推断；只用于诊断，不改变任何行为。
- **子进程崩溃矩阵**：引擎新增 `fault-injection` feature（仅 testkit 启用），worker 在“应用某个 op 之前/之后”按 `DELTA_UPDATE_CRASH_AT` abort；测试对两个阶段各跑一次，断言下一次启动重放到同一棵树、无残留文件。生产二进制不含该钩子。
- **journal 重放属性测试**：随机内容 + 任意中断点（`0..=ops`）下，先重放前缀再重放完整 journal 的最终树与直接完整重放一致，且第二次重放不改变任何文件哈希；覆盖 `Backup` / `Place` / `Trash` / `RemoveTrash` 的组合，而不只是固定用例。
- **`worker.log` 结构化为 `event=` 行**：每条记录改为 `event=<name> ts=<unix 秒> key=value ...`（值含空格/引号时才加双引号，`worker_log::parse` 可还原），时间戳用于与 Windows 事件日志、杀毒软件隔离记录对齐；`inspect --bundle` 优先按该格式读取回退证据，并继续兼容旧版纯文本行。日志仍是一行一条，异常消息里的换行仍会被压平。
- **`migrate` 给出前端 API 对照**：迁移指南新增第 5 节，把官方 `check()` / `downloadAndInstall` / `relaunch` / `onUpdaterEvent` 映射到 `check()` / `prepare()` / `restartToApply()` / `listen(STATE_EVENT)`，并附一段可直接粘贴的 `createUpdateController()` 片段；`--write` 写出的文件与 stdout 仍来自同一个字符串，另有测试锁住这两者不会漏行。
- **运行期信任根 `set_trusted_keys`**：宿主可在 `main` 开头用 `TrustMode::Intersect` 把进程信任根收窄为“内嵌配置 ∩ 宿主集合”（交集为空即拒绝启动），或用 `TrustMode::PinnedOnly` 显式接管信任根。两者都作用于同一处解析，所以 GUI 与替换 worker 不会拿到两个不同的信任集合；信任根一旦解析即冻结，第二次调用或在 builder 之后调用都返回 `E_CONFIG_INVALID`，而不是只改到一半。构建期 `pinned-keys` 与它仍按先后顺序叠加，收窄只会更窄。
- **文档进入 CI 门禁**：`cargo xtask ci` 新增 `RUSTDOCFLAGS=-D warnings cargo doc`，公开文档里的私有项 intra-doc 链接不再能悄悄失效；顺手修掉 `worker_log::parse` 与 `rollback` 的两处断链。
- **e2e 改测信封主路径**：模拟发布同时提供 `latest.envelope.json`（清单与签名在同一对象里），`delta_update` 断言“已是最新时只下载一个对象”；此前夹具只发布清单 + 签名，等于一直在测回退路径。旧客户端的回退行为由 `envelope_contract` 覆盖。
- **`inspect --bundle` 报出最新 worker 事件**：JSON 增加 `worker_event`（`name` / `ts` / 失败时的 `msg`），人类输出在汇总行后附一行；`inspect --journal-dir` 同样在末尾打印这条事件，工单与 CI 不必解析 `worker.log` 就能看到这次是成功还是失败。旧版纯文本日志下该字段为 `null`。
- **后台自动准备失败不再静默**：自动检查后触发的 `prepare` 失败原本被 `let _ =` 丢弃，现在写 `tracing::warn`（状态早已广播给前端），宿主日志里能看到原因；发布路径里三处“刚赋过 Some 又 unwrap”的写法改为局部变量，去掉可 panic 的分支。
- **补齐 CLI 参数参考与前端守卫测试**：`docs/reference/api.md` 补上 `release --additional-signing-key` / `--notes-file` / `--mandatory` / `--min-supported`、`doctor --simulate-failure` / `--reason`、`init` 与 `report --json`，并把 `--jobs` 默认值改为实际的 `min(max(核数/2, 1), 4)`；`packages/plugin-api` 新增 `types.test.ts`，覆盖 `isCommitted` / `isRolledBack` / `isFailed` / `isUpdateRequired` / `isBusy` 五个此前只有类型检查的状态守卫。
- **`init --signing-key` 免去手工复制公钥**：传入私钥路径即可派生公钥并写入 `signing_public_keys`，可重复以一次写入轮换用的多把；`init` 的缺失公钥提示同步改为这条一步路径。
- **私钥加载报错可读**：`--key` / `--signing-key` 读不到密钥时不再只说 “Wrong password”，而是提示设置 `MINISIGN_PASSWORD`，并说明 `minisign -W` 生成的无密码密钥无法被读取、需用 `minisign -G` 重新生成。密钥文件缺失则报 “read …”，不再被密码错误掩盖。
- **`serve` 直接打印可用 endpoint**：启动时输出 `http://<host>:<port>/manifests/latest.json` 与 `allow_insecure_http: true` 提示；绑定 `0.0.0.0` 时改印回环地址并警告明文 HTTP 只对回环生效，省去手工拼 URL 与踩“从别的机器连不上”的坑。
- **前端新增 `describeUpdate(state)`**：把 `isReady` / `canPrepare` / `canRestart` / `isBusy` / `isUpdateRequired` / `error` 等 UI 判断收敛成一份实现，React hook 与 Vue/Svelte/原生 JS 共用同一套语义，不再各自比较状态字符串；`UpdateView` 一并导出。
- **`inspect --journal-dir --json` 补齐 `worker_event`**：人类输出早已打印最新 worker 事件，JSON 现在也带同一个字段（`name`/`ts`/`msg`），CI 与工单系统拿到的信息与人看到的一致。
- **`--jobs 0` 不再让估计与实际并行度分叉**：此前扫描按 1 个线程、补丁池按 rayon 默认线程运行，而内存峰值估计按 1 个槽位计算，可能低估真实峰值；现在统一收敛到 `max(jobs, 1)`，扫描、补丁与内存估算使用同一个数。默认并行度的计算也只剩 `scan::default_jobs()` 一处。
- **暂存文件不再重复全量哈希**：`prepare` 写入并校验每个暂存文件时记录 `(size, mtime)` 到进程内 `VerifiedInventory`，`prepare` 末尾的 `verify_plan` 与 `begin_commit` 只在 size/mtime 仍匹配时复用该记录，跨进程恢复（`resume_prepared`、崩溃恢复）仍按原样全量重哈希。大更新少读 2 遍暂存区；重放阶段对 staged 源与目标的校验不变，暂存区被替换仍会在重放被拒绝。
- **旧文件哈希复用 `check` 扫描**：`check` 把将被替换/删除的旧文件 `(size, mtime, sha256)` 留在会话内，`begin_commit` 只在 size/mtime 仍匹配时复用，文件在 check 之后被改动则重新哈希；回滚仍使用提交前快照。这样一次更新不再为了 rollback 快照把旧文件重读一遍，跨进程恢复保持全量校验。
- **下载文件内实时进度**：`Fetcher::download_with_progress`（默认实现转调 `download`，外部 fetcher 无需改动）让 `HttpFetcher` 在写入每个 chunk 时报告字节数；`Progress::Downloading.completed` 因此按 100ms 节流连续增长，单个数百 MB 的对象不再“完成后一次跳到 100%”。计划量与实际回调不一致时由 `finish` 补齐，累计值仍严格等于 `check` 报告的下载量。
- **清单 `ETag`/304 重新验证**：`check` 对 `latest.json` 发送 `If-None-Match`，清单未变化时只传输一个 304；签名对象仍每次重新获取。测试用的 `MockServer` 同步支持 ETag 与 `304`，并新增 `not_modified()` 计数断言。
- **下载总并发上限**：`FetchLimits` 新增 `request_concurrency`（默认 8），`HttpFetcher` 用信号量限制文件级与 Range 级请求的合计连接数；`max_concurrent_downloads × range_concurrency` 不再等于真实连接峰值。
- **发布端并行上传**：`upload_objects` 用有界线程（4 路）并行 PUT，任一失败即停止后续上传并返回首个错误；全部成功后才做原有的大小 HEAD 校验，发布顺序与清单写入时机不变。
- **`serve` 流式响应**：演示服务器不再把对象整读进内存，`Range` 请求只从磁盘读取请求区间；几百 MB 的安装包也能用本机 `serve` 联调。HEAD / 206 / 416 行为不变，`tests/serve.rs` 的 7 个用例全部覆盖。
- **状态迁移表与协议文档对齐**：`EngineState::can_transition_to` 补齐 `Checking → Idle/Prepared/Committed/RolledBack`、`Prepared/Committed → Checking`、`Downloading → Cancelled`，与 `protocol.md` §6.2 的 mermaid 和“检查后回到原稳定状态”的说明一致；新增用例逐条断言每条文档化迁移，`protocol.md` 同步补上回流边。
- **确认健康后丢弃过期 check 快照**：`confirm_healthy` 完成清理后清空会话里的 `verified`/diff 与扫描哈希，下一次 `prepare` 重新 `check`，不会用更新前那棵树去 staging（此前只是多下载一次，现在语义也正确）。
- **统一“本进程已验证文件”模型**：`check` 的旧文件哈希与 `prepare` 的暂存文件哈希共用 `VerifiedInventory`，删掉重复的 `ScanStamp`；两者仍是 size+mtime 命中才复用，跨进程全量校验。
- **可选 `logging` feature**：启用后 `init()` 与 `run_applier_from_context()` 会在宿主没有 subscriber 时自动安装一个 stderr subscriber，级别由 `DELTA_UPDATE_LOG` 控制（`error`/`warn`/`info`/`debug`/`trace`，默认 `info`）；已安装的 `tauri-plugin-log` 等不会被覆盖。`xtask ci` 增加该 feature 的编译检查，文档（README、troubleshooting、getting-started）同步说明。
- **文档标明已验证的 Tauri 版本**：`getting-started` §11 明确“已验证版本 = `Cargo.lock` 中解析出的版本（rc.4 为 `tauri 2.12.5`）”，并给出升级 Tauri 时需要重跑的验证清单，避免宽版本 `tauri = "2"` 与文档记录漂移。
- **结构化 `ErrorPayload.detail`**：`detail` 不再恒为空，对带结构化字段的错误输出 `key=value; key=value`（`http_status`、`required_bytes`/`available_bytes`、`limit_bytes`、`file_size`/`budget`、schema 版本、迁移起止版本等），只含数值与枚举、不含路径或服务器原文；UI 与工单不必再解析本地化文案。
- **`skip_version` 命令（第 11 个）**：把最近一次 `check` 找到的版本写入 `skipped_version`，`check` 在下个更高版本前返回 `available: false`。版本由插件从 check 结果取，前端不能指定；强制更新（`min_supported_version`）与已 `Prepared` 的更新会拒绝并返回 `E_INVALID_TRANSITION`。权限集、TS SDK（`skipVersion` / controller `skip`）与文档同步。
- **状态迁移校验接入**：`PluginState::set_state` 现在用 `EngineState::can_transition_to` 校验并告警未文档化迁移（不阻断 UI）；迁移表补齐命令层直接进入 `Downloading`/`Prepared` 的边、`Prepared → Failed` 与启动 `Idle → Failed`，插件单测与引擎单测共同锁定这些边。
- **Rust ↔ TS 契约测试**：新增 `types_contract`，直接读取 `packages/plugin-api/src/types.ts` 并断言状态名顺序、事件名、`UpdateError`/`UpdateStatePayload`/`UpdateProgress` 字段与 Rust 序列化一致，`ErrorAction`/category 的 wire 形式稳定。类型仍是手写两份，但漂移现在会直接让测试失败。
- **`doctor` 离线校验安装树**：`doctor --journal-dir <DIR> --install-root <DIR>` 用 journal 里的 `installed_manifest.json`（缺失时回退 `verified_manifest.json`）逐个校验文件，列出缺失/哈希不符并输出 JSON（`mode: "verify-files"`），退出码非零。解决“远程版本没变、`check` 返回已是最新，但本地文件已被杀软/用户破坏”时无从发现的问题。
- **覆盖率可见性**：CI 新增 `coverage (engine)` job，用 `cargo-llvm-cov` 生成 lcov 并上传 artifact；阈值门禁等基线稳定后再加。
- **默认权限集改为 `manage-confirm`**：`init` 与 `migrate` 默认写入 `manage-confirm`（`manage` + `confirm_healthy`），前端按文档调用 `confirm_healthy()` 不再被 ACL 拒绝；`default` 降为兼容集，`manage` 仍保留给“前端不能确认健康”的严格划分。示例应用同步改用该集合。
- **`init --auto` 零前端代码**：写入 `auto_check/auto_apply/auto_confirm = true`，应用启动后自动检查并准备、退出时替换、下次启动自动确认，无需任何前端代码；需要进度或“稍后提醒”时再接入 SDK。
- **接入路径前置**：`getting-started` 新增 §1.1「最快接入：零前端代码」，两条命令 + 一个 `main.rs`；`init` 输出补齐 Cargo 依赖行（含 `logging` feature）与前端 SDK 安装命令。
- **`doctor --check-config` 检测回滚保护关闭**：当 `auto_confirm=false` 且 `src-tauri/capabilities` 未授予 `confirm_healthy` 时给出可执行警告；JSON 新增 `confirm_health_granted` 字段，CI 可直接断言。
- **`init --merge-config` 一条命令完成接入**：把生成的 `plugins.delta-update` 合并进 `src-tauri/tauri.conf.json` 并写入 capability；已有该段时只报告不覆盖，首次改写保留 `tauri.conf.json.bak`。文档最快路径缩为 `init --auto --merge-config` + 一个 `main.rs`。
- **`init` 输出的依赖版本改为取自 crate 版本**：不再硬编码 `1.0.0-rc.4`，发版时不会与 `init` 提示漂移。
- **`--merge-config` 健壮性打磨**：改 `tauri.conf.json` 走临时文件 + 原子替换（不会留下截断文件）；检测到 `tauri.conf.json5` 时给出明确提示而不是“找不到配置文件”；第二次运行时只报告“未修改”，不再同时打印“请合并”的说明。
- **根 README 增加“快速接入（零前端代码）”**：安装命令之后直接给出 `init --auto --merge-config` + `main.rs`，GitHub 首屏即可看到最短路径。
- **`doctor --check-config` 校验 capability 文件本身**：`src-tauri/capabilities/*.json` 改为解析而非子串匹配，无法解析的文件写入 `errors` 并使 `ok=false`（退出码非零）——Tauri 启动时会因坏 capability 失败，现在 CI 能提前发现。
- **`init --merge-config` 失败不留半成品**：先合并 `tauri.conf.json`，成功后才写 capability；项目结构不对时直接失败且不产生任何文件（有测试锁定）。
- **Rust 侧确认健康**：新增 `tauri_plugin_delta_update::confirm_healthy(app.handle())`，语义与命令一致（重置启动计数、清理 Journal/PREPARED、回到 `Idle`），供无 WebView/托盘应用或原生启动流程使用，不再被迫开启 `auto_confirm` 或依赖前端。
- **前端错误类型收紧**：`UpdateError.category` 从 `string` 改为 13 值联合类型（`action` 维持 12 值联合）；`types_contract` 同时校验 Rust 枚举的 wire 值与 `types.ts` 字面量逐项一致，UI 可以直接 `switch` 而不必猜字符串。
- **MSRV 门禁**：CI 新增 `msrv (1.90)` job，只用 `rust-version = "1.90"` 检查三个发布 crate（dev-dependency 允许更新）；依赖升级若悄悄抬高 MSRV 会直接失败。

## [1.0.0-rc.4] - 2026-11-15

`rc.4` 包含未发布的 `rc.1`–`rc.3` 全部内容：rc.1 缺少 `serve` 与 DX 改进；rc.2 的发布等待逻辑依赖 `cargo info` 的预发布语义；rc.3 改用 crates.io REST API，但尚未包含本轮的 schema、锁与 prepare 进度加固。rc.4 是首个包含完整 5 分钟演示路径、可安全发布的候选版。公共 API 已冻结，`1.x` 只做兼容新增，breaking change 必须升 major；rc 阶段只接收修复，发现问题发 `rc.5`，不原地覆盖已推送的 tag。

### 接入

- 一行接入：`BuilderExt::run_with_delta_update(context)` 替换 `.run(context)`，在 GUI 启动前处理 worker 模式。
- `delta-update init` / `migrate` 生成配置、capability 与迁移清单，默认最小权限集 `manage`。
- 前端 `createUpdateController()` 与 `useUpdater()`：类型守卫（`isPrepared` / `isCommitted` / `isRolledBack` / `isFailed` / `isUpdateRequired`）与派生状态，接入方不再手写状态字符串比较。
- `update_required` / `UpdateRequired`：低于发布者最低支持版本时，应用可自行决定限制程度。

### 发布

- `release --pipeline`：生成 → 自测 → 上传 → 审计 → 报告，失败即停。
- `rollback --to-version`：复用已发布清单，只改变 `latest.json` 指向，不重建补丁。
- `report --history`：跨版本覆盖率趋势与回退文件。
- `--self-test`：在 `--from` 的临时副本上演练 apply + rollback。
- `release --min-supported`：把最低可接受版本写进签名清单。

### 诊断

- `inspect --bundle`：用户 journal × 远端 manifest × `worker.log` 三方对照。
- `doctor --watch`：发布后持续观察端点与对象。
- `export_diagnostics` / `open_diagnostics_folder`：应用内一键生成脱敏诊断包。
- `get_update_history`：本地读取 `completed` / `rolled_back` / `failed` 终态记录，插件不上报。
- `doctor --simulate-failure lock|patch|disk`：用真实代码路径产出 `E_UPDATE_LOCKED`、`E_PATCH_SOURCE_MISMATCH`、`E_DISK_INSUFFICIENT`，不写任何状态、不需要 `--endpoint`，供客户端验证错误界面。

### 安全

- Journal 与签名清单绑定：worker 重新验签 `verified_manifest.json`，拒绝未绑定的重放。
- [信任模型](docs/security/trust-model.md)：逐文件信任边界与残余风险，结论为无 RCE 路径。
- `min_supported_version`：强制安全更新的协议基础。
- 无签名恢复收口到 `#[doc(hidden)] Engine::new_legacy`，生产路径不可达。

### 可靠性

- 崩溃循环分级：阈值 3 + 正常退出折扣（`exit_grace_period_secs`）。
- SIGKILL、并发 prepare、跨卷 copy 回退与多路径故障注入测试。
- 原子发布顺序、内容寻址 blob、断点复用与全量回退。
- 机器级安装的启动恢复先弹一次 `MessageBoxW` 说明原因，再走 `ShellExecuteExW("runas")`；点“否”与关掉系统 UAC 都映射到 `UacCancelled`，状态为 `Failed` 并在下次启动重试。

### 工具

- `key-info`、`clear_skipped_version`、`inspect` 退出码契约。
- `bench-check`、`contract-check`、`version-sync` 与 CI 模板。
- 发布 SBOM、`release-report.json`、`--watch` 观察窗口。
- 新增 `scan_tree` bench（10k 文件，冷扫 682 ms / 缓存命中 29 ms）；`bench-check` 只与同 CPU 型号的基线比较，避免共享 runner 换硬件后被误判为回归。
- `real-test/run.ps1` 用 `serve --port 0` 并解析实际端口，演示不再和本机 8123 端口冲突。
- 仓库内的 `.cargo/config.toml` 与 `.npmrc` 不再写国内镜像：`cargo publish` 拒绝向被替换的源发布，镜像只放本机配置。

### 详细变更

#### 新增

- **本地 HTTP 服务**：新增 `delta-update serve --dir <DIR> --port <PORT>`，只绑定 loopback，支持 `GET`/`HEAD`/单段 `Range`；`real-test/run.ps1` 改用它，5 分钟演示不再需要 Python。新增 `tests/serve.rs`（200/206/416/HEAD/多段/百分号穿越/反斜杠/盘符/符号链接）与 e2e `http_serve`（release → serve → check/prepare/apply/confirm），`cargo xtask ci` 也会编译 `real-test/demo-app`，避免演示落后于 `EngineConfig` 的 API 变更。
- **覆盖率 JSON**：`report --history <DIR> --json` 输出 `v`/`tool` 信封与每版本的 `coverage_percent`、`fallbacks`、`coverage_drop`；`xtask contract-check` 固定该信封，CLI 契约附 `jq` 门禁示例。
- **CLI 帮助配方**：`release --help` 尾部列出首次发布、常规增量、CI 一体化与紧急回滚四条命令（占位符显式标注），`serve --help` 提示不要暴露到公网。
- **发布元数据**：workspace 与三个发布 crate 补充 `repository`/`homepage` 与 `os::windows-apis` 分类，npm 包补充 `repository`/`bugs`/`homepage`；README 增加贡献指南入口，`init` 的第 4 步提示用 `doctor --check-config` 校验合并后的配置。
- **升级残留可诊断**：`prepared.json` 与 `commit.meta.json` 增加独立 schema（旧文件默认按 1 读取）；未来 schema 返回 `E_JOURNAL_FORMAT_TOO_NEW`，不再当作“损坏”。installed manifest 改为先写签名、再写清单，只剩一半时明确报告“上次确认可能被中断”。
- **并发与恢复加固**：`rollback::rollback` 现在自行获取 `update.lock`（恢复路径使用免锁的 `rollback_locked`）；`confirm_healthy` 遇到锁竞争按 200/400 ms 重试 3 次，避免与长 prepare 撞车时误报失败。
- **未变化文件校验进度**：`prepare` 在下载前校验未变化文件时发出新的 `Progress::Scanning`（每 50 个文件一次），插件映射为 `Preparing` 进度，大安装不再长时间无事件。
- **发布端内存告警**：`release` 的峰值估算从 4× 调整为 6×（覆盖 qbsdiff 后缀数组与 diff/extra），超过物理内存 75% 时提示降低 `--jobs` 或 `--patch-max-file-size`。
- **`serve` Windows 变体测试**：补充 NTFS ADS、`\\?\` 设备前缀、8.3 短名与尾随空格/点的穿越测试。
- **文档补齐**：信任模型增加“部署者信任边界清单”与对应测试位置；版本承诺补充 plan/commit schema 门控；接入指南补充多平台共存与适用规模；README 增加 5 分钟演示入口，CLI 增加 `development-tools::build-utils` 分类。
- **更新历史 API**：引擎在 `journal/update_history.jsonl` 追加终态记录（`completed` / `rolled_back` / `failed`，含 `duration_ms`、`from_version`、`reason` / `error_code`），超过 256 KiB 保留最后 200 行；新增 `Engine::update_history(limit)`、插件命令 `get_update_history`（`monitor`/`manage`/`default`）、`getUpdateHistory()` 与 `UpdateRecord` 类型。数据只留在本地，插件不上报。
- **强制安全更新**：清单新增可选 `min_supported_version`（SemVer，且 `<= version`）；`check` 返回 `update_required` 与 `min_supported_version`，插件新增稳定状态 `UpdateRequired`（payload 增加 `min_supported_version`），`useUpdater` 增加 `isUpdateRequired`；`release --min-supported` 负责写入。引擎不阻止应用运行，严格程度由应用决定。
- **发布后审计**：`delta-update inspect --from-release <bucket> --version <v> --public-key <pub>` 下载并验签版本化清单，输出与 `release --verbose` 同构的逐文件表格、`delta coverage` 汇总，并对每个 `delta_key`/`full_key` 做 `HEAD` 大小校验（不下载对象）；缺失或大小不符时以退出码 `2` 失败。
- **离线配置校验**：`delta-update doctor --check-config --dir <project>` 用引擎的配置 schema 校验 `plugins.delta-update`，不访问网络、不要求 `install_dir` 存在，可直接作为 CI 门禁。
- **稳定退出码**：`EngineError::exit_code()` 定义全命令一致契约（`1` 暂时性、`2` 需人工、`3` 内部错误），CLI `main` 透传，保留 `inspect` 既有 `0/1/2` 语义。
- **JSON 版本头**：所有 `--json` 输出顶层包含 `"v": 1` 与 `"tool": "delta-update-cli"`。
- **崩溃循环分级设计**：新增 [docs/design/crash-loop-grading.md](docs/design/crash-loop-grading.md)，区分 crash-on-start / healthy-start-unconfirmed / acknowledged-start，并给出“先调默认阈值、再看是否引入 `acknowledge_start`”的取舍。
- **诊断包一键定位**：新增 `open_diagnostics_folder` 命令（`manage`/`default`）与 `openDiagnosticsFolder()`，在资源管理器中打开 `app_log_dir()`；命令不接受路径参数，无法打开任意目录。
- **发布 SBOM**：`release` 额外上传 `manifests/<version>.sbom.json`，字段从已签名清单派生（路径、哈希、大小、策略、对象键），供企业/合规审计；客户端不读取。
- **一体化发布**：`release --pipeline` 依次执行生成、自测、上传、审计，成功后写出 `release-report.json`（`v`/`tool`/覆盖率/自测/审计）；任一步失败即停止，退出码沿用 `EngineError::exit_code()`。
- **CLI 契约**：新增 [docs/cli-contract.md](docs/cli-contract.md)（退出码表、`--json` 信封、发布报告 schema）与 `cargo xtask contract-check`（静态检查 JSON 信封与退出码表），并接入 `xtask ci`。
- **崩溃循环可观测**：启动时把阈值写入 `journal/crash_loop_threshold`，`inspect` 输出 `启动尝试 / 崩溃循环阈值`，并在下一次启动就会回滚时给出警告。
- **CI 模板**：`examples/ci/github-actions-release.yml` 与 `gitlab-ci.yml`，把 `release --pipeline` 与报告归档串成可复制的最小流水线。
- **`useUpdater` 重试**：新增 `retryPrepare()` / `retryRestart()`，按当前状态跳过无意义调用，接入方不再手写 `if/else`。
- **每文件补丁回退留痕**：`prepare` 在补丁失败回退全量时向 `worker.log` 追加 `patch fallback: <path>: <code>`；`worker.log` 的追加/裁剪下沉到 `delta_update_engine::worker_log`，worker 与 prepare 共用。
- **诊断包对照**：`inspect --bundle <bundle.json> [--from-release ...]` 输出“文件 × manifest 策略 × journal 操作 × 回退证据”对照表，汇总 `patched / fell back / full by design / removed`，支持 `--json`。
- **发布趋势**：`release --report <DIR>` 按 `<version>.json` 归档；`delta-update report --history <DIR>` 输出跨版本覆盖率趋势，覆盖率较上一版本下降超过 20 个百分点时列出新增回退文件。报告新增 `fallbacks` 字段（路径 + 原因）。
- **B5 退出路径验证**：新增 `lifecycle_contract` 用例覆盖“超过 grace 正常退出减一”“grace 内退出不减”“另一实例持锁时退出不阻塞且不折扣”。
- **性能回归门禁**：`cargo xtask bench-check [--threshold 0.10]` 读取 criterion 的 `change/estimates.json`，点估计与置信上界都超过阈值才失败；缺少基线时打印警告而不是静默通过。新增 `.github/workflows/bench.yml`（main 保存 `--save-baseline main`，PR 恢复后 `--baseline main` 对比）。
- **迁移脚手架**：`migrate --write` 只创建 `capabilities/delta-update.json` 与 `delta-update-migration.md`，已存在则跳过；`tauri.conf.json`、`Cargo.toml`、`main.rs` 保持原样。`init` 与 `migrate` 共用 `scaffold` 模块。
- **发布后观察窗口**：`doctor --watch <SECONDS> --interval <SECONDS>` 反复执行同一套检查，任一轮失败即失败；与 `--json` 互斥。
- **社区入场券**：新增 [SECURITY.md](SECURITY.md)（报告渠道、支持范围、已知信任边界）、[版本与兼容承诺](docs/reference/versioning.md)（crate SemVer、manifest schema 永久承诺、密钥轮换）与 `.github/pull_request_template.md`（兼容性检查清单）。
- **发布后观察串入流水线**：`release --pipeline --watch <SECONDS> --interval <SECONDS>` 在审计后持续重跑对象审计，任一缺失即失败；报告新增 `watch` 字段（秒数/间隔/轮次）。
- **信任模型文档**：[docs/security/trust-model.md](docs/security/trust-model.md) 固化攻击者能力、逐文件信任边界与残余风险（结论：无 RCE 路径，最坏是 DoS 或回滚到签名清单中存在过的旧字节）。
- **SIGKILL 恢复测试**：`worker_process` 用 `TerminateProcess` 在提交中途杀 worker，断言只留下 `apply started`、无 `commit.status`，下一次恢复完成剩余 ops。
- **并发 prepare 测试**：`staging_contract` 覆盖“第二个 prepare 复用暂存文件、不重复下载”与“prepare 持锁期间 check 仍能返回清单”。
- **GitHub Actions tag 触发**：`release.yml` 支持 `push: tags: ['v*']`，从 tag 提取版本并复用 `version-sync` 校验。
- **安全披露流程**：[SECURITY.md](SECURITY.md) 补充“确认 → 修复 → 私有 advisory → 公开 advisory → 补丁版本”的时间线与支持版本策略；新增 [安全公告](docs/security/advisories.md)（受影响版本 / 修复版本表格，当前为空）。
- **5 分钟首跑**：[开发者接入指南](docs/guides/getting-started.md) 新增“先看效果”一节，直接引用 `real-test/run.ps1`，说明依赖、脚本步骤与预期输出。
- **灰度发布设计**：新增 [docs/design/gray-release.md](docs/design/gray-release.md)，对比 channel 扩展、`client_id` 服务端路由与清单内 `percent` 三种方案；结论是近期用 channel、长期用服务端路由、不实现客户端自选比例。

#### 变更

- **文档交付入库**：`.gitignore` 不再整体忽略 `docs/design/` 与 `real-test/`。设计文档改为只忽略 `*.draft.md`；`real-test/` 只忽略 `work/`、`keys/` 与生成的 `demo-app/Cargo.lock`（`**/target` 已覆盖构建产物），脚本与演示源码随仓库提交，干净 checkout 中 `getting-started.md` 的引用不再 404。
- **README 选型对比**：新增“为什么选 delta-update”表，按更新单位、下载量、平台、签名模型、应用时机、回滚、失败恢复与维护成本对比官方 updater。
- **发布演练与 rc**：[release.md](docs/operations/release.md) 补充 `1.0.0-rc.4` 演练步骤与“tag 必须等于 workspace 版本”的约束；`release.yml` 用 `cargo metadata` 读取 workspace 版本（不再正则匹配 `Cargo.toml`），在版本号含 `-` 时用 npm `next` tag 发布，并用 crates.io REST API 按精确版本轮询（`/api/v1/crates/<crate>/<version>`），不依赖 `cargo search`/`cargo info` 的输出格式；[versioning.md](docs/reference/versioning.md) 明确 `1.0` 的稳定范围（`EngineConfig`、`EngineState`、错误枚举、manifest schema、Journal format、`UpdateRecord`）。
- **rc 反馈入口**：README 顶部增加 rc 横幅；新增 `.github/ISSUE_TEMPLATE/rc-feedback.yml`，用三个具体问题收集接入卡点、`init`/`migrate` 可读性与 `worker.log` 异常。
- **公开 API 收口**：`EngineConfig` 删除 `allow_unsigned_journal_recovery`。无签名恢复只存在于 `#[doc(hidden)]` 的 `Engine::new_legacy(config, true)`，插件与 CLI 只走 `Engine::new`，因此生产路径不可能误开；`spawn_replacement` 的对应拒绝分支随之删除。
- **SECURITY.md 渠道收敛**：只保留 GitHub Security Advisories，移除占位邮箱。
- **崩溃循环默认放宽**：`crash_loop_threshold` 默认从 2 提到 3；新增 `exit_grace_period_secs`（默认 10 秒），更新已提交但未确认时，正常退出会把计数减一（`Engine::discount_clean_exit`），崩溃不会走退出钩子，因此仍正常累计。不引入 `acknowledge_start`，设计记录见 [crash-loop-grading.md](docs/design/crash-loop-grading.md)。
- **`release --verify` 覆盖 SBOM**：verify 阶段额外 `HEAD` 确认 `<version>.sbom.json` 存在。
- **`doctor --json` 模式字段**：`doctor` 与 `doctor --check-config` 的 JSON 都用 `mode`（`endpoints`/`config`）区分，公共字段形状一致。
- **配置 schema 下沉**：`PluginConfig` 与校验逻辑移入 `delta_update_engine::config`，插件 `Config` 变为 `pub use`，CLI 与插件零复制共享同一套校验。
- **一行接入**：新增 `BuilderExt::run_with_delta_update(context)`，替换 `.run(context)` 即可在 GUI 启动前处理 worker 模式，消除“GUI 正常启动但 worker 未执行”的顺序陷阱；底层 `run_applier_from_context` 保留。
- **发布前自测**：`release --self-test`（需 `--from`）在临时副本上执行 journal apply + inverse rollback，验证补丁能落到真实安装树、`.old` 备份与回滚能恢复原状。
- **迁移工具**：新增 `delta-update migrate --dir <PATH>`，读取 `plugins.updater` 的 endpoint/pubkey，打印 delta 配置、capability、Cargo.toml/main.rs 替换与手工清单；明确提示官方 `latest.json` **不能复用**。只打印，不写文件。
- **回滚逃生舱**：新增 `clear_skipped_version` 命令（`manage`/`default`）与 `clearSkippedVersion()`，发布者重发同一版本号后可解除 `skipped_version`。
- **前端类型守卫**：新增 `isCommitted`/`isFailed`/`isRolledBack`/`isBusy`；`useUpdater` 返回 `isChecking`/`isDownloading`/`isReady`/`canPrepare`/`canRestart`/`error` 等派生值。
- **接入默认值更安全**：`init` 的 `--permission-set` 默认改为 `manage`（不含 `confirm_healthy`）；`default` 标记为兼容集，需要前端确认健康时显式指定。`init` 输出开头新增“下一步（3 项）”，先讲 worker 入口、公钥与 HTTPS，再给 JSON 片段。
- **`key-info` 子命令**：`delta-update key-info --key release.key` 直接输出 base64 公钥与 key ID，不再依赖外部 minisign CLI 或手工解析 `.pub`。
- **发布可观测性**：`release` 默认输出新增 `delta coverage: N/M modified files patched (...)`，按 `too large`/`ratio`/`compressed` 拆分回退原因；patch 并行默认降为 `min(核数/2, 4)` 并打印 `patch jobs` 与预估峰值内存，`--jobs` 可覆盖。
- **worker 启动留痕**：`apply`/`recovery` 在进入任何可能失败的逻辑前先写 `apply started ...` / `recovery started ...`，进程级 abort 后诊断包仍能看到 worker 启动过。
- **错误可行动性**：`NetworkError` 的 `user_action` 按 DNS/TLS/proxy/timeout/4xx/5xx/限流/签名过期/签名服务分别给出建议，不再统一落到“检查网络”。
- **开发期告警**：debug 构建启用 `auto_check` 时输出警告（会每次启动访问 endpoint），与既有 `auto_apply` 警告对齐。
- **清理可观测**：`confirm_healthy` 清理 `.old`/`.trash` 失败时输出 `tracing::warn`，仍不阻塞确认。
- **下载短路**：Range 下载在 `chunk_count < 2` 时直接回退单流，避免 9–16 MiB 文件走“无并行收益 + 目录合并开销”的路径。
- **`doctor` 提示**：presigned endpoint 被拒绝时明确指向 `delta-update verify --bucket <uri>`。
- **Windows-only 编译期约束**：插件在非 Windows 目标直接 `compile_error!`；发布任务改到 `windows-latest`，并把 `sleep 60` 换成轮询 `cargo search` 直到新版本可见。
- **前端控制器**：`controller.stop()` 在最后一个引用释放时清空快照，`getState()` 返回 `null`，避免后续订阅者渲染已停止监听的旧状态。
- **测试与文档**：`replay` 新增注入 `CrossesDevices` 的单测，确保 copy 回退在任何卷上都被执行；`worker_process` 断言 `retries <= 3`；`doctor` 新增 presigned 拒绝用例；前端新增“停止后快照为空”的用例；安全文档明确 `commit.meta.json`/`old_hashes.json` 的信任边界；示例用命名常量并说明“按初始化完成确认，而不是定时器”。

- **平台范围收敛为 Windows 桌面**：插件在非 Windows 平台进入 Disabled/Failed 并返回 `E_UNSUPPORTED_PLATFORM`，主应用仍可启动；移除 Linux/macOS 文件级替换与 `E_UNSUPPORTED_FORMAT` 的错误承诺，文档、CI、示例统一为 Windows 10+。
- **发布端改为内容寻址 blob**：CLI 为所有条目（含 `Unchanged`）生成 `full_key = blobs/<sha256>`，相同内容只上传一份；客户端可在跨版本升级、本地文件损坏/缺失时直接修复，不再只支持 N-1 → N。
- **运行端未变化文件修复**：`prepare` 发现本地文件与清单不一致时，不再直接失败，而是用 `full_key` 全量修复；补丁源不可用时仍安全回退。
- **安全默认值**：`auto_apply` 与 `auto_confirm` 默认改为 `false`；配置/平台错误降级为 Disabled，不再阻止宿主应用启动；`init` 不再输出非法占位公钥，必须提供真实 `--public-key`。
- **安装根收紧**：worker 要求 `install_root` 精确等于自身可执行文件目录；插件生产构建拒绝更宽的 `install_dir`；清单/安装路径拒绝 `.old`/`.trash`（大小写不敏感）。
- **Journal 签名绑定**：`begin_commit` 写 `commit.meta.json`，worker 通过新增的 `run_applier_from_context()` 从内嵌配置读取公钥，验签 `verified_manifest.json` 并校验每个 `Place` 的目标哈希/大小来自签名清单；回滚 `Restore` 用 `installed_manifest` 或 `old_hashes` 校验。旧 `run_applier_from_args()` 会失败关闭，`run_applier_from_context()` 在 worker 模式下缺少公钥时直接失败退出，不会退化为不验签重放。
- **验签默认失败关闭**：`verify_commit_journal` 在无有效公钥时拒绝执行；只有引擎配置显式设置 `allow_unsigned_journal_recovery: true`（影响 `Engine` 提交/恢复路径，仅测试/迁移）才跳过并输出警告；worker 入口始终失败关闭，Tauri 插件为 `false`，且 `spawn_replacement` 会拒绝该 flag 与 worker 的组合。
- **恢复超时错误**：提权恢复等待超时改为 `E_APPLY_RECOVERY_TIMEOUT`，`action` 为 `restart`，明确引导用户重启应用让下一次启动幂等收敛。
- **权限集拆分**：新增 `delta-update:monitor`（仅 `check`/`status`）与 `delta-update:manage`（管理命令，不含 `confirm_healthy`）；`default` 保持全部权限以兼容。
- **验证与执行零窗口**：`apply_commit_verified` 验签后直接执行内存中的 `Journal`，不再按路径重读；`Backup.dst` 必须精确为 `.old/<commit_id>/<src>`，`Trash.trash_dst` 必须等于 `src`。
- **提交点完整性**：`begin_commit` 在缺少 `verified_manifest.json` 时返回 `E_NOT_PREPARED`（引导重新 `check()`），不再生成 worker 必然拒绝的 pending journal；执行前还校验 journal 与 `apply.json` 的 `version` 一致。
- **回滚备份校验**：`begin_commit` 记录 `old_hashes.json`；inverse `Restore` 用旧哈希快照校验备份，损坏备份返回 `E_JOURNAL_REPLAY_FAILED`，不再“自证正确”。旧文件元数据读取失败（非 NotFound）会中止提交，而不是静默放弃该文件的哈希保护。
- **下载韧性**：同 size 但哈希错误的文件先删除再重下，避免 Range EOF 416；Range 下载遇到预签名 403 会回退单流并刷新 URL；HTTP 重定向逐跳校验 scheme/host/allowed_hosts。
- **CLI 可靠性**：对象上传增加 3 次退避重试，S3/COS 总超时从 300s 提升到 1800s；CLI 初始化 tracing-subscriber；worker 失败写入 `journal/worker.log`。
- **可观测性**：`inspect` 修正 Trash/RemoveTrash 的 commit_id 路径，并在诊断中包含 rollback journal；补丁应用强制执行 `patch_memory_factor` 预算；不支持的已知补丁策略会输出警告并回退全量；`worker.log` 记录 `commit_id` 与日志路径。
- **补丁 I/O**：源文件只读取一次，并在应用前就地校验其哈希，去掉 `apply_patch` 之前的整文件预读，同时消除“先校验、后读取”之间源文件被替换的窗口。
- **进度单位显式化**：状态事件的 `progress` 新增 `unit`（`bytes`/`files`/`ops`），前端不再需要按状态猜测 `completed` 的含义；旧客户端可忽略该字段。
- **接入与 CLI 提示**：`init` 明确配置合并位置并改用 `run_applier_from_context`；`release`/`verify --help` 列出 COS/S3 所需环境变量；`--patch-max-file-size` 的内存说明改为实际组成而非未经验证的固定倍数。
- **配置告警**：release 构建中启用 `allow_insecure_http` 会输出显眼的 `tracing::warn`（该开关本身仍只允许 loopback）；debug 下 `install_dir` 与 exe 目录不一致时会提示 worker 无法替换文件。
- **分块下载可调**：`FetchLimits` 新增 `range_chunk_threshold`、`range_chunk_size`、`range_concurrency`，默认值不变，引擎级用户可按网络环境调整。
- **`init --write`**：在 `src-tauri/capabilities/delta-update.json` 生成独立 capability（identifier 为 `delta-update`，不覆盖已有文件），但仍不改写 `tauri.conf.json`。
- **`init --permission-set`**：可选 `default`/`manage`/`monitor`，生产环境可直接生成最小权限集；输出附带 minisign 密钥生成命令，默认集时提示改用更窄的权限；检测到官方 updater 配置时提示移除旧依赖与权限。
- **诊断包**：`inspect --export <PATH>` 输出单文件 JSON，包含报告、`worker.log` 尾部 64 KiB、journal 目录文件清单、系统信息（Windows 版本、安装形态）与工具版本，便于用户直接附到工单；诊断逻辑下沉到 `delta_update_engine::diagnostics`，插件新增 `export_diagnostics` 命令（`exportDiagnostics()`）让应用自身生成同样的诊断包，路径由插件决定、前端不可指定。
- **提交审计**：`worker.log` 在成功时写 `apply commit <id> ok in <ms> (version <v>, retries <n>)` / `recovery ok in <ms> (retries <n>)`，失败时写 `... failed after <ms> (retries <n>): ...`（错误消息中的换行替换为空格，保证一条日志一行）；`n` 是本次提交/恢复中文件占用重试的次数（成功与失败都记录，进程进入对应模式时清零）；文件超过 1 MiB 时自动裁剪为最近 256 KiB，避免持续失败导致无限增长。
- **云占位文件跳过**：`scan_local` 通过 `MetadataExt::file_attributes()` 识别 OneDrive/Files On-Demand 与离线占位文件（`RECALL_ON_DATA_ACCESS` / `OFFLINE`；不把 `RECALL_ON_OPEN` 当作占位，避免已水合文件误判），跳过哈希并输出 warning，避免 `check` 触发整树水合卡顿；这些文件不进入 `modified`/`removed`，若清单仍包含则按缺失文件从全量 blob 修复。`CheckOutcome`/`CheckResult` 新增 `cloud_placeholders_skipped` 供 UI 解释下载量。
- **诊断包脱敏**：`inspect --export --redact` 与插件的 `export_diagnostics`（始终脱敏）把 `install_root`、`staging_root`、`journal_root`、用户主目录前缀替换为占位符，并在 `redacted` 字段注明。
- **重试策略统一**：移至 `fs::retry_file_in_use`，固定 200/400/800 ms 三次；覆盖同卷 rename/remove、跨卷 copy/rename/remove 与 `remove_dir_all_best_effort`，消除同卷与跨卷的耐心差异。清理路径单独识别 `ERROR_DIR_NOT_EMPTY`（145）——杀软短暂持有已移动文件时 Windows 会报“目录非空”，仅重试 32/33 会漏掉该场景（本轮由 `lifecycle_contract` 回归测试捕获）。
- **磁盘预检**：`preflight` 除 staging 卷外也检查安装根卷的剩余空间，覆盖 `staging_dir` 跨卷配置；`.old`/`.trash` 为同卷 rename，不重复计入。
- **Journal 格式前向兼容**：读到比客户端更新的 `format` 时返回 `E_JOURNAL_FORMAT_TOO_NEW`（`action = update_client`），引导升级客户端而不是报告“损坏”。
- **网络错误分类**：连接失败会区分 DNS、TLS 握手与代理前缀，弱网排障不再只有 `E_NETWORK_CONNECT`。
- **发布端时间偏差提示**：COS/S3 上传返回 403 且响应体含 `RequestTimeTooSkewed`/`Request has expired` 时，明确提示检查发布机 NTP/系统时间；HEAD 响应缺少 `Content-Length` 时报错而不是当作 0。
- **元数据与文档**：Cargo/npm 包描述统一标注 Windows-only；README 首屏新增“何时使用/与官方 updater 的边界”对照与 Windows 环境矩阵入口；补充密钥轮换 runbook、轮换期间的 `E_SIGNATURE_NO_TRUSTED_KEY` 预期、`fetch_signature` 403 排查、`.old`/`.trash` 集中备份路径语义、`verify --sample 0` 跳过下载、旧客户端遇到更高格式 Journal 与 `apply.json` 损坏的处置；示例补“本地跑通完整链路”步骤。
- **测试**：新增 `future_journal_format_requires_a_client_update`，证明更高 Journal 格式经 `recover_and_cleanup` 返回 `NeedsAttention` 且码值为 `E_JOURNAL_FORMAT_TOO_NEW`（`action = update_client`），而不是 `E_JOURNAL_CORRUPT`；新增 `parent_wait_timeout_reports_a_helper_failure`、`export_writes_a_support_bundle_with_the_worker_log_tail`、`sharing_violations_name_the_likely_cause`。
- **e2e 走生产路径**：e2e harness 改用 `apply_commit_verified`，对象布局改为 `blobs/<sha256>`（含未变化条目），并断言 `commit.meta.json`/`old_hashes.json` 已清理。
- 项目更名为 **Delta Update Engine（增量更新内核）**：仓库与根包标识统一为 `delta-update-engine`；核心 crate 名称不变，插件 `tauri-plugin-delta-update`、CLI `delta-update-cli` 与前端包 `tauri-plugin-delta-update-api` 保持不变。README、LICENSE、Cargo 元数据与全部文档同步更新。
- 文档校准：目录结构补上 `hash_cache`、`recovery`、Journal plan/state、50k 编解码基准与源码导出脚本；修正 `patch/apply` 被误写为“流式应用”的描述。
- 发布端：新增 S3 兼容发布（AWS S3 / Cloudflare R2 / MinIO，SigV4 path-style），`--bucket s3://bucket`；凭证支持 `S3_ACCESS_KEY_ID` / `S3_SECRET_ACCESS_KEY` / `S3_REGION` / `S3_ENDPOINT`，并兼容 `AWS_*` 变量。
- 离线诊断：新增 `delta-update inspect --journal-dir <DIR> [--json]`，直接解码 `apply.json`、`commit.status`、Journal、PREPARED、attempts 与 skipped_version，输出可读结论；损坏文件列为警告而不是崩溃。
- 弱网处理：HTTP 429 按可重试处理并尊重 `Retry-After`（上限 60 秒），清单、签名与对象下载共用该策略。
- 进度透明度：`ProgressPayload` 新增可选 `file`，前端可在下载/校验阶段显示当前文件名；`progress` 类型同步为可选字段。
- 大文件策略：CLI 新增 `--patch-max-file-size`（默认 64 MiB），超过阈值的文件直接全量，避免 qbsdiff 约 17 倍输入大小的内存峰值；文件内分块差分暂不实现，已在文档中标注边界。
- 断点复用：`prepare` 先校验已存在的暂存目标，哈希匹配直接复用；已下载的 patch 在大小匹配时复用。取消、崩溃或重复调用 prepare 不再重复下载同一文件。
- 离线诊断增强：`inspect --verbose` 逐条列出 `FileOp` 及 `landed` / `pending` / `backed_up` 状态，便于判断替换进度与备份完整性。
- 下载加速：≥ 8 MiB 的对象按 8 MiB 分块、最多 4 路并发 Range 下载，合并后统一校验；服务端忽略 Range、分块异常或尺寸不符时自动回退单流，不改变最终哈希校验。
- 接入 CLI：新增 `delta-update init`，按 `--endpoint` / `--public-key` 生成可直接合并的 `plugins.delta-update` 配置与 capability 片段，并列出接入检查项。
- 大对象重试：单个 Range 分块失败时按指数退避重试（尊重 `Retry-After`），不再因一个分块的瞬时 502 丢弃全部已下载分块；合并改为写临时文件后原子 rename，崩溃不会留下半截目标文件。
- `inspect` 门禁：存在未完成/回滚 Journal 时返回退出码 `1`（重启可恢复），状态损坏返回 `2`（需人工介入），干净状态返回 `0`。
- 接入迁移：`delta-update init --dir` 会读取现有 `src-tauri/tauri.conf.json`，复用 `plugins.delta-update` 的 endpoint/公钥，或从官方 updater 的 `pubkey` 迁移公钥。
- 下载清理：每次 `download` 前清理过期的 `.chunks` 目录与 `.merging` 临时文件，避免崩溃残留撑爆缓存。
- 修复：自定义 `headers` 现在只发送到清单与签名请求，不再泄露到第三方对象下载（此前实现与文档相反）。
- 测试：新增 `crates/delta-update-testkit/tests/worker_process.rs`，用真实 worker 二进制跨进程验证签名绑定的提交、启动恢复、`install_root` 精确匹配与错误密钥拒绝；新增自定义 Range 分块参数测试。

## [0.1.0] - 初始开发版

### Added

- `Engine::check`：拉取清单与 detached 签名、验签、清单校验、通道/版本守卫、本地差异计算，并缓存验签快照。
- `Engine::prepare`：只物化变化文件、未变化文件原地校验、qbsdiff+zstd 补丁应用、全量回退、取消、磁盘与暂存上限预检、`prepared.json` 持久化。
- `Engine::begin_commit`：TDJ1 二进制 Journal（尾部 SHA-256、5 类操作）、`apply.json`、`update.lock`，提交点前不触碰根目录。
- 替换进程执行器：幂等向前重放、跨卷复制+原子 rename、执行前后哈希校验、`commit.status`。
- 启动恢复：重放未完成 Journal、崩溃循环检测、逆日志回滚、`skipped_version`、健康确认清理。
- CLI 发布管线：`release` 扫描/差异计划/qbsdiff+zstd `.tdp`/60% 降级/清单构建/minisign 签名/原子发布；`verify` 回读验签并抽样应用补丁；`verify-key` 校验密钥配对；`doctor` 检查多端点版本与对象可访问性。
- 发布端：COS REST v5 签名（固定文档向量测试）与本地目录发布；`--prefix` 贯穿清单与对象键；`--dry-run`、`--require-delta`、`--jobs`。
- Tauri 插件生命周期：六个命令接入引擎，`auto_check` 后台 check+prepare、退出时 `auto_apply`、主窗口就绪后 `auto_confirm`，以及启动恢复状态映射与进度事件。
- 替换进程：`--delta-update-apply <journal_dir> <commit_id> [--relaunch]` 参数入口，等待父进程退出后执行 Journal；`restart_to_apply` 通过 `--relaunch` 重新拉起新版本；Windows 下无窗口启动，并校验 `install_root` 必须精确等于 worker 自身所在目录。
- 提权提交：安装根不可写时（典型是 `Program Files`）先探测写权限，再通过 `ShellExecuteW("runas")` 启动替换进程，UAC 提示出现在应用退出后；取消授权会撤销提交点（删除 Journal/apply.json）并保留 PREPARED，下次启动复用重试；提权 worker 完成后经 Explorer 降权拉起新版本。
- 启动期提权恢复：per-machine 安装在上次提交/回滚中断后，下一次启动先判断恢复是否需要写安装根；需要且不可写时通过 `ShellExecuteExW("runas")` 同步运行同一二进制的 `--delta-update-recover <journal_dir> <crash_loop_threshold>` 模式并等待结果，再以 `recover_after_elevation` 读取状态。正常的“已提交待确认”启动不弹 UAC；取消授权保留 Journal 与回滚素材并进入 `Failed`，下次启动重试。提权 worker 与父进程共享同一次启动计数，不会重复累加。
- 恢复核心重构为 `recovery` 模块：`Engine::recover_and_cleanup`、`Engine::recovery_needs_install_write`、`Engine::recover_after_elevation` 与 worker 侧 `run_recovery` 共用同一份重放/回滚/复用逻辑。
- 进度修复：`Downloading` 改为累计字节（`total` 为本次下载总量，`completed` 单调递增），`Preparing` 按已暂存文件计数；插件以 100ms 窗口合并事件，避免大文件集 IPC 风暴。
- 启动回滚可见：`StartupOutcome::RolledBack` 现在映射为 `EngineState::RolledBack` 并广播，前端可提示“已回滚到 vX”。
- 接入防呆：worker 模式参数到达 `setup` 时返回 `E_CONFIG_INVALID`，提示必须在 `main` 开头调用 `run_applier_from_context(&context)`，不再静默开第二个实例。
- 定时检查：新增 `check_interval_secs`（可选，最小 60 秒），空闲或失败状态下周期执行 check+prepare。
- 发布说明与强制更新：清单新增可选 `notes`（最大 64 KiB）与 `mandatory`，CLI 新增 `--notes-file` / `--mandatory`，`check` 结果透传到前端。
- 前端 DX：`tauri-plugin-delta-update-api` 新增 `createUpdateController()`（快照 + 订阅 + 六个命令）与可选 React 18+ 子路径 `tauri-plugin-delta-update-api/react` 的 `useUpdater()`；`ConfirmResult` 与返回类型更精确；示例改用控制器并延迟健康确认。
- 控制器时序：`start()` 改为“先订阅事件、再读取 `status` 快照”，避免启动瞬间的事件被旧快照覆盖；`start()`/`stop()` 按引用计数管理监听，多组件共享同一 controller 时不会被先卸载的组件提前断开；`useUpdater()` 启动失败不再产生未处理的 Promise rejection。
- 事件载荷：Downloading/Preparing/Committing/Failed 状态的 `version` 现在携带本次目标版本，UI 可在下载/准备阶段直接展示“正在更新到 vX”；`status` 返回同样字段。
- 文档修正：React 示例在 `Prepared` 状态改用 `restart()`，并说明 `confirm()` 仅用于重启后的健康确认。
- 企业网络：插件新增 `proxy` 与 `headers` 配置，支持 HTTP/SOCKS 代理和清单/签名请求的鉴权头（不会发送到第三方对象主机）；`ErrorPayload` 新增稳定的 `ErrorAction` 动作码，便于 UI 本地化。
- 检查性能：新增 `journal_dir/hash_cache.json`，按 `size + mtime` 复用安装根文件哈希，大目录的重复 check 只重新哈希变化文件；更新确认后自动失效，缓存损坏或缺失时自动回退全量哈希；`prepare` 仍对未变化文件逐个重哈希，缓存不会绕过内容校验。
- 异步运行时保护：`check` 的安装树扫描、`prepare` 的未变化文件重哈希、暂存文件哈希与 PREPARED 全量校验全部移到阻塞线程池，大目录/大文件更新不再占住异步运行时。
- 暂存 I/O 去重：全量下载后不再重复整文件哈希（下载校验已覆盖）；补丁只读取 82 字节头部再交给 `apply_patch`，避免为大补丁额外加载整包。
- 跨进程一致性：`Engine::prepare` 在暂存与 PREPARED 持久化期间持有 `update.lock`，与 commit/recover/rollback 一致；第二个实例的 prepare 立即返回 `E_UPDATE_LOCKED`。
- 手动更新流程：`check` 成功后 120 秒内调用 `prepare` 直接复用验签结果，不再重复请求清单与签名。
- 定时检查：使用 `MissedTickBehavior::Skip`，系统休眠唤醒后不会连续触发多次检查。
- 类型体验：`isPrepared()` 改为 TypeScript 类型谓词，收窄后 `version` 为非空字符串。
- 错误动作：清单解析/过大/版本号非法映射为 `contact_support`，只有 schema 过新才建议 `update_client`；版本回退拒绝建议 `check_update`，避免 UI 给出错误指引。
- 订阅韧性：`createUpdateController` 隔离抛出异常的 listener，一个组件报错不影响其他订阅者；`subscribe` 与事件广播使用同一套保护。
- 类型契约：`PrepareResult.state` 修正为 `UpdateStateName`——并发 prepare 时返回的是当前进度状态名，而不是永远 `"Prepared"`。
- 定时恢复：`RolledBack` 状态下定时检查也会重试，长驻应用可在发布修复版本后自动恢复；后台检查失败不会覆盖 `RolledBack` 提示。
- 本地开发：debug 构建且 `auto_apply: true` 时输出警告，避免退出时把 `target/debug` 的开发二进制替换成发布版；接入指南新增本地开发注意事项。
- 健康确认解耦：`confirm_healthy` 在没有待清理的已完成提交时不再获取 `update.lock`，命令层也不再等待命令锁。长时间 prepare 持锁期间，自动健康确认仍能重置启动计数，避免“每次启动都在下载、退出时未确认”被误判为崩溃循环。
- 错误文案：`E_UPDATE_LOCKED`、`E_INVALID_TRANSITION`、`E_CANCELLED`、`E_NOT_PREPARED` 使用针对性的 `user_action`，不再落到“收集日志”“检查安全软件”这类泛化建议。
- 路径配置错误可直接定位：`install_root` / `staging_root` / `journal_root` / `install_dir` 的绝对路径与“不得位于安装目录内”错误现在会打印实际路径值。
- Journal 容量：上限提升到 32 MiB / 100 000 个操作，与默认 `max_files = 20000` 的最坏情况对齐，避免“全部替换 + 大量删除”在提交点触发 `E_JOURNAL_CORRUPT`；新增 50 000 op 的编解码基准。
- 文档：协议状态机与端到端调用链改用 Mermaid；接入指南说明替换进程是同一 exe 的短生命周期 worker；前端包补充 Vue 3 / Svelte 用法；README 明确 engine 可独立于 Tauri 使用。
- 取消语义：`cancel_prepare` 不再抢先广播 `Cancelled`，由正在结束的 prepare 统一发布，避免“取消动作与下载完成同时发生”时出现事件与实际状态不一致。
- 文档修正：故障排查不再声称插件自动写日志，补充 `tracing-subscriber` 初始化与 `tauri-plugin-log` 桥接方法；澄清 `Checking` 是瞬态、检查结束后的回流是合法状态。
- 发布元数据：engine/plugin/cli 补充 `readme`、`keywords`、`categories`、`documentation`；testkit 开发依赖改为 path-only，避免要求发布测试夹具 crate；npm 包补充 `keywords` 与 `sideEffects`。
- 性能基线：新增 `journal/verify` criterion 基准（100 个 Journal 操作重放、1000 个暂存文件校验），并为所有 bench 声明 `harness = false`。
- 文档：补充 per-machine 启动恢复、Authenticode 签名、NSIS perUser/perMachine 手动验收清单、crates.io/npm 发布顺序与 `key_rotation` 当前边界。
- `HttpFetcher::new_default`：统一 10s 连接超时、30s 单次读取超时与 User-Agent，避免大对象被总超时中断。
- 网络重试：连接/超时/5xx 指数退避，最多 3 次；4xx 立即失败。
- 测试夹具：真实 HTTP `MockServer`（Range 开关、断流注入、403/5xx、请求与 Range 记录）与运行时 minisign 测试密钥。
- 端到端场景：`e2e` 覆盖首次安装、增量更新、无更新零下载、5xx 重试、崩溃循环回滚、UAC 取消恢复、跨卷替换与真实 CLI 回滚发布；断言增量成功时全量对象未被请求。
- 清理韧性：`confirm_healthy` 与回滚删除 staging/备份目录时对 Windows 瞬时占用重试，避免目录永久残留。
- 恢复语义修复：确认流程删掉 Journal 后中断，下次启动仍读取 `commit.status=completed` 并报告 `Committed`，不再误复用已消费的 PREPARED 计划。
- 故障注入测试：Journal J-01..J-12（部分提交、状态丢失、重复重放、外部篡改、失败重试）与 Committer C-01..C-07/R-09/R-10（替换运行中镜像、残留备份、trash 创建、并发锁、确认后不回滚、阈值 1，以及 `FaultyFs` 注入的磁盘满、权限拒绝与落盘损坏）。
- 提交失败恢复：`commit.status=failed` 在下次启动先幂等重放，临时性失败可直接续完；仍失败则按逆日志回滚到旧版本并记录 `skipped_version`，不再让安装停留在混合状态。
- 文件移动仅在跨卷（`ErrorKind::CrossesDevices`）时回退到复制；权限或磁盘错误立即失败，避免无谓的大文件复制并暴露真实原因。
- 测试稳定性：修正 `cancelled_prepare_keeps_staged_files` 对并发下载顺序的错误假设，改为以取消时已完成的对象做断言。
- 网络与暂存韧性测试：F-01 断流续传、F-02/F-03 预签名刷新、F-04 Range 不支持回退全量、F-05 有效头但载荷错误回退全量、F-06 重试有界、F-08 4xx 不重试、F-09 并发上限、F-10 读超时；S-04 补丁与全量双双失败、S-05 下载前磁盘空间预检（超大声明体积触发真实可用空间不足）、S-07 PREPARED 跨重启复用、S-08 暂存区篡改阻止提交。
- 预签名 URL：`signing_endpoint` 按协议 §9.5 的 POST 契约换取清单/签名/对象下载 URL，缓存并在到期前 60 秒刷新；403 时刷新后从当前偏移续传，连续 3 次仍失败返回 `E_NETWORK_PRESIGN_EXPIRED`。
- prepare 并发下载：按 `max_concurrent_downloads`（默认 4）限制并发，保持暂存结果排序、取消与失败即停语义；F-09 用延迟响应断言并发峰值不超限。
- 签名错误细分：受信 key ID 匹配但清单被篡改返回 `E_SIGNATURE_INVALID`；签名对象 404 返回 `E_SIGNATURE_SIG_MISSING`，不再一律归为无受信密钥。
- 安全测试：SEC-01/02/03 清单字段篡改、SEC-08 签名缺失、SEC-10 `key_rotation` 不扩大信任集、SEC-14 Journal 路径逃逸、SEC-16 多受信密钥、SEC-17 暂存源篡改重放失败、SEC-18 超大清单、SEC-19 解压上限。
- 生命周期边界：`cancel_prepare` 取消后保留已完成暂存文件，下次 prepare 直接复用；缺少 PREPARED 时 `begin_commit`/`resume_prepared` 返回 `E_NOT_PREPARED`；新增默认权限覆盖六个命令的契约测试。
- 插件生命周期测试：`tests/lifecycle_contract.rs` 用 Tauri mock runtime 覆盖 P-01/P-02/P-03/P-04/P-06/P-11/P-14，包括启动期 Journal 恢复、崩溃循环回滚、`auto_check` 后台 prepare 与 `Prepared` 事件、`auto_confirm` 窗口就绪延迟确认、`confirm_healthy` 的备份清理、退出时提交 Journal flush 以及无 ACL 时命令被拒；同文件覆盖 SEC-12（未知命令被运行时拒绝）与 SEC-13（额外 IPC 参数被忽略）；Windows 测试目标补充 comctl32 v6 清单依赖以便加载 mock runtime。
- 平台范围：只交付 Windows 桌面端，移除移动端占位模块；非桌面平台仍在注册期返回 `E_UNSUPPORTED_PLATFORM`，不会静默失败。
- 工程骨架：workspace、引擎/插件/CLI/testkit crate、前端包、示例与端到端测试目录。
- 目录结构规范、协议、架构与测试文档。
- 国内镜像配置与基础 CI 门禁。
