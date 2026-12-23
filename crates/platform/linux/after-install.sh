#!/bin/sh
# The rule for 道's hotkey counts at once, without a restart. A system without udev installs 道 too.
udevadm control --reload && udevadm trigger --subsystem-match=misc --subsystem-match=input || true
