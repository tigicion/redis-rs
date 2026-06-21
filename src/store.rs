use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};
use crate::resp::Value;

/// The value stored in memory
#[derive(Debug, Clone)]
pub enum Data {
    String(String),
    List(Vec<String>),
    Hash(HashMap<String, String>),
    Set(HashSetWrapper),
    ZSet(ZSetWrapper),
}

#[derive(Debug, Clone)]
pub struct HashSetWrapper {
    pub items: HashMap<String, ()>,
}

impl HashSetWrapper {
    pub fn new() -> Self {
        HashSetWrapper {
            items: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ZSetWrapper {
    /// member -> score
    pub members: HashMap<String, f64>,
}

impl ZSetWrapper {
    pub fn new() -> Self {
        ZSetWrapper {
            members: HashMap::new(),
        }
    }

    /// Get members sorted by (score asc, then member lexicographically)
    pub fn sorted(&self) -> Vec<(f64, String)> {
        let mut items: Vec<(f64, String)> = self
            .members
            .iter()
            .map(|(m, s)| (*s, m.clone()))
            .collect();
        items.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        items
    }
}

fn format_score(score: f64) -> String {
    if score == score.trunc() && score.is_finite() {
        format!("{}", score as i64)
    } else {
        format!("{}", score)
    }
}

/// A score bound for ZRANGEBYSCORE / ZCOUNT etc.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScoreBound {
    InfNeg,               // -inf
    InfPos,               // +inf
    Inclusive(f64),
    Exclusive(f64),
}

impl ScoreBound {
    /// Parse a Redis score bound string (e.g. "-inf", "+inf", "(5.0", "5.0")
    pub fn parse(s: &str) -> Result<ScoreBound, String> {
        let s = s.trim();
        if s.eq_ignore_ascii_case("-inf") {
            return Ok(ScoreBound::InfNeg);
        }
        if s.eq_ignore_ascii_case("+inf") {
            return Ok(ScoreBound::InfPos);
        }
        let (val_str, exclusive) = if let Some(stripped) = s.strip_prefix('(') {
            (stripped, true)
        } else {
            (s, false)
        };
        let val: f64 = val_str.parse().map_err(|_| {
            "ERR min or max is not a float".to_string()
        })?;
        if exclusive {
            Ok(ScoreBound::Exclusive(val))
        } else {
            Ok(ScoreBound::Inclusive(val))
        }
    }

    /// Check if a score satisfies this bound (min side: score must be >= this bound).
    pub fn min_satisfied(&self, score: f64) -> bool {
        match self {
            ScoreBound::InfNeg => true,
            ScoreBound::InfPos => false, // +inf as min: nothing satisfies
            ScoreBound::Inclusive(v) => score >= *v,
            ScoreBound::Exclusive(v) => score > *v,
        }
    }

    /// Check if a score satisfies this bound (max side: score must be <= this bound).
    pub fn max_satisfied(&self, score: f64) -> bool {
        match self {
            ScoreBound::InfNeg => false, // -inf as max: nothing satisfies
            ScoreBound::InfPos => true,
            ScoreBound::Inclusive(v) => score <= *v,
            ScoreBound::Exclusive(v) => score < *v,
        }
    }
}

/// A stored entry with optional expiry
#[derive(Debug, Clone)]
pub struct Entry {
    pub data: Data,
    pub expires_at: Option<u64>, // unix timestamp in seconds
}

impl Entry {
    pub fn is_expired(&self) -> bool {
        if let Some(exp) = self.expires_at {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs();
            now >= exp
        } else {
            false
        }
    }
}

pub type DataType = &'static str;

impl Data {
    pub fn type_name(&self) -> DataType {
        match self {
            Data::String(_) => "string",
            Data::List(_) => "list",
            Data::Hash(_) => "hash",
            Data::Set(_) => "set",
            Data::ZSet(_) => "zset",
        }
    }
}

/// The in-memory store
pub struct Store {
    data: HashMap<String, Entry>,
    /// MULTI/EXEC transaction state
    pub multi: bool,
    pub multi_queue: Vec<Vec<String>>,
}

impl Store {
    pub fn new() -> Self {
        Store {
            data: HashMap::new(),
            multi: false,
            multi_queue: Vec::new(),
        }
    }

    /// Get an entry (None if missing or expired).
    /// Expired entries are lazily removed.
    pub fn get(&mut self, key: &str) -> Option<&Entry> {
        let expired = self.data.get(key).map(|e| e.is_expired()).unwrap_or(false);
        if expired {
            self.data.remove(key);
            return None;
        }
        self.data.get(key)
    }

    /// Get mutable entry (None if missing or expired)
    pub fn get_mut(&mut self, key: &str) -> Option<&mut Entry> {
        let expired = self.data.get(key).map(|e| e.is_expired()).unwrap_or(false);
        if expired {
            self.data.remove(key);
            return None;
        }
        self.data.get_mut(key)
    }

    /// Set string value
    pub fn set_string(&mut self, key: String, value: String) {
        self.data.insert(
            key,
            Entry {
                data: Data::String(value),
                expires_at: None,
            },
        );
    }

    /// Set string with expiry
    pub fn set_string_ex(&mut self, key: String, value: String, ttl_secs: u64) {
        let expires_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
            + ttl_secs;
        self.data.insert(
            key,
            Entry {
                data: Data::String(value),
                expires_at: Some(expires_at),
            },
        );
    }

    /// Get string value (None if missing, wrong type, or expired)
    pub fn get_string(&mut self, key: &str) -> Option<&str> {
        match &self.get(key)?.data {
            Data::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Get mutable string value
    pub fn get_string_mut(&mut self, key: &str) -> Option<&mut String> {
        match &mut self.get_mut(key)?.data {
            Data::String(s) => Some(s),
            _ => None,
        }
    }

    /// Get string value as i64 (for INCR etc.)
    pub fn get_string_i64(&mut self, key: &str) -> Option<i64> {
        self.get_string(key).and_then(|s| s.parse().ok())
    }

    /// Set i64 as string
    pub fn set_string_i64(&mut self, key: String, val: i64) {
        self.set_string(key, val.to_string());
    }

    /// Append to string (create if missing)
    pub fn append_string(&mut self, key: String, suffix: &str) -> usize {
        if let Some(entry) = self.get_mut(&key) {
            if let Data::String(s) = &mut entry.data {
                s.push_str(suffix);
                return s.len();
            }
        }
        // Key missing or wrong type → create new
        self.set_string(key, suffix.to_string());
        suffix.len()
    }

    /// Delete key(s), return count of deleted
    pub fn del(&mut self, keys: &[String]) -> usize {
        let mut count = 0;
        for k in keys {
            // Only delete if exists and not expired
            if self.get(k).is_some() {
                self.data.remove(k);
                count += 1;
            }
        }
        count
    }

    /// Check exists (not expired)
    pub fn exists(&mut self, key: &str) -> bool {
        self.get(key).is_some()
    }

    /// Get TTL: -2 if missing, -1 if no expiry, >=0 seconds remaining
    pub fn ttl(&mut self, key: &str) -> i64 {
        match self.get(key) {
            None => -2,
            Some(entry) => match entry.expires_at {
                None => -1,
                Some(exp) => {
                    let now = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap()
                        .as_secs();
                    if now >= exp {
                        self.data.remove(key);
                        -2
                    } else {
                        (exp - now) as i64
                    }
                }
            },
        }
    }

    /// Set expiry on key. Returns 1 if set, 0 if key doesn't exist.
    pub fn expire(&mut self, key: &str, ttl_secs: u64) -> usize {
        match self.get_mut(key) {
            None => 0,
            Some(entry) => {
                let expires_at = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_secs()
                    + ttl_secs;
                entry.expires_at = Some(expires_at);
                1
            }
        }
    }

    /// Remove expiry from key. Returns 1 if removed, 0 if no expiry or key missing.
    pub fn persist(&mut self, key: &str) -> usize {
        match self.get_mut(key) {
            None => 0,
            Some(entry) => {
                if entry.expires_at.is_some() {
                    entry.expires_at = None;
                    1
                } else {
                    0
                }
            }
        }
    }

    /// Get type name
    pub fn type_name(&mut self, key: &str) -> &'static str {
        match self.get(key) {
            None => "none",
            Some(entry) => entry.data.type_name(),
        }
    }

    /// Rename key: rename oldkey to newkey. Returns "OK" or error.
    pub fn rename(&mut self, old_key: &str, new_key: &str) -> Result<(), &'static str> {
        if old_key == new_key {
            return Err("ERR source and destination keys are the same");
        }
        // get the old entry (and handle expiry)
        let old_exists = self.get(old_key).is_some();
        if !old_exists {
            return Err("ERR no such key");
        }
        // Clone the entry out
        let entry = self.data.remove(old_key).unwrap();
        self.data.insert(new_key.to_string(), entry);
        Ok(())
    }

    // --- List operations ---

    /// RPUSH: append elements to the right of the list. Returns new length.
    pub fn rpush(&mut self, key: String, values: &[String]) -> usize {
        let entry = self.data.entry(key).or_insert_with(|| Entry {
            data: Data::List(Vec::new()),
            expires_at: None,
        });
        match &mut entry.data {
            Data::List(list) => {
                list.extend(values.iter().cloned());
                list.len()
            }
            _ => 0, // wrong type, handled in commands
        }
    }

    /// LPUSH: prepend elements to the left of the list. Returns new length.
    pub fn lpush(&mut self, key: String, values: &[String]) -> usize {
        let entry = self.data.entry(key).or_insert_with(|| Entry {
            data: Data::List(Vec::new()),
            expires_at: None,
        });
        match &mut entry.data {
            Data::List(list) => {
                for v in values.iter() {
                    list.insert(0, v.clone());
                }
                list.len()
            }
            _ => 0,
        }
    }

    /// LRANGE: get elements [start, stop] (inclusive, negative indices ok)
    pub fn lrange(&mut self, key: &str, start: i64, stop: i64) -> Option<Vec<String>> {
        match &self.get(key)?.data {
            Data::List(list) => {
                let len = list.len() as i64;
                if len == 0 {
                    return Some(vec![]);
                }
                let start = if start < 0 { (len + start).max(0) } else { start.min(len - 1) };
                let stop = if stop < 0 { (len + stop).max(0) } else { stop.min(len - 1) };
                if start > stop {
                    return Some(vec![]);
                }
                Some(list[start as usize..=stop as usize].to_vec())
            }
            _ => None,
        }
    }

    /// LLEN: list length
    pub fn llen(&mut self, key: &str) -> Option<usize> {
        match &self.get(key)?.data {
            Data::List(list) => Some(list.len()),
            _ => None,
        }
    }

    /// LPOP: remove and return first element
    pub fn lpop(&mut self, key: &str) -> Option<String> {
        match &mut self.get_mut(key)?.data {
            Data::List(list) => {
                if list.is_empty() {
                    None
                } else {
                    Some(list.remove(0))
                }
            }
            _ => None,
        }
    }

    /// RPOP: remove and return last element
    pub fn rpop(&mut self, key: &str) -> Option<String> {
        match &mut self.get_mut(key)?.data {
            Data::List(list) => list.pop(),
            _ => None,
        }
    }

    // --- Hash operations ---

    /// HSET: set field in hash. Returns 1 if new field, 0 if updated.
    pub fn hset(&mut self, key: String, field: String, value: String) -> usize {
        let entry = self.data.entry(key).or_insert_with(|| Entry {
            data: Data::Hash(HashMap::new()),
            expires_at: None,
        });
        match &mut entry.data {
            Data::Hash(h) => {
                if h.insert(field, value).is_none() {
                    1
                } else {
                    0
                }
            }
            _ => 0,
        }
    }

    /// HGET: get field value
    pub fn hget(&mut self, key: &str, field: &str) -> Option<String> {
        match &self.get(key)?.data {
            Data::Hash(h) => h.get(field).cloned(),
            _ => None,
        }
    }

    /// HEXISTS: check if field exists
    pub fn hexists(&mut self, key: &str, field: &str) -> Option<bool> {
        match &self.get(key)?.data {
            Data::Hash(h) => Some(h.contains_key(field)),
            _ => None,
        }
    }

    /// HLEN: number of fields
    pub fn hlen(&mut self, key: &str) -> Option<usize> {
        match &self.get(key)?.data {
            Data::Hash(h) => Some(h.len()),
            _ => None,
        }
    }

    /// HDEL: delete field(s). Returns count deleted.
    pub fn hdel(&mut self, key: &str, fields: &[String]) -> usize {
        match self.get_mut(key) {
            Some(entry) => match &mut entry.data {
                Data::Hash(h) => {
                    let mut count = 0;
                    for f in fields {
                        if h.remove(f).is_some() {
                            count += 1;
                        }
                    }
                    count
                }
                _ => 0,
            },
            None => 0,
        }
    }

    // --- Set operations ---

    /// SADD: add members to set. Returns count newly added.
    pub fn sadd(&mut self, key: String, members: &[String]) -> usize {
        let entry = self.data.entry(key).or_insert_with(|| Entry {
            data: Data::Set(HashSetWrapper::new()),
            expires_at: None,
        });
        match &mut entry.data {
            Data::Set(s) => {
                let mut added = 0;
                for m in members {
                    if s.items.insert(m.clone(), ()).is_none() {
                        added += 1;
                    }
                }
                added
            }
            _ => 0,
        }
    }

    /// SCARD: set cardinality
    pub fn scard(&mut self, key: &str) -> Option<usize> {
        match &self.get(key)?.data {
            Data::Set(s) => Some(s.items.len()),
            _ => None,
        }
    }

    /// SISMEMBER: check if member exists
    pub fn sismember(&mut self, key: &str, member: &str) -> Option<bool> {
        match &self.get(key)?.data {
            Data::Set(s) => Some(s.items.contains_key(member)),
            _ => None,
        }
    }

    /// SREM: remove members. Returns count removed.
    pub fn srem(&mut self, key: &str, members: &[String]) -> usize {
        match self.get_mut(key) {
            Some(entry) => match &mut entry.data {
                Data::Set(s) => {
                    let mut removed = 0;
                    for m in members {
                        if s.items.remove(m).is_some() {
                            removed += 1;
                        }
                    }
                    removed
                }
                _ => 0,
            },
            None => 0,
        }
    }

    // --- Set operations: intersection/union/diff ---

    /// SINTER: intersection of multiple sets.
    pub fn sinter(&mut self, keys: &[String]) -> Vec<String> {
        if keys.is_empty() {
            return vec![];
        }
        // Get the first set
        let first = match self.get(&keys[0]) {
            Some(entry) => match &entry.data {
                Data::Set(s) => s.items.clone(),
                _ => return vec![],
            },
            None => return vec![],
        };
        let mut result: HashMap<String, ()> = first;
        for k in &keys[1..] {
            let other = match self.get(k) {
                Some(entry) => match &entry.data {
                    Data::Set(s) => &s.items,
                    _ => return vec![],
                },
                None => return vec![],
            };
            result.retain(|m, _| other.contains_key(m));
        }
        let mut members: Vec<String> = result.keys().cloned().collect();
        members.sort();
        members
    }

    /// SUNION: union of multiple sets.
    pub fn sunion(&mut self, keys: &[String]) -> Vec<String> {
        let mut result: HashMap<String, ()> = HashMap::new();
        for k in keys {
            if let Some(entry) = self.get(k) {
                if let Data::Set(s) = &entry.data {
                    for m in s.items.keys() {
                        result.insert(m.clone(), ());
                    }
                }
            }
        }
        let mut members: Vec<String> = result.keys().cloned().collect();
        members.sort();
        members
    }

    /// SDIFF: difference of first set minus all others.
    pub fn sdiff(&mut self, keys: &[String]) -> Vec<String> {
        if keys.is_empty() {
            return vec![];
        }
        let first = match self.get(&keys[0]) {
            Some(entry) => match &entry.data {
                Data::Set(s) => s.items.clone(),
                _ => return vec![],
            },
            None => return vec![],
        };
        let mut result: HashMap<String, ()> = first;
        for k in &keys[1..] {
            if let Some(entry) = self.get(k) {
                if let Data::Set(s) = &entry.data {
                    for m in s.items.keys() {
                        result.remove(m);
                    }
                }
            }
        }
        let mut members: Vec<String> = result.keys().cloned().collect();
        members.sort();
        members
    }

    /// Check if key's type matches the expected type. Returns Ok(()) or Err(msg).
    pub fn check_type(
        &mut self,
        key: &str,
        expected: DataType,
    ) -> Result<(), String> {
        match self.get(key) {
            None => Ok(()), // key doesn't exist — type check not needed for writes
            Some(entry) => {
                if entry.data.type_name() != expected {
                    Err(format!(
                        "WRONGTYPE Operation against a key holding the wrong kind of value"
                    ))
                } else {
                    Ok(())
                }
            }
        }
    }

    /// Check type and also require the key to exist
    pub fn check_type_exists(
        &mut self,
        key: &str,
        expected: DataType,
    ) -> Result<(), String> {
        match self.get(key) {
            None => Ok(()), // key missing is handled separately by command
            Some(entry) => {
                if entry.data.type_name() != expected {
                    Err(format!(
                        "WRONGTYPE Operation against a key holding the wrong kind of value"
                    ))
                } else {
                    Ok(())
                }
            }
        }
    }

    // --- String range operations ---

    /// GETRANGE: return substring by byte offsets (inclusive)
    pub fn getrange(&mut self, key: &str, start: i64, end: i64) -> Option<String> {
        let s = self.get_string(key)?;
        let bytes = s.as_bytes();
        let len = bytes.len() as i64;
        if len == 0 {
            return Some(String::new());
        }
        let s_idx = if start < 0 { (len + start).max(0) } else { start.min(len - 1) };
        let e_idx = if end < 0 { (len + end).max(0) } else { end.min(len - 1) };
        if s_idx > e_idx {
            return Some(String::new());
        }
        Some(String::from_utf8_lossy(&bytes[s_idx as usize..=e_idx as usize]).to_string())
    }

    /// SETEX: set key with value and TTL
    pub fn setex(&mut self, key: String, ttl: u64, value: String) {
        self.set_string_ex(key, value, ttl);
    }

    /// GETDEL: get value and delete key
    pub fn getdel(&mut self, key: &str) -> Option<String> {
        let val = self.get_string(key).map(|s| s.to_string());
        self.data.remove(key);
        val
    }

    /// DBSIZE: count non-expired keys
    pub fn dbsize(&mut self) -> usize {
        self.data.retain(|_, e| !e.is_expired());
        self.data.len()
    }

    /// COPY: copy value from source to dest. Returns 1 if copied, 0 if source missing.
    pub fn copy_key(&mut self, source: &str, dest: &str) -> usize {
        if source == dest {
            return 0;
        }
        match self.get(source) {
            None => 0,
            Some(entry) => {
                let entry = entry.clone();
                self.data.insert(dest.to_string(), entry);
                1
            }
        }
    }

    // --- Extended List operations ---

    /// LINDEX: get element at index
    pub fn lindex(&mut self, key: &str, index: i64) -> Option<String> {
        match &self.get(key)?.data {
            Data::List(list) => {
                let len = list.len() as i64;
                if len == 0 {
                    return None;
                }
                let idx = if index < 0 { len + index } else { index };
                if idx < 0 || idx >= len {
                    return None;
                }
                list.get(idx as usize).cloned()
            }
            _ => None,
        }
    }

    /// LSET: set element at index. Returns Ok(()) or Err(msg).
    pub fn lset(&mut self, key: &str, index: i64, value: String) -> Result<(), &'static str> {
        match self.get_mut(key) {
            Some(entry) => match &mut entry.data {
                Data::List(list) => {
                    let len = list.len() as i64;
                    if len == 0 {
                        return Err("ERR index out of range");
                    }
                    let idx = if index < 0 { len + index } else { index };
                    if idx < 0 || idx >= len {
                        return Err("ERR index out of range");
                    }
                    list[idx as usize] = value;
                    Ok(())
                }
                _ => Err("WRONGTYPE Operation against a key holding the wrong kind of value"),
            },
            None => Err("ERR no such key"),
        }
    }

    /// LREM: remove count occurrences of value from list.
    /// count>0: remove from left; count<0: remove from right; count=0: remove all.
    /// Returns number of elements removed.
    pub fn lrem(&mut self, key: &str, count: i64, value: &str) -> usize {
        match self.get_mut(key) {
            Some(entry) => match &mut entry.data {
                Data::List(list) => {
                    let mut removed = 0;
                    if count >= 0 {
                        let limit = if count == 0 { list.len() } else { count as usize };
                        let mut i = 0;
                        while i < list.len() && removed < limit {
                            if list[i] == value {
                                list.remove(i);
                                removed += 1;
                            } else {
                                i += 1;
                            }
                        }
                    } else {
                        let limit = (-count) as usize;
                        let mut i = list.len();
                        while i > 0 && removed < limit {
                            i -= 1;
                            if list[i] == value {
                                list.remove(i);
                                removed += 1;
                            }
                        }
                    }
                    removed
                }
                _ => 0,
            },
            None => 0,
        }
    }

    /// RPOPLPUSH: RPOP source, LPUSH dest. Returns the popped element.
    pub fn rpoplpush(&mut self, source: &str, dest: &str) -> Option<String> {
        let val = self.rpop(source)?;
        // ensure dest exists as a list
        let entry = self.data.entry(dest.to_string()).or_insert_with(|| Entry {
            data: Data::List(Vec::new()),
            expires_at: None,
        });
        if let Data::List(list) = &mut entry.data {
            list.insert(0, val.clone());
        }
        // update expiry for source if it became empty
        // Actually Redis keeps empty lists. We just leave them.
        Some(val)
    }

    /// LINSERT: insert element before or after a pivot value. Returns new length or -1 if pivot not found.
    pub fn linsert(&mut self, key: &str, before: bool, pivot: &str, value: &str) -> Option<i64> {
        match self.get_mut(key) {
            Some(entry) => {
                if let Data::List(list) = &mut entry.data {
                    for i in 0..list.len() {
                        if list[i] == pivot {
                            if before {
                                list.insert(i, value.to_string());
                            } else {
                                list.insert(i + 1, value.to_string());
                            }
                            return Some(list.len() as i64);
                        }
                    }
                    Some(-1) // pivot not found
                } else {
                    None
                }
            }
            None => Some(0), // key doesn't exist: Redis returns 0
        }
    }

    // --- Extended Hash operations ---

    /// HINCRBY: increment hash field by delta. Returns new value.
    pub fn hincrby(&mut self, key: &str, field: &str, delta: i64) -> Option<i64> {
        match self.get_mut(key) {
            Some(entry) => match &mut entry.data {
                Data::Hash(h) => {
                    let current: i64 = h.get(field).and_then(|s| s.parse().ok()).unwrap_or(0);
                    let new_val = current + delta;
                    h.insert(field.to_string(), new_val.to_string());
                    Some(new_val)
                }
                _ => None,
            },
            None => {
                // key doesn't exist: create hash and set field
                let mut h = HashMap::new();
                h.insert(field.to_string(), delta.to_string());
                self.data.insert(
                    key.to_string(),
                    Entry {
                        data: Data::Hash(h),
                        expires_at: None,
                    },
                );
                Some(delta)
            }
        }
    }

    /// HMGET: get multiple field values. Returns Vec of Option<String>.
    pub fn hmget(&mut self, key: &str, fields: &[String]) -> Vec<Option<String>> {
        match self.get(key) {
            Some(entry) => match &entry.data {
                Data::Hash(h) => fields.iter().map(|f| h.get(f).cloned()).collect(),
                _ => fields.iter().map(|_| None).collect(),
            },
            None => fields.iter().map(|_| None).collect(),
        }
    }

    /// HKEYS: return all field names in the hash.
    pub fn hkeys(&mut self, key: &str) -> Option<Vec<String>> {
        match &self.get(key)?.data {
            Data::Hash(h) => Some(h.keys().cloned().collect()),
            _ => None,
        }
    }

    /// HVALS: return all field values in the hash.
    pub fn hvals(&mut self, key: &str) -> Option<Vec<String>> {
        match &self.get(key)?.data {
            Data::Hash(h) => Some(h.values().cloned().collect()),
            _ => None,
        }
    }

    /// HGETALL: return all fields and values interleaved.
    pub fn hgetall(&mut self, key: &str) -> Option<Vec<String>> {
        match &self.get(key)?.data {
            Data::Hash(h) => {
                let mut result = Vec::new();
                for (k, v) in h.iter() {
                    result.push(k.clone());
                    result.push(v.clone());
                }
                Some(result)
            }
            _ => None,
        }
    }

    // --- Bitmap operations ---

    /// SETBIT: set bit at offset to value (0 or 1). Returns old bit value.
    pub fn setbit(&mut self, key: &str, offset: usize, value: u8) -> Option<u8> {
        let entry = self.data.entry(key.to_string()).or_insert_with(|| Entry {
            data: Data::String(String::new()),
            expires_at: None,
        });
        match &mut entry.data {
            Data::String(s) => {
                let byte_idx = offset / 8;
                let bit_idx = offset % 8;
                let mut bytes: Vec<u8> = s.bytes().collect();
                while bytes.len() <= byte_idx {
                    bytes.push(0);
                }
                let old_byte = bytes[byte_idx];
                let old_bit = (old_byte >> (7 - bit_idx)) & 1;
                if value == 1 {
                    bytes[byte_idx] = old_byte | (1 << (7 - bit_idx));
                } else {
                    bytes[byte_idx] = old_byte & !(1 << (7 - bit_idx));
                }
                *s = String::from_utf8_lossy(&bytes).to_string();
                Some(old_bit)
            }
            _ => None,
        }
    }

    /// GETBIT: get bit at offset. Returns 0 or 1.
    pub fn getbit(&mut self, key: &str, offset: usize) -> Option<u8> {
        let s = self.get_string(key)?;
        let byte_idx = offset / 8;
        let bit_idx = offset % 8;
        let bytes = s.as_bytes();
        if byte_idx >= bytes.len() {
            return Some(0);
        }
        Some((bytes[byte_idx] >> (7 - bit_idx)) & 1)
    }

    /// BITCOUNT: count set bits in the string value.
    pub fn bitcount(&mut self, key: &str) -> Option<usize> {
        let s = self.get_string(key)?;
        Some(s.as_bytes().iter().map(|b| b.count_ones() as usize).sum())
    }

    /// BITCOUNT with byte range [start, end] (inclusive, negative ok)
    pub fn bitcount_range(&mut self, key: &str, start: i64, end: i64) -> Option<usize> {
        let s = self.get_string(key)?;
        let bytes = s.as_bytes();
        let len = bytes.len() as i64;
        if len == 0 {
            return Some(0);
        }
        let s_idx = if start < 0 { (len + start).max(0) } else { start.min(len - 1) };
        let e_idx = if end < 0 { (len + end).max(0) } else { end.min(len - 1) };
        if s_idx > e_idx {
            return Some(0);
        }
        Some(bytes[s_idx as usize..=e_idx as usize].iter().map(|b| b.count_ones() as usize).sum())
    }

    /// SETRANGE: overwrite part of string starting at offset.
    /// Pads with zero bytes if offset > current length. Returns new length.
    pub fn setrange(&mut self, key: &str, offset: usize, value: &str) -> usize {
        let entry = self.data.entry(key.to_string()).or_insert_with(|| Entry {
            data: Data::String(String::new()),
            expires_at: None,
        });
        if let Data::String(s) = &mut entry.data {
            let mut bytes: Vec<u8> = s.bytes().collect();
            let vbytes = value.as_bytes();
            while bytes.len() < offset {
                bytes.push(0);
            }
            let end = offset + vbytes.len();
            while bytes.len() < end {
                bytes.push(0);
            }
            for (i, b) in vbytes.iter().enumerate() {
                bytes[offset + i] = *b;
            }
            let new_len = bytes.len();
            *s = String::from_utf8_lossy(&bytes).to_string();
            new_len
        } else {
            0
        }
    }

    // --- ZSet operations ---

    /// ZADD: add members with scores. Returns number of newly added members (not updated).
    pub fn zadd(&mut self, key: String, pairs: &[(f64, String)]) -> usize {
        let entry = self.data.entry(key).or_insert_with(|| Entry {
            data: Data::ZSet(ZSetWrapper::new()),
            expires_at: None,
        });
        match &mut entry.data {
            Data::ZSet(zs) => {
                let mut added = 0;
                for (score, member) in pairs {
                    if zs.members.insert(member.clone(), *score).is_none() {
                        added += 1;
                    }
                }
                added
            }
            _ => 0,
        }
    }

    /// ZSCORE: get score of member (as formatted string)
    pub fn zscore(&mut self, key: &str, member: &str) -> Option<String> {
        match &self.get(key)?.data {
            Data::ZSet(zs) => zs.members.get(member).map(|s| format_score(*s)),
            _ => None,
        }
    }

    /// ZCARD: number of members in zset
    pub fn zcard(&mut self, key: &str) -> Option<usize> {
        match &self.get(key)?.data {
            Data::ZSet(zs) => Some(zs.members.len()),
            _ => None,
        }
    }

    /// ZRANGE: get members in [start, stop] sorted by score asc.
    /// Returns Vec of (member, score) where score is formatted string or None.
    pub fn zrange(
        &mut self,
        key: &str,
        start: i64,
        stop: i64,
        withscores: bool,
    ) -> Option<Vec<Value>> {
        match &self.get(key)?.data {
            Data::ZSet(zs) => {
                let sorted = zs.sorted();
                let len = sorted.len() as i64;
                if len == 0 {
                    return Some(vec![]);
                }
                let s_idx = if start < 0 { (len + start).max(0) } else { start.min(len - 1) };
                let e_idx = if stop < 0 { (len + stop).max(0) } else { stop.min(len - 1) };
                if s_idx > e_idx {
                    return Some(vec![]);
                }
                let mut result = Vec::new();
                for i in s_idx as usize..=e_idx as usize {
                    if let Some((score, member)) = sorted.get(i) {
                        result.push(Value::Bulk(Some(member.clone())));
                        if withscores {
                            result.push(Value::Bulk(Some(format_score(*score))));
                        }
                    }
                }
                Some(result)
            }
            _ => None,
        }
    }

    /// ZRANK: 0-based rank of member sorted by score asc. None if not found.
    pub fn zrank(&mut self, key: &str, member: &str) -> Option<usize> {
        match &self.get(key)?.data {
            Data::ZSet(zs) => {
                if !zs.members.contains_key(member) {
                    return None;
                }
                let sorted = zs.sorted();
                sorted.iter().position(|(_, m)| m == member)
            }
            _ => None,
        }
    }

    /// ZINCRBY: increment member's score. Returns the new score as formatted string.
    pub fn zincrby(&mut self, key: &str, delta: f64, member: &str) -> Option<String> {
        match self.get_mut(key) {
            Some(entry) => match &mut entry.data {
                Data::ZSet(zs) => {
                    let current = zs.members.get(member).copied().unwrap_or(0.0);
                    let new_score = current + delta;
                    zs.members.insert(member.to_string(), new_score);
                    Some(format_score(new_score))
                }
                _ => None,
            },
            None => {
                // Key doesn't exist: create zset and add member
                let mut zs = ZSetWrapper::new();
                let new_score = delta; // start from 0 + delta
                zs.members.insert(member.to_string(), new_score);
                self.data.insert(
                    key.to_string(),
                    Entry {
                        data: Data::ZSet(zs),
                        expires_at: None,
                    },
                );
                Some(format_score(new_score))
            }
        }
    }

    /// ZREM: remove members. Returns count removed.
    pub fn zrem(&mut self, key: &str, members: &[String]) -> usize {
        match self.get_mut(key) {
            Some(entry) => match &mut entry.data {
                Data::ZSet(zs) => {
                    let mut removed = 0;
                    for m in members {
                        if zs.members.remove(m).is_some() {
                            removed += 1;
                        }
                    }
                    removed
                }
                _ => 0,
            },
            None => 0,
        }
    }

    // --- Extended ZSet operations ---

    /// ZRANGEBYSCORE: get members with scores between min and max bounds.
    pub fn zrangebyscore(
        &mut self,
        key: &str,
        min: ScoreBound,
        max: ScoreBound,
        withscores: bool,
    ) -> Option<Vec<crate::resp::Value>> {
        match &self.get(key)?.data {
            Data::ZSet(zs) => {
                let sorted = zs.sorted();
                let mut result = Vec::new();
                for (score, member) in &sorted {
                    if min.min_satisfied(*score) && max.max_satisfied(*score) {
                        result.push(crate::resp::Value::Bulk(Some(member.clone())));
                        if withscores {
                            result.push(crate::resp::Value::Bulk(Some(format_score(*score))));
                        }
                    }
                }
                Some(result)
            }
            _ => None,
        }
    }

    /// ZREVRANGE: get members in [start, stop] sorted by score desc.
    pub fn zrevrange(
        &mut self,
        key: &str,
        start: i64,
        stop: i64,
        withscores: bool,
    ) -> Option<Vec<crate::resp::Value>> {
        match &self.get(key)?.data {
            Data::ZSet(zs) => {
                let mut sorted = zs.sorted();
                sorted.reverse(); // descending
                let len = sorted.len() as i64;
                if len == 0 {
                    return Some(vec![]);
                }
                let s_idx = if start < 0 { (len + start).max(0) } else { start.min(len - 1) };
                let e_idx = if stop < 0 { (len + stop).max(0) } else { stop.min(len - 1) };
                if s_idx > e_idx {
                    return Some(vec![]);
                }
                let mut result = Vec::new();
                for i in s_idx as usize..=e_idx as usize {
                    if let Some((score, member)) = sorted.get(i) {
                        result.push(crate::resp::Value::Bulk(Some(member.clone())));
                        if withscores {
                            result.push(crate::resp::Value::Bulk(Some(format_score(*score))));
                        }
                    }
                }
                Some(result)
            }
            _ => None,
        }
    }

    /// ZCOUNT: count members with scores between min and max bounds.
    pub fn zcount(&mut self, key: &str, min: ScoreBound, max: ScoreBound) -> Option<usize> {
        match &self.get(key)?.data {
            Data::ZSet(zs) => {
                let count = zs.members.values().filter(|s| min.min_satisfied(**s) && max.max_satisfied(**s)).count();
                Some(count)
            }
            _ => None,
        }
    }

    // --- Key management ---

    /// KEYS: return all keys matching a glob pattern.
    /// Simple implementation: supports * wildcard only.
    pub fn keys(&mut self, pattern: &str) -> Vec<String> {
        self.data.retain(|_, e| !e.is_expired());
        if pattern == "*" {
            return self.data.keys().cloned().collect();
        }
        // Simple glob: * matches anything
        let prefix = pattern.trim_end_matches('*');
        let suffix = pattern.trim_start_matches('*');
        if pattern.starts_with('*') && pattern.ends_with('*') && pattern.len() > 1 {
            // *substring*
            let inner = &pattern[1..pattern.len() - 1];
            self.data.keys().filter(|k| k.contains(inner)).cloned().collect()
        } else if pattern.starts_with('*') {
            // *suffix
            self.data.keys().filter(|k| k.ends_with(suffix)).cloned().collect()
        } else if pattern.ends_with('*') {
            // prefix*
            self.data.keys().filter(|k| k.starts_with(prefix)).cloned().collect()
        } else {
            // exact match (with ? and [] not supported)
            self.data.keys().filter(|k| *k == pattern).cloned().collect()
        }
    }

    /// SCAN: iterate over keys with cursor.
    /// Returns (next_cursor, keys). Simplified: returns all matching keys at once.
    pub fn scan(&mut self, _cursor: usize, pattern: Option<&str>, _count: Option<usize>) -> (usize, Vec<String>) {
        self.data.retain(|_, e| !e.is_expired());
        let all: Vec<String> = if let Some(pat) = pattern {
            self.keys(pat)
        } else {
            self.data.keys().cloned().collect()
        };
        // Always return cursor 0 (scan complete) for simplicity
        (0, all)
    }

    /// PTTL: TTL in milliseconds. -2 if missing, -1 if no expiry, >=0 ms remaining.
    pub fn pttl(&mut self, key: &str) -> i64 {
        match self.get(key) {
            None => -2,
            Some(entry) => match entry.expires_at {
                None => -1,
                Some(exp) => {
                    let now = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap()
                        .as_millis() as u64;
                    let exp_ms = exp * 1000;
                    if now >= exp_ms {
                        self.data.remove(key);
                        -2
                    } else {
                        (exp_ms - now) as i64
                    }
                }
            },
        }
    }

    /// PEXPIRE: set expiry in milliseconds. Returns 1 if set, 0 if key doesn't exist.
    pub fn pexpire(&mut self, key: &str, ttl_ms: u64) -> usize {
        let ttl_secs = (ttl_ms + 999) / 1000; // round up to nearest second
        self.expire(key, ttl_secs)
    }
}
