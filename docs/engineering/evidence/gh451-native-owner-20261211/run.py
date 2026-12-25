#!/usr/bin/env python3
"""Observe two local disposable fixture runs. Never authorize another app or change OS policy."""
import hashlib
import json
import pathlib
import subprocess
import sys
import time

root = pathlib.Path(__file__).resolve().parent
app = root / "GH451Repro.app"
exe = app / "Contents/MacOS/GH451Repro"
sender = root / "sender"

def require(condition, message):
    if not condition:
        raise RuntimeError(message)

def hash_file(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()
def call(mode, pid):
    p = subprocess.run([str(sender), mode, str(pid), str(app)], capture_output=True, text=True, timeout=15)
    return {"mode": mode, "exit": p.returncode, "stdout": p.stdout.strip(), "stderr": p.stderr.strip()}
def wait_line(proc, file, prefix, timeout=15):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        for line in file.read_text().splitlines():
            if line.startswith(prefix):
                return line
        if proc.poll() is not None:
            break
        time.sleep(.05)
    raise RuntimeError(f"missing {prefix!r}; exit={proc.poll()}")
def run(case, output):
    output.mkdir()
    log = output / "stdout.txt"
    err = output / "stderr.txt"
    saved = output / "saved.txt"
    result = {"case": case, "state": "FAIL", "runner_signals": [], "sender_results": [],
              "executable_sha256": hash_file(exe), "source_sha256": {n:hash_file(root/n) for n in ("fixture.rs","fixture.m","sender.m","run.py")}}
    proc = None
    try:
        with log.open("w") as out, err.open("w") as stderr:
            proc = subprocess.Popen([str(exe), case, str(saved)], stdout=out, stderr=stderr, cwd=output)
            result["pid"] = proc.pid
            window = int(wait_line(proc, log, "ready_window ").split()[1])
            result["window"] = window
            # Wait for the WindowServer to observe the same real window.
            deadline = time.monotonic()+12
            while True:
                census=call("census", proc.pid)
                if census["exit"] == 0 and window in json.loads(census["stdout"]):
                    break
                if time.monotonic() >= deadline: raise RuntimeError(f"no independent ready window: {census}")
                time.sleep(.15)
            result["initial_census"]=census
            if case=="veto":
                first=call("quit",proc.pid)
                result["sender_results"].append(first)
                if first["exit"] != 0 or first["stdout"] != "native_reply -128":
                    raise RuntimeError(f"expected native cancel reply: {first}")
                require(wait_line(proc,log,"veto_window ") == f"veto_window {window}", "veto window identity changed")
                wait_line(proc,log,"veto_reply_returned")
                time.sleep(.5)
                after=call("census",proc.pid)
                result["veto_census"]=after
                require(
                    proc.poll() is None and after["exit"]==0 and window in json.loads(after["stdout"]),
                    "veto did not preserve the process and observed window",
                )
                require(not saved.exists(), "veto must preserve worker custody")
            final=call("quit",proc.pid)
            result["sender_results"].append(final)
            result["exit_code"]=proc.wait(timeout=15)
            lines=log.read_text().splitlines()
            result["events"]=lines
            require(final["exit"]==0 and final["stdout"]=="native_reply 0", f"expected native success reply: {final}")
            require(result["exit_code"]==0, f"fixture exit must be zero: {result['exit_code']}")
            require(lines.count("native_request")==(2 if case=="veto" else 1), "unexpected native request count")
            require(lines.count("modal_service")==lines.count("native_request"), "missing or extra modal service")
            require(lines.count("reply_yes")==1, "expected one affirmative reply")
            require(
                all(event in lines for event in ("owner_released", "worker_joined", "reply_yes"))
                and lines.index("owner_released") < lines.index("worker_joined") < lines.index("reply_yes"),
                "cleanup must precede affirmative reply",
            )
            require(saved.read_bytes()==b"fixture document saved\n", "unexpected saved document bytes")
            require(not any(x in lines for x in ("wrong_mode","cleanup_failed","veto_window_missing","bad_ready")), "fixture reported a failure event")
            result["saved_sha256"]=hash_file(saved)
            result["state"]="PASS"
    except Exception as e:
        result["failure"]=repr(e)
    finally:
        if proc is not None and proc.poll() is None:
            # This is only our own fixture child. Failure cleanup never earns a pass.
            result["runner_signals"].append("SIGTERM")
            proc.terminate()
            try: proc.wait(timeout=4)
            except subprocess.TimeoutExpired:
                result["runner_signals"].append("SIGKILL")
                proc.kill()
                proc.wait()
        if log.exists(): result["events"]=log.read_text().splitlines()
        (output/"result.json").write_text(json.dumps(result,indent=2)+"\n")
        print(json.dumps(result),flush=True)
    return result["state"]=="PASS"
if __name__=="__main__":
    if len(sys.argv)!=2: raise SystemExit("one new run directory required")
    base=pathlib.Path(sys.argv[1]).resolve()
    base.mkdir()
    ok=run("clean",base/"clean")
    if ok: ok=run("veto",base/"veto")
    raise SystemExit(0 if ok else 1)
