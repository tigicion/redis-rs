# redis-rs

一个用 **Rust 标准库**实现的 Redis 兼容服务器:RESP2 协议,支持 strings / lists / hashes / sets / sorted sets / bitmaps / 事务(MULTI-EXEC)等约 80 个命令,多线程、key 过期。

> 🐉 **完全由 [DAO CODE](https://github.com/tigicion/dao-code) 自主开发** —— 在 `dao --goal` 长任务自主模式下,从零实现、自跑测试、自我纠错完成。详见 dao-code 的长任务能力。

## 运行

```bash
cargo run --release            # 默认监听 127.0.0.1:6399
PORT=6380 cargo run --release  # 自定义端口

# 另开一个终端,用任意 redis 客户端连:
redis-cli -p 6399 ping         # → PONG
redis-cli -p 6399 set k v
redis-cli -p 6399 get k        # → "v"
```

## 测试

行为测试 oracle(零依赖 Python,启服务器逐条发 RESP 校验回复):

```bash
python3 tests/resp_suite.py    # 全绿 = 兼容性达标
```

## 支持的命令(节选)

- **String**:GET/SET(EX/NX)/GETSET/SETNX/APPEND/STRLEN/INCR/DECR/INCRBY/MSET/MGET/GETRANGE/SETEX/GETDEL/BITCOUNT/SETBIT/GETBIT…
- **List**:LPUSH/RPUSH/LPOP/RPOP/LRANGE/LLEN/LINDEX/LSET/LREM/RPOPLPUSH
- **Hash**:HSET/HGET/HDEL/HEXISTS/HLEN/HMGET/HINCRBY
- **Set**:SADD/SREM/SCARD/SISMEMBER
- **Sorted Set**:ZADD/ZSCORE/ZCARD/ZRANGE(WITHSCORES)/ZRANK/ZINCRBY/ZREM
- **Key**:DEL/EXISTS/EXPIRE/TTL/PERSIST/TYPE/RENAME/COPY/DBSIZE
- **Tx**:MULTI/EXEC

## 结构

```
src/resp.rs       RESP2 编解码
src/store.rs      内存存储引擎(多类型 + 惰性过期)
src/commands.rs   命令分发
src/server.rs     TCP 多线程服务器
src/main.rs       入口(读 PORT)
tests/            行为测试 oracle
```

MIT License.
