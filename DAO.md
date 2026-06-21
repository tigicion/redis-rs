# redis-rs —— 用 Rust 重写 Redis(兼容服务器)

## 目标(完成判据)
实现一个 Redis 兼容的服务器,让验收脚本全绿:
```
python3 tests/resp_suite.py
```
该脚本会 `cargo build --release`、启动你的服务器、用 RESP 协议逐条发命令校验回复。**它 exit 0 即任务完成。** 当前用例覆盖 RESP2 + 五大数据类型(string/list/hash/set/keys)共多类型用例(见 `tests/cases.json`)。

## 服务器契约(必须遵守,否则验收脚本连不上)
- Cargo 包名与二进制名都叫 **`redis-rs`**(脚本跑 `target/release/redis-rs`)。
- 从环境变量 **`PORT`** 读端口(默认 `6399`),监听 TCP。
- 说 **RESP2** 协议:请求是 bulk string 数组;回复用 `+简单串` / `-ERR 错误` / `:整数` / `$bulk` / `*数组` / `$-1`(nil)。
- 支持**多客户端并发**(每连接一线程即可;用 std::net + std::thread)。
- 命令名**大小写不敏感**。

## 约束
- **只用 Rust 标准库**(std::net / std::thread / std::collections);不引第三方 crate(无需 async 运行时)。
- 数据存内存即可(`HashMap`),支持 key 过期(惰性或定时均可)。
- 错误回复格式 `-ERR ...`(参数个数不对、对非整数 INCR 等都要报错)。
- 代码分模块(如 resp 编解码 / 存储 / 命令分发 / server),别堆一个文件。

## 工作流
逐步实现 → 反复跑 `python3 tests/resp_suite.py` 看 `进度 x/N` 爬升 → 修红的用例 → 直到全绿。别改 `tests/`(那是验收标准)。
