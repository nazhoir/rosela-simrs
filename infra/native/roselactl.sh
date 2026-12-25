#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Installed as /usr/local/sbin/roselactl: runs roselactl with the settings
# in /etc/rosela, for example `sudo roselactl audit-verify`.
set -eu
. /opt/rosela/lib/rosela-native.sh
require_root
ctl "$@"
