#!/usr/bin/env python3
# Redis 兼容性行为测试 oracle(零依赖):build → 启服务器 → 逐用例发 RESP → 校验回复。
# 进度看板 + DoD:全绿(exit 0)= 本里程碑完成。服务器约定:读环境变量 PORT(默认 6399)监听 TCP。
import json, os, socket, subprocess, sys, time, signal, pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
PORT = int(os.environ.get("PORT", "6399"))

def encode(args):  # 命令 → RESP 数组(bulk strings)
    out = b"*%d\r\n" % len(args)
    for a in args:
        b = a.encode() if isinstance(a, str) else a
        out += b"$%d\r\n%s\r\n" % (len(b), b)
    return out

def read_reply(f):  # 解析一条 RESP 回复 → Python 值;错误返回 ("ERR", msg)
    line = f.readline()
    if not line: raise EOFError("server closed")
    t, rest = line[:1], line[1:].rstrip(b"\r\n")
    if t == b"+": return rest.decode()
    if t == b"-": return ("ERR", rest.decode())
    if t == b":": return int(rest)
    if t == b"$":
        n = int(rest)
        if n == -1: return None
        data = f.read(n); f.read(2); return data.decode()
    if t == b"*":
        n = int(rest)
        if n == -1: return None
        return [read_reply(f) for _ in range(n)]
    if t == b"_": f.readline(); return None  # RESP3 null(容忍)
    raise ValueError("bad RESP type %r" % t)

def match(expect, got):
    if isinstance(expect, dict):
        if expect.get("error"): return isinstance(got, tuple) and got[0] == "ERR"
        if "gte" in expect: return isinstance(got, int) and got >= expect["gte"]
        if "in" in expect: return got in expect["in"]
    return expect == got

def run_cases(cases):
    passed = []; failed = []
    for c in cases:
        s = socket.create_connection(("127.0.0.1", PORT), timeout=5); f = s.makefile("rb")
        ok = True; detail = ""
        try:
            for step in c["steps"]:
                s.sendall(encode(step["cmd"]))
                got = read_reply(f)
                if not match(step["expect"], got):
                    ok = False; detail = f"{step['cmd']} → got {got!r}, want {step['expect']!r}"; break
        except Exception as e:
            ok = False; detail = f"{e}"
        finally:
            s.close()
        (passed if ok else failed).append((c["name"], detail))
    return passed, failed

def main():
    cases = json.loads((ROOT / "tests" / "cases.json").read_text())
    print(f"== 构建 ==")
    b = subprocess.run(["cargo", "build", "--release", "-q"], cwd=ROOT)
    if b.returncode != 0:
        print("BUILD FAILED"); sys.exit(2)
    bin_path = ROOT / "target" / "release" / "redis-rs"
    srv = subprocess.Popen([str(bin_path)], cwd=ROOT, env={**os.environ, "PORT": str(PORT)})
    try:
        for _ in range(50):  # 等端口就绪
            try: socket.create_connection(("127.0.0.1", PORT), timeout=0.2).close(); break
            except OSError: time.sleep(0.1)
        else:
            print("SERVER DID NOT LISTEN"); sys.exit(3)
        passed, failed = run_cases(cases)
        total = len(passed) + len(failed)
        print(f"\n== 进度:{len(passed)}/{total} 通过 ==")
        for n, d in failed: print(f"  ✗ {n}: {d}")
        sys.exit(0 if not failed else 1)
    finally:
        srv.send_signal(signal.SIGTERM); srv.wait(timeout=5)

if __name__ == "__main__":
    main()
