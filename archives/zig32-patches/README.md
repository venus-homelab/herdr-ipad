# zig 0.16.0 arm32 补丁留存（2026-11-30 归档）

zig 路线已退役（ghostty-vt 重写为纯 Rust），这里是 `zig/lib/std/` 里改过的
两个文件的补丁后全文。重建 zig 工具链时：下载官方 0.16.0，用这两份覆盖：

- `Io/Threaded.zig` — 6 处 32 位修复（@ptrCast 对齐、@intCast、stderr 互斥锁
  的 u32 影子字段；iOS 上 Thread.Id = u64，需 truncate）
- `heap.zig` — page_size_min/max_default 两个 Apple switch 里
  `.arm,.armeb,.thumb,.thumbeb => 4 << 10`

背景见 docs/herdr.md §8-§9。zig 官方包可重新下载（Linux x86_64 约 55MB）。
