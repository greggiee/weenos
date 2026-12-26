"""Check visible cursor position and clicks using PS/2, then two USB hotplug cycles."""
from pathlib import Path
import json
import os
import subprocess as sp
import time

os.chdir(Path(__file__).resolve().parents[1])
out = Path("out")
log = out / "pointer-serial.log"
log.write_text("")
vm = sp.Popen([
    "qemu-system-x86_64", "-accel", "tcg", "-cpu", "max", "-smp", "2", "-m", "1024",
    "-cdrom", str(out / "WeenOS-0.1.1-Live-x86_64.iso"), "-vga", "std",
    "-nic", "none", "-usb", "-display", "none", "-serial", f"file:{log}", "-qmp", "stdio"
], stdin=sp.PIPE, stdout=sp.PIPE, text=True)


def qmp(name, **args):
    vm.stdin.write(json.dumps(dict(execute=name, arguments=args)) + "\n")
    vm.stdin.flush()
    while True:
        response = json.loads(vm.stdout.readline())
        if "error" in response:
            raise RuntimeError(response)
        if "return" in response:
            return response["return"]


def wait_serial(marker, count=1, timeout=8):
    deadline = time.monotonic() + timeout
    while log.read_text().count(marker) < count:
        if time.monotonic() > deadline:
            raise RuntimeError(log.read_text())
        time.sleep(.15)


def send_button():
    for down in (True, False):
        qmp("input-send-event", events=[{"type": "btn", "data": {"button": "left", "down": down}}])
        time.sleep(.12)


def check_cursor(x, y):
    time.sleep(.9)
    shot = out / "pointer.ppm"
    qmp("screendump", filename=str(shot))
    magic, size, maximum, data = shot.read_bytes().split(b"\n", 3)
    assert (magic, size, maximum) == (b"P6", b"1280 768", b"255")
    # Look for the white cursor body over the sidebar, away from labels.
    count = 0
    for j in range(y - 2, y + 24):
        for i in range(x - 2, x + 23):
            offset = 3 * (1280 * j + i)
            count += min(data[offset:offset+3]) >= 240
    assert count > 45, f"Cursor missing at {x},{y}, bright pixels={count}"


try:
    qmp("qmp_capabilities")
    wait_serial("WEEN_READY", timeout=75)
    time.sleep(.7)
    for _ in range(10):
        qmp("input-send-event", events=[
            {"type": "rel", "data": {"axis": "x", "value": -74}},
            {"type": "rel", "data": {"axis": "y", "value": -9}}
        ])
        time.sleep(.06)
    check_cursor(366, 434)
    send_button()
    wait_serial("Ween page 4")
    print("PASS: PS/2 cursor and click", flush=True)
    for number, (y, page) in enumerate([(387, 3), (277, 1)]):
        time.sleep(.9)
        index = log.read_text().count("Ween input connected:")
        device = "tablet" + str(number)
        qmp("device_add", driver="usb-tablet", id=device)
        wait_serial("Ween input connected:", index+1)
        time.sleep(.4)
        qmp("input-send-event", events=[
            {"type": "abs", "data": {"axis": axis, "value": round(pos * 32767)}}
            for axis, pos in [("x", 366 / 1280), ("y", y / 768)]
        ])
        check_cursor(366, y)
        send_button()
        wait_serial(f"Ween page {page}")
        print(f"PASS: tablet {number+1} connected, moved and clicked", flush=True)
        qmp("device_del", id=device)
        time.sleep(1)
    qmp("send-key", keys=[{"type": "qcode", "data": "f8"}])
    wait_serial("Ween page 7")
    time.sleep(.7)
    qmp("send-key", keys=[{"type": "qcode", "data": "ret"}])
    assert vm.wait(timeout=15) == 0
finally:
    if vm.poll() is None:
        vm.terminate()
    vm.wait()
