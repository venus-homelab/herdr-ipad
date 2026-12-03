# herdr TUI 移植专项（armv7s iOS 10.3.3）

> 日期：2026-11-29 · 状态：**✅ 完成（2026-11-30）——ghostty-vt 已重写为纯 Rust
> （alacritty_terminal 内核，见 §10），官方客户端 remote attach +
> workspace/pane 全功能实测可用（Windows 客户端验收）**
> 工作区：`tmp/herdr-probe/`（源码 + 补丁 + 组装脚本，未入库）

## 1. 它是什么、为什么做

herdr（herdr.dev，Apache-2.0，Rust）是为 coding agents 设计的终端复用器：
server 常驻后台管 PTY，客户端（TUI/手机 App）经 SSH attach。
目标是让 iPad4 以 **machine** 身份进入 herdr 侧边栏——
官方明确不支持（"Linux/macOS on x86_64/aarch64, or Windows on x86_64"），
本专项把它撑起来。

## 2. 设备侧最终形态

| 项 | 值 |
|---|---|
| 二进制 | `/var/mobile/.local/bin/herdr`（armv7s Mach-O，28MB，已 ldid -S） |
| 常驻 | **LaunchDaemon `com.<yourname>.herdrd`**（KeepAlive，mobile 用户）——SSH 会话清理/锁屏杀不死，这是 iOS 后台进程唯一正路 |
| 实测 | `status server --json` → running / protocol 22 / endpoint_compatible / **detached_server_daemon:true**；跨 SSH 断开存活 |

### uname shim 作用域（2026-11-30 定稿）

伪装只作用于 **ossh(22226) 非交互会话**（`~/.ssh/environment` 注入 PATH，
herdr bridge 的唯一通道）；dropbear(22) 交互/非交互均为真身 Darwin
（`~/.profile` 的注入已撤）。shim 本体自足实现（全 flag 精确应答，
真身在 /bin/uname），见 device-setup/uname-shim。

## 3. 工具链（仓库第一条 Rust 线）

```
rustup nightly 1.102 + rust-src → -Zbuild-std（armv7s-apple-ios 是 tier 3）
链接器：rust-probe/ios-link.sh（照抄 cc-wrapper 姿势：直调 x-ld64，
        -arch armv7s -platform_version ios 10.3 -undefined dynamic_lookup -lSystem tbd）
crates.io 走 USTC sparse 镜像（~/.cargo/config.toml）；GitHub release 大件走 本机 socks5 代理（详见私有配置）
```
设备探针三连：hello → PTY/UDS/waitpid（probe2）→ AtomicU64 四线程争用（probe3），
全部 ldid 三件套后实测通过。**armv7s 的 64 位原子是内联指令，无 libcalls。**

## 4. 源码补丁清单（全部在 herdr-src）

1. `crates/ghostty-vt/build.rs`：zig_target 映射加 armv7s → `arm-ios`；
   wuffs/wuffs 归档走 assemble-armv7s.sh（见下）
2. `vendor/libghostty-vt/pkg/wuffs/build.zig`：arm+Darwin 时跳过 zig 编 C，
   链接 cc-wrapper 预编的 wuffs 对象（zig 的 clang wrapper 对 Apple 32 位
   传 `-mabi=`，Apple 目标拒收）
3. `vendor/libghostty-vt/build.zig`：arm32 Apple 跳过 dylib（只产 static）
4. **`assemble-armv7s.sh`（核心）**：zig 0.16 的 arm32 Mach-O 对象读写完全未实现
   （静态归档静默产空壳、注入对象报 "failed to parse TBD"）。
   出路：`zig build --verbose` 抓权威模块命令行 → 改 `build-obj
   -fno-emit-bin -femit-asm` 吐 40MB 汇编文本 → clang(-target armv7s) 组装
   → darwin-ar 合并 wuffs 对象。汇编没有格式版本陷阱。
5. zig 安装目录 `lib/std/heap.zig`：page_size_min/max 的 Apple switch 加 arm=4K
6. 依赖补丁：simd-adler32（RUSTFLAGS -C target-feature=-neon，arm32 NEON
   intrinsics 在 nightly 仍 unstable）、num_threads/serial2（libc 的
   cfg(macos) API → 本地 vendor fork，mach_task_self_ 直接声明）
7. `crates/ghostty-vt/src/bindings.rs`：删除 63 个 bindgen 64 位布局断言
8. `src/platform/fallback.rs`：iOS 命中的平台桩——补 11 个 server 必需函数
   （client stream 读写、配置原子写、tcgetpgrp），**detach 改真实现**
   （pre_exec setsid + getsid(0)==pid 检测）；无 SIGHUP 免疫时 SSH 断开会
   收割 server——配合 LaunchDaemon 后由 launchd 直接管理，问题消解
9. `src/remote/attach.rs`：客户端平台白名单收 `iPad*/iPhone*` 前缀与
   armv7s（iPad 的 `uname -m` 报机器标识 "iPad3,4"，不是架构）

## 5. 客户端侧（另一台机器）

- 用本仓库编出的 patched 客户端（x86_64-linux，`herdr-src/target/release/herdr`）
  替换官方 0.9.5——白名单 patch 是 hard requirement，否则 uname 检查先行拒绝
- `~/.ssh/config` 配 iPad 别名（dropbear:22 / ossh:22226 均可）
- `herdr machine add ipad --label "ipad4"` 或 `herdr --remote ipad`
- 发现路径命中设备上已装的二进制（`/var/mobile/.local/bin/herdr` 在
  Darwin 候选表里），不会触发下载（macos-armv7s 的 release asset 不存在）

## 6. 已知限制

- RUSTFLAGS 关了 NEON（simd-adler32 的 arm32 NEON intrinsics 问题），
  性能损失可忽略（A6X 单核）
- 设备端无 coding agents，iPad machine 的价值 = 统一侧边栏里的
  iPad shell/工具窗格（7z/git/ffmpeg 等已部署工具）
- zig 那套补丁绑 0.16.0；herdr 升级需重对

## 7. 重建命令速查（2026-11-30 起无 zig 版）

```sh
cd <repo>/herdr-src
source ~/.cargo/env
export SDKROOT=$HOME/ios-tool/iPhoneOS10.3.sdk IPHONEOS_DEPLOYMENT_TARGET=10.3 RUSTUP_TOOLCHAIN=nightly
export RUSTFLAGS="-C target-feature=-neon"   # simd-adler32 的 arm32 NEON 问题仍在
# 链接器走 .cargo/config.toml → scripts/ios-link.sh（rustc→ld64 驱动）
cargo build -Zbuild-std=panic_abort,core,std --target armv7s-apple-ios --release
# 检查：cargo check -Zbuild-std=panic_abort,core,std --target armv7s-apple-ios --workspace
# 部署：cat 流传输 → chmod 755 → chown mobile:mobile → ldid -S
```

zig 相关变量（ZIG/WUFFS_PREBUILT/LIBGHOSTTY_VT_SIMD/ASSEMBLE_SCRIPT、
RUSTFLAGS 的 link-arg）**全部作废**：ghostty-vt 已是纯 Rust crate（见 §10）。


## 8. attach 卡点（2026-11-29 深挖记录，待上游级修复）

**现象**：machine add / 暖启动稳定可用；attach（长连接，服务端初始化
Terminal/RenderState）在 zig FFI 内 SIGSEGV。

**证据链**（probes/probe4-7，全部设备实测）：
- probe5：纯函数 `ghostty_unicode_codepoint_width` 完全正常 -> zig 产码
  本身可在设备执行
- probe6：`ghostty_terminal_new` **正确签名**（注意：第一个参数是
  allocator！早期 probe4 崩溃是探针自己的签名 bug）+ NULL allocator
  （官方 default 约定）在部分构建上 rc=-1；显式 malloc vtable 则
  terminal_new 成功
- probe7：即便 terminal_new 成功，`render_state_update/free` 仍 SIGSEGV
  @NULL；server 侧三处崩溃点（fullReset / render_state_free /
  encode_graphics_output）分布在 Terminal、RenderState、kitty graphics
  三个子系统
- 已排除：FFI 结构布局（bindgen 32 位重生成）、allocator、TLS、符号缺失、
  jetsam、-Dcpu 变体、窗口尺寸
- crash 现场（反汇编）：`strb r1, [r0+0x18]`，r0=NULL；zig 内部调用约定
  的 sret 走 lr（`add lr, sp, #N` 后直接 bl，bl 覆写 lr）——同源码在
  64 位全绿，32 位稳定崩，指向 zig 0.16/LLVM arm32 后端的结构传参缺陷

**结论**：kitty graphics 的 FFI 面可以编译期关掉（已做，见 README），
但 Terminal/RenderState 的核心生命周期也踩同一 zig 缺陷，attach 需要
上游级修复（zig 修 arm32 ABI，或 ghostty-vt 出 32 位测试/支持）。

**修复（2026-11-29 深夜，commit dbaa20e）**：三处绕行后 attach 稳定——
① kitty graphics 编译期关闭（zig feature gate + Rust 注册早退）；
② selection 渲染分支 arm32 跳过（render.zig comptime break）；
③ REMOTE_BRIDGE_IDLE_TIMEOUT_SUPPORTED 加 ios（bridge 不再拒
   --idle-timeout-v1）；外加 zig std Io/Threaded.zig 6 处 32 位补丁 +
   **libghostty-vt 改用 zig Debug 优化级别组装**（ReleaseFast/ReleaseSafe
   的 arm32 产码有 codegen 缺陷，Debug 正确——正确性换性能）。
**实测**：官方客户端 attach 连接存活小时级、workspace/pane 创建成功、
零崩溃。当前可用形态：machine add + attach + workspace/pane 全通。

## 9. 迁移与重建提示（herdr-ipad 仓库内）

- zig 包缓存：仓库 zig-cache/（ZIG_GLOBAL_CACHE_DIR 指向它）
- wuffs 预编对象：dist/wuffs-armv7s.o（重编用 clang -target
  armv7s-apple-ios10.3 + kitty 宏集）
- 归档输出与 RUSTFLAGS 的 link-arg 必须是同一路径：
  export GHOSTTY_VT_ARCHIVE=<repo>/dist/libghostty-vt.a
- 伪装层三件套在 device/（uname shim 装到 ~/.local/bin、
  ssh environment、sshd PermitUserEnvironment yes），
  **客户端 ssh 必须走开 PermitUserEnvironment 的那个 sshd**（22226）

## 10. ghostty-vt 重写：zig 内核 → alacritty_terminal（2026-11-30）

**为什么**：§8 的 attach SIGSEGV 根因是 zig 0.16/LLVM arm32 后端的结构传参缺陷
（64 位同码全绿、32 位稳定崩，zig Debug 建也慢 10-50 倍）。上游不再支持
arm32，等修复无意义 → 换内核。

**方案**：`crates/ghostty-vt` 全量重写为纯 Rust，内核换
`alacritty_terminal 0.25`（纯 Rust：vte/bitflags/parking_lot/regex-automata）。
对外 API 形状保持 FFI 时代表面，herdr 主体零改动。probe8 先行在设备上验证了
alacritty 的 VT 解析/光标（零崩溃）。

**crate 模块**（已作为一等文件入库，`!herdr-src/crates/ghostty-vt` 例外）：
- `lib.rs`：Terminal（全部 FFI 时代方法，挂在 alacritty grid 上）+
  RenderState 快照 + RowIterator/RowIter/RowCells/RowCellIter
- `input.rs`：KeyEvent/KeyEncoder/MouseEvent/MouseEncoder，真实编码
  （legacy xterm + kitty CSI-u 子集；SGR/SGR-pixels 鼠标）
- `ffi.rs`：FFI 时代枚举/常量垫片（GhosttyKey* 等，纯整数别名）
- `kitty.rs`：KittyImage* 类型（管线在 armv7s 编译期仍禁用）
- `palette.rs`：xterm-256 调色板 + codepoint 宽度（unicode-width）
- `pane_graphics_files.rs`：上游原样保留（图形文件存储，herdr re-import）

**关键契约还原**（herdr 侧写死的行为）：
- `cells.bg_color()/fg_color()` 返回**经快照调色板解析的 RgbColor**；
  `content_bg_color()` 返回**原始 CellColor**（供 inverse 处理）
- `RowIter::selection()` 必须返回 `Ok(None)`——herdr 见到 Some 会走
  fallback 分支（选择渲染是 herdr 自己的状态）
- `Terminal::write(bytes)` = pty→VT 喂数（无返回值）；响应走
  write_pty 回调或 take_pty_output
- `mode_get/set` 用宿主 override 掩码叠加 alacritty 跟踪的位
- `clear_screen()` 返回 bool；`compress_incremental()` 返回 Unsupported

**相对 zig 后端的功能降级**（全部记录在案，后续可补）：
1. kitty 图形管线禁用（本就是 SIGSEGV 源，先保 attach）
2. OSC 7 pwd 不跟踪（alacritty 无此事件）→ cwd 指示器不更新
3. damage 跟踪粗粒度：每次 update 全量快照、全行 dirty（性能可后补）
4. 链接：cell 级 hyperlink 走 alacritty；无链接时的词选择用有界空白扫描
5. 光标 blinking 直接采 alacritty CursorStyle（herdr 的 decscusr 跟踪器并存）

**验证路径**：cargo check 全绿（288→0）→ release 构建 → 设备部署
（三件套：chmod/chown/ldid -S）→ 官方客户端 attach。

**选型启示（已立为用户级准则）**：legacy 32 位/小众 iOS 目标不引入 zig
类依赖——先问“上游还为这个 target 测试吗”；绕不动的 codegen/ABI 级
“毒”直接换依赖，不供没人修的角落。详见 ~/.dsh/AGENTS.md 准则 18
“远离 zig”（2026-12-03）。

## 11. 渲染残影（2026-12-01 观测，暂归档）

**症状**（用户报，已不复现）：滚动条来回滚动后，个别字符遗留残影（该重画的
格子没重画），Windows 官方客户端可见。

**已排除**：ghostty-vt 快照层（probe10：104×39 + ANSI 颜色 ls 输出 + 滚动
往返，117 行自校验全对）；kitty 关闭/全量快照两个已知项（机制上都不产生
残影）；"上游 bug"（早先 LOCAL 复现的 SGR 泄漏是取证脚本自身缺陷——VT
模拟器未处理 CSI 跨 chunk 切断，已修复并以修好的模拟器对官方 Linux 栈
取证：0 可疑行，与 iPad 一致干净）。

**最可能机制**：server 增量帧与客户端屏幕失步（低概率时序），同日的
config.toml（login shell）修改伴随了 killall 重启 server——重启重置渲染
diff 基准后残影消失，因此因果指向重启而非 login 本身。

**复发时取证**：拉伸窗口触发全帧重绘。残影消失 → server 增量帧失步
（考虑在滚动事件后强制全帧）；仍残留 → 出带渲染事件日志的 debug server。

## 12. 滚轮方向修复（2026-12-01）

**症状**：iPad 上滚轮方向与 Windows 客户端连宿主机相反。
**根因**：ghostty 的 scroll viewport delta 语义（正 = 视口向下回新内容，
负 = 向上看历史——herdr 的 scroll_up 发负、scroll_down 发正）与 alacritty
的 Scroll::Delta（正 = offset 增加 = 向上）**相反**；移植时只验证了行为
自洽（probe9），没对照调用方约定。修法：scroll_viewport_delta 取反桥接；
scroll_viewport_row 与公共 delta 解耦（alacritty 原生 offset 空间直算）。
**教训**：移植 FFI 函数时逐个对照**调用方的符号约定**，行为自洽 ≠ 语义正确。

## 13. iPad 本地 agent 路线决策（2026-12-01）

**背景**：herdr 的定位是 agent 工作区，但设备上还没有 agent 本体。评估了
JS 运行时路线（跑 Claude Code）与 Rust agent CLI 路线。

- **bun（已放弃）**：新版确实 Rust 化（GitHub 语言统计 Rust 92.5M 居首，
  Zig 归零），但 JS 引擎**仍是 C++ WebKit JavaScriptCore**（vendor 构建期
  checkout，boringssl/libuv/lsquic/tinycc/yarr 等 10 个 C 底座陪绑）。
  armv7s 需要编 JSC——WebKit 官方早已放弃 32 位 ARM，fork 的 32 位支持
  状态是一票否决点。与 Node（V8 无 iOS target，nodejs-mobile 补丁停在
  Node 10/12）同量级大工程（5-10 天当量，月内），投入产出比不成立。
  仓库 945M 源码已清理。
- **codex（可行性实证，暂缓于构建内存）**：OpenAI 的 Rust agent CLI——
  830/831 编译单元在 armv7s 通过（全部 C 库含 aws-lc/ring/tree-sitter 编过），
  唯一剩余 codex-core 单 crate rustc 峰值 2.6G 超构建机 3G 内存。
  全部补丁与恢复方案已归档：github.com/venus-homelab/codex-ipad——openssl 仅 musl 激活
  （armv7s 走 rustls），C 依赖仅 tree-sitter 系（apply-patch/shell-command
  两个 crate，cc 交叉环境现成）。cargo check 跑通后即部署试点。
- **Claude Code**：Node 生态，iPad 本地跑不动——继续走"宿主机跑 agent、
  iPad 做 herdr 终端/看板"的现状架构。

## 14. JS 运行时三连判死 + Node 生态分工（2026-12-01 收档）

**问题**：armv7s 上有没有能用的 JS 运行时？有没有兼容 Node 生态的？

**三连判定**（证据见上文与仓库记录）：

| 运行时 | JS 引擎 | 判死点 |
|---|---|---|
| bun（Rust 化新版） | WebKit JSC（C++，vendor checkout） | WebKit 官方弃 32 位 ARM；fork 状态未知 + 10 个 C 底座陪绑 |
| deno | V8（C++，rusty_v8） | rusty_v8 官方 44 个预编译资产（v152.2.0）**全部 64 位**；"iOS + 32 位 ARM"组合在 V8 源码里从未存在 |
| Node 本体 | V8 | nodejs-mobile 补丁集停在 Node 10/12；现代 Claude Code 需 Node 18+ |

**结构性根因**：iPad4 的 A6X 是 32 位 CPU——现代 JS 引擎（JSC/V8）的
新版本都只活 64 位。这是平台代差，不是移植技术问题。

**"能跑 JS" ≠ "能跑 agent"**：Claude Code/Gemini CLI 需要 Node 18+ 级别的
完整 node:* API + JIT 级性能，任何 armv7s 引擎（系统 JSC ES2017 /
QuickJS-NG ES2023 / Boa 纯 Rust）都撑不起。

**armv7s 上"能用"的 JS 运行时**（脚本场景，待 probe11 实测）：
系统 JavaScriptCore.framework（零移植，ES2017）、QuickJS-NG + rquickjs
（ES2023，纯 C 2MB）、Boa（纯 Rust）。配套 polyfill 运行时 txiki.js。

**Node 生态的真实替代**：
1. herdr 远程架构——Node 工具跑宿主机，iPad 是终端/看板（现状，正确姿势）
2. npm 热门工具的 Rust 原生替身直接装：codex（agent）、oxlint（lint）、
   dprint（format）、tsgo（微软官方 Rust TS）、rolldown（bundler）
3. iPad 本地 agent = codex（见 §13）

## 15. lexe（QuickJS 系 Node 兼容运行时）armv7s 移植成功（2026-12-02）

**lexe**（[Ray-D-Song/lexe](https://github.com/Ray-D-Song/lexe)，LLRT fork）
在 iPad4 armv7s 上**编译通过、链接成功、设备运行验证通过**。

**验证结果**（设备实测）：
- `console.log` ✓、`path.join` ✓、JSON ✓、Date ✓
- `fs.writeFileSync/readFileSync/existsSync/readdirSync` ✓
- `crypto.createHash("sha256")` ✓

**与 §14 三连判死的关系**：lexe 是 QuickJS 引擎（非 V8/JSC），不受
"现代 JS 引擎只活 64 位"的结构性限制。lexe 的 Node API 覆盖度（fs/crypto/
path/http/net/tls 等）远超"能跑 JS"的最低线，是 armv7s 上**第一个可用的
Node 兼容运行时**。

**移植代价**（9 项补丁）：
1. rquickjs-sys bindgen armv7s-apple-ios 绑定（Apple ABI double align=4）
2. lexe_utils/lexe_napi size_t u64→qjs::size_t（8 处）
3. users-0.11.0 registry 补丁（iOS cfg gates）
4. ring-0.17.14 registry 补丁（ASM_TARGETS ios32 + Apple+ARM 汇编禁令移除
   + 7 个 pregenerated ios32 .S）
5. lexe_fs graceful stream-class skip（node:stream JS init 上游未接线）
6. webassembly/wasmz 从 base 摘除（Zig 无 iOS target）
7. snmalloc 从 iOS 摘除（std System 分配器）
8. ios-cc.sh（armv7s cc-wrapper，含 cc-rs MSVC 误判防御）
9. ios-link.sh + ar/ranlib darwin-format 垫片

**已知缺口**：node:stream JS 模块未注册（上游）→ fs.createReadStream
不可用（同步 API 正常）；node:webassembly 已摘除；snmalloc 已摘除。

**仓库**：venus-homelab/lexe-ipad（branch: armv7s-ios-clean）

## 11. agent 面板识别（2026-12-03 修复，iPad4 + lexe 载体）

**症状**：pane 里跑着 pi（终端标题都是 "π - mobile"），左侧 agents
状态栏 / `herdr agent list` 始终为空。

**根因三层**（设备实证，见 probes/ios-procprobe.c）：

1. **平台层**：iOS 构建走 `cfg(not(linux,macos))` fallback 后端，
   `foreground_job`/`available_pane_shell` 恒 None → detected_agent 恒空、
   `agent.start` 恒报 `agent_pane_busy`。**修复**：iOS 启用 macos 后端。
2. **符号层**：libc-0.2.190 把 libproc（proc_pidinfo/proc_listpids）标为
   "Prohibited on iOS"（App Store 政策，非符号缺失）。**修复**：macos.rs 内
   iOS shim——extern "C" 直连 libSystem + `proc_bsdinfo` 结构体逐字段抄
   libc macOS 定义。机型实测：proc_pidinfo 返回 136 ✓ proc_listallpids ✓。
   Carbon（TIS 输入源）整簇保持 macos 独享（iOS 不链接 Carbon 框架）。
3. **argv 层**：**iOS 10 的 KERN_PROCARGS2 抹掉 argv 段**（全缓冲扫描
   cli.js 无命中；exec_path 截尾成 "il/mobile"，argc 保留，**env 段完整**）。
   herdr 检测依赖 argv 解包（lexe cli.js → pi）全部失效。**修复**：
   身份走 herdr 内置 `HERDR_AGENT` env hint（`process_agent_hint` 读
   procargs2_env）+ lexe 加入通用运行时解包名单（argv 可用平台同样生效）。

**设备配套**：`/var/mobile/.local/bin/pi` launcher 先
`HERDR_AGENT=pi; export HERDR_AGENT` 再 `exec lexe cli.js`——进程组
leader 的 env hint 即被 probe 读取命中（read_hint 路径）。

**验证**：新 pane 内启动 pi → `herdr agent list` 出现 agent=pi、
agent_session 挂载（扩展上报被受理）、状态 idle/done 正常流转。

**叠序补丁**：`patches/herdr-0.9.5-agent-detect-fallback.patch`
（在主 port patch 之后 `patch -p1` 应用；含 4 文件终态，
已自验证 pristine+主patch+补丁 == herdr-src）。

**注意**：KERN_PROCARGS2 的 argv 抹除是 iOS 内核行为，未来若 macOS-style
argv 识别回归会静默失效——env hint 是 iOS 上的主通道，勿删 launcher 的
HERDR_AGENT 注入。
