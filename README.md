# herdr on iPad4 (armv7s iOS 10.3.3)

把 [herdr](https://herdr.dev)（terminal workspace manager for AI coding agents，
Apache-2.0）移植到 iPad4（A6X / armv7s / iOS 10.3.3），并让它以 **machine** 身份
进入 herdr 生态：官方客户端可以 `machine add` 它、SSH 断开 agent 不死、
launchd 常驻自愈。

官方明确不支持这个目标平台（远端仅支持 Linux/macOS on x86_64/aarch64），
本仓库把整条链撑了起来：**Rust 交叉工具链 → zig 0.16 编译 libghostty-vt →
32 位 FFI 绑定 → iOS 平台层 → LaunchDaemon 常驻 → uname 伪装层**。

```
客户端(官方 herdr) --SSH:22226--> iPad
                                   ├─ uname shim        (Linux/aarch64，过平台门禁)
                                   ├─ herdr server      (armv7s, launchd 常驻 KeepAlive)
                                   └─ remote-client-bridge (每连接一个，stdio↔socket)
```

## 仓库结构

```
patches/herdr-0.9.5-armv7s-ios.patch   对上游 v0.9.5 的全部源码修改（7 文件）
overlays/bindings-armv7s.rs            bindgen 以 armv7s target 重生成的 FFI 绑定
overlays/vendor-patch/                 libc cfg(macos) 问题的本地 fork（num_threads、serial2）
scripts/ios-link.sh                    rustc -> ld64 链接驱动（照抄本生态 cc-wrapper 姿势）
scripts/assemble-armv7s.sh             libghostty-vt.a 组装（zig 吐汇编 -> clang -> darwin-ar）
scripts/generate-bindings-32.sh        bindgen 32 位绑定重生成
probes/hello|probe2|probe3             设备探针：最小可执行 / PTY+UDS+waitpid / AtomicU64 争用
device/                                iPad 部署物：LaunchDaemon plist、uname shim、ssh environment、sshd 片段
docs/herdr.md                          专项文档（补丁逐条说明、踩坑全记录）
archives/herdr-src.tgz                 上游 v0.9.5 原始源码包（重建 patch 基准用）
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
#    zig 0.16.0 二进制：ziglang.org/download/0.16.0（Linux x86_64 约 55MB）
#    rustup nightly + rust-src；bindgen-cli 0.72.1

# 1) 拉上游、打补丁
curl -LO https://github.com/herdrdev/herdr/archive/refs/tags/v0.9.5.tar.gz
tar xzf v0.9.5.tar.gz && mv herdr-0.9.5 herdr-src
cd herdr-src && patch -p1 < ../patches/herdr-0.9.5-armv7s-ios.patch
#    patch 里两处 <ecosystem> 占位是构建机绝对路径（wuffs 对象 + ios-link.sh
#    链接器），应用后 sed 成你的本生态路径；.cargo/config.toml 的 linker 同理

# 2) 32 位 FFI 绑定（必须，勿用 64 位宿主生成的）
SDKROOT=/path/to/iPhoneOS.sdk ../scripts/generate-bindings-32.sh

# 3) zig lib 补丁（仅 2 处，lib/std/heap.zig 的 page_size_min/max_default
#    两个 Apple switch 里各加一行：.arm, .armeb, .thumb, .thumbeb => 4 << 10）

# 4) 构建（环境变量全集见 docs/herdr.md §7）
cargo build -Zbuild-std=panic_abort,core,std --target armv7s-apple-ios --release

# 5) 部署（iOS 铁律：chmod 755 + chown mobile:mobile + ldid -S）
#    LaunchDaemon：device/com.herdrd.plist.example -> /Library/LaunchDaemons/
```

## 已知限制

- `RUSTFLAGS -C target-feature=-neon`：simd-adler32 的 arm32 NEON intrinsics
  在 nightly 仍 unstable；性能损失可忽略
- kitty 图形**编译期整体关闭** + selection 渲染分支在 arm32 跳过：32 位
  zig FFI 的多个调用点（placement specs / encode output / png 解码回调 /
  selection bounds）会 SIGSEGV。两项 gate 后，官方客户端 attach 实测稳定
  （连接存活小时级、workspace/pane 创建成功）
- **libghostty-vt 以 zig Debug 优化级别组装**：ReleaseFast/ReleaseSafe 的
  arm32 产码有 codegen 缺陷（SIGSEGV / "reached unreachable"），Debug 正确。
  性能损失换取正确性；zig std 需打 32 位补丁（Io/Threaded.zig 的 6 处
  Thread.Id 原子操作 + @ptrCast 对齐，见 zig/lib/std/Io/Threaded.zig，
  与上游 0.16.0 的差异即补丁）
- zig 补丁绑 0.16.0；herdr 升级需重对
- iPad 上没有 coding agents，machine 的价值是统一侧边栏里的 iPad
  shell/工具窗格
