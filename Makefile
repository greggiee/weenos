SHELL := /bin/bash
.PHONY: all live desktop test smoke verify pack
all: live desktop
live:
	bash vm/build.sh
desktop:
	bash distro/installer.sh
test:
	bash vm/check.sh
smoke: live
	python3 vm/smoke.py
	python3 vm/smoke.py uefi
	python3 vm/pointer_test.py
verify: desktop
	isoinfo -i out/WeenOS-Setup.iso -R -x /ks.cfg >out/ks.verify
	isoinfo -i out/WeenOS-Setup.iso -R -x /ween.tar >out/payload.tar
	grep -F "$$(sha256sum out/payload.tar | cut -d' ' -f1)" out/ks.verify
	tar -tf out/payload.tar | grep -Fx usr/bin/ween
pack: all
	bash vm/package.sh
