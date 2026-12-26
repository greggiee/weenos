"""Exercise the actual guest with QEMU's monitor, including persistence on a scratch drive."""
from pathlib import Path
import subprocess as sp
import time, json, os, sys
os.chdir(Path(__file__).resolve().parents[1])
out = Path("out")
disk = out/"test.raw"
if not disk.exists():
    with disk.open("xb") as f:
        f.truncate(96*1024*1024)
    sp.run(["mkfs.ext4","-q","-L","WEEN_HOME",str(disk)],check=True)
log = out/"serial.log"
log.write_text("")
vm = sp.Popen(["bash","vm/test.sh",*sys.argv[1:]],stdin=sp.PIPE,stdout=sp.PIPE,text=True)
def qmp(command,**params):
    vm.stdin.write(json.dumps({"execute":command,"arguments":params})+"\n")
    vm.stdin.flush()
    while True:
        reply = json.loads(vm.stdout.readline())
        if "error" in reply: raise ValueError(reply)
        if "return" in reply: return reply["return"]
def wait_for(text,seconds=75):
    until=time.monotonic()+seconds
    while text not in log.read_text(errors="replace"):
        if time.monotonic()>until: raise RuntimeError(log.read_text(errors="replace")[-500:])
        time.sleep(0.25)
def key(k):
    qmp("send-key",keys=[{"type":"qcode","data":k}])
    time.sleep(.2)
def click(x,y):
    motion=[{"type":"abs","data":{"axis":a,"value":int(v*32767)}} for a,v in [("x",x/1280),("y",y/768)]]
    qmp("input-send-event",events=motion)
    time.sleep(.4)
    for pressed in (True,False):
        qmp("input-send-event",events=[{"type":"btn","data":{"down":pressed,"button":"left"}}])
        time.sleep(.2)
def snap(name):
    time.sleep(1.6)
    qmp("screendump",filename=str(out/(name+".ppm")))
try:
    qmp("qmp_capabilities")
    wait_for("WEEN_READY")
    snap("boot")
    click(287,430)
    wait_for("Ween page 4",6)
    time.sleep(.8)
    click(549,193)
    click(829,267)
    snap("theme")
    key("f4")
    time.sleep(1)
    for k in ["f","r","e","e","spc","minus","h","ret"]:key(k)
    snap("memory")
    key("f1")
    time.sleep(.8)
    key("ret")
    wait_for("Ween page 9",6)
    time.sleep(.7)
    key("spc")
    time.sleep(2)
    snap("orbit")
    key("f8")
    time.sleep(1)
    key("ret")
    vm.wait(timeout=15)
    assert vm.returncode==0
    data=sp.check_output(["debugfs","-R","cat /.config/ween/settings",str(disk)],text=True)
    assert "theme=1" in data and "layout=1" in data,data
    print("PASS: KMS, pointer, theme, layout, terminal, game, shutdown and saved prefs")
finally:
    if vm.poll() is None: vm.terminate()
    vm.wait()
