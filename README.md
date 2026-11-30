# herdr on iPad4 (armv7s iOS 10.3.3)

把 [herdr](https://herdr.dev)（terminal workspace manager for AI coding agents，
Apache-2.0）移植到 iPad4（A6X / armv7s / iOS 10.3.3），并让它以 **machine** 身份
进入 herdr 生态：官方客户端可以 `machine add` 它、SSH 断开 agent 不死、
launchd 常驻自愈、**remote attach + workspace/pane 全功能可用**
（2026-11-30，Windows 官方客户端实测）。

官方明确不支持这个目标平台（远端仅支持 Linux/macOS on x86_64/aarch64），
本仓库把整条链撑了起来：**Rust 交叉工具链 → ghostty-vt 纯 Rust 重写
（alacritty_terminal 0.25 内核，zig 0.16 FFI 被 32 位 codegen 缺陷逼退）→
iOS 平台层 → LaunchDaemon 常驻 → uname 伪装层**。

```
客户端(官方 herdr) --SSH:22226--> iPad
                                   ├─ uname shim        (Linux/aarch64，过平台门禁)
                                   ├─ herdr server      (armv7s, launchd 常驻 KeepAlive)
                                   │    └─ crates/ghostty-vt (纯 Rust, 本仓库一等文件)
                                   └─ remote-client-bridge (每连接一个，stdio↔socket)
```

## 仓库结构

```
herdr-src/crates/ghostty-vt/           ★ 纯 Rust VT 内核（一等文件，100% 本仓库代码）
patches/herdr-0.9.5-armv7s-ios.patch   对上游 v0.9.5 其余源码的全部修改
overlays/                              zig 时代资产：32 位 FFI 绑定、vendor fork（证据链留存）
scripts/ios-link.sh                    rustc -> ld64 链接驱动（照抄本生态 cc-wrapper 姿势）
scripts/attach-smoke-test.py           attach 回归冒烟（pty + marker 回显环回）
scripts/assemble-armv7s.sh             (历史) zig 汇编组装管线，随重写退役
probes/probe1..8                       设备探针：工具链 / FFI / zig codegen / alacritty 验证
device/                                iPad 部署物：LaunchDaemon plist、uname shim、ssh environment、sshd 片段
docs/herdr.md                          专项文档（补丁逐条说明、踩坑全记录）
archives/zig32-patches/                zig32 补丁留存（Threaded.zig 6 处 + heap.zig 2 处，全文）
```

## 关键认知（为什么每一步长这样）

1. **zig 0.16 不能读写 arm32 Mach-O 对象**：静态归档静默产空壳、注入对象报
   `failed to parse TBD file`。出路是让它吐**汇编文本**（`-femit-asm`，无格式
   陷阱），再用真 Apple-target clang 组装、darwin-ar 归档。
2. **bindgen 必须以 armv7s target 重生成**：64 位宿主生成的结构布局在 32 位
   上整体错位（`GhosttyPaste` 56 vs 32 字节），症状是任意 FFI 路径
   SIGSEGV（`Terminal.fullReset`、`render_state_free`）。
3. **Rust 对象与 C 对象的架构子类型必须一致**：rustc 产 armv7s，链接声明
   armv7s；cc-wrapper 生态默认 armv7 会被 ld64 以
   "built for iOS-armv7 but building for iOS-armv7s" 拒收整个归档。
4. **iOS 后台进程只有 LaunchDaemon 一条正路**：SSH 会话派生的进程
   （setsid 也一样）会被系统收割；`KeepAlive` 的 LaunchDaemon 是
   dropbear 同款活法。
5. **官方客户端的平台门禁在远端 `uname` 上**：sshd `PermitUserEnvironment yes`
   + `~/.ssh/environment` 的 PATH 前置 + `~/.local/bin/uname` shim
   （`-s`→Linux、`-m`→aarch64，其余透传真 uname）即可让官方 0.9.5 客户端
   无补丁直连。注意必须报 **aarch64**——Linux 的 ARM 白名单里没有 armv7。

## 重建流程（另一台 iPad / 另一台构建机）

```sh
# 0) 前置：本仓库工具链经验出自 ~/ios-armv7-builder 生态（clang+x-ld64+tbd+ldid）
#    rustup nightly + rust-src（armv7s-apple-ios 是 tier 3，需 -Zbuild-std）

# 1) 拉上游、打补丁（ghostty-vt crate 会被仓库内的一等文件覆盖）
curl -LO https://github.com/herdrdev/herdr/archive/refs/tags/v0.9.5.tar.gz
tar xzf v0.9.5.tar.gz && mv herdr-0.9.5 herdr-src
cd herdr-src && patch -p1 < ../patches/herdr-0.9.5-armv7s-ios.patch
#    patch 里 <ecosystem> 占位是构建机绝对路径（ios-link.sh 链接器），
#    应用后 sed 成你的本生态路径；.cargo/config.toml 的 linker 同理
#    ghostty-vt：rm -rf crates/ghostty-vt && cp -r <repo>/herdr-src/crates/ghostty-vt crates/

# 2) 构建（环境变量全集见 docs/herdr.md §7）
export SDKROOT=/path/to/iPhoneOS.sdk IPHONEOS_DEPLOYMENT_TARGET=10.3
export RUSTUP_TOOLCHAIN=nightly RUSTFLAGS="-C target-feature=-neon"
cargo build -Zbuild-std=panic_abort,core,std --target armv7s-apple-ios --release

# 3) 部署（iOS 铁律：chmod 755 + chown mobile:mobile + ldid -S，覆盖必须重签）
#    LaunchDaemon：device/com.herdrd.plist.example -> /Library/LaunchDaemons/

# 4) 冒烟回归（客户端机上）：python3 scripts/attach-smoke-test.py <ssh-target>
```

## 已知限制

- `RUSTFLAGS -C target-feature=-neon`：simd-adler32 的 arm32 NEON intrinsics
  在 nightly 仍 unstable；性能损失可忽略
- kitty 图形管线编译期关闭（本就是 zig 时代 SIGSEGV 源，先保 attach 稳定）
- OSC 7 pwd 不跟踪（alacritty 无此事件）→ cwd 指示器不更新
- 渲染 damage 粗粒度：每次快照全行 dirty；目前实测流畅，卡了再细化
- 详见 docs/herdr.md §10（重写记录 + 与 zig 后端的功能对照）

## zig 时代的关键认知（历史，已被架构替代）

zig 0.16 的 arm32 路线最终被放弃（ReleaseFast/Debug 均有 32 位 codegen 缺陷，
attach SIGSEGV），完整踩坑记录见 docs/herdr.md §3-§9：
对象层损坏、TBD 误判、bindgen 32 位重生成、架构子类型一致性、
Io/Threaded.zig 六处 32 位补丁。这些教训解释了仓库里的 patches/、
probes/、zig/ 目录为何存在——它们是替换决策的证据链。

## 其它

- iPad 上没有 coding agents，machine 的价值是统一侧边栏里的 iPad
  shell/工具窗格
- 不向上游提 issue：设备本身已退役，上游也不会再支持 arm32

