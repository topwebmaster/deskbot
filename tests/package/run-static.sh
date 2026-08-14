#!/bin/sh
set -eu

node --test tests/package/*.test.mjs
sh -n packaging/build-deb.sh packaging/debian/postinst packaging/debian/prerm packaging/debian/postrm
sh tests/package/package-assembly.sh
sh tests/package/package-reproducibility.sh
