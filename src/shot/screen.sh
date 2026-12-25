#!/usr/bin/env bash
if ! command -v Xvfb || ! ls /usr/share/vulkan/icd.d/lvp_icd*; then
  echo "Installing Xvfb and Mesa on this server" >&2
  apt() { sudo apt-get -o DPkg::Lock::Timeout=120 "$@"; }
  apt update && apt install -y xvfb mesa-vulkan-drivers
fi >/dev/null 2> >(grep ^Installing >&2)
