use crate::resp::Value;
use crate::store::Store;

/// Dispatch a command and return a RESP value reply.
pub fn execute(store: &mut Store, args: &[String]) -> Value {
    if args.is_empty() {
        return Value::Error("ERR empty command".into());
    }
    let cmd = args[0].to_uppercase();

    // MULTI/EXEC transaction handling
    if store.multi && cmd.as_str() != "EXEC" && cmd.as_str() != "DISCARD" && cmd.as_str() != "MULTI" {
        store.multi_queue.push(args.to_vec());
        return Value::Simple("QUEUED".into());
    }

    match cmd.as_str() {
        "PING" => cmd_ping(args),
        "ECHO" => cmd_echo(args),
        "SET" => cmd_set(store, args),
        "GET" => cmd_get(store, args),
        "EXISTS" => cmd_exists(store, args),
        "DEL" => cmd_del(store, args),
        "INCR" => cmd_incr(store, args, 1),
        "DECR" => cmd_incr(store, args, -1),
        "INCRBY" => {
            if args.len() < 3 {
                return Value::Error("ERR wrong number of arguments for 'incrby' command".into());
            }
            let delta: i64 = match args[2].parse() {
                Ok(n) => n,
                Err(_) => return Value::Error("ERR value is not an integer or out of range".into()),
            };
            cmd_incr(store, args, delta)
        }
        "APPEND" => cmd_append(store, args),
        "STRLEN" => cmd_strlen(store, args),
        "TTL" => cmd_ttl(store, args),
        "EXPIRE" => cmd_expire(store, args),
        "TYPE" => cmd_type(store, args),
        "GETSET" => cmd_getset(store, args),
        "SETNX" => cmd_setnx(store, args),
        "MSET" => cmd_mset(store, args),
        "MGET" => cmd_mget(store, args),
        "RENAME" => cmd_rename(store, args),
        "PERSIST" => cmd_persist(store, args),
        "GETRANGE" => cmd_getrange(store, args),
        "SETEX" => cmd_setex(store, args),
        "GETDEL" => cmd_getdel(store, args),
        "DBSIZE" => cmd_dbsize(store, args),
        "COPY" => cmd_copy(store, args),
        "RPUSH" => cmd_list_push(store, args, false),
        "LPUSH" => cmd_list_push(store, args, true),
        "LRANGE" => cmd_lrange(store, args),
        "LLEN" => cmd_llen(store, args),
        "LPOP" => cmd_lpop(store, args),
        "RPOP" => cmd_rpop(store, args),
        "LINDEX" => cmd_lindex(store, args),
        "LSET" => cmd_lset(store, args),
        "LREM" => cmd_lrem(store, args),
        "RPOPLPUSH" => cmd_rpoplpush(store, args),
        "LINSERT" => cmd_linsert(store, args),
        "HSET" => cmd_hset(store, args),
        "HGET" => cmd_hget(store, args),
        "HEXISTS" => cmd_hexists(store, args),
        "HLEN" => cmd_hlen(store, args),
        "HDEL" => cmd_hdel(store, args),
        "HINCRBY" => cmd_hincrby(store, args),
        "HMGET" => cmd_hmget(store, args),
        "HKEYS" => cmd_hkeys(store, args),
        "HVALS" => cmd_hvals(store, args),
        "HGETALL" => cmd_hgetall(store, args),
        "SADD" => cmd_sadd(store, args),
        "SCARD" => cmd_scard(store, args),
        "SISMEMBER" => cmd_sismember(store, args),
        "SREM" => cmd_srem(store, args),
        "SINTER" => cmd_sinter(store, args),
        "SUNION" => cmd_sunion(store, args),
        "SDIFF" => cmd_sdiff(store, args),
        "SETBIT" => cmd_setbit(store, args),
        "GETBIT" => cmd_getbit(store, args),
        "BITCOUNT" => cmd_bitcount(store, args),
        "SETRANGE" => cmd_setrange(store, args),
        "ZADD" => cmd_zadd(store, args),
        "ZSCORE" => cmd_zscore(store, args),
        "ZCARD" => cmd_zcard(store, args),
        "ZRANGE" => cmd_zrange(store, args),
        "ZRANK" => cmd_zrank(store, args),
        "ZINCRBY" => cmd_zincrby(store, args),
        "ZREM" => cmd_zrem(store, args),
        "ZRANGEBYSCORE" => cmd_zrangebyscore(store, args),
        "ZREVRANGE" => cmd_zrevrange(store, args),
        "ZCOUNT" => cmd_zcount(store, args),
        "KEYS" => cmd_keys(store, args),
        "SCAN" => cmd_scan(store, args),
        "PTTL" => cmd_pttl(store, args),
        "PEXPIRE" => cmd_pexpire(store, args),
        "MULTI" => {
            if store.multi {
                Value::Error("ERR MULTI calls can not be nested".into())
            } else {
                store.multi = true;
                store.multi_queue.clear();
                Value::Simple("OK".into())
            }
        }
        "EXEC" => {
            if !store.multi {
                return Value::Error("ERR EXEC without MULTI".into());
            }
            store.multi = false;
            let queued: Vec<Vec<String>> = std::mem::take(&mut store.multi_queue);
            let mut results = Vec::new();
            for cmd_args in &queued {
                if cmd_args.is_empty() {
                    results.push(Value::Error("ERR empty command".into()));
                } else {
                    results.push(execute_single(store, cmd_args));
                }
            }
            Value::Array(results)
        }
        "DISCARD" => {
            if !store.multi {
                return Value::Error("ERR DISCARD without MULTI".into());
            }
            store.multi = false;
            store.multi_queue.clear();
            Value::Simple("OK".into())
        }
        _ => Value::Error(format!("ERR unknown command '{}'", args[0].to_lowercase())),
    }
}

/// Execute a single command without MULTI/EXEC wrapping (used inside EXEC).
fn execute_single(store: &mut Store, args: &[String]) -> Value {
    if args.is_empty() {
        return Value::Error("ERR empty command".into());
    }
    let cmd = args[0].to_uppercase();
    match cmd.as_str() {
        "PING" => cmd_ping(args),
        "ECHO" => cmd_echo(args),
        "SET" => cmd_set(store, args),
        "GET" => cmd_get(store, args),
        "EXISTS" => cmd_exists(store, args),
        "DEL" => cmd_del(store, args),
        "INCR" => cmd_incr(store, args, 1),
        "DECR" => cmd_incr(store, args, -1),
        "INCRBY" => {
            if args.len() < 3 {
                return Value::Error("ERR wrong number of arguments for 'incrby' command".into());
            }
            let delta: i64 = match args[2].parse() {
                Ok(n) => n,
                Err(_) => return Value::Error("ERR value is not an integer or out of range".into()),
            };
            cmd_incr(store, args, delta)
        }
        "APPEND" => cmd_append(store, args),
        "STRLEN" => cmd_strlen(store, args),
        "TTL" => cmd_ttl(store, args),
        "EXPIRE" => cmd_expire(store, args),
        "TYPE" => cmd_type(store, args),
        "GETSET" => cmd_getset(store, args),
        "SETNX" => cmd_setnx(store, args),
        "MSET" => cmd_mset(store, args),
        "MGET" => cmd_mget(store, args),
        "RENAME" => cmd_rename(store, args),
        "PERSIST" => cmd_persist(store, args),
        "GETRANGE" => cmd_getrange(store, args),
        "SETEX" => cmd_setex(store, args),
        "GETDEL" => cmd_getdel(store, args),
        "DBSIZE" => cmd_dbsize(store, args),
        "COPY" => cmd_copy(store, args),
        "RPUSH" => cmd_list_push(store, args, false),
        "LPUSH" => cmd_list_push(store, args, true),
        "LRANGE" => cmd_lrange(store, args),
        "LLEN" => cmd_llen(store, args),
        "LPOP" => cmd_lpop(store, args),
        "RPOP" => cmd_rpop(store, args),
        "LINDEX" => cmd_lindex(store, args),
        "LSET" => cmd_lset(store, args),
        "LREM" => cmd_lrem(store, args),
        "RPOPLPUSH" => cmd_rpoplpush(store, args),
        "LINSERT" => cmd_linsert(store, args),
        "HSET" => cmd_hset(store, args),
        "HGET" => cmd_hget(store, args),
        "HEXISTS" => cmd_hexists(store, args),
        "HLEN" => cmd_hlen(store, args),
        "HDEL" => cmd_hdel(store, args),
        "HINCRBY" => cmd_hincrby(store, args),
        "HMGET" => cmd_hmget(store, args),
        "HKEYS" => cmd_hkeys(store, args),
        "HVALS" => cmd_hvals(store, args),
        "HGETALL" => cmd_hgetall(store, args),
        "SADD" => cmd_sadd(store, args),
        "SCARD" => cmd_scard(store, args),
        "SISMEMBER" => cmd_sismember(store, args),
        "SREM" => cmd_srem(store, args),
        "SINTER" => cmd_sinter(store, args),
        "SUNION" => cmd_sunion(store, args),
        "SDIFF" => cmd_sdiff(store, args),
        "SETBIT" => cmd_setbit(store, args),
        "GETBIT" => cmd_getbit(store, args),
        "BITCOUNT" => cmd_bitcount(store, args),
        "SETRANGE" => cmd_setrange(store, args),
        "ZADD" => cmd_zadd(store, args),
        "ZSCORE" => cmd_zscore(store, args),
        "ZCARD" => cmd_zcard(store, args),
        "ZRANGE" => cmd_zrange(store, args),
        "ZRANK" => cmd_zrank(store, args),
        "ZINCRBY" => cmd_zincrby(store, args),
        "ZREM" => cmd_zrem(store, args),
        "ZRANGEBYSCORE" => cmd_zrangebyscore(store, args),
        "ZREVRANGE" => cmd_zrevrange(store, args),
        "ZCOUNT" => cmd_zcount(store, args),
        "KEYS" => cmd_keys(store, args),
        "SCAN" => cmd_scan(store, args),
        "PTTL" => cmd_pttl(store, args),
        "PEXPIRE" => cmd_pexpire(store, args),
        _ => Value::Error(format!("ERR unknown command '{}'", args[0].to_lowercase())),
    }
}

fn check_arity(args: &[String], expected: usize, cmd: &str) -> Result<(), Value> {
    if args.len() != expected {
        Err(Value::Error(format!(
            "ERR wrong number of arguments for '{}' command",
            cmd
        )))
    } else {
        Ok(())
    }
}

fn cmd_ping(args: &[String]) -> Value {
    match args.len() {
        1 => Value::Simple("PONG".into()),
        2 => Value::Bulk(Some(args[1].clone())),
        _ => Value::Error("ERR wrong number of arguments for 'ping' command".into()),
    }
}

fn cmd_echo(args: &[String]) -> Value {
    if args.len() != 2 {
        return Value::Error("ERR wrong number of arguments for 'echo' command".into());
    }
    Value::Bulk(Some(args[1].clone()))
}

fn cmd_set(store: &mut Store, args: &[String]) -> Value {
    match args.len() {
        3 => {
            store.set_string(args[1].clone(), args[2].clone());
            Value::Simple("OK".into())
        }
        5 => {
            if args[3].to_uppercase() != "EX" {
                return Value::Error("ERR syntax error".into());
            }
            let ttl: u64 = match args[4].parse() {
                Ok(n) => n,
                Err(_) => return Value::Error("ERR value is not an integer or out of range".into()),
            };
            store.set_string_ex(args[1].clone(), args[2].clone(), ttl);
            Value::Simple("OK".into())
        }
        _ => Value::Error("ERR wrong number of arguments for 'set' command".into()),
    }
}

fn cmd_get(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 2, "get") {
        return e;
    }
    match store.get_string(&args[1]) {
        Some(s) => Value::Bulk(Some(s.to_string())),
        None => Value::Bulk(None),
    }
}

fn cmd_exists(store: &mut Store, args: &[String]) -> Value {
    if args.len() < 2 {
        return Value::Error("ERR wrong number of arguments for 'exists' command".into());
    }
    let count = args[1..].iter().filter(|k| store.exists(k)).count();
    Value::Integer(count as i64)
}

fn cmd_del(store: &mut Store, args: &[String]) -> Value {
    if args.len() < 2 {
        return Value::Error("ERR wrong number of arguments for 'del' command".into());
    }
    let count = store.del(&args[1..].to_vec());
    Value::Integer(count as i64)
}

fn cmd_incr(store: &mut Store, args: &[String], delta: i64) -> Value {
    if args.len() < 2 {
        return Value::Error("ERR wrong number of arguments for 'incr' command".into());
    }
    let key = &args[1];
    if let Err(e) = store.check_type_exists(key, "string") {
        return Value::Error(e);
    }
    match store.get_string_i64(key) {
        Some(val) => {
            let new_val = val + delta;
            store.set_string_i64(key.clone(), new_val);
            Value::Integer(new_val)
        }
        None => {
            if store.exists(key) {
                return Value::Error("ERR value is not an integer or out of range".into());
            }
            store.set_string_i64(key.clone(), delta);
            Value::Integer(delta)
        }
    }
}

fn cmd_append(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 3, "append") {
        return e;
    }
    if let Err(e) = store.check_type_exists(&args[1], "string") {
        return Value::Error(e);
    }
    let new_len = store.append_string(args[1].clone(), &args[2]);
    Value::Integer(new_len as i64)
}

fn cmd_strlen(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 2, "strlen") {
        return e;
    }
    match store.get_string(&args[1]) {
        Some(s) => Value::Integer(s.len() as i64),
        None => Value::Integer(0),
    }
}

fn cmd_ttl(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 2, "ttl") {
        return e;
    }
    Value::Integer(store.ttl(&args[1]))
}

fn cmd_expire(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 3, "expire") {
        return e;
    }
    let ttl: u64 = match args[2].parse() {
        Ok(n) => n,
        Err(_) => return Value::Error("ERR value is not an integer or out of range".into()),
    };
    Value::Integer(store.expire(&args[1], ttl) as i64)
}

fn cmd_type(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 2, "type") {
        return e;
    }
    Value::Simple(store.type_name(&args[1]).to_string())
}

fn cmd_getset(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 3, "getset") {
        return e;
    }
    let old = store.get_string(&args[1]).map(|s| s.to_string());
    if let Err(e) = store.check_type_exists(&args[1], "string") {
        return Value::Error(e);
    }
    store.set_string(args[1].clone(), args[2].clone());
    match old {
        Some(s) => Value::Bulk(Some(s)),
        None => Value::Bulk(None),
    }
}

fn cmd_setnx(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 3, "setnx") {
        return e;
    }
    if store.exists(&args[1]) {
        Value::Integer(0)
    } else {
        store.set_string(args[1].clone(), args[2].clone());
        Value::Integer(1)
    }
}

fn cmd_mset(store: &mut Store, args: &[String]) -> Value {
    if args.len() < 3 || args.len() % 2 != 1 {
        return Value::Error("ERR wrong number of arguments for 'mset' command".into());
    }
    let mut i = 1;
    while i < args.len() {
        store.set_string(args[i].clone(), args[i + 1].clone());
        i += 2;
    }
    Value::Simple("OK".into())
}

fn cmd_mget(store: &mut Store, args: &[String]) -> Value {
    if args.len() < 2 {
        return Value::Error("ERR wrong number of arguments for 'mget' command".into());
    }
    let mut result = Vec::new();
    for k in &args[1..] {
        match store.get_string(k) {
            Some(s) => result.push(Value::Bulk(Some(s.to_string()))),
            None => result.push(Value::Bulk(None)),
        }
    }
    Value::Array(result)
}

fn cmd_rename(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 3, "rename") {
        return e;
    }
    match store.rename(&args[1], &args[2]) {
        Ok(()) => Value::Simple("OK".into()),
        Err(e) => Value::Error(e.to_string()),
    }
}

fn cmd_persist(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 2, "persist") {
        return e;
    }
    Value::Integer(store.persist(&args[1]) as i64)
}

// ---- New String commands ----

fn cmd_getrange(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 4, "getrange") {
        return e;
    }
    let start: i64 = match args[2].parse() {
        Ok(n) => n,
        Err(_) => return Value::Error("ERR value is not an integer or out of range".into()),
    };
    let end: i64 = match args[3].parse() {
        Ok(n) => n,
        Err(_) => return Value::Error("ERR value is not an integer or out of range".into()),
    };
    match store.getrange(&args[1], start, end) {
        Some(s) => Value::Bulk(Some(s)),
        None => Value::Bulk(None),
    }
}

fn cmd_setex(store: &mut Store, args: &[String]) -> Value {
    // SETEX key seconds value
    if args.len() != 4 {
        return Value::Error("ERR wrong number of arguments for 'setex' command".into());
    }
    let ttl: u64 = match args[2].parse() {
        Ok(n) => n,
        Err(_) => return Value::Error("ERR value is not an integer or out of range".into()),
    };
    store.setex(args[1].clone(), ttl, args[3].clone());
    Value::Simple("OK".into())
}

fn cmd_getdel(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 2, "getdel") {
        return e;
    }
    match store.getdel(&args[1]) {
        Some(s) => Value::Bulk(Some(s)),
        None => Value::Bulk(None),
    }
}

fn cmd_dbsize(store: &mut Store, _args: &[String]) -> Value {
    Value::Integer(store.dbsize() as i64)
}

fn cmd_copy(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 3, "copy") {
        return e;
    }
    Value::Integer(store.copy_key(&args[1], &args[2]) as i64)
}

// ---- List commands ----

fn check_list_type(store: &mut Store, key: &str) -> Result<(), Value> {
    match store.get(key) {
        None => Ok(()),
        Some(entry) => {
            if !matches!(entry.data, crate::store::Data::List(_)) {
                Err(Value::Error(
                    "WRONGTYPE Operation against a key holding the wrong kind of value".into(),
                ))
            } else {
                Ok(())
            }
        }
    }
}

fn cmd_list_push(store: &mut Store, args: &[String], left: bool) -> Value {
    if args.len() < 3 {
        let cmd = if left { "lpush" } else { "rpush" };
        return Value::Error(format!("ERR wrong number of arguments for '{}' command", cmd));
    }
    if let Err(e) = check_list_type(store, &args[1]) {
        return e;
    }
    let values: Vec<String> = args[2..].to_vec();
    let len = if left {
        store.lpush(args[1].clone(), &values)
    } else {
        store.rpush(args[1].clone(), &values)
    };
    Value::Integer(len as i64)
}

fn cmd_lrange(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 4, "lrange") {
        return e;
    }
    let start: i64 = match args[2].parse() {
        Ok(n) => n,
        Err(_) => return Value::Error("ERR value is not an integer or out of range".into()),
    };
    let stop: i64 = match args[3].parse() {
        Ok(n) => n,
        Err(_) => return Value::Error("ERR value is not an integer or out of range".into()),
    };
    match store.lrange(&args[1], start, stop) {
        Some(list) => {
            let arr: Vec<Value> = list.into_iter().map(|s| Value::Bulk(Some(s))).collect();
            Value::Array(arr)
        }
        None => Value::Array(vec![]),
    }
}

fn cmd_llen(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 2, "llen") {
        return e;
    }
    match store.llen(&args[1]) {
        Some(n) => Value::Integer(n as i64),
        None => Value::Integer(0),
    }
}

fn cmd_lpop(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 2, "lpop") {
        return e;
    }
    match store.lpop(&args[1]) {
        Some(s) => Value::Bulk(Some(s)),
        None => Value::Bulk(None),
    }
}

fn cmd_rpop(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 2, "rpop") {
        return e;
    }
    match store.rpop(&args[1]) {
        Some(s) => Value::Bulk(Some(s)),
        None => Value::Bulk(None),
    }
}

fn cmd_lindex(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 3, "lindex") {
        return e;
    }
    let index: i64 = match args[2].parse() {
        Ok(n) => n,
        Err(_) => return Value::Error("ERR value is not an integer or out of range".into()),
    };
    match store.lindex(&args[1], index) {
        Some(s) => Value::Bulk(Some(s)),
        None => Value::Bulk(None),
    }
}

fn cmd_lset(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 4, "lset") {
        return e;
    }
    let index: i64 = match args[2].parse() {
        Ok(n) => n,
        Err(_) => return Value::Error("ERR value is not an integer or out of range".into()),
    };
    match store.lset(&args[1], index, args[3].clone()) {
        Ok(()) => Value::Simple("OK".into()),
        Err(e) => Value::Error(e.to_string()),
    }
}

fn cmd_lrem(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 4, "lrem") {
        return e;
    }
    let count: i64 = match args[2].parse() {
        Ok(n) => n,
        Err(_) => return Value::Error("ERR value is not an integer or out of range".into()),
    };
    let removed = store.lrem(&args[1], count, &args[3]);
    Value::Integer(removed as i64)
}

fn cmd_rpoplpush(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 3, "rpoplpush") {
        return e;
    }
    match store.rpoplpush(&args[1], &args[2]) {
        Some(s) => Value::Bulk(Some(s)),
        None => Value::Bulk(None),
    }
}

// ---- Hash commands ----

fn check_hash_type(store: &mut Store, key: &str) -> Result<(), Value> {
    match store.get(key) {
        None => Ok(()),
        Some(entry) => {
            if !matches!(entry.data, crate::store::Data::Hash(_)) {
                Err(Value::Error(
                    "WRONGTYPE Operation against a key holding the wrong kind of value".into(),
                ))
            } else {
                Ok(())
            }
        }
    }
}

fn cmd_hset(store: &mut Store, args: &[String]) -> Value {
    if args.len() != 4 {
        return Value::Error("ERR wrong number of arguments for 'hset' command".into());
    }
    if let Err(e) = check_hash_type(store, &args[1]) {
        return e;
    }
    let added = store.hset(args[1].clone(), args[2].clone(), args[3].clone());
    Value::Integer(added as i64)
}

fn cmd_hget(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 3, "hget") {
        return e;
    }
    match store.hget(&args[1], &args[2]) {
        Some(s) => Value::Bulk(Some(s)),
        None => Value::Bulk(None),
    }
}

fn cmd_hexists(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 3, "hexists") {
        return e;
    }
    match store.hexists(&args[1], &args[2]) {
        Some(true) => Value::Integer(1),
        _ => Value::Integer(0),
    }
}

fn cmd_hlen(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 2, "hlen") {
        return e;
    }
    match store.hlen(&args[1]) {
        Some(n) => Value::Integer(n as i64),
        None => Value::Integer(0),
    }
}

fn cmd_hdel(store: &mut Store, args: &[String]) -> Value {
    if args.len() < 3 {
        return Value::Error("ERR wrong number of arguments for 'hdel' command".into());
    }
    let removed = store.hdel(&args[1], &args[2..].to_vec());
    Value::Integer(removed as i64)
}

fn cmd_hincrby(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 4, "hincrby") {
        return e;
    }
    let delta: i64 = match args[3].parse() {
        Ok(n) => n,
        Err(_) => return Value::Error("ERR value is not an integer or out of range".into()),
    };
    // check type
    if let Err(e) = check_hash_type(store, &args[1]) {
        return e;
    }
    match store.hincrby(&args[1], &args[2], delta) {
        Some(n) => Value::Integer(n),
        None => Value::Error("WRONGTYPE Operation against a key holding the wrong kind of value".into()),
    }
}

fn cmd_hmget(store: &mut Store, args: &[String]) -> Value {
    if args.len() < 3 {
        return Value::Error("ERR wrong number of arguments for 'hmget' command".into());
    }
    let fields: Vec<String> = args[2..].to_vec();
    let results = store.hmget(&args[1], &fields);
    let arr: Vec<Value> = results.into_iter().map(|opt| match opt {
        Some(s) => Value::Bulk(Some(s)),
        None => Value::Bulk(None),
    }).collect();
    Value::Array(arr)
}

// ---- Set commands ----

fn check_set_type(store: &mut Store, key: &str) -> Result<(), Value> {
    match store.get(key) {
        None => Ok(()),
        Some(entry) => {
            if !matches!(entry.data, crate::store::Data::Set(_)) {
                Err(Value::Error(
                    "WRONGTYPE Operation against a key holding the wrong kind of value".into(),
                ))
            } else {
                Ok(())
            }
        }
    }
}

fn cmd_sadd(store: &mut Store, args: &[String]) -> Value {
    if args.len() < 3 {
        return Value::Error("ERR wrong number of arguments for 'sadd' command".into());
    }
    if let Err(e) = check_set_type(store, &args[1]) {
        return e;
    }
    let added = store.sadd(args[1].clone(), &args[2..].to_vec());
    Value::Integer(added as i64)
}

fn cmd_scard(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 2, "scard") {
        return e;
    }
    match store.scard(&args[1]) {
        Some(n) => Value::Integer(n as i64),
        None => Value::Integer(0),
    }
}

fn cmd_sismember(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 3, "sismember") {
        return e;
    }
    match store.sismember(&args[1], &args[2]) {
        Some(true) => Value::Integer(1),
        _ => Value::Integer(0),
    }
}

fn cmd_srem(store: &mut Store, args: &[String]) -> Value {
    if args.len() < 3 {
        return Value::Error("ERR wrong number of arguments for 'srem' command".into());
    }
    let removed = store.srem(&args[1], &args[2..].to_vec());
    Value::Integer(removed as i64)
}

// ---- Bitmap commands ----

fn cmd_setbit(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 4, "setbit") {
        return e;
    }
    let offset: usize = match args[2].parse() {
        Ok(n) => n,
        Err(_) => return Value::Error("ERR bit offset is not an integer or out of range".into()),
    };
    let value: u8 = match args[3].parse() {
        Ok(0) => 0,
        Ok(1) => 1,
        _ => return Value::Error("ERR bit is not an integer or out of range".into()),
    };
    // Check type
    if let Err(e) = store.check_type_exists(&args[1], "string") {
        return Value::Error(e);
    }
    match store.setbit(&args[1], offset, value) {
        Some(old) => Value::Integer(old as i64),
        None => Value::Error("WRONGTYPE Operation against a key holding the wrong kind of value".into()),
    }
}

fn cmd_getbit(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 3, "getbit") {
        return e;
    }
    let offset: usize = match args[2].parse() {
        Ok(n) => n,
        Err(_) => return Value::Error("ERR bit offset is not an integer or out of range".into()),
    };
    match store.getbit(&args[1], offset) {
        Some(b) => Value::Integer(b as i64),
        None => Value::Integer(0),
    }
}

// ---- ZSet commands ----

fn check_zset_type(store: &mut Store, key: &str) -> Result<(), Value> {
    match store.get(key) {
        None => Ok(()),
        Some(entry) => {
            if !matches!(entry.data, crate::store::Data::ZSet(_)) {
                Err(Value::Error(
                    "WRONGTYPE Operation against a key holding the wrong kind of value".into(),
                ))
            } else {
                Ok(())
            }
        }
    }
}

fn cmd_zadd(store: &mut Store, args: &[String]) -> Value {
    // ZADD key score member [score member ...]
    if args.len() < 4 || args.len() % 2 != 0 {
        return Value::Error("ERR wrong number of arguments for 'zadd' command".into());
    }
    if let Err(e) = check_zset_type(store, &args[1]) {
        return e;
    }
    let mut pairs = Vec::new();
    let mut i = 2;
    while i < args.len() {
        let score: f64 = match args[i].parse() {
            Ok(n) => n,
            Err(_) => return Value::Error("ERR value is not a valid float".into()),
        };
        pairs.push((score, args[i + 1].clone()));
        i += 2;
    }
    let added = store.zadd(args[1].clone(), &pairs);
    Value::Integer(added as i64)
}

fn cmd_zscore(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 3, "zscore") {
        return e;
    }
    match store.zscore(&args[1], &args[2]) {
        Some(s) => Value::Bulk(Some(s)),
        None => Value::Bulk(None),
    }
}

fn cmd_zcard(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 2, "zcard") {
        return e;
    }
    match store.zcard(&args[1]) {
        Some(n) => Value::Integer(n as i64),
        None => Value::Integer(0),
    }
}

fn cmd_zrange(store: &mut Store, args: &[String]) -> Value {
    if args.len() < 4 {
        return Value::Error("ERR wrong number of arguments for 'zrange' command".into());
    }
    let start: i64 = match args[2].parse() {
        Ok(n) => n,
        Err(_) => return Value::Error("ERR value is not an integer or out of range".into()),
    };
    let stop: i64 = match args[3].parse() {
        Ok(n) => n,
        Err(_) => return Value::Error("ERR value is not an integer or out of range".into()),
    };
    let withscores = args.len() >= 5 && args[4].to_uppercase() == "WITHSCORES";
    // additional arg count check
    if !withscores && args.len() > 4 {
        return Value::Error("ERR syntax error".into());
    }
    if withscores && args.len() != 5 {
        return Value::Error("ERR syntax error".into());
    }
    match store.zrange(&args[1], start, stop, withscores) {
        Some(arr) => Value::Array(arr),
        None => Value::Array(vec![]),
    }
}

fn cmd_zrank(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 3, "zrank") {
        return e;
    }
    match store.zrank(&args[1], &args[2]) {
        Some(n) => Value::Integer(n as i64),
        None => Value::Bulk(None),
    }
}

fn cmd_zincrby(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 4, "zincrby") {
        return e;
    }
    let delta: f64 = match args[2].parse() {
        Ok(n) => n,
        Err(_) => return Value::Error("ERR value is not a valid float".into()),
    };
    // check type
    if let Err(e) = check_zset_type(store, &args[1]) {
        return e;
    }
    match store.zincrby(&args[1], delta, &args[3]) {
        Some(s) => Value::Bulk(Some(s)),
        None => Value::Error("WRONGTYPE Operation against a key holding the wrong kind of value".into()),
    }
}

fn cmd_zrem(store: &mut Store, args: &[String]) -> Value {
    if args.len() < 3 {
        return Value::Error("ERR wrong number of arguments for 'zrem' command".into());
    }
    let removed = store.zrem(&args[1], &args[2..].to_vec());
    Value::Integer(removed as i64)
}

// ---- New string / bitmap commands ----

fn cmd_setrange(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 4, "setrange") {
        return e;
    }
    let offset: usize = match args[2].parse() {
        Ok(n) => n,
        Err(_) => return Value::Error("ERR value is not an integer or out of range".into()),
    };
    // Check type
    if let Err(e) = store.check_type_exists(&args[1], "string") {
        return Value::Error(e);
    }
    let new_len = store.setrange(&args[1], offset, &args[3]);
    Value::Integer(new_len as i64)
}

// Update BITCOUNT to handle start/end range
fn cmd_bitcount(store: &mut Store, args: &[String]) -> Value {
    match args.len() {
        2 => match store.bitcount(&args[1]) {
            Some(n) => Value::Integer(n as i64),
            None => Value::Integer(0),
        },
        4 => {
            let start: i64 = match args[2].parse() {
                Ok(n) => n,
                Err(_) => return Value::Error("ERR value is not an integer or out of range".into()),
            };
            let end: i64 = match args[3].parse() {
                Ok(n) => n,
                Err(_) => return Value::Error("ERR value is not an integer or out of range".into()),
            };
            match store.bitcount_range(&args[1], start, end) {
                Some(n) => Value::Integer(n as i64),
                None => Value::Integer(0),
            }
        }
        _ => Value::Error("ERR wrong number of arguments for 'bitcount' command".into()),
    }
}

// ---- List extended commands ----

fn cmd_linsert(store: &mut Store, args: &[String]) -> Value {
    // LINSERT key BEFORE|AFTER pivot element
    if args.len() != 5 {
        return Value::Error("ERR wrong number of arguments for 'linsert' command".into());
    }
    let before = match args[2].to_uppercase().as_str() {
        "BEFORE" => true,
        "AFTER" => false,
        _ => return Value::Error("ERR syntax error".into()),
    };
    match store.linsert(&args[1], before, &args[3], &args[4]) {
        Some(n) => {
            if n == -1 {
                Value::Integer(-1)
            } else {
                Value::Integer(n)
            }
        }
        None => Value::Error("WRONGTYPE Operation against a key holding the wrong kind of value".into()),
    }
}

// ---- Hash extended commands ----

fn cmd_hkeys(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 2, "hkeys") {
        return e;
    }
    match store.hkeys(&args[1]) {
        Some(keys) => Value::Array(keys.into_iter().map(|k| Value::Bulk(Some(k))).collect()),
        None => Value::Array(vec![]),
    }
}

fn cmd_hvals(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 2, "hvals") {
        return e;
    }
    match store.hvals(&args[1]) {
        Some(vals) => Value::Array(vals.into_iter().map(|v| Value::Bulk(Some(v))).collect()),
        None => Value::Array(vec![]),
    }
}

fn cmd_hgetall(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 2, "hgetall") {
        return e;
    }
    match store.hgetall(&args[1]) {
        Some(pairs) => Value::Array(pairs.into_iter().map(|s| Value::Bulk(Some(s))).collect()),
        None => Value::Array(vec![]),
    }
}

// ---- Set extended commands ----

fn cmd_sinter(store: &mut Store, args: &[String]) -> Value {
    if args.len() < 2 {
        return Value::Error("ERR wrong number of arguments for 'sinter' command".into());
    }
    let keys: Vec<String> = args[1..].to_vec();
    let members = store.sinter(&keys);
    Value::Array(members.into_iter().map(|m| Value::Bulk(Some(m))).collect())
}

fn cmd_sunion(store: &mut Store, args: &[String]) -> Value {
    if args.len() < 2 {
        return Value::Error("ERR wrong number of arguments for 'sunion' command".into());
    }
    let keys: Vec<String> = args[1..].to_vec();
    let members = store.sunion(&keys);
    Value::Array(members.into_iter().map(|m| Value::Bulk(Some(m))).collect())
}

fn cmd_sdiff(store: &mut Store, args: &[String]) -> Value {
    if args.len() < 2 {
        return Value::Error("ERR wrong number of arguments for 'sdiff' command".into());
    }
    let keys: Vec<String> = args[1..].to_vec();
    let members = store.sdiff(&keys);
    Value::Array(members.into_iter().map(|m| Value::Bulk(Some(m))).collect())
}

// ---- ZSet extended commands ----

fn cmd_zrangebyscore(store: &mut Store, args: &[String]) -> Value {
    if args.len() < 4 {
        return Value::Error("ERR wrong number of arguments for 'zrangebyscore' command".into());
    }
    let min = match crate::store::ScoreBound::parse(&args[2]) {
        Ok(b) => b,
        Err(e) => return Value::Error(e),
    };
    let max = match crate::store::ScoreBound::parse(&args[3]) {
        Ok(b) => b,
        Err(e) => return Value::Error(e),
    };
    let withscores = args.len() >= 5 && args[4].to_uppercase() == "WITHSCORES";
    match store.zrangebyscore(&args[1], min, max, withscores) {
        Some(arr) => Value::Array(arr),
        None => Value::Array(vec![]),
    }
}

fn cmd_zrevrange(store: &mut Store, args: &[String]) -> Value {
    if args.len() < 4 {
        return Value::Error("ERR wrong number of arguments for 'zrevrange' command".into());
    }
    let start: i64 = match args[2].parse() {
        Ok(n) => n,
        Err(_) => return Value::Error("ERR value is not an integer or out of range".into()),
    };
    let stop: i64 = match args[3].parse() {
        Ok(n) => n,
        Err(_) => return Value::Error("ERR value is not an integer or out of range".into()),
    };
    let withscores = args.len() >= 5 && args[4].to_uppercase() == "WITHSCORES";
    match store.zrevrange(&args[1], start, stop, withscores) {
        Some(arr) => Value::Array(arr),
        None => Value::Array(vec![]),
    }
}

fn cmd_zcount(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 4, "zcount") {
        return e;
    }
    let min = match crate::store::ScoreBound::parse(&args[2]) {
        Ok(b) => b,
        Err(e) => return Value::Error(e),
    };
    let max = match crate::store::ScoreBound::parse(&args[3]) {
        Ok(b) => b,
        Err(e) => return Value::Error(e),
    };
    match store.zcount(&args[1], min, max) {
        Some(n) => Value::Integer(n as i64),
        None => Value::Integer(0),
    }
}

// ---- Key management commands ----

fn cmd_keys(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 2, "keys") {
        return e;
    }
    let keys = store.keys(&args[1]);
    Value::Array(keys.into_iter().map(|k| Value::Bulk(Some(k))).collect())
}

fn cmd_scan(store: &mut Store, args: &[String]) -> Value {
    // SCAN cursor [MATCH pattern] [COUNT count]
    let cursor: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut pattern = None;
    let mut count = None;
    let mut i = 2;
    while i < args.len() {
        match args[i].to_uppercase().as_str() {
            "MATCH" => {
                if i + 1 < args.len() {
                    pattern = Some(args[i + 1].as_str());
                    i += 2;
                } else {
                    return Value::Error("ERR syntax error".into());
                }
            }
            "COUNT" => {
                if i + 1 < args.len() {
                    count = args[i + 1].parse().ok();
                    i += 2;
                } else {
                    return Value::Error("ERR syntax error".into());
                }
            }
            _ => break,
        }
    }
    let (next_cursor, keys) = store.scan(cursor, pattern, count);
    let arr = vec![
        Value::Bulk(Some(next_cursor.to_string())),
        Value::Array(keys.into_iter().map(|k| Value::Bulk(Some(k))).collect()),
    ];
    Value::Array(arr)
}

fn cmd_pttl(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 2, "pttl") {
        return e;
    }
    Value::Integer(store.pttl(&args[1]))
}

fn cmd_pexpire(store: &mut Store, args: &[String]) -> Value {
    if let Err(e) = check_arity(args, 3, "pexpire") {
        return e;
    }
    let ttl_ms: u64 = match args[2].parse() {
        Ok(n) => n,
        Err(_) => return Value::Error("ERR value is not an integer or out of range".into()),
    };
    Value::Integer(store.pexpire(&args[1], ttl_ms) as i64)
}
